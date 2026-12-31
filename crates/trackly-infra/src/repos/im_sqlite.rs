//! SQLite-адаптер ядра мессенджера im_* (V058, Phase 43).
//!
//! Нулевой по размеру репозиторий со встроенными функциями над `&Connection`
//! (`Transaction` разыменовывается). Все запросы параметризованы. Бизнес-проверок
//! членства и публикации событий здесь нет — это слой сервиса.

use std::collections::HashMap;

use rusqlite::{params, Connection, OptionalExtension, Row};
use trackly_core::domain::im::{ConversationKind, VisibleWindow, EMPTY_DOC_JSON};
use trackly_core::error::AppError;

use super::im_access::{eligible_user_count_on, ELIGIBLE_SQL};
use super::request_chat;
use crate::error_conversions::map_rusqlite;

/// SQLite-backed IM repository (zero-sized).
#[derive(Debug, Default, Clone)]
pub struct SqliteImRepository;

/// Строка результата поиска по сообщениям (D-27, D-29).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SearchHitRow {
    pub message_id: i64,
    pub conversation_id: i64,
    pub seq: i64,
    pub created_at_utc: i64,
    pub author_user_id: Option<i64>,
    pub body_text: String,
}

/// Беседа.
#[derive(Debug, Clone)]
pub struct ImConversationRow {
    pub id: i64,
    pub kind: ConversationKind,
    pub title: Option<String>,
    pub dialog_key: Option<String>,
    pub created_by_user_id: i64,
    pub created_at_utc: i64,
    pub last_seq: i64,
    pub archived_at_utc: Option<i64>,
    /// Заявка-родитель; задана только у беседы вида `Request` (V075).
    pub request_id: Option<i64>,
}

/// Строка списка участников комнаты.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImMemberListRow {
    pub user_id: i64,
    pub full_name: String,
    pub role: String,
    pub joined_at_utc: i64,
    /// Вышел из комнаты «для всех» (там выход - это `hidden_at_utc`); у остальных
    /// видов всегда false: скрытие комнаты - «Убрать из списка», а не выход.
    pub left: bool,
}

/// Ревизия-снимок сообщения (D-13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImRevisionRow {
    pub rev: i64,
    pub body_json: String,
    pub body_text: String,
    pub deleted: bool,
    pub edited_at_utc: Option<i64>,
}

/// Вложение версии правки; `removed_by_edit` - файл есть в более ранней версии и
/// отсутствует в следующей за ней (его убрала эта правка).
#[derive(Debug, Clone)]
pub struct RevisionAttachment {
    pub row: super::im_ops::MessageAttachmentRow,
    pub removed_by_edit: bool,
}

/// Одна версия сообщения в истории правок.
#[derive(Debug, Clone)]
pub struct RevisionVersion {
    /// Время версии: `edited_at_utc`, у исходного текста - `created_at_utc`.
    pub at_utc: i64,
    pub original: bool,
    pub body_json: String,
    pub body_text: String,
    pub attachments: Vec<RevisionAttachment>,
    /// Id файлов документа версии, строки которых в таблице уже нет.
    pub missing_attachment_ids: Vec<i64>,
}

/// История правок сообщения: версии от новой к исходной.
#[derive(Debug, Clone)]
pub struct MessageRevisions {
    pub created_at_utc: i64,
    pub author_user_id: Option<i64>,
    pub versions: Vec<RevisionVersion>,
}

/// Строка участника.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImMemberRow {
    pub role: String,
    pub left_at_utc: Option<i64>,
    pub left_seq: Option<i64>,
    pub visible_from_seq: i64,
    pub last_read_seq: i64,
    /// Бессрочное заглушение беседы этим участником (Phase 51, D-01).
    pub muted: bool,
    /// «Убрать из списка»; у комнаты «для всех» это признак выхода (55.1, D-05).
    pub hidden_at_utc: Option<i64>,
}

/// Реакция в выдаче: эмодзи, счётчик, ставил ли зритель.
pub type ReactionCount = (String, i64, bool);

/// Реакции по id сообщения.
pub type ReactionsByMessage = HashMap<i64, Vec<ReactionCount>>;

/// Сообщение.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImMessageRow {
    pub id: i64,
    pub conversation_id: i64,
    pub seq: i64,
    pub rev: i64,
    pub kind: String,
    pub author_user_id: Option<i64>,
    pub client_msg_id: Option<String>,
    pub body_json: String,
    pub body_text: String,
    pub created_at_utc: i64,
    pub reply_to_id: Option<i64>,
    /// Сообщение удалено (надгробие); строки удалённых не фильтруются (D-06).
    pub deleted: bool,
    pub edited_at_utc: Option<i64>,
    pub fwd_author_user_id: Option<i64>,
    pub fwd_author_name: Option<String>,
    /// Надгробие стирания навсегда (Фаза 52, D-10): строка живёт только ради доставки
    /// дельтой по `rev`, страничные чтения её не отдают.
    pub purged: bool,
    /// «из заявки №N»: откуда сообщение пришло при объединении заявок (Phase 56, D-29).
    pub moved_from_request_id: Option<i64>,
}

/// Новое сообщение.
#[derive(Debug, Clone)]
pub struct ImMessageNew<'a> {
    pub conversation_id: i64,
    pub seq: i64,
    pub rev: i64,
    pub kind: &'a str,
    pub author_user_id: Option<i64>,
    pub client_msg_id: Option<&'a str>,
    pub body_json: &'a str,
    pub body_text: &'a str,
    pub created_at_utc: i64,
    pub fwd_author_user_id: Option<i64>,
    pub fwd_author_name: Option<&'a str>,
}

const MSG_COLS: &str = "id, conversation_id, seq, rev, kind, author_user_id, client_msg_id, \
    body_json, body_text, created_at_utc, reply_to_id, deleted_at_utc IS NOT NULL, \
    edited_at_utc, fwd_author_user_id, fwd_author_name, purged_at_utc IS NOT NULL, \
    moved_from_request_id";

fn map_msg(r: &Row<'_>) -> rusqlite::Result<ImMessageRow> {
    Ok(ImMessageRow {
        id: r.get(0)?,
        conversation_id: r.get(1)?,
        seq: r.get(2)?,
        rev: r.get(3)?,
        kind: r.get(4)?,
        author_user_id: r.get(5)?,
        client_msg_id: r.get(6)?,
        body_json: r.get(7)?,
        body_text: r.get(8)?,
        created_at_utc: r.get(9)?,
        reply_to_id: r.get(10)?,
        deleted: r.get(11)?,
        edited_at_utc: r.get(12)?,
        fwd_author_user_id: r.get(13)?,
        fwd_author_name: r.get(14)?,
        purged: r.get(15)?,
        moved_from_request_id: r.get(16)?,
    })
}

/// Вид беседы из колонки `idx`. Неизвестное значение - ошибка чтения, а не вид
/// по умолчанию.
pub(crate) fn conv_kind_at(r: &Row<'_>, idx: usize) -> rusqlite::Result<ConversationKind> {
    let raw: String = r.get(idx)?;
    ConversationKind::parse(&raw).ok_or_else(|| {
        rusqlite::Error::FromSqlConversionFailure(
            idx,
            rusqlite::types::Type::Text,
            format!("invalid im_conversations.kind in DB: {raw}").into(),
        )
    })
}

fn map_conv(r: &Row<'_>) -> rusqlite::Result<ImConversationRow> {
    Ok(ImConversationRow {
        id: r.get(0)?,
        kind: conv_kind_at(r, 1)?,
        title: r.get(2)?,
        dialog_key: r.get(3)?,
        created_by_user_id: r.get(4)?,
        created_at_utc: r.get(5)?,
        last_seq: r.get(6)?,
        archived_at_utc: r.get(7)?,
        request_id: r.get(8)?,
    })
}

fn map_member(r: &Row<'_>, off: usize) -> rusqlite::Result<ImMemberRow> {
    Ok(ImMemberRow {
        role: r.get(off)?,
        left_at_utc: r.get(off + 1)?,
        left_seq: r.get(off + 2)?,
        visible_from_seq: r.get(off + 3)?,
        last_read_seq: r.get(off + 4)?,
        muted: r.get::<_, i64>(off + 5)? != 0,
        hidden_at_utc: r.get(off + 6)?,
    })
}

/// Предикат окна: `seq >= lo`, `seq <= hi`, `rev <= max_rev` (NULL = без границы).
/// Параметры ?2 (lo), ?3 (hi), ?4 (max_rev); ?1 — беседа.
/// Выборки по строкам `im_members` одной беседы `?1`: у комнаты «для всех» строка
/// членства не означает, поэтому негодные (D-03) отсеиваются по `users`. Для
/// остальных видов условие всегда истинно.
fn everyone_eligible_sql() -> String {
    format!(
        "((SELECT kind FROM im_conversations WHERE id = ?1) <> 'everyone' \
          OR m.user_id IN (SELECT id FROM users WHERE {ELIGIBLE_SQL}))"
    )
}

/// У комнаты «для всех» вышедший (D-05) не входит в прочитавших и непрочитавших (D-11).
const EVERYONE_NOT_EXITED_SQL: &str =
    "((SELECT kind FROM im_conversations WHERE id = ?1) <> 'everyone' \
      OR m.hidden_at_utc IS NULL)";

const WINDOW_SQL: &str = "conversation_id = ?1 AND seq >= ?2 \
    AND (?3 IS NULL OR seq <= ?3) AND (?4 IS NULL OR rev <= ?4)";

/// Страница истории беседы по умолчанию (Фаза 48, `im_history`).
pub const HISTORY_PAGE_DEFAULT: i64 = 50;
/// Потолок страницы истории.
pub const HISTORY_PAGE_MAX: i64 = 200;

/// Откуда брать страницу истории.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryPointer {
    /// Последняя страница окна.
    Last,
    /// Строго старше `seq`.
    Before(i64),
    /// Строго новее `seq`.
    After(i64),
    /// Вокруг `seq`: сам `seq` и новее — примерно половина, старше — остаток.
    Around(i64),
}

/// Фраза FTS5: нормализованный запрос в кавычках с удвоением кавычек. Операторы
/// (`AND`, `OR`, `NEAR`, `*`, `-`) внутри фразы - обычный текст.
pub(super) fn fts_phrase(q: &str) -> String {
    format!(
        "\"{}\"",
        trackly_core::domain::im::norm_fts(q).replace('"', "\"\"")
    )
}

/// Экранирование метасимволов LIKE (`\`, `%`, `_`) под `ESCAPE '\'`.
pub(super) fn escape_like(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        if matches!(c, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

impl SqliteImRepository {
    /// Любой Conflict (UNIQUE, CHECK, FK) при вставке. Безопасность держится на
    /// повторном поиске по ключу: не найден — исходная ошибка пробрасывается.
    pub fn is_constraint_conflict(err: &AppError) -> bool {
        matches!(err, AppError::Conflict { .. })
    }

    pub fn create_conversation_on(
        &self,
        conn: &Connection,
        kind: ConversationKind,
        title: Option<&str>,
        dialog_key: Option<&str>,
        created_by: i64,
        now: i64,
    ) -> Result<i64, AppError> {
        conn.execute(
            "INSERT INTO im_conversations (kind, title, dialog_key, created_by_user_id, \
             created_at_utc) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![kind.as_str(), title, dialog_key, created_by, now],
        )
        .map_err(map_rusqlite)?;
        Ok(conn.last_insert_rowid())
    }

    /// Беседа заявки: участников нет, доступ вычисляется из заявки
    /// (`im_access::access_on`). Не более одной на заявку. До Фазы 56 вызывается
    /// только из тестов (D-08).
    pub fn create_request_conversation_on(
        &self,
        conn: &Connection,
        request_id: i64,
        created_by: i64,
        now: i64,
    ) -> Result<i64, AppError> {
        conn.execute(
            "INSERT INTO im_conversations (kind, request_id, created_by_user_id, \
             created_at_utc) VALUES (?1, ?2, ?3, ?4)",
            params![
                ConversationKind::Request.as_str(),
                request_id,
                created_by,
                now
            ],
        )
        .map_err(map_rusqlite)?;
        Ok(conn.last_insert_rowid())
    }

    pub fn insert_member_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        user_id: i64,
        role: &str,
        now: i64,
        visible_from_seq: i64,
    ) -> Result<(), AppError> {
        conn.execute(
            "INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc, \
             visible_from_seq) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![conversation_id, user_id, role, now, visible_from_seq],
        )
        .map_err(map_rusqlite)?;
        Ok(())
    }

    pub fn member_row_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        user_id: i64,
    ) -> Result<Option<ImMemberRow>, AppError> {
        conn.query_row(
            "SELECT role, left_at_utc, left_seq, visible_from_seq, last_read_seq, muted, \
             hidden_at_utc FROM im_members WHERE conversation_id = ?1 AND user_id = ?2",
            params![conversation_id, user_id],
            |r| map_member(r, 0),
        )
        .optional()
        .map_err(map_rusqlite)
    }

    pub fn active_member_ids_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
    ) -> Result<Vec<i64>, AppError> {
        let mut st = conn
            .prepare(
                "SELECT user_id FROM im_members WHERE conversation_id = ?1 \
                 AND left_at_utc IS NULL ORDER BY user_id",
            )
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map([conversation_id], |r| r.get(0))
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<i64>, _>>().map_err(map_rusqlite)
    }

    /// `left_at_utc` и `left_seq` ставятся вместе (D-06).
    pub fn mark_left_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        user_id: i64,
        now: i64,
        left_seq: i64,
    ) -> Result<(), AppError> {
        conn.execute(
            "UPDATE im_members SET left_at_utc = ?3, left_seq = ?4 \
             WHERE conversation_id = ?1 AND user_id = ?2",
            params![conversation_id, user_id, now, left_seq],
        )
        .map_err(map_rusqlite)?;
        Ok(())
    }

    /// D-02 / D-11: возврат — `joined_at_utc` перезаписывается, видна вся история,
    /// непрочитанным считается только то, что после входа, роль — `member`.
    pub fn rejoin_member_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        user_id: i64,
        now: i64,
    ) -> Result<(), AppError> {
        conn.execute(
            "UPDATE im_members SET left_at_utc = NULL, left_seq = NULL, joined_at_utc = ?3, \
             visible_from_seq = 0, role = 'member', hidden_at_utc = NULL, \
             last_read_seq = (SELECT last_seq FROM im_conversations WHERE id = ?1) \
             WHERE conversation_id = ?1 AND user_id = ?2",
            params![conversation_id, user_id, now],
        )
        .map_err(map_rusqlite)?;
        Ok(())
    }

    /// Вход нового участника: вся история (D-11), прочитанным считается всё до входа.
    pub fn insert_member_joined_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        user_id: i64,
        role: &str,
        now: i64,
    ) -> Result<(), AppError> {
        conn.execute(
            "INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc, \
             visible_from_seq, last_read_seq) VALUES (?1, ?2, ?3, ?4, 0, \
             (SELECT last_seq FROM im_conversations WHERE id = ?1))",
            params![conversation_id, user_id, role, now],
        )
        .map_err(map_rusqlite)?;
        Ok(())
    }

    pub fn conversation_row_on(
        &self,
        conn: &Connection,
        id: i64,
    ) -> Result<Option<ImConversationRow>, AppError> {
        conn.query_row(
            "SELECT id, kind, title, dialog_key, created_by_user_id, created_at_utc, \
             last_seq, archived_at_utc, request_id FROM im_conversations WHERE id = ?1",
            [id],
            map_conv,
        )
        .optional()
        .map_err(map_rusqlite)
    }

    /// Закреплённое сообщение беседы: (id сообщения, кем закреплено, когда).
    pub fn pinned_of_on(
        &self,
        conn: &Connection,
        conv: i64,
    ) -> Result<Option<(i64, i64, i64)>, AppError> {
        let r = conn
            .query_row(
                "SELECT pinned_message_id, pinned_by_user_id, pinned_at_utc \
                 FROM im_conversations c WHERE c.id = ?1 AND (pinned_message_id IS NULL \
                 OR EXISTS (SELECT 1 FROM im_messages m WHERE m.id = c.pinned_message_id \
                            AND m.purged_at_utc IS NULL))",
                [conv],
                |r| {
                    Ok((
                        r.get::<_, Option<i64>>(0)?,
                        r.get::<_, Option<i64>>(1)?,
                        r.get::<_, Option<i64>>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(map_rusqlite)?;
        Ok(match r {
            Some((Some(m), by, at)) => Some((m, by.unwrap_or(0), at.unwrap_or(0))),
            _ => None,
        })
    }

    pub fn find_dialog_by_key_on(
        &self,
        conn: &Connection,
        key: &str,
    ) -> Result<Option<i64>, AppError> {
        conn.query_row(
            "SELECT id FROM im_conversations WHERE dialog_key = ?1",
            [key],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_rusqlite)
    }

    /// D-05: архив — колонка.
    pub fn set_archived_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        now: i64,
    ) -> Result<(), AppError> {
        conn.execute(
            "UPDATE im_conversations SET archived_at_utc = ?2 WHERE id = ?1",
            params![conversation_id, now],
        )
        .map_err(map_rusqlite)?;
        Ok(())
    }

    /// Возврат комнаты из архива (ADM-06).
    pub fn unset_archived_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
    ) -> Result<(), AppError> {
        conn.execute(
            "UPDATE im_conversations SET archived_at_utc = NULL WHERE id = ?1",
            params![conversation_id],
        )
        .map_err(map_rusqlite)?;
        Ok(())
    }

    /// При передаче роли сначала понижать прежнего Автора, затем повышать нового
    /// (частичный UNIQUE-индекс не допускает двух действующих Авторов).
    pub fn set_member_role_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        user_id: i64,
        role: &str,
    ) -> Result<(), AppError> {
        conn.execute(
            "UPDATE im_members SET role = ?3 WHERE conversation_id = ?1 AND user_id = ?2",
            params![conversation_id, user_id, role],
        )
        .map_err(map_rusqlite)?;
        Ok(())
    }

    /// Действующие участники комнаты с именами; вышедшие из «для всех» - с `left`.
    pub fn member_list_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
    ) -> Result<Vec<ImMemberListRow>, AppError> {
        let mut st = conn
            .prepare(&format!(
                "SELECT m.user_id, u.full_name, m.role, m.joined_at_utc, \
                 m.hidden_at_utc IS NOT NULL AND EXISTS (SELECT 1 FROM im_conversations c \
                 WHERE c.id = m.conversation_id AND c.kind = 'everyone') \
                 FROM im_members m JOIN users u ON u.id = m.user_id \
                 WHERE m.conversation_id = ?1 AND m.left_at_utc IS NULL AND {} \
                 ORDER BY m.joined_at_utc, m.user_id",
                everyone_eligible_sql()
            ))
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map([conversation_id], |r| {
                Ok(ImMemberListRow {
                    user_id: r.get(0)?,
                    full_name: r.get(1)?,
                    role: r.get(2)?,
                    joined_at_utc: r.get(3)?,
                    left: r.get(4)?,
                })
            })
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
    }

    /// Кандидаты в преемники Автора: (user_id, joined_at_utc) — формат `pick_successor`.
    pub fn successor_candidates_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        exclude_user: i64,
    ) -> Result<Vec<(i64, i64)>, AppError> {
        let mut st = conn
            .prepare(
                "SELECT m.user_id, m.joined_at_utc FROM im_members m \
                 JOIN users u ON u.id = m.user_id \
                 WHERE m.conversation_id = ?1 AND m.left_at_utc IS NULL AND m.user_id <> ?2 \
                 AND u.is_active = 1 AND u.deleted_at_utc IS NULL AND u.is_system = 0 \
                 ORDER BY m.joined_at_utc, m.user_id",
            )
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map(params![conversation_id, exclude_user], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
    }

    /// Кандидаты в преемники Автора комнаты «для всех» (D-18): те же условия, что у
    /// [`Self::successor_candidates_on`], и пользователь не вышел. Третье поле -
    /// открывал ли он комнату: (user_id, joined_at_utc, opened).
    pub fn everyone_successor_candidates_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        exclude_user: i64,
    ) -> Result<Vec<(i64, i64, bool)>, AppError> {
        let mut st = conn
            .prepare(
                "SELECT m.user_id, m.joined_at_utc, m.last_read_at_utc IS NOT NULL \
                 FROM im_members m JOIN users u ON u.id = m.user_id \
                 WHERE m.conversation_id = ?1 AND m.left_at_utc IS NULL \
                 AND m.hidden_at_utc IS NULL AND m.user_id <> ?2 \
                 AND u.is_active = 1 AND u.deleted_at_utc IS NULL AND u.is_system = 0 \
                 ORDER BY m.joined_at_utc, m.user_id",
            )
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map(params![conversation_id, exclude_user], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
    }

    /// Все комнаты «для всех» по возрастанию id.
    pub fn everyone_conversation_ids_on(&self, conn: &Connection) -> Result<Vec<i64>, AppError> {
        let mut st = conn
            .prepare("SELECT id FROM im_conversations WHERE kind = 'everyone' ORDER BY id")
            .map_err(map_rusqlite)?;
        let rows = st.query_map([], |r| r.get(0)).map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<i64>, _>>().map_err(map_rusqlite)
    }

    /// Комнаты (не диалоги), где пользователь — действующий участник.
    ///
    /// `everyone` здесь намеренно нет: по этому списку отключение учётной записи
    /// замораживает окно и пишет системную строку, а разблокированный обязан снова
    /// видеть комнату «для всех» целиком (D-10).
    pub fn active_rooms_of_user_on(
        &self,
        conn: &Connection,
        user_id: i64,
    ) -> Result<Vec<i64>, AppError> {
        let mut st = conn
            .prepare(
                "SELECT c.id FROM im_members m JOIN im_conversations c ON c.id = m.conversation_id \
                 WHERE m.user_id = ?1 AND m.left_at_utc IS NULL AND c.kind = 'room' ORDER BY c.id",
            )
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map([user_id], |r| r.get(0))
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<i64>, _>>().map_err(map_rusqlite)
    }

    /// Люди для выбора: только id и ФИО; отключённые, удалённые, системный и сам
    /// ищущий исключены в SQL.
    pub fn active_users_on(
        &self,
        conn: &Connection,
        exclude_user: i64,
    ) -> Result<Vec<(i64, String)>, AppError> {
        let mut st = conn
            .prepare(
                "SELECT id, full_name FROM users WHERE is_active = 1 \
                 AND deleted_at_utc IS NULL AND is_system = 0 AND id <> ?1 \
                 ORDER BY full_name, id",
            )
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map([exclude_user], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
    }

    pub fn user_name_on(&self, conn: &Connection, id: i64) -> Result<Option<String>, AppError> {
        conn.query_row("SELECT full_name FROM users WHERE id = ?1", [id], |r| {
            r.get(0)
        })
        .optional()
        .map_err(map_rusqlite)
    }

    /// Второй участник диалога: (id, ФИО, активен ли).
    pub fn dialog_peer_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        user_id: i64,
    ) -> Result<Option<(i64, String, bool)>, AppError> {
        conn.query_row(
            "SELECT u.id, u.full_name, (u.is_active = 1 AND u.deleted_at_utc IS NULL) \
             FROM im_members m JOIN users u ON u.id = m.user_id \
             WHERE m.conversation_id = ?1 AND m.user_id <> ?2 ORDER BY m.user_id LIMIT 1",
            params![conversation_id, user_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, bool>(2)?)),
        )
        .optional()
        .map_err(map_rusqlite)
    }

    /// Серверный счётчик непрочитанного: текстовые сообщения чужих авторов с
    /// `seq` выше курсора прочтения в окне видимости (D-07). Системные строки и
    /// собственные сообщения не считаются.
    pub fn unread_count_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        user_id: i64,
        last_read_seq: i64,
        visible_from_seq: i64,
    ) -> Result<i64, AppError> {
        conn.query_row(
            "SELECT COUNT(*) FROM im_messages WHERE conversation_id = ?1 AND kind = 'text' \
             AND author_user_id IS NOT NULL AND author_user_id <> ?2 \
             AND seq > ?3 AND seq >= ?4 AND deleted_at_utc IS NULL AND purged_at_utc IS NULL",
            params![conversation_id, user_id, last_read_seq, visible_from_seq],
            |r| r.get(0),
        )
        .map_err(map_rusqlite)
    }

    /// Phase 51 (D-04, ALR-05): число непрочитанных сообщений, обращённых к читателю:
    /// упоминание его, «@все» или ответ на его сообщение. Заглушение не учитывается.
    /// Старые сообщения без строк `im_mentions` считаются только как ответы (D-30).
    /// Прочитанное поимённо (`im_message_reads`, только беседы заявок) - прочитано, где бы
    /// ни стоял курсор.
    pub fn unread_mention_count_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        user_id: i64,
        last_read_seq: i64,
        visible_from_seq: i64,
    ) -> Result<i64, AppError> {
        // Лента и счётчики заявок зовут это на каждую заявку: разбор запроса здесь дороже его
        // самого, поэтому запрос берётся из кэша соединения.
        let fresh: i64 = conn
            .prepare_cached(
                "SELECT COUNT(*) FROM im_messages m WHERE m.conversation_id = ?1 \
                 AND m.kind = 'text' \
                 AND m.author_user_id IS NOT NULL AND m.author_user_id <> ?2 \
                 AND m.seq > ?3 AND m.seq >= ?4 AND m.deleted_at_utc IS NULL \
                 AND m.purged_at_utc IS NULL \
                 AND NOT EXISTS (SELECT 1 FROM im_message_reads mr \
                                 WHERE mr.message_id = m.id AND mr.user_id = ?2) \
                 AND (EXISTS (SELECT 1 FROM im_mentions x WHERE x.message_id = m.id \
                              AND x.user_id IN (?2, 0)) \
                      OR m.reply_to_id IN (SELECT id FROM im_messages \
                           WHERE conversation_id = ?1 AND author_user_id = ?2))",
            )
            .and_then(|mut s| {
                s.query_row(
                    params![conversation_id, user_id, last_read_seq, visible_from_seq],
                    |r| r.get(0),
                )
            })
            .map_err(map_rusqlite)?;
        // R-WR-04: упоминания, добавленные правкой уже прочитанного (курсором или поимённо);
        // непрочитанные посчитаны выше, второй раз не считаются.
        let edited: i64 = conn
            .prepare_cached(
                "SELECT COUNT(*) FROM im_mention_unread u \
                 JOIN im_messages m ON m.id = u.message_id \
                 WHERE u.user_id = ?2 AND u.conversation_id = ?1 AND m.conversation_id = ?1 \
                 AND m.kind = 'text' AND m.author_user_id <> ?2 \
                 AND (m.seq <= ?3 OR EXISTS (SELECT 1 FROM im_message_reads mr \
                                             WHERE mr.message_id = m.id AND mr.user_id = ?2)) \
                 AND m.seq >= ?4 AND m.deleted_at_utc IS NULL \
                 AND m.purged_at_utc IS NULL",
            )
            .and_then(|mut s| {
                s.query_row(
                    params![conversation_id, user_id, last_read_seq, visible_from_seq],
                    |r| r.get(0),
                )
            })
            .map_err(map_rusqlite)?;
        Ok(fresh + edited)
    }

    /// Фаза 52 (R-WR-04): id сообщений страницы, по которым у читателя есть строка
    /// `im_mention_unread` (упоминание от правки прочитанного, ещё не снятое).
    pub fn mention_unseen_for_page_on(
        &self,
        conn: &Connection,
        user_id: i64,
        rows: &[&ImMessageRow],
    ) -> Result<std::collections::HashSet<i64>, AppError> {
        let ids: Vec<i64> = rows
            .iter()
            .filter(|r| !r.deleted && r.kind == "text" && r.author_user_id != Some(user_id))
            .map(|r| r.id)
            .collect();
        let mut out = std::collections::HashSet::new();
        if ids.is_empty() {
            return Ok(out);
        }
        let marks = vec!["?"; ids.len()].join(",");
        let mut st = conn
            .prepare(&format!(
                "SELECT message_id FROM im_mention_unread \
                 WHERE user_id = ? AND message_id IN ({marks})"
            ))
            .map_err(map_rusqlite)?;
        let mut args: Vec<i64> = vec![user_id];
        args.extend(&ids);
        let it = st
            .query_map(rusqlite::params_from_iter(args.iter()), |r| {
                r.get::<_, i64>(0)
            })
            .map_err(map_rusqlite)?;
        for x in it {
            out.insert(x.map_err(map_rusqlite)?);
        }
        Ok(out)
    }

    /// Максимальная `rev` сообщений беседы в окне - стартовый курсор `im_sync` (0, если пусто).
    /// Надгробия учитываются: курсор не должен отставать от стирания.
    pub fn last_rev_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        visible_from_seq: i64,
    ) -> Result<i64, AppError> {
        conn.query_row(
            "SELECT COALESCE(MAX(rev), 0) FROM im_messages \
             WHERE conversation_id = ?1 AND seq >= ?2",
            params![conversation_id, visible_from_seq],
            |r| r.get(0),
        )
        .map_err(map_rusqlite)
    }

    /// Признак внимания для страницы сообщений глазами `user_id`: id сообщения ->
    /// (`mention` | `reply` | `all` | `added`, ревизия). Приоритет mention > reply > all;
    /// `added` - только у системной строки с меткой для читателя. Свои и удалённые
    /// сообщения признака не имеют. Три запроса на страницу, не на сообщение.
    pub fn attention_for_page_on(
        &self,
        conn: &Connection,
        user_id: i64,
        rows: &[&ImMessageRow],
    ) -> Result<HashMap<i64, (&'static str, i64)>, AppError> {
        let mut out: HashMap<i64, (&'static str, i64)> = HashMap::new();
        let cand: Vec<&ImMessageRow> = rows
            .iter()
            .copied()
            .filter(|r| !r.deleted && r.author_user_id != Some(user_id))
            .collect();
        if cand.is_empty() {
            return Ok(out);
        }
        let text_ids: Vec<i64> = cand
            .iter()
            .filter(|r| r.kind == "text")
            .map(|r| r.id)
            .collect();
        // Упоминания: mention (моя строка) и all (строка 0).
        let mut mention: HashMap<i64, i64> = HashMap::new();
        let mut all: HashMap<i64, i64> = HashMap::new();
        if !text_ids.is_empty() {
            let marks = vec!["?"; text_ids.len()].join(",");
            let mut st = conn
                .prepare(&format!(
                    "SELECT message_id, user_id, rev FROM im_mentions \
                     WHERE user_id IN (?, 0) AND message_id IN ({marks})"
                ))
                .map_err(map_rusqlite)?;
            let mut args: Vec<i64> = vec![user_id];
            args.extend(&text_ids);
            let it = st
                .query_map(rusqlite::params_from_iter(args.iter()), |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, i64>(2)?,
                    ))
                })
                .map_err(map_rusqlite)?;
            for x in it {
                let (mid, uid, rev) = x.map_err(map_rusqlite)?;
                if uid == 0 {
                    all.insert(mid, rev);
                } else {
                    mention.insert(mid, rev);
                }
            }
        }
        // Ответы на мои сообщения.
        let reply_ids: Vec<i64> = cand
            .iter()
            .filter(|r| r.kind == "text")
            .filter_map(|r| r.reply_to_id)
            .collect();
        let mut mine: std::collections::HashSet<i64> = std::collections::HashSet::new();
        if !reply_ids.is_empty() {
            let marks = vec!["?"; reply_ids.len()].join(",");
            let mut st = conn
                .prepare(&format!(
                    "SELECT id FROM im_messages WHERE author_user_id = ? AND id IN ({marks})"
                ))
                .map_err(map_rusqlite)?;
            let mut args: Vec<i64> = vec![user_id];
            args.extend(&reply_ids);
            let it = st
                .query_map(rusqlite::params_from_iter(args.iter()), |r| {
                    r.get::<_, i64>(0)
                })
                .map_err(map_rusqlite)?;
            for x in it {
                mine.insert(x.map_err(map_rusqlite)?);
            }
        }
        // Метки «добавили»: пары (беседа, seq) системных строк страницы.
        let mut added: std::collections::HashSet<(i64, i64)> = std::collections::HashSet::new();
        let sys: Vec<&ImMessageRow> = cand
            .iter()
            .copied()
            .filter(|r| r.kind == "system")
            .collect();
        if !sys.is_empty() {
            let marks = vec!["?"; sys.len()].join(",");
            let mut st = conn
                .prepare(&format!(
                    "SELECT conversation_id, seq FROM im_added_notice \
                     WHERE user_id = ? AND seq IN ({marks})"
                ))
                .map_err(map_rusqlite)?;
            let mut args: Vec<i64> = vec![user_id];
            args.extend(sys.iter().map(|r| r.seq));
            let it = st
                .query_map(rusqlite::params_from_iter(args.iter()), |r| {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
                })
                .map_err(map_rusqlite)?;
            for x in it {
                added.insert(x.map_err(map_rusqlite)?);
            }
        }
        for r in cand {
            if r.kind == "system" {
                if added.contains(&(r.conversation_id, r.seq)) {
                    out.insert(r.id, ("added", r.seq));
                }
                continue;
            }
            if let Some(rev) = mention.get(&r.id) {
                out.insert(r.id, ("mention", *rev));
            } else if r.reply_to_id.is_some_and(|rid| mine.contains(&rid)) {
                // Ответ создаётся один раз: первая ревизия равна seq.
                out.insert(r.id, ("reply", r.seq));
            } else if let Some(rev) = all.get(&r.id) {
                out.insert(r.id, ("all", *rev));
            }
        }
        Ok(out)
    }

    /// Курсор прочтения собеседника диалога (для галочек).
    pub fn member_last_read_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        user_id: i64,
    ) -> Result<Option<i64>, AppError> {
        conn.query_row(
            "SELECT last_read_seq FROM im_members WHERE conversation_id = ?1 AND user_id = ?2",
            params![conversation_id, user_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_rusqlite)
    }

    /// ФИО текущих (не вышедших) участников беседы.
    pub fn member_names_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
    ) -> Result<Vec<String>, AppError> {
        let mut st = conn
            .prepare(
                "SELECT u.full_name FROM im_members m JOIN users u ON u.id = m.user_id \
                 WHERE m.conversation_id = ?1 AND m.left_at_utc IS NULL \
                 ORDER BY u.full_name, u.id",
            )
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map([conversation_id], |r| r.get::<_, String>(0))
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
    }

    /// ФИО пользователей по id (для `authorFullName`).
    pub fn user_names_on(
        &self,
        conn: &Connection,
        ids: &[i64],
    ) -> Result<std::collections::HashMap<i64, String>, AppError> {
        let mut out = std::collections::HashMap::new();
        let mut st = conn
            .prepare("SELECT full_name FROM users WHERE id = ?1")
            .map_err(map_rusqlite)?;
        for id in ids {
            if out.contains_key(id) {
                continue;
            }
            if let Some(n) = st
                .query_row([id], |r| r.get::<_, String>(0))
                .optional()
                .map_err(map_rusqlite)?
            {
                out.insert(*id, n);
            }
        }
        Ok(out)
    }

    /// Беседы, скрытые пользователем («Убрать из списка», D-14).
    pub fn hidden_conversation_ids_on(
        &self,
        conn: &Connection,
        user_id: i64,
    ) -> Result<std::collections::HashSet<i64>, AppError> {
        let mut st = conn
            .prepare(
                "SELECT conversation_id FROM im_members \
                 WHERE user_id = ?1 AND hidden_at_utc IS NOT NULL",
            )
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map([user_id], |r| r.get::<_, i64>(0))
            .map_err(map_rusqlite)?;
        rows.collect::<Result<_, _>>().map_err(map_rusqlite)
    }

    pub fn pin_count_on(&self, conn: &Connection, user_id: i64) -> Result<i64, AppError> {
        conn.query_row(
            "SELECT COUNT(*) FROM im_pins WHERE user_id = ?1",
            [user_id],
            |r| r.get(0),
        )
        .map_err(map_rusqlite)
    }

    /// Идемпотентно.
    pub fn pin_on(
        &self,
        conn: &Connection,
        user_id: i64,
        conversation_id: i64,
        now: i64,
    ) -> Result<(), AppError> {
        conn.execute(
            "INSERT OR IGNORE INTO im_pins (user_id, conversation_id, pinned_at_utc) \
             VALUES (?1, ?2, ?3)",
            params![user_id, conversation_id, now],
        )
        .map_err(map_rusqlite)?;
        Ok(())
    }

    pub fn unpin_on(
        &self,
        conn: &Connection,
        user_id: i64,
        conversation_id: i64,
    ) -> Result<(), AppError> {
        conn.execute(
            "DELETE FROM im_pins WHERE user_id = ?1 AND conversation_id = ?2",
            params![user_id, conversation_id],
        )
        .map_err(map_rusqlite)?;
        Ok(())
    }

    pub fn is_pinned_on(
        &self,
        conn: &Connection,
        user_id: i64,
        conversation_id: i64,
    ) -> Result<bool, AppError> {
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM im_pins WHERE user_id = ?1 AND conversation_id = ?2)",
            params![user_id, conversation_id],
            |r| r.get(0),
        )
        .map_err(map_rusqlite)
    }

    /// conv → pinned_at_utc.
    pub fn pins_of_user_on(
        &self,
        conn: &Connection,
        user_id: i64,
    ) -> Result<HashMap<i64, i64>, AppError> {
        let mut st = conn
            .prepare("SELECT conversation_id, pinned_at_utc FROM im_pins WHERE user_id = ?1")
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map([user_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(map_rusqlite)?;
        rows.collect::<Result<HashMap<_, _>, _>>()
            .map_err(map_rusqlite)
    }

    /// D-13: снимок ТЕКУЩЕГО состояния сообщения (до правки/удаления).
    pub fn snapshot_message_revision_on(
        &self,
        conn: &Connection,
        message_id: i64,
        now: i64,
    ) -> Result<(), AppError> {
        conn.execute(
            "INSERT OR REPLACE INTO im_message_revisions \
             (message_id, rev, body_json, body_text, deleted, snapshot_at_utc, edited_at_utc) \
             SELECT id, rev, body_json, body_text, deleted_at_utc IS NOT NULL, ?2, edited_at_utc \
             FROM im_messages WHERE id = ?1",
            params![message_id, now],
        )
        .map_err(map_rusqlite)?;
        Ok(())
    }

    /// Последняя ревизия с `rev <= max_rev`.
    pub fn revision_as_of_on(
        &self,
        conn: &Connection,
        message_id: i64,
        max_rev: i64,
    ) -> Result<Option<ImRevisionRow>, AppError> {
        conn.query_row(
            "SELECT rev, body_json, body_text, deleted, edited_at_utc FROM im_message_revisions \
             WHERE message_id = ?1 AND rev <= ?2 ORDER BY rev DESC LIMIT 1",
            params![message_id, max_rev],
            |r| {
                Ok(ImRevisionRow {
                    rev: r.get(0)?,
                    body_json: r.get(1)?,
                    body_text: r.get(2)?,
                    deleted: r.get(3)?,
                    edited_at_utc: r.get(4)?,
                })
            },
        )
        .optional()
        .map_err(map_rusqlite)
    }

    /// D-04: новый seq/rev одним запросом; вызывать на соединении единственного
    /// писателя внутри транзакции (откат возвращает счётчик).
    pub fn bump_last_seq_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
    ) -> Result<i64, AppError> {
        conn.query_row(
            "UPDATE im_conversations SET last_seq = last_seq + 1 WHERE id = ?1 \
             RETURNING last_seq",
            [conversation_id],
            |r| r.get(0),
        )
        .map_err(map_rusqlite)
    }

    pub fn last_seq_on(&self, conn: &Connection, conversation_id: i64) -> Result<i64, AppError> {
        conn.query_row(
            "SELECT last_seq FROM im_conversations WHERE id = ?1",
            [conversation_id],
            |r| r.get(0),
        )
        .map_err(map_rusqlite)
    }

    pub fn find_by_client_id_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        author_user_id: i64,
        client_msg_id: &str,
    ) -> Result<Option<ImMessageRow>, AppError> {
        conn.query_row(
            &format!(
                "SELECT {MSG_COLS} FROM im_messages WHERE conversation_id = ?1 \
                 AND author_user_id = ?2 AND client_msg_id = ?3"
            ),
            params![conversation_id, author_user_id, client_msg_id],
            map_msg,
        )
        .optional()
        .map_err(map_rusqlite)
    }

    /// D-27/D-29: поиск по сообщениям всех бесед вызывающего. Членство и окно видимости
    /// входят в сам SQL (JOIN im_members): окно `visible_from_seq`, у вышедшего
    /// `seq <= left_seq`, скрытые беседы и удалённые не ищутся.
    /// Запрос от 3 знаков идёт фразой FTS5, 2 знака - через `tr_fold` LIKE с потолком
    /// просмотра, 1 знак - пустой результат. Результат: новые сначала, `limit` строк.
    ///
    /// S-WR-01: строки вышедшего, не менявшиеся после выхода (`rev <= left_seq`), ищутся
    /// по индексу; изменённые после выхода (правка, реакция) - по снимку ревизии на
    /// `left_seq` (`search_left_changed_on`), иначе любая реакция выбрасывала бы
    /// сообщение из поиска вышедшего, а правка подменяла бы искомый текст.
    pub fn search_messages_on(
        &self,
        conn: &Connection,
        user_id: i64,
        query: &str,
        before_id: Option<i64>,
        limit: i64,
    ) -> Result<Vec<SearchHitRow>, AppError> {
        self.search_messages_scan_on(conn, user_id, query, before_id, limit)
            .map(|(hits, _)| hits)
    }

    /// То же, что `search_messages_on`, плюс признак `scan_exhausted` (S-IN-04): короткий
    /// путь (2 знака) просмотрел `SEARCH_SHORT_SCAN_MAX` строк и упёрся в потолок, значит
    /// за ним могут быть ещё совпадения, даже если на странице их меньше лимита.
    pub fn search_messages_scan_on(
        &self,
        conn: &Connection,
        user_id: i64,
        query: &str,
        before_id: Option<i64>,
        limit: i64,
    ) -> Result<(Vec<SearchHitRow>, bool), AppError> {
        if limit <= 0 {
            return Ok((Vec::new(), false));
        }
        let (mut hits, ex_a) = self.search_indexed_on(conn, user_id, query, before_id, limit)?;
        let (more, ex_b) = self.search_left_changed_on(conn, user_id, query, before_id, limit)?;
        hits.extend(more);
        hits.sort_by_key(|h| std::cmp::Reverse(h.message_id));
        hits.dedup_by_key(|h| h.message_id);
        hits.truncate(usize::try_from(limit).unwrap_or(0));
        Ok((hits, ex_a || ex_b))
    }

    /// Окно вышедшего, строки, изменённые после выхода (`rev > left_seq`): текст берётся
    /// из снимка ревизии на `left_seq`, совпадение - подстрокой со свёрткой регистра и
    /// `ё = е` (как индекс и короткий путь). Удалённые сейчас не ищутся (D-27); строка без
    /// снимка или удалённая в снимке - тоже. Просмотр ограничен `SEARCH_SHORT_SCAN_MAX`.
    fn search_left_changed_on(
        &self,
        conn: &Connection,
        user_id: i64,
        query: &str,
        before_id: Option<i64>,
        limit: i64,
    ) -> Result<(Vec<SearchHitRow>, bool), AppError> {
        use trackly_core::domain::im::{name_matches, SEARCH_SHORT_SCAN_MAX};
        let q = query.trim();
        if q.chars().count() < 2 || limit <= 0 {
            return Ok((Vec::new(), false));
        }
        let mut st = conn
            .prepare(&format!(
                "SELECT m.id, m.conversation_id, m.seq, m.created_at_utc, m.author_user_id, \
                 mem.left_seq FROM im_messages m \
                 JOIN im_members mem ON mem.conversation_id = m.conversation_id \
                 AND mem.user_id = :me \
                 JOIN im_conversations c ON c.id = m.conversation_id \
                 AND c.kind IN ('dialog', 'room', 'everyone') \
                 WHERE m.kind = 'text' AND m.deleted_at_utc IS NULL AND m.purged_at_utc IS NULL \
                 AND mem.hidden_at_utc IS NULL AND mem.left_at_utc IS NOT NULL \
                 AND mem.left_seq IS NOT NULL AND m.seq >= mem.visible_from_seq \
                 AND m.seq <= mem.left_seq AND m.rev > mem.left_seq \
                 AND (c.kind <> 'everyone' \
                      OR mem.user_id IN (SELECT id FROM users WHERE {ELIGIBLE_SQL})) \
                 AND (:before IS NULL OR m.id < :before) \
                 ORDER BY m.id DESC LIMIT :scan"
            ))
            .map_err(map_rusqlite)?;
        let cands: Vec<(SearchHitRow, i64)> = st
            .query_map(
                rusqlite::named_params! {
                    ":me": user_id, ":before": before_id, ":scan": SEARCH_SHORT_SCAN_MAX
                },
                |r| {
                    Ok((
                        SearchHitRow {
                            message_id: r.get(0)?,
                            conversation_id: r.get(1)?,
                            seq: r.get(2)?,
                            created_at_utc: r.get(3)?,
                            author_user_id: r.get(4)?,
                            body_text: String::new(),
                        },
                        r.get(5)?,
                    ))
                },
            )
            .map_err(map_rusqlite)?
            .collect::<Result<_, _>>()
            .map_err(map_rusqlite)?;
        let scan_exhausted = cands.len() as i64 >= SEARCH_SHORT_SCAN_MAX;
        let mut out = Vec::new();
        for (mut hit, hi) in cands {
            let Some(rev) = self.revision_as_of_on(conn, hit.message_id, hi)? else {
                continue;
            };
            if rev.deleted || !name_matches(&rev.body_text, q) {
                continue;
            }
            hit.body_text = rev.body_text;
            out.push(hit);
            if out.len() as i64 >= limit {
                break;
            }
        }
        Ok((out, scan_exhausted))
    }

    /// Поиск по индексу (FTS5 / `tr_fold`) среди строк, видимых как есть: у текущего
    /// участника - живые строки окна, у вышедшего - не менявшиеся после выхода.
    fn search_indexed_on(
        &self,
        conn: &Connection,
        user_id: i64,
        query: &str,
        before_id: Option<i64>,
        limit: i64,
    ) -> Result<(Vec<SearchHitRow>, bool), AppError> {
        use trackly_core::domain::im::{fold_name, norm_fts, SEARCH_SHORT_SCAN_MAX};
        const COLS: &str = "m.id, m.conversation_id, m.seq, m.created_at_utc, \
                            m.author_user_id, m.body_text";
        let visible = format!(
            "JOIN im_members mem ON mem.conversation_id = m.conversation_id \
             AND mem.user_id = :me \
             JOIN im_conversations c ON c.id = m.conversation_id \
             AND c.kind IN ('dialog', 'room', 'everyone') \
             WHERE m.kind = 'text' AND m.deleted_at_utc IS NULL AND m.purged_at_utc IS NULL \
             AND mem.hidden_at_utc IS NULL AND m.seq >= mem.visible_from_seq \
             AND (mem.left_at_utc IS NULL OR (mem.left_seq IS NOT NULL \
                  AND m.seq <= mem.left_seq AND m.rev <= mem.left_seq)) \
             AND (c.kind <> 'everyone' \
                  OR mem.user_id IN (SELECT id FROM users WHERE {ELIGIBLE_SQL})) \
             AND (:before IS NULL OR m.id < :before)"
        );
        let q = query.trim();
        let chars = q.chars().count();
        if chars < 2 || limit <= 0 {
            return Ok((Vec::new(), false));
        }
        let map = |r: &Row<'_>| -> rusqlite::Result<SearchHitRow> {
            Ok(SearchHitRow {
                message_id: r.get(0)?,
                conversation_id: r.get(1)?,
                seq: r.get(2)?,
                created_at_utc: r.get(3)?,
                author_user_id: r.get(4)?,
                body_text: r.get(5)?,
            })
        };
        if chars >= 3 {
            let phrase = fts_phrase(q);
            let sql = format!(
                "SELECT {COLS} FROM im_messages_fts f JOIN im_messages m ON m.id = f.rowid \
                 {visible} AND im_messages_fts MATCH :phrase ORDER BY m.id DESC LIMIT :limit"
            );
            let mut st = conn.prepare(&sql).map_err(map_rusqlite)?;
            let rows = st
                .query_map(
                    rusqlite::named_params! {
                        ":me": user_id, ":before": before_id,
                        ":phrase": phrase, ":limit": limit
                    },
                    map,
                )
                .map_err(map_rusqlite)?;
            return rows
                .collect::<Result<Vec<_>, _>>()
                .map(|v| (v, false))
                .map_err(map_rusqlite);
        }
        // Просмотрено ли ровно потолок строк окна (S-IN-04).
        let scanned: i64 = conn
            .query_row(
                &format!(
                    "SELECT COUNT(*) FROM (SELECT 1 FROM im_messages m {visible} \
                     ORDER BY m.id DESC LIMIT :scan)"
                ),
                rusqlite::named_params! {
                    ":me": user_id, ":before": before_id, ":scan": SEARCH_SHORT_SCAN_MAX
                },
                |r| r.get(0),
            )
            .map_err(map_rusqlite)?;
        let scan_exhausted = scanned >= SEARCH_SHORT_SCAN_MAX;
        let like = format!("%{}%", escape_like(&fold_name(&norm_fts(q))));
        let sql = format!(
            "SELECT s.id, s.conversation_id, s.seq, s.created_at_utc, s.author_user_id, s.body_text \
             FROM (SELECT {COLS} FROM im_messages m {visible} \
                   ORDER BY m.id DESC LIMIT :scan) s \
             WHERE tr_fold(s.body_text) LIKE :like ESCAPE '\\' \
             ORDER BY s.id DESC LIMIT :limit"
        );
        let mut st = conn.prepare(&sql).map_err(map_rusqlite)?;
        let rows = st
            .query_map(
                rusqlite::named_params! {
                    ":me": user_id, ":before": before_id, ":scan": SEARCH_SHORT_SCAN_MAX,
                    ":like": like, ":limit": limit
                },
                map,
            )
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<_>, _>>()
            .map(|v| (v, scan_exhausted))
            .map_err(map_rusqlite)
    }

    pub fn insert_message_on(
        &self,
        conn: &Connection,
        n: &ImMessageNew<'_>,
    ) -> Result<i64, AppError> {
        conn.execute(
            "INSERT INTO im_messages (conversation_id, seq, rev, kind, author_user_id, \
             client_msg_id, body_json, body_text, created_at_utc, \
             fwd_author_user_id, fwd_author_name) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                n.conversation_id,
                n.seq,
                n.rev,
                n.kind,
                n.author_user_id,
                n.client_msg_id,
                n.body_json,
                n.body_text,
                n.created_at_utc,
                n.fwd_author_user_id,
                n.fwd_author_name
            ],
        )
        .map_err(map_rusqlite)?;
        let id = conn.last_insert_rowid();
        if n.kind == "text" {
            conn.execute(
                "INSERT INTO im_messages_fts(rowid, body_norm) VALUES (?1, ?2)",
                params![id, trackly_core::domain::im::norm_fts(n.body_text)],
            )
            .map_err(map_rusqlite)?;
        }
        Ok(id)
    }

    /// Проставляет ответ-на после вставки (в той же транзакции).
    pub fn set_reply_to_on(
        &self,
        conn: &Connection,
        message_id: i64,
        reply_to_id: i64,
    ) -> Result<(), AppError> {
        conn.execute(
            "UPDATE im_messages SET reply_to_id = ?2 WHERE id = ?1",
            params![message_id, reply_to_id],
        )
        .map_err(map_rusqlite)?;
        Ok(())
    }

    /// Сообщение принадлежит этой беседе и попадает в окно участника.
    pub fn message_in_window_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        message_id: i64,
        w: &VisibleWindow,
    ) -> Result<bool, AppError> {
        conn.query_row(
            "SELECT 1 FROM im_messages WHERE id = ?5 AND conversation_id = ?1 \
             AND seq >= ?2 AND (?3 IS NULL OR seq <= ?3) AND (?4 IS NULL OR rev <= ?4)",
            params![conversation_id, w.lo_seq, w.hi_seq, w.max_rev, message_id],
            |_| Ok(()),
        )
        .optional()
        .map(|o| o.is_some())
        .map_err(map_rusqlite)
    }

    /// Реакции набора сообщений одним запросом `IN (...)`: по сообщению - список
    /// `(эмодзи, счётчик, ставил ли зритель)` в стабильном порядке (по первой реакции).
    /// `max_rev` - потолок ревизии реакции для вышедшего (реакции после выхода не видны).
    pub fn reactions_of_messages_on(
        &self,
        conn: &Connection,
        message_ids: &[i64],
        viewer_id: i64,
        max_rev: Option<i64>,
    ) -> Result<ReactionsByMessage, AppError> {
        let mut out: ReactionsByMessage = HashMap::new();
        if message_ids.is_empty() {
            return Ok(out);
        }
        let marks = vec!["?"; message_ids.len()].join(",");
        let sql = format!(
            "SELECT message_id, emoji, COUNT(*), MAX(user_id = ?1) FROM im_reactions \
             WHERE (?2 IS NULL OR rev <= ?2) AND message_id IN ({marks}) \
             GROUP BY message_id, emoji ORDER BY message_id, MIN(id)"
        );
        let mut vals: Vec<rusqlite::types::Value> = vec![viewer_id.into(), max_rev.into()];
        vals.extend(message_ids.iter().map(|i| rusqlite::types::Value::from(*i)));
        let mut st = conn.prepare(&sql).map_err(map_rusqlite)?;
        let rows = st
            .query_map(rusqlite::params_from_iter(vals), |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, i64>(2)?,
                    r.get::<_, i64>(3)? != 0,
                ))
            })
            .map_err(map_rusqlite)?;
        for r in rows {
            let (m, e, c, mine) = r.map_err(map_rusqlite)?;
            out.entry(m).or_default().push((e, c, mine));
        }
        Ok(out)
    }

    /// Как `message_in_window_on`, но удалённое сообщение не считается живым
    /// (ответы, реакции, выдача файла).
    pub fn message_live_in_window_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        message_id: i64,
        w: &VisibleWindow,
    ) -> Result<bool, AppError> {
        conn.query_row(
            "SELECT 1 FROM im_messages WHERE id = ?5 AND conversation_id = ?1 \
             AND seq >= ?2 AND (?3 IS NULL OR seq <= ?3) AND (?4 IS NULL OR rev <= ?4) \
             AND deleted_at_utc IS NULL",
            params![conversation_id, w.lo_seq, w.hi_seq, w.max_rev, message_id],
            |_| Ok(()),
        )
        .optional()
        .map(|o| o.is_some())
        .map_err(map_rusqlite)
    }

    /// D-24/D-31: время прочтения сообщения с номером `message_seq` по пользователям -
    /// `at_utc` самого раннего продвижения курсора с `up_to_seq >= message_seq`.
    /// `None` - время неизвестно (строка бэкфилла с `at_utc NULL` либо курсор без строки).
    pub fn read_times_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        message_seq: i64,
        user_ids: &[i64],
    ) -> Result<HashMap<i64, Option<i64>>, AppError> {
        let mut out = HashMap::new();
        let mut st = conn
            .prepare(
                "SELECT CASE WHEN synthetic = 1 THEN NULL ELSE at_utc END FROM im_read_advances \
                 WHERE conversation_id = ?1 AND user_id = ?2 AND up_to_seq >= ?3 \
                 ORDER BY up_to_seq ASC, rowid ASC LIMIT 1",
            )
            .map_err(map_rusqlite)?;
        for uid in user_ids {
            let t: Option<Option<i64>> = st
                .query_row(params![conversation_id, uid, message_seq], |r| r.get(0))
                .optional()
                .map_err(map_rusqlite)?;
            out.insert(*uid, t.flatten());
        }
        Ok(out)
    }

    /// Участники (включая вышедших и исключённых), чей курсор достиг сообщения и
    /// для кого оно было в окне (`visible_from_seq <= seq`); автор исключён (D-25).
    pub fn message_readers_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        message_seq: i64,
        author_id: Option<i64>,
    ) -> Result<Vec<(i64, String)>, AppError> {
        let request = self
            .conversation_row_on(conn, conversation_id)?
            .is_some_and(|c| c.request_id.is_some());
        if request {
            return self.request_message_readers_on(conn, conversation_id, message_seq, author_id);
        }
        let mut st = conn
            .prepare(&format!(
                "SELECT m.user_id, u.full_name FROM im_members m \
                 JOIN users u ON u.id = m.user_id \
                 WHERE m.conversation_id = ?1 AND m.last_read_seq >= ?2 \
                 AND m.visible_from_seq <= ?2 AND (?3 IS NULL OR m.user_id <> ?3) \
                 AND {} AND {EVERYONE_NOT_EXITED_SQL} \
                 ORDER BY u.full_name, m.user_id",
                everyone_eligible_sql()
            ))
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map(params![conversation_id, message_seq, author_id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
    }

    /// У заявки членства нет: прочитавшие берутся из `im_reader_state` и `im_message_reads`.
    fn request_message_readers_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        message_seq: i64,
        author_id: Option<i64>,
    ) -> Result<Vec<(i64, String)>, AppError> {
        let id: Option<i64> = conn
            .query_row(
                "SELECT id FROM im_messages WHERE conversation_id = ?1 AND seq = ?2",
                [conversation_id, message_seq],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_rusqlite)?;
        let Some(id) = id else {
            return Ok(Vec::new());
        };
        let readers =
            request_chat::message_readers_on(conn, conversation_id, id, message_seq, author_id)?;
        Ok(readers
            .into_iter()
            .map(|r| (r.user_id, r.full_name))
            .collect())
    }

    /// S-CR-04: прочитавшие сообщение глазами вышедшего - ответ, замороженный на момент
    /// его выхода `until_utc`. Только продвижения курсора с известным временем не позже
    /// выхода: прочтения после выхода и курсоры без времени (бэкфилл, системная
    /// установка при входе - момент относительно выхода неизвестен) не показываются,
    /// иначе вышедший узнавал бы о составе и активности после выхода. Автор исключён.
    /// Фильтра годности `everyone` тут намеренно нет: у этого вида окно не
    /// замораживается (`left_at_utc` пуст), и сюда он не приходит.
    /// Строки: `(user_id, ФИО, время прочтения)`.
    pub fn message_readers_until_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        message_seq: i64,
        author_id: Option<i64>,
        until_utc: i64,
    ) -> Result<Vec<(i64, String, i64)>, AppError> {
        let mut st = conn
            .prepare(
                "SELECT a.user_id, u.full_name, MIN(a.at_utc) FROM im_read_advances a \
                 JOIN users u ON u.id = a.user_id \
                 JOIN im_members m ON m.conversation_id = a.conversation_id \
                   AND m.user_id = a.user_id \
                 WHERE a.conversation_id = ?1 AND a.up_to_seq >= ?2 \
                 AND a.synthetic = 0 AND a.at_utc IS NOT NULL AND a.at_utc <= ?4 \
                 AND m.visible_from_seq <= ?2 AND (?3 IS NULL OR a.user_id <> ?3) \
                 GROUP BY a.user_id, u.full_name ORDER BY u.full_name, a.user_id",
            )
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map(
                params![conversation_id, message_seq, author_id, until_utc],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
    }

    /// Действующие участники, ещё не дочитавшие до сообщения (D-25); не больше `limit`.
    pub fn message_unread_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        message_seq: i64,
        author_id: Option<i64>,
        limit: i64,
    ) -> Result<Vec<(i64, String)>, AppError> {
        let mut st = conn
            .prepare(&format!(
                "SELECT m.user_id, u.full_name FROM im_members m \
                 JOIN users u ON u.id = m.user_id \
                 WHERE m.conversation_id = ?1 AND m.left_at_utc IS NULL \
                 AND m.last_read_seq < ?2 AND m.visible_from_seq <= ?2 \
                 AND (?3 IS NULL OR m.user_id <> ?3) \
                 AND {} AND {EVERYONE_NOT_EXITED_SQL} \
                 ORDER BY u.full_name, m.user_id LIMIT ?4",
                everyone_eligible_sql()
            ))
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map(
                params![conversation_id, message_seq, author_id, limit],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
    }

    /// Реакции сообщения с именами в порядке постановки: `(эмодзи, user_id, ФИО)`.
    /// `max_rev` - потолок ревизии для вышедшего зрителя.
    pub fn reaction_users_on(
        &self,
        conn: &Connection,
        message_id: i64,
        max_rev: Option<i64>,
    ) -> Result<Vec<(String, i64, String)>, AppError> {
        let mut st = conn
            .prepare(
                "SELECT r.emoji, r.user_id, u.full_name FROM im_reactions r \
                 JOIN users u ON u.id = r.user_id \
                 WHERE r.message_id = ?1 AND (?2 IS NULL OR r.rev <= ?2) ORDER BY r.id",
            )
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map(params![message_id, max_rev], |r| {
                Ok((r.get(0)?, r.get(1)?, r.get(2)?))
            })
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
    }

    pub fn get_message_on(
        &self,
        conn: &Connection,
        id: i64,
    ) -> Result<Option<ImMessageRow>, AppError> {
        conn.query_row(
            &format!("SELECT {MSG_COLS} FROM im_messages WHERE id = ?1"),
            [id],
            map_msg,
        )
        .optional()
        .map_err(map_rusqlite)
    }

    /// Беседы пользователя, включая те, из которых он вышел (для read_only).
    pub fn conversations_of_user_on(
        &self,
        conn: &Connection,
        user_id: i64,
    ) -> Result<Vec<(ImConversationRow, ImMemberRow)>, AppError> {
        // D-03: у вида everyone строка участника не даёт доступа негодной записи.
        let mut st = conn
            .prepare(&format!(
                "SELECT c.id, c.kind, c.title, c.dialog_key, c.created_by_user_id, \
                 c.created_at_utc, c.last_seq, c.archived_at_utc, c.request_id, m.role, m.left_at_utc, m.left_seq, \
                 m.visible_from_seq, m.last_read_seq, m.muted, m.hidden_at_utc \
                 FROM im_members m JOIN im_conversations c ON c.id = m.conversation_id \
                 WHERE m.user_id = ?1 AND c.kind IN ('dialog', 'room', 'everyone') \
                 AND (c.kind <> 'everyone' \
                      OR m.user_id IN (SELECT id FROM users WHERE {ELIGIBLE_SQL})) \
                 ORDER BY c.id"
            ))
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map([user_id], |r| Ok((map_conv(r)?, map_member(r, 9)?)))
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
    }

    /// Сообщения окна с `rev > after_rev`, по возрастанию rev.
    /// Надгробия стирания НЕ фильтруются: исчезновение доходит до клиента дельтой.
    pub fn messages_after_rev_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        after_rev: i64,
        w: &VisibleWindow,
        limit: i64,
    ) -> Result<Vec<ImMessageRow>, AppError> {
        let mut st = conn
            .prepare(&format!(
                "SELECT {MSG_COLS} FROM im_messages WHERE {WINDOW_SQL} AND rev > ?5 \
                 ORDER BY rev ASC LIMIT ?6"
            ))
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map(
                params![
                    conversation_id,
                    w.lo_seq,
                    w.hi_seq,
                    w.max_rev,
                    after_rev,
                    limit
                ],
                map_msg,
            )
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
    }

    /// Окно целиком (без фильтра по rev клиента), по возрастанию seq.
    pub fn messages_window_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        w: &VisibleWindow,
        limit: i64,
    ) -> Result<Vec<ImMessageRow>, AppError> {
        let mut st = conn
            .prepare(&format!(
                "SELECT {MSG_COLS} FROM im_messages WHERE {WINDOW_SQL} \
                 AND purged_at_utc IS NULL ORDER BY seq ASC LIMIT ?5"
            ))
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map(
                params![conversation_id, w.lo_seq, w.hi_seq, w.max_rev, limit],
                map_msg,
            )
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
    }

    /// Последние `limit` сообщений окна по seq, отдаются по возрастанию.
    pub fn messages_last_page_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        w: &VisibleWindow,
        limit: i64,
    ) -> Result<Vec<ImMessageRow>, AppError> {
        let mut st = conn
            .prepare(&format!(
                "SELECT {MSG_COLS} FROM im_messages WHERE {WINDOW_SQL} \
                 AND purged_at_utc IS NULL ORDER BY seq DESC LIMIT ?5"
            ))
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map(
                params![conversation_id, w.lo_seq, w.hi_seq, w.max_rev, limit],
                map_msg,
            )
            .map_err(map_rusqlite)?;
        let mut v = rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)?;
        v.reverse();
        Ok(v)
    }

    /// Есть ли в окне сообщение с seq в `[lo, hi]` (границы окна учитываются).
    fn history_exists_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        w: &VisibleWindow,
        lo: i64,
        hi: i64,
    ) -> Result<bool, AppError> {
        let lo = lo.max(w.lo_seq);
        let hi = w.hi_seq.map_or(hi, |h| h.min(hi));
        if lo > hi {
            return Ok(false);
        }
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM im_messages WHERE conversation_id = ?1 \
             AND seq >= ?2 AND seq <= ?3 AND purged_at_utc IS NULL)",
            params![conversation_id, lo, hi],
            |r| r.get::<_, bool>(0),
        )
        .map_err(map_rusqlite)
    }

    /// Выборка по seq в границах окна: `seq` в `[lo, hi]`, порядок и лимит заданы.
    /// Ограничение `rev` окна здесь не применяется: правки после выхода для
    /// вышедшего участника подменяются снимком (`left_effective_on`).
    fn history_range_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        w: &VisibleWindow,
        (lo, hi): (i64, i64),
        desc: bool,
        limit: i64,
    ) -> Result<Vec<ImMessageRow>, AppError> {
        let lo = lo.max(w.lo_seq);
        let hi = w.hi_seq.map_or(hi, |h| h.min(hi));
        if lo > hi || limit <= 0 {
            return Ok(Vec::new());
        }
        let mut st = conn
            .prepare(&format!(
                "SELECT {MSG_COLS} FROM im_messages WHERE conversation_id = ?1 \
                 AND seq >= ?2 AND seq <= ?3 AND purged_at_utc IS NULL \
                 ORDER BY seq {} LIMIT ?4",
                if desc { "DESC" } else { "ASC" }
            ))
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map(params![conversation_id, lo, hi, limit], map_msg)
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
    }

    /// Страница истории по возрастанию seq и признаки `(has_older, has_newer)`
    /// в пределах окна видимости. `limit` приводится к 1..=`HISTORY_PAGE_MAX`.
    pub fn history_page_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        w: &VisibleWindow,
        pointer: HistoryPointer,
        limit: i64,
    ) -> Result<(Vec<ImMessageRow>, bool, bool), AppError> {
        let limit = limit.clamp(1, HISTORY_PAGE_MAX);
        let (min, max) = (i64::MIN, i64::MAX);
        let mut rows = match pointer {
            HistoryPointer::Last => {
                let mut v =
                    self.history_range_on(conn, conversation_id, w, (min, max), true, limit)?;
                v.reverse();
                v
            }
            HistoryPointer::Before(s) => {
                let mut v = self.history_range_on(
                    conn,
                    conversation_id,
                    w,
                    (min, s.saturating_sub(1)),
                    true,
                    limit,
                )?;
                v.reverse();
                v
            }
            HistoryPointer::After(s) => self.history_range_on(
                conn,
                conversation_id,
                w,
                (s.saturating_add(1), max),
                false,
                limit,
            )?,
            HistoryPointer::Around(s) => {
                let mut after = self.history_range_on(
                    conn,
                    conversation_id,
                    w,
                    (s, max),
                    false,
                    limit - limit / 2,
                )?;
                let want_before = limit - after.len() as i64;
                let mut before = self.history_range_on(
                    conn,
                    conversation_id,
                    w,
                    (min, s.saturating_sub(1)),
                    true,
                    want_before,
                )?;
                if (before.len() as i64) < want_before {
                    // У нижнего края: добираем страницу вверх по seq.
                    after = self.history_range_on(
                        conn,
                        conversation_id,
                        w,
                        (s, max),
                        false,
                        limit - before.len() as i64,
                    )?;
                }
                before.reverse();
                before.extend(after);
                before
            }
        };
        let (ref_lo, ref_hi) = match pointer {
            HistoryPointer::Last => (w.lo_seq, max),
            HistoryPointer::Before(s) | HistoryPointer::Around(s) => (s, s),
            HistoryPointer::After(s) => (s.saturating_add(1), s.saturating_add(1)),
        };
        let first = rows.first().map_or(ref_lo, |r| r.seq);
        let last = rows.last().map_or(ref_hi, |r| r.seq);
        let has_older =
            self.history_exists_on(conn, conversation_id, w, min, first.saturating_sub(1))?;
        let has_newer = if rows.is_empty() {
            self.history_exists_on(conn, conversation_id, w, last, max)?
        } else {
            self.history_exists_on(conn, conversation_id, w, last.saturating_add(1), max)?
        };
        if let Some(hi) = w.hi_seq {
            for r in &mut rows {
                *r = self.left_effective_on(conn, r.clone(), hi)?;
            }
        }
        Ok((rows, has_older, has_newer))
    }

    /// D-13: подстановка снимка ревизии, актуального на `hi` (left_seq).
    /// Строка с `rev <= hi` не менялась после выхода и отдаётся как есть; иначе берётся
    /// последний снимок с `rev <= hi`, а без снимка отдаётся удалённая строка с пустой обёрткой (утечки нового
    /// содержимого нет). Вызывать только для окна вышедшего участника.
    pub fn left_effective_on(
        &self,
        conn: &Connection,
        mut row: ImMessageRow,
        hi: i64,
    ) -> Result<ImMessageRow, AppError> {
        if row.rev <= hi {
            return Ok(row);
        }
        if let Some(rev) = self.revision_as_of_on(conn, row.id, hi)? {
            row.rev = rev.rev;
            row.body_json = rev.body_json;
            row.body_text = rev.body_text;
            row.deleted = rev.deleted;
            row.edited_at_utc = rev.edited_at_utc;
        } else {
            row.deleted = true;
            row.rev = row.seq;
            row.body_json = EMPTY_DOC_JSON.to_string();
            row.body_text = String::new();
        }
        Ok(row)
    }

    /// Строки окна вышедшего участника `[lo, hi]` с подстановкой снимков и
    /// эффективным `rev > after_rev`. Членство обеспечивает вызывающий: `w` берётся из
    /// строки `im_members` самого участника (`member_window(visible_from, left_seq)`),
    /// беседа берётся от `conversations_of_user_on`.
    fn left_view_rows_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        after_rev: i64,
        w: &VisibleWindow,
        order_desc_limit: Option<i64>,
    ) -> Result<Vec<ImMessageRow>, AppError> {
        let Some(hi) = w.hi_seq else {
            return Err(AppError::Validation {
                field: "window".into(),
                message: "окно исключённого без left_seq".into(),
            });
        };
        // Префильтр rev > after_rev — надмножество: изменённое после выхода имеет
        // rev > hi, а читатели вызывают с after_rev < hi.
        let mut sql = format!(
            "SELECT {MSG_COLS} FROM im_messages WHERE conversation_id = ?1 AND seq >= ?2 \
             AND seq <= ?3 AND rev > ?4 AND purged_at_utc IS NULL ORDER BY seq {}",
            if order_desc_limit.is_some() {
                "DESC"
            } else {
                "ASC"
            }
        );
        if order_desc_limit.is_some() {
            sql.push_str(" LIMIT ?5");
        }
        let mut st = conn.prepare(&sql).map_err(map_rusqlite)?;
        let raw = if let Some(n) = order_desc_limit {
            st.query_map(
                params![conversation_id, w.lo_seq, hi, after_rev, n],
                map_msg,
            )
        } else {
            st.query_map(params![conversation_id, w.lo_seq, hi, after_rev], map_msg)
        }
        .map_err(map_rusqlite)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite)?;
        let mut out = Vec::with_capacity(raw.len());
        for r in raw {
            let e = self.left_effective_on(conn, r, hi)?;
            if e.rev > after_rev {
                out.push(e);
            }
        }
        Ok(out)
    }

    /// Окно исключённого: сообщения с эффективным `rev > after_rev`, по возрастанию rev.
    pub fn left_view_after_rev_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        after_rev: i64,
        w: &VisibleWindow,
        limit: i64,
    ) -> Result<Vec<ImMessageRow>, AppError> {
        let mut v = self.left_view_rows_on(conn, conversation_id, after_rev, w, None)?;
        v.sort_by_key(|r| (r.rev, r.seq));
        v.truncate(usize::try_from(limit.max(0)).unwrap_or(0));
        Ok(v)
    }

    /// Окно исключённого: последние `limit` сообщений по seq, по возрастанию.
    pub fn left_view_last_page_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        w: &VisibleWindow,
        limit: i64,
    ) -> Result<Vec<ImMessageRow>, AppError> {
        let mut v = self.left_view_rows_on(conn, conversation_id, 0, w, Some(limit))?;
        v.reverse();
        Ok(v)
    }

    /// Страница истории вышедшего участника (D-13): указатели Last/Before/After/Around
    /// в границах `[visible_from, left_seq]`, содержимое — снимок ревизии на `left_seq`
    /// либо надгробие. Окно без `left_seq` отвергается (иначе страница стала бы живой).
    /// `has_newer` всегда `false`: после выхода для участника ничего нет.
    pub fn left_view_page_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        w: &VisibleWindow,
        pointer: HistoryPointer,
        limit: i64,
    ) -> Result<(Vec<ImMessageRow>, bool, bool), AppError> {
        let Some(hi) = w.hi_seq else {
            return Err(AppError::Validation {
                field: "window".into(),
                message: "окно исключённого без left_seq".into(),
            });
        };
        let (rows, has_older, _) =
            self.history_page_on(conn, conversation_id, w, pointer, limit)?;
        debug_assert!(rows.iter().all(|r| r.seq <= hi));
        Ok((rows, has_older, false))
    }

    /// Число сообщений окна с `rev > after_rev` — для порога reload.
    /// Надгробия считаются (как в `messages_after_rev_on`): надгробие нужно дельте.
    pub fn count_after_rev_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        after_rev: i64,
        w: &VisibleWindow,
    ) -> Result<i64, AppError> {
        conn.query_row(
            &format!("SELECT COUNT(*) FROM im_messages WHERE {WINDOW_SQL} AND rev > ?5"),
            params![conversation_id, w.lo_seq, w.hi_seq, w.max_rev, after_rev],
            |r| r.get(0),
        )
        .map_err(map_rusqlite)
    }
}

/// Строка списка бесед расследования (Фаза 52, ADM-04): без текстов сообщений.
#[derive(Debug, Clone)]
pub struct ModConversationRow {
    pub id: i64,
    pub kind: ConversationKind,
    /// Название комнаты; у диалога `None` (название собирает сервис).
    pub title: Option<String>,
    pub archived: bool,
    /// Администратор не действующий участник беседы.
    pub foreign: bool,
    /// Время последнего неудалённого текстового сообщения; тело не выбирается.
    pub last_message_at_utc: Option<i64>,
    /// Первые три участника по ФИО (без системной записи и удалённых).
    pub participants: Vec<String>,
    pub rest_count: i64,
    /// Только у вида `everyone`: число годных; `participants` тогда пуст.
    pub member_count: Option<i64>,
}

/// Строка списка заявок расследования (D-22): без текстов сообщений.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModRequestListRow {
    pub conversation_id: i64,
    pub request_id: i64,
    pub request_type: String,
    pub request_deleted: bool,
    /// Первые три участвующих, автор заявки первым.
    pub participant_names: Vec<String>,
    pub participant_total: i64,
    pub last_message_at_utc: Option<i64>,
}

/// Строка списка комнат администратора (Фаза 52, ADM-06): без текстов сообщений.
#[derive(Debug, Clone)]
pub struct ModRoomRow {
    pub id: i64,
    pub title: String,
    /// ФИО действующего Автора; `None` - у комнаты нет действующего Автора.
    pub author_name: Option<String>,
    /// Действующие участники без системной записи.
    pub active_members: i64,
    pub archived: bool,
    /// `Room` или `Everyone`; у вида `everyone` `active_members` - все годные.
    pub kind: ConversationKind,
}

/// Участник беседы для администратора.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModParticipantRow {
    pub user_id: i64,
    pub name: String,
    pub role: String,
    /// Состоит в беседе сейчас (не вышел и не исключён).
    pub active: bool,
}

/// Сообщение чужой ленты: строка плюс признаки удаления. У удалённого `row.body_*` -
/// последний живой снимок (D-04), а не пустая обёртка.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForeignMessageRow {
    pub row: ImMessageRow,
    pub deleted_at_utc: Option<i64>,
    /// Удалил не автор сообщения.
    pub deleted_by_admin: bool,
}

/// Подстрока поиска -> шаблон LIKE по свёрнутому тексту.
fn like_of(query: &str) -> String {
    let mut like = String::from("%");
    for c in trackly_core::domain::im::fold_name(query).chars() {
        if matches!(c, '\\' | '%' | '_') {
            like.push('\\');
        }
        like.push(c);
    }
    like.push('%');
    like
}

impl SqliteImRepository {
    /// Все беседы (комнаты и диалоги) для расследования; заявок здесь нет, у них свой
    /// список (D-22). Порядок: по последнему
    /// сообщению (новые сверху), затем по id. Поиск - по названию комнаты и ФИО
    /// участников, не по текстам. Только чтение. `total` - число подходящих бесед.
    pub fn conversations_all_on(
        &self,
        conn: &Connection,
        admin_id: i64,
        query: Option<&str>,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<ModConversationRow>, i64), AppError> {
        let like = query.map(like_of);
        let total: i64 = conn
            .query_row(
                &format!("SELECT COUNT(*) FROM im_conversations c WHERE {MOD_CONV_LIST_FILTER}"),
                params![like],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)?;
        let rows = self.mod_conv_rows_on(conn, admin_id, &like, None, offset.max(0), limit)?;
        Ok((rows, total))
    }

    /// Переписки заявок для расследования (D-22), включая удалённые заявки (D-23). Порядок:
    /// по последнему сообщению, пустые переписки в конце. Поиск - по началу номера и ФИО
    /// участвующего, не по текстам. Только чтение. `total` - число подходящих заявок.
    pub fn mod_requests_list_on(
        &self,
        conn: &Connection,
        query: Option<&str>,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<ModRequestListRow>, i64), AppError> {
        let like = query.map(like_of);
        let number = query.and_then(request_chat::number_pattern);
        let from = format!(
            "FROM im_conversations c JOIN requests r ON r.id = c.request_id \
              WHERE c.kind = 'request' AND (?1 IS NULL OR {})",
            request_chat::mod_match_sql("?2", "?1")
        );
        let total: i64 = conn
            .query_row(
                &format!("SELECT COUNT(*) {from}"),
                params![like, number],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)?;
        let mut st = conn
            .prepare(&format!(
                "SELECT c.id, r.id, r.request_type, r.deleted_at_utc IS NOT NULL, \
                        {LAST_TEXT_AT_SQL} AS last_at \
                   {from} \
                  ORDER BY last_at IS NULL, last_at DESC, r.id DESC LIMIT ?3 OFFSET ?4"
            ))
            .map_err(map_rusqlite)?;
        let mut rows = st
            .query_map(params![like, number, limit, offset.max(0)], |r| {
                Ok(ModRequestListRow {
                    conversation_id: r.get(0)?,
                    request_id: r.get(1)?,
                    request_type: r.get(2)?,
                    request_deleted: r.get(3)?,
                    participant_names: Vec::new(),
                    participant_total: 0,
                    last_message_at_utc: r.get(4)?,
                })
            })
            .map_err(map_rusqlite)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_rusqlite)?;
        for row in &mut rows {
            let people = request_chat::mod_involved_on(conn, row.request_id)?;
            row.participant_total = people.len() as i64;
            row.participant_names = people.into_iter().take(3).map(|p| p.full_name).collect();
        }
        Ok((rows, total))
    }

    /// Список комнат для управления (ADM-06): активные, затем архив; внутри по названию.
    /// `archived`: `None` - все, `Some(false)` - активные, `Some(true)` - в архиве.
    /// Поиск - по названию (регистр и `ё = е` не различаются). Только чтение.
    pub fn rooms_all_on(
        &self,
        conn: &Connection,
        query: Option<&str>,
        archived: Option<bool>,
        offset: i64,
        limit: i64,
    ) -> Result<(Vec<ModRoomRow>, i64), AppError> {
        const FILTER: &str = "c.kind IN ('room', 'everyone') \
            AND (?1 IS NULL OR tr_fold(c.title) LIKE ?1 ESCAPE '\\') \
            AND (?2 IS NULL OR (c.archived_at_utc IS NOT NULL) = ?2)";
        let like = query.map(like_of);
        let total: i64 = conn
            .query_row(
                &format!("SELECT COUNT(*) FROM im_conversations c WHERE {FILTER}"),
                params![like, archived],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)?;
        // Комната «для всех»: число участников - все годные, а не строки состояния.
        let eligible = eligible_user_count_on(conn)?;
        // WR-05: у «для всех» роль без преемника остаётся за вышедшим или негодным Автором
        // (план 06, A2), но управлять он не может - для модерации это «нет Автора».
        let mut st = conn
            .prepare(&format!(
                "SELECT c.id, COALESCE(c.title, ''), c.archived_at_utc IS NOT NULL, \
                        (SELECT u.full_name FROM im_members m JOIN users u ON u.id = m.user_id \
                          WHERE m.conversation_id = c.id AND m.role = 'creator' \
                            AND m.left_at_utc IS NULL \
                            AND (c.kind <> 'everyone' OR (m.hidden_at_utc IS NULL \
                                 AND m.user_id IN (SELECT id FROM users WHERE {ELIGIBLE_SQL})))), \
                        (SELECT COUNT(*) FROM im_members m JOIN users u ON u.id = m.user_id \
                          WHERE m.conversation_id = c.id AND m.left_at_utc IS NULL \
                            AND u.is_system = 0), \
                        c.kind \
                   FROM im_conversations c WHERE {FILTER} \
                  ORDER BY (c.archived_at_utc IS NOT NULL), tr_fold(COALESCE(c.title, '')), c.id \
                  LIMIT ?3 OFFSET ?4"
            ))
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map(params![like, archived, limit, offset.max(0)], |r| {
                let kind = conv_kind_at(r, 5)?;
                Ok(ModRoomRow {
                    kind,
                    id: r.get(0)?,
                    title: r.get(1)?,
                    archived: r.get(2)?,
                    author_name: r.get(3)?,
                    active_members: match kind {
                        ConversationKind::Everyone => eligible,
                        ConversationKind::Dialog
                        | ConversationKind::Room
                        | ConversationKind::Request
                        | ConversationKind::Announcement => r.get(4)?,
                    },
                })
            })
            .map_err(map_rusqlite)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_rusqlite)?;
        Ok((rows, total))
    }

    /// Действующий Автор комнаты (роль `creator`, не вышел).
    pub fn active_author_id_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
    ) -> Result<Option<i64>, AppError> {
        conn.query_row(
            "SELECT user_id FROM im_members WHERE conversation_id = ?1 \
             AND role = 'creator' AND left_at_utc IS NULL",
            [conversation_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_rusqlite)
    }

    /// Сводка одной беседы в том же виде, что строка списка: любой модерируемый вид,
    /// включая беседу заявки.
    pub fn conversation_mod_row_on(
        &self,
        conn: &Connection,
        admin_id: i64,
        conversation_id: i64,
    ) -> Result<Option<ModConversationRow>, AppError> {
        Ok(self
            .mod_conv_rows_on(conn, admin_id, &None, Some(conversation_id), 0, 1)?
            .into_iter()
            .next())
    }

    fn mod_conv_rows_on(
        &self,
        conn: &Connection,
        admin_id: i64,
        like: &Option<String>,
        only_id: Option<i64>,
        offset: i64,
        limit: i64,
    ) -> Result<Vec<ModConversationRow>, AppError> {
        let filter = match only_id {
            Some(_) => MOD_CONV_BY_ID_FILTER,
            None => MOD_CONV_LIST_FILTER,
        };
        let mut st = conn
            .prepare(&format!(
                "SELECT c.id, c.kind, c.title, c.archived_at_utc IS NOT NULL, \
                        NOT EXISTS (SELECT 1 FROM im_members am \
                                     WHERE am.conversation_id = c.id AND am.user_id = ?3 \
                                       AND am.left_at_utc IS NULL \
                                       AND (c.kind <> 'everyone' OR am.hidden_at_utc IS NULL)), \
                        {LAST_TEXT_AT_SQL} AS last_at, c.request_id \
                   FROM im_conversations c WHERE {filter} \
                  ORDER BY COALESCE(last_at, 0) DESC, c.id DESC LIMIT ?4 OFFSET ?5"
            ))
            .map_err(map_rusqlite)?;
        let mut rows = st
            .query_map(params![like, only_id, admin_id, limit, offset], |r| {
                let request_id: Option<i64> = r.get(6)?;
                let row = ModConversationRow {
                    id: r.get(0)?,
                    kind: conv_kind_at(r, 1)?,
                    title: r.get(2)?,
                    archived: r.get(3)?,
                    foreign: r.get(4)?,
                    last_message_at_utc: r.get(5)?,
                    participants: Vec::new(),
                    rest_count: 0,
                    member_count: None,
                };
                Ok((row, request_id))
            })
            .map_err(map_rusqlite)?
            .collect::<Result<Vec<_>, _>>()
            .map_err(map_rusqlite)?;
        let mut names = conn
            .prepare(
                "SELECT u.full_name FROM im_members m JOIN users u ON u.id = m.user_id \
                  WHERE m.conversation_id = ?1 AND m.left_at_utc IS NULL \
                    AND u.is_system = 0 AND u.deleted_at_utc IS NULL \
                  ORDER BY u.full_name, u.id",
            )
            .map_err(map_rusqlite)?;
        let eligible = eligible_user_count_on(conn)?;
        for (row, request_id) in &mut rows {
            // Состав «для всех» не перечисляется: вместо ФИО - число годных.
            let all: Vec<String> = match row.kind {
                ConversationKind::Everyone => {
                    row.member_count = Some(eligible);
                    continue;
                }
                ConversationKind::Request => match request_id {
                    Some(id) => request_chat::mod_involved_on(conn, *id)?
                        .into_iter()
                        .map(|p| p.full_name)
                        .collect(),
                    None => Vec::new(),
                },
                ConversationKind::Dialog
                | ConversationKind::Room
                | ConversationKind::Announcement => names
                    .query_map([row.id], |r| r.get::<_, String>(0))
                    .map_err(map_rusqlite)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(map_rusqlite)?,
            };
            row.rest_count = all.len().saturating_sub(3) as i64;
            row.participants = all.into_iter().take(3).collect();
        }
        Ok(rows.into_iter().map(|(row, _)| row).collect())
    }

    /// Полный состав беседы с признаком «состоит сейчас»; системная запись и удалённые
    /// учётные записи не показываются. У заявки членства нет: состав - участвующие (D-07).
    pub fn mod_participants_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
    ) -> Result<Vec<ModParticipantRow>, AppError> {
        let request_id = self
            .conversation_row_on(conn, conversation_id)?
            .and_then(|c| c.request_id);
        if let Some(request_id) = request_id {
            return Ok(request_chat::mod_involved_on(conn, request_id)?
                .into_iter()
                .map(|p| ModParticipantRow {
                    user_id: p.user_id,
                    name: p.full_name,
                    role: "member".to_string(),
                    active: p.active,
                })
                .collect());
        }
        let mut st = conn
            .prepare(&format!(
                "SELECT m.user_id, u.full_name, m.role, \
                        m.left_at_utc IS NULL AND {EVERYONE_NOT_EXITED_SQL} AS active \
                   FROM im_members m JOIN users u ON u.id = m.user_id \
                  WHERE m.conversation_id = ?1 AND u.is_system = 0 AND u.deleted_at_utc IS NULL \
                    AND {} \
                  ORDER BY active DESC, m.joined_at_utc, m.user_id",
                everyone_eligible_sql()
            ))
            .map_err(map_rusqlite)?;
        let rows = st
            .query_map([conversation_id], |r| {
                Ok(ModParticipantRow {
                    user_id: r.get(0)?,
                    name: r.get(1)?,
                    role: r.get(2)?,
                    active: r.get(3)?,
                })
            })
            .map_err(map_rusqlite)?;
        rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
    }

    /// История правок сообщения чужой беседы (только чтение, ADM-05). Снимок делается на
    /// каждый бамп `rev` (правка, реакция, закреп), поэтому версии дедуплицируются по
    /// `edited_at_utc`: в группе остаётся последний снимок, у неудалённого сообщения -
    /// сама строка. `NULL` = исходный текст со временем `created_at_utc`. Удалённое
    /// сообщение отдаёт только живые снимки. Чужая беседа и стёртое навсегда - `NotFound`.
    pub fn revisions_for_on(
        &self,
        conn: &Connection,
        conv: i64,
        mid: i64,
    ) -> Result<MessageRevisions, AppError> {
        let not_found = || AppError::NotFound {
            entity: "im_message",
            id: mid,
        };
        let row = self.get_message_on(conn, mid)?.ok_or_else(not_found)?;
        if row.conversation_id != conv || row.kind != "text" || row.purged {
            return Err(not_found());
        }
        // (ключ группы, тело) от новой к старой; первый встреченный ключ побеждает.
        let mut cands: Vec<(Option<i64>, String, String)> = Vec::new();
        if !row.deleted {
            cands.push((
                row.edited_at_utc,
                row.body_json.clone(),
                row.body_text.clone(),
            ));
        }
        let mut st = conn
            .prepare(
                "SELECT edited_at_utc, body_json, body_text FROM im_message_revisions \
                 WHERE message_id = ?1 AND deleted = 0 ORDER BY rev DESC",
            )
            .map_err(map_rusqlite)?;
        let snaps = st
            .query_map([mid], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(map_rusqlite)?;
        for s in snaps {
            cands.push(s.map_err(map_rusqlite)?);
        }
        let mut seen: Vec<Option<i64>> = Vec::new();
        let mut uniq: Vec<(Option<i64>, String, String)> = Vec::new();
        for c in cands {
            if !seen.contains(&c.0) {
                seen.push(c.0);
                uniq.push(c);
            }
        }
        uniq.sort_by_key(|c| std::cmp::Reverse(c.0.unwrap_or(i64::MIN)));
        let id_sets: Vec<Vec<i64>> = uniq
            .iter()
            .map(|c| super::im_ops::doc_attachment_ids(&c.1))
            .collect();
        let mut versions = Vec::with_capacity(uniq.len());
        for (i, (edited, body_json, body_text)) in uniq.iter().enumerate() {
            let rows = super::im_ops::attachments_of_docs_on(conn, &[(mid, body_json.as_str())])?;
            // Версия новее (индекс i - 1): файл, которого в ней нет, убран той правкой.
            let newer = i.checked_sub(1).map(|n| &id_sets[n]);
            let missing_attachment_ids = id_sets[i]
                .iter()
                .copied()
                .filter(|id| !rows.iter().any(|r| r.id == *id))
                .collect();
            let attachments = rows
                .into_iter()
                .map(|r| RevisionAttachment {
                    removed_by_edit: newer.is_some_and(|n| !n.contains(&r.id)),
                    row: r,
                })
                .collect();
            versions.push(RevisionVersion {
                at_utc: edited.unwrap_or(row.created_at_utc),
                original: edited.is_none(),
                body_json: body_json.clone(),
                body_text: body_text.clone(),
                attachments,
                missing_attachment_ids,
            });
        }
        Ok(MessageRevisions {
            created_at_utc: row.created_at_utc,
            author_user_id: row.author_user_id,
            versions,
        })
    }

    /// Страница чужой истории: окно «всё» (`member_window(0, None)`), стёртые навсегда
    /// исключены, прочтения не двигаются (записи нет вовсе). Удалённые отдаются телом из
    /// последнего живого снимка (D-04). Признаки `(has_older, has_newer)` как у
    /// `history_page_on`.
    pub fn foreign_history_page_on(
        &self,
        conn: &Connection,
        conversation_id: i64,
        pointer: HistoryPointer,
        limit: i64,
    ) -> Result<(Vec<ForeignMessageRow>, bool, bool), AppError> {
        let w = trackly_core::domain::im::member_window(0, None);
        let (rows, older, newer) =
            self.history_page_on(conn, conversation_id, &w, pointer, limit)?;
        let mut meta = conn
            .prepare("SELECT deleted_at_utc, deleted_by_user_id FROM im_messages WHERE id = ?1")
            .map_err(map_rusqlite)?;
        let mut snap = conn
            .prepare(
                "SELECT body_json, body_text FROM im_message_revisions \
                  WHERE message_id = ?1 AND deleted = 0 ORDER BY rev DESC LIMIT 1",
            )
            .map_err(map_rusqlite)?;
        let mut out = Vec::with_capacity(rows.len());
        for mut row in rows {
            let (mut deleted_at, mut by_admin) = (None, false);
            if row.deleted && row.kind == "text" {
                let (at, by): (Option<i64>, Option<i64>) = meta
                    .query_row([row.id], |r| Ok((r.get(0)?, r.get(1)?)))
                    .map_err(map_rusqlite)?;
                deleted_at = at;
                by_admin = matches!((by, row.author_user_id), (Some(b), Some(a)) if b != a);
                let s: Option<(String, String)> = snap
                    .query_row([row.id], |r| Ok((r.get(0)?, r.get(1)?)))
                    .optional()
                    .map_err(map_rusqlite)?;
                let (j, t) = s.unwrap_or_else(|| (EMPTY_DOC_JSON.to_string(), String::new()));
                row.body_json = j;
                row.body_text = t;
            }
            out.push(ForeignMessageRow {
                row,
                deleted_at_utc: deleted_at,
                deleted_by_admin: by_admin,
            });
        }
        Ok((out, older, newer))
    }
}

/// Время последнего неудалённого текстового сообщения беседы `c`.
const LAST_TEXT_AT_SQL: &str = "(SELECT MAX(m.created_at_utc) FROM im_messages m \
    WHERE m.conversation_id = c.id AND m.kind = 'text' \
      AND m.deleted_at_utc IS NULL AND m.purged_at_utc IS NULL)";

/// Одна беседа расследования по id (?2): все модерируемые виды (`is_moderated`).
const MOD_CONV_BY_ID_FILTER: &str =
    "c.kind IN ('dialog', 'room', 'everyone', 'request') AND c.id = ?2";

/// Список «Беседы» расследования: ?1 - шаблон LIKE или NULL. Бесед заявок здесь нет:
/// иначе их увидел бы список Link (D-22).
const MOD_CONV_LIST_FILTER: &str = "c.kind IN ('dialog', 'room', 'everyone') \
    AND (?1 IS NULL \
    OR tr_fold(c.title) LIKE ?1 ESCAPE '\\' \
    OR EXISTS (SELECT 1 FROM im_members mm JOIN users uu ON uu.id = mm.user_id \
                WHERE mm.conversation_id = c.id AND tr_fold(uu.full_name) LIKE ?1 ESCAPE '\\'))";
