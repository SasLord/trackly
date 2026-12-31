//! Чат заявки на модели `im_*`: правила прочтения, события, непрочитанное (Phase 56).
//!
//! Одно место для переноса, объединения заявок и сервиса. Функции берут
//! `&Connection` (`Transaction` разыменовывается). `audit_log` только читается:
//! события в сообщения не копируются (D-06).

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension};
use trackly_core::auth::Role;
use trackly_core::domain::chat::request_type_has_chat;
use trackly_core::domain::im::{fold_name, norm_fts, SEARCH_MIN_CHARS, SEARCH_SHORT_SCAN_MAX};
use trackly_core::error::AppError;

use super::im_access::{access_on, request_parent_for_on, request_recipients_on};
use super::im_ops::{
    discard_user_drafts_files_on, reaction_unread_count_on, request_audience_on, RequestAudience,
};
use super::im_sqlite::{escape_like, fts_phrase, ImMessageRow};
use super::repairs_sqlite::request_visibility_clause;
use super::{SqliteImRepository, SqliteRepairRepository};
use crate::error_conversions::map_rusqlite;

/// Признак выполненного переноса `chat_*` -> `im_*`; пишется в его транзакции.
const MIGRATED_KEY: &str = "request_chat_im_migrated";

/// События аудита до появления чата заявок непрочитанными не считаются.
const BASELINE_SQL: &str = "COALESCE((SELECT CAST(value AS INTEGER) FROM app_settings \
    WHERE key = 'chat_unread_baseline_audit_id'), 0)";

/// Событие с `message_id` - файл сообщения: оно видно в самом сообщении.
const MESSAGE_MARKER_FILTER: &str = "COALESCE(a.payload_json, '') NOT LIKE '%\"message_id\"%'";

/// То же для старых записей без маркера: удаление и восстановление файла сообщения
/// раньше писались без него. Лента их не показывала, значит и считать их нельзя:
/// невидимое событие нечем прочитать, счётчик не погас бы никогда.
const MESSAGE_FILE_FILTER: &str = "NOT (a.action LIKE 'custom:attachment_%' AND EXISTS ( \
    SELECT 1 FROM attachments mf \
     WHERE mf.id = CASE WHEN json_valid(a.payload_json) \
                        THEN json_extract(a.payload_json, '$.attachment_id') END \
       AND (mf.message_id IS NOT NULL OR mf.parent_kind = 'im_message')))";

/// «Файл стёрт навсегда» - служебная запись: по ней [`super::im_ops`] находит копии стёртого
/// файла. Людям её не показывают: удаление файла в «Истории» и ленте уже есть.
const PURGED_FILE_FILTER: &str = "a.action <> 'custom:attachment_purged'";

/// Запись аудита видна в чате заявки (и рядовые события, и вложения).
pub(super) fn event_filter() -> String {
    format!(
        "a.entity_type = 'request' AND a.action NOT IN ('list', 'get') \
         AND {PURGED_FILE_FILTER} AND {MESSAGE_MARKER_FILTER} AND {MESSAGE_FILE_FILTER}"
    )
}

/// Непрочитанные сообщения беседы `c` пользователем `?1`; `rs` - его `im_reader_state`.
/// Единственное определение условия. Автор NULL считается чужим; части одного
/// старого сообщения (общий `legacy_chat_id`) дают единицу (D-32).
const UNREAD_MESSAGES_SQL: &str =
    "(SELECT COUNT(DISTINCT COALESCE(m.legacy_chat_id, -m.id)) FROM im_messages m \
       WHERE m.conversation_id = c.id AND m.kind = 'text' \
         AND m.author_user_id IS NOT ?1 \
         AND m.seq > COALESCE(rs.last_read_seq, 0) \
         AND m.deleted_at_utc IS NULL AND m.purged_at_utc IS NULL \
         AND NOT EXISTS (SELECT 1 FROM im_message_reads mr \
                          WHERE mr.message_id = m.id AND mr.user_id = ?1))";

// ------------------------------------------------------------- признак переноса

/// Перенесена ли переписка заявок; до переноса чата заявок нет (D-26).
pub fn migrated_flag_on(conn: &Connection) -> Result<bool, AppError> {
    Ok(SqliteRepairRepository
        .read_setting(conn, MIGRATED_KEY)?
        .as_deref()
        == Some("1"))
}

/// Когда перенесена переписка заявок; `None` - ещё нет.
pub(super) fn migrated_at_on(conn: &Connection) -> Result<Option<i64>, AppError> {
    conn.query_row(
        "SELECT updated_at_utc FROM app_settings WHERE key = ?1 AND value = '1'",
        [MIGRATED_KEY],
        |r| r.get(0),
    )
    .optional()
    .map_err(map_rusqlite)
}

pub fn set_migrated_flag_on(conn: &Connection, now: i64) -> Result<(), AppError> {
    SqliteRepairRepository.upsert_setting(conn, MIGRATED_KEY, "1", now)
}

// ------------------------------------------------------------- жизнь вместе с заявкой

/// Заводит беседу новой заявке; звать в транзакции её вставки. До переноса и для типа
/// без чата не делает ничего, повторный вызов безопасен.
pub fn ensure_conversation_on(
    conn: &Connection,
    request_id: i64,
    requested_by: i64,
    now: i64,
) -> Result<(), AppError> {
    let request_type: String = conn
        .query_row(
            "SELECT request_type FROM requests WHERE id = ?1",
            [request_id],
            |r| r.get(0),
        )
        .map_err(map_rusqlite)?;
    if request_type_has_chat(&request_type)
        && migrated_flag_on(conn)?
        && conversation_id_on(conn, request_id)?.is_none()
    {
        SqliteImRepository.create_request_conversation_on(conn, request_id, requested_by, now)?;
    }
    Ok(())
}

/// Стирает черновики заявки вместе с их файлами (D-20) и возвращает, чьи они были. Звать
/// в транзакции закрытия или удаления: после неё писать в чат нельзя, дописать нечего.
pub fn clear_drafts_on(conn: &Connection, request_id: i64) -> Result<Vec<i64>, AppError> {
    let Some(conv) = conversation_id_on(conn, request_id)? else {
        return Ok(Vec::new());
    };
    let mut stmt = conn
        .prepare(
            "SELECT user_id FROM im_drafts WHERE conversation_id = ?1 \
             UNION SELECT uploaded_by_user_id FROM attachments \
                    WHERE parent_kind = 'im_draft' AND parent_id = ?1 \
                      AND uploaded_by_user_id IS NOT NULL",
        )
        .map_err(map_rusqlite)?;
    let users = stmt
        .query_map([conv], |r| r.get(0))
        .map_err(map_rusqlite)?
        .collect::<Result<Vec<i64>, _>>()
        .map_err(map_rusqlite)?;
    for user in &users {
        discard_user_drafts_files_on(conn, conv, *user)?;
    }
    Ok(users)
}

/// Кому после коммита сказать, что черновика больше нет.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClearedDrafts {
    pub conversation_id: i64,
    pub audience: RequestAudience,
    pub user_ids: Vec<i64>,
}

/// Адресаты сигнала для списка от [`clear_drafts_on`]; `None` - сигналить не о чем. Читать
/// в той же транзакции, при удалении заявки - до него: у удалённой чата уже нет.
pub fn cleared_drafts_on(
    conn: &Connection,
    request_id: i64,
    user_ids: Vec<i64>,
) -> Result<Option<ClearedDrafts>, AppError> {
    if user_ids.is_empty() {
        return Ok(None);
    }
    let Some(conversation_id) = conversation_id_on(conn, request_id)? else {
        return Ok(None);
    };
    Ok(
        request_audience_on(conn, conversation_id)?.map(|audience| ClearedDrafts {
            conversation_id,
            audience,
            user_ids,
        }),
    )
}

// ------------------------------------------------------------------- прочтение

/// Множество прочитанного -> курсор `last_read_seq` и id для `im_message_reads`.
///
/// `rows` по возрастанию seq: `(seq, message_id, чужое, прочитано)`. Курсор -
/// последний seq перед первым чужим непрочитанным; 0, если до него нет чужих.
/// Прочитанные чужие выше курсора возвращаются поимённо.
pub fn split_read(rows: &[(i64, i64, bool, bool)]) -> (i64, Vec<i64>) {
    let stop = rows
        .iter()
        .position(|(_, _, foreign, read)| *foreign && !*read)
        .unwrap_or(rows.len());
    let (prefix, rest) = rows.split_at(stop);
    let cursor = if prefix.iter().any(|r| r.2) {
        prefix.last().map_or(0, |r| r.0)
    } else {
        0
    };
    let extra = rest.iter().filter(|r| r.2 && r.3).map(|r| r.1).collect();
    (cursor, extra)
}

/// Продвигает прочтение сообщений заявки: только вперёд и не выше `last_seq`. Доступ
/// проверяется здесь же (T-55-11). `true` - курсор сдвинулся.
///
/// Строки `im_message_reads`, которые курсор обогнал, остаются: в них сказано, что
/// сообщение прочитано раньше и когда. Без них перенесённое прочтение получило бы время
/// этого продвижения (D-27).
pub fn advance_request_read_on(
    conn: &Connection,
    conversation_id: i64,
    user_id: i64,
    up_to: i64,
    now: i64,
) -> Result<bool, AppError> {
    let Some(access) = access_on(conn, conversation_id, user_id)? else {
        return Ok(false);
    };
    let after = up_to.min(access.conv.last_seq);
    if access.conv.request_id.is_none() || after <= access.member.last_read_seq {
        return Ok(false);
    }
    conn.execute(
        "INSERT INTO im_reader_state (conversation_id, user_id, last_read_seq, last_read_at_utc) \
         VALUES (?1, ?2, ?3, ?4) \
         ON CONFLICT (conversation_id, user_id) DO UPDATE SET \
           last_read_seq = excluded.last_read_seq, \
           last_read_at_utc = excluded.last_read_at_utc",
        params![conversation_id, user_id, after, now],
    )
    .map_err(map_rusqlite)?;
    conn.execute(
        "INSERT INTO im_read_advances (conversation_id, user_id, up_to_seq, at_utc, synthetic) \
         VALUES (?1, ?2, ?3, ?4, 0)",
        params![conversation_id, user_id, after, now],
    )
    .map_err(map_rusqlite)?;
    Ok(true)
}

/// Прочитавший сообщение заявки.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestReader {
    pub user_id: i64,
    pub full_name: String,
    /// Общая учётная запись десктопов (D-30).
    pub is_system: bool,
    /// `None` - время неизвестно (D-27).
    pub read_at_utc: Option<i64>,
}

/// Все, кто прочитал сообщение (D-07), кроме автора, по ФИО: курсор дошёл до `seq` либо
/// есть поимённая строка. Потерявшие доступ остаются: прочтение уже состоялось.
pub fn message_readers_on(
    conn: &Connection,
    conversation_id: i64,
    message_id: i64,
    seq: i64,
    author: Option<i64>,
) -> Result<Vec<RequestReader>, AppError> {
    let mut stmt = conn
        .prepare(
            "SELECT u.id, u.full_name, u.is_system, mr.message_id IS NOT NULL, mr.at_utc \
               FROM users u \
               LEFT JOIN im_reader_state rs \
                 ON rs.user_id = u.id AND rs.conversation_id = ?1 \
               LEFT JOIN im_message_reads mr ON mr.user_id = u.id AND mr.message_id = ?2 \
              WHERE (rs.last_read_seq >= ?3 OR mr.message_id IS NOT NULL) AND u.id IS NOT ?4 \
              ORDER BY u.full_name, u.id",
        )
        .map_err(map_rusqlite)?;
    let rows: Vec<(RequestReader, bool)> = stmt
        .query_map(params![conversation_id, message_id, seq, author], |r| {
            Ok((
                RequestReader {
                    user_id: r.get(0)?,
                    full_name: r.get(1)?,
                    is_system: r.get(2)?,
                    read_at_utc: r.get(4)?,
                },
                r.get(3)?,
            ))
        })
        .map_err(map_rusqlite)?
        .collect::<Result<_, _>>()
        .map_err(map_rusqlite)?;
    // У поимённой строки своё время, даже неизвестное: курсор мог обогнать её позже.
    let by_cursor: Vec<i64> = rows
        .iter()
        .filter(|(_, named)| !named)
        .map(|(r, _)| r.user_id)
        .collect();
    let times = SqliteImRepository.read_times_on(conn, conversation_id, seq, &by_cursor)?;
    Ok(rows
        .into_iter()
        .map(|(mut r, named)| {
            if !named {
                r.read_at_utc = times.get(&r.user_id).copied().flatten();
            }
            r
        })
        .collect())
}

/// Курсор событий пользователя; строки или значения нет - водяной знак.
pub fn events_cursor_on(
    conn: &Connection,
    conversation_id: i64,
    user_id: i64,
) -> Result<i64, AppError> {
    conn.query_row(
        &format!(
            "SELECT COALESCE((SELECT last_audit_id FROM im_reader_state \
               WHERE conversation_id = ?1 AND user_id = ?2), {BASELINE_SQL})"
        ),
        params![conversation_id, user_id],
        |r| r.get(0),
    )
    .map_err(map_rusqlite)
}

/// Наибольший id события, видимого в чате заявки; 0 - событий нет.
pub fn max_audit_id_on(conn: &Connection, request_id: i64) -> Result<i64, AppError> {
    conn.query_row(
        &format!(
            "SELECT COALESCE(MAX(a.id), 0) FROM audit_log a \
              WHERE a.entity_id = ?1 AND {}",
            event_filter()
        ),
        params![request_id],
        |r| r.get(0),
    )
    .map_err(map_rusqlite)
}

/// Продвигает курсор событий (D-09): только вперёд и не выше последнего события
/// заявки. Доступ проверяется здесь же. `true` - курсор сдвинулся.
pub fn advance_events_read_on(
    conn: &Connection,
    conversation_id: i64,
    user_id: i64,
    up_to: i64,
) -> Result<bool, AppError> {
    let Some(request_id) =
        access_on(conn, conversation_id, user_id)?.and_then(|a| a.conv.request_id)
    else {
        return Ok(false);
    };
    let after = up_to.min(max_audit_id_on(conn, request_id)?);
    raise_events_cursor_on(conn, conversation_id, user_id, after)
}

fn raise_events_cursor_on(
    conn: &Connection,
    conversation_id: i64,
    user_id: i64,
    after: i64,
) -> Result<bool, AppError> {
    if after <= events_cursor_on(conn, conversation_id, user_id)? {
        return Ok(false);
    }
    conn.execute(
        "INSERT INTO im_reader_state (conversation_id, user_id, last_audit_id) \
         VALUES (?1, ?2, ?3) \
         ON CONFLICT (conversation_id, user_id) DO UPDATE SET \
           last_audit_id = excluded.last_audit_id",
        params![conversation_id, user_id, after],
    )
    .map_err(map_rusqlite)?;
    Ok(true)
}

/// Последнее событие заявки, если `user_id` её сейчас не видит и вот-вот станет участником;
/// `None` - он автор, участник или специалист: у них события копились не зря. Звать до
/// добавления, итог отдать [`start_events_after_on`].
pub fn events_before_joining_on(
    conn: &Connection,
    request_id: i64,
    user_id: i64,
) -> Result<Option<i64>, AppError> {
    let newcomer: bool = conn
        .query_row(
            &format!(
                "SELECT EXISTS (SELECT 1 FROM requests r JOIN users u ON u.id = ?2 \
                   WHERE r.id = ?1 AND u.role = 'employee' AND NOT {})",
                request_visibility_clause("?2")
            ),
            params![request_id, user_id],
            |r| r.get(0),
        )
        .map_err(map_rusqlite)?;
    newcomer
        .then(|| max_audit_id_on(conn, request_id))
        .transpose()
}

/// Новому участнику прежние события прочитаны: они были без него, и ни счётчик, ни уведомления
/// о них говорить не должны. Само присоединение записывается позже и остаётся новым. При
/// объединении звать после слияния бесед: заглушение источника берётся тому, у кого в цели
/// строки нет.
pub fn start_events_after_on(
    conn: &Connection,
    request_id: i64,
    user_id: i64,
    before: Option<i64>,
) -> Result<(), AppError> {
    let (Some(before), Some(conv)) = (before, conversation_id_on(conn, request_id)?) else {
        return Ok(());
    };
    raise_events_cursor_on(conn, conv, user_id, before).map(|_| ())
}

// --------------------------------------------------------------------- события

/// Событие заявки для ленты.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestEventRow {
    pub audit_id: i64,
    pub action: String,
    pub user_id: Option<i64>,
    pub user_name: Option<String>,
    pub payload_json: Option<String>,
    pub created_at_utc: i64,
}

/// Запись аудита о вложении заявки.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentAuditRow {
    /// Отсюда всегда `Some`; `None` остаётся событию из истории вложений, для
    /// которого записи аудита не нашлось: прочтение по нему не отметить.
    pub audit_id: Option<i64>,
    pub user_id: Option<i64>,
    pub user_name: Option<String>,
    pub action: String,
    pub created_at_utc: i64,
    pub payload_json: Option<String>,
    /// Файл сейчас; `None` - строки вложения уже нет (стёрто навсегда).
    pub file: Option<EventFile>,
}

/// Состояние файла из события.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventFile {
    pub mime: String,
    pub deleted: bool,
}

/// События заявки без вложений, по возрастанию времени.
pub fn list_events_on(
    conn: &Connection,
    request_id: i64,
) -> Result<Vec<RequestEventRow>, AppError> {
    query_events(conn, request_id, OLDEST_FIRST)
}

/// Порядок событий ленты чата.
const OLDEST_FIRST: &str = "ORDER BY a.created_at_utc ASC, a.id ASC";
/// Только последнее событие; порядок обратен [`OLDEST_FIRST`].
const LATEST_ONE: &str = "ORDER BY a.created_at_utc DESC, a.id DESC LIMIT 1";

fn query_events(
    conn: &Connection,
    request_id: i64,
    order: &str,
) -> Result<Vec<RequestEventRow>, AppError> {
    let sql = format!(
        "SELECT a.id, a.action, a.user_id, u.full_name, a.payload_json, a.created_at_utc \
           FROM audit_log a \
           LEFT JOIN users u ON u.id = a.user_id \
          WHERE a.entity_id = ?1 AND {} \
            AND a.action NOT LIKE 'custom:attachment_%' \
          {order}",
        event_filter()
    );
    let mut stmt = conn.prepare(&sql).map_err(map_rusqlite)?;
    let rows = stmt
        .query_map(params![request_id], |r| {
            Ok(RequestEventRow {
                audit_id: r.get(0)?,
                action: r.get(1)?,
                user_id: r.get(2)?,
                user_name: r.get(3)?,
                payload_json: r.get(4)?,
                created_at_utc: r.get(5)?,
            })
        })
        .map_err(map_rusqlite)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite)?;
    Ok(rows)
}

/// Аудит вложений заявки (без файлов сообщений), по возрастанию времени.
pub fn list_attachment_audit_on(
    conn: &Connection,
    request_id: i64,
) -> Result<Vec<AttachmentAuditRow>, AppError> {
    query_attachment_audit(conn, request_id, OLDEST_FIRST)
}

/// Последнее видимое событие заявки: рядовое или о вложении.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LastEvent {
    Request(RequestEventRow),
    File(AttachmentAuditRow),
}

/// Последнее событие по тому же отбору и порядку, что у ленты чата. Доступ проверяет
/// вызывающий.
pub(super) fn last_event_on(
    conn: &Connection,
    request_id: i64,
) -> Result<Option<LastEvent>, AppError> {
    let event = query_events(conn, request_id, LATEST_ONE)?.pop();
    let file = query_attachment_audit(conn, request_id, LATEST_ONE)?.pop();
    Ok(match (event, file) {
        (Some(e), Some(f))
            if (f.created_at_utc, f.audit_id) > (e.created_at_utc, Some(e.audit_id)) =>
        {
            Some(LastEvent::File(f))
        }
        (Some(e), _) => Some(LastEvent::Request(e)),
        (None, f) => f.map(LastEvent::File),
    })
}

fn query_attachment_audit(
    conn: &Connection,
    request_id: i64,
    order: &str,
) -> Result<Vec<AttachmentAuditRow>, AppError> {
    let sql = format!(
        "SELECT a.id, a.user_id, a.action, a.created_at_utc, a.payload_json, \
                u.full_name, f.mime, f.deleted_at_utc IS NOT NULL \
           FROM audit_log a \
           LEFT JOIN users u ON u.id = a.user_id \
           LEFT JOIN attachments f \
             ON f.id = CASE WHEN json_valid(a.payload_json) \
                            THEN json_extract(a.payload_json, '$.attachment_id') END \
          WHERE a.entity_id = ?1 AND {} \
            AND a.action LIKE 'custom:attachment_%' \
          {order}",
        event_filter()
    );
    let mut stmt = conn.prepare(&sql).map_err(map_rusqlite)?;
    let rows = stmt
        .query_map(params![request_id], |r| {
            Ok(AttachmentAuditRow {
                audit_id: r.get(0)?,
                user_id: r.get(1)?,
                action: r.get(2)?,
                created_at_utc: r.get(3)?,
                payload_json: r.get(4)?,
                user_name: r.get(5)?,
                file: match r.get::<_, Option<String>>(6)? {
                    Some(mime) => Some(EventFile {
                        mime,
                        deleted: r.get(7)?,
                    }),
                    None => None,
                },
            })
        })
        .map_err(map_rusqlite)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite)?;
    Ok(rows)
}

/// Код действия без приставки `custom:`: одно и то же действие пишут и с ней, и без неё.
pub fn bare_action(action: &str) -> &str {
    action.strip_prefix("custom:").unwrap_or(action)
}

/// Последнее событие с результатом заявки: только у него виден «Комментарий специалиста».
pub fn last_resolution_index(events: &[RequestEventRow]) -> Option<usize> {
    events.iter().rposition(|e| {
        matches!(
            bare_action(&e.action),
            "complete" | "reject" | "repair_complete"
        )
    })
}

// ------------------------------------------------------------- доступ и люди

/// Заявка глазами того, кому её чат открыт.
#[derive(Debug, Clone)]
pub struct RequestViewer {
    /// Роль из БД, а не из сессии.
    pub role: Role,
    pub requested_by: Option<i64>,
}

/// Доступ к чату заявки по её номеру, без беседы. `None` одинаково означает: заявки
/// нет, она удалена, у её типа нет чата, доступа нет.
pub fn request_viewer_on(
    conn: &Connection,
    request_id: i64,
    user_id: i64,
) -> Result<Option<RequestViewer>, AppError> {
    Ok(
        request_parent_for_on(conn, Some(request_id), user_id)?.map(|(p, role)| RequestViewer {
            role,
            requested_by: p.requested_by,
        }),
    )
}

/// Беседа заявки; доступ проверяет вызывающий.
pub fn conversation_id_on(conn: &Connection, request_id: i64) -> Result<Option<i64>, AppError> {
    conn.query_row(
        "SELECT id FROM im_conversations WHERE request_id = ?1 AND kind = 'request'",
        [request_id],
        |r| r.get(0),
    )
    .optional()
    .map_err(map_rusqlite)
}

/// Сообщение автора с этим `client_msg_id`, ушедшее при объединении вместе с перепиской: ищется в
/// беседах заявок, в которые заявку поглотили, по очереди. Доступ к найденному проверяет
/// вызывающий.
pub fn find_moved_by_client_id_on(
    conn: &Connection,
    request_id: i64,
    author: i64,
    client_msg_id: &str,
) -> Result<Option<ImMessageRow>, AppError> {
    let mut seen = vec![request_id];
    while let Some(next) = merged_into_on(conn, seen[seen.len() - 1])? {
        if seen.contains(&next) {
            break;
        }
        if let Some(conv) = conversation_id_on(conn, next)? {
            let found =
                SqliteImRepository.find_by_client_id_on(conn, conv, author, client_msg_id)?;
            if found.is_some() {
                return Ok(found);
            }
        }
        seen.push(next);
    }
    Ok(None)
}

/// Заявка, в которую объединили эту; `None` - не объединяли.
fn merged_into_on(conn: &Connection, request_id: i64) -> Result<Option<i64>, AppError> {
    let target: Option<Option<i64>> = conn
        .query_row(
            "SELECT CASE WHEN json_valid(payload_json) \
                         THEN json_extract(payload_json, '$.into_request_id') END \
               FROM audit_log \
              WHERE entity_type = 'request' AND entity_id = ?1 \
                AND action = 'custom:repair_merged_into' ORDER BY id DESC LIMIT 1",
            [request_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_rusqlite)?;
    Ok(target.flatten())
}

/// Кого можно упомянуть (D-12): `(id, ФИО)` всех, кому [`access_on`] даёт доступ, кроме
/// системного «Администратора» (D-30).
pub fn people_with_access_on(
    conn: &Connection,
    request_id: i64,
) -> Result<Vec<(i64, String)>, AppError> {
    let mut stmt = conn
        .prepare("SELECT full_name FROM users WHERE id = ?1 AND is_system = 0")
        .map_err(map_rusqlite)?;
    let mut out = Vec::new();
    for id in request_recipients_on(conn, Some(request_id))? {
        let name: Option<String> = stmt
            .query_row([id], |r| r.get(0))
            .optional()
            .map_err(map_rusqlite)?;
        out.extend(name.map(|n| (id, n)));
    }
    Ok(out)
}

/// Кто причастен к заявке (D-07): автор, участники, писавшие в чат и выполнявшие
/// действия; столбец `user_id`. `request` - выражение с id заявки. Доступ не проверяется.
fn acted_sql(request: &str) -> String {
    format!(
        "SELECT requested_by_user_id AS user_id FROM requests WHERE id = {request} \
         UNION SELECT user_id FROM request_participants WHERE request_id = {request} \
         UNION SELECT am.author_user_id FROM im_messages am \
                 JOIN im_conversations ac ON ac.id = am.conversation_id \
                WHERE ac.request_id = {request} AND am.kind = 'text' \
         UNION SELECT user_id FROM audit_log \
                WHERE entity_type = 'request' AND entity_id = {request} \
                  AND action NOT IN ('list', 'get')"
    )
}

/// Участвующие в заявке (D-07) по возрастанию id. Только те, у кого доступ есть и
/// сейчас, без системного.
pub fn involved_user_ids_on(conn: &Connection, request_id: i64) -> Result<Vec<i64>, AppError> {
    let mut stmt = conn.prepare(&acted_sql("?1")).map_err(map_rusqlite)?;
    let acted = stmt
        .query_map([request_id], |r| r.get::<_, Option<i64>>(0))
        .map_err(map_rusqlite)?
        .collect::<Result<HashSet<_>, _>>()
        .map_err(map_rusqlite)?;
    Ok(people_with_access_on(conn, request_id)?
        .into_iter()
        .map(|(id, _)| id)
        .filter(|id| acted.contains(&Some(*id)))
        .collect())
}

// -------------------------------------------------------------- расследование

/// Участвующий в заявке для расследования.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ModInvolvedRow {
    pub user_id: i64,
    pub full_name: String,
    /// Доступ к заявке есть; удаление самой заявки не учитывается.
    pub active: bool,
}

/// Участвующие (D-07) глазами расследования: и у удалённой заявки, и потерявшие доступ.
/// Сначала те, у кого доступ есть, среди них первым автор заявки. Системная и удалённые
/// учётные записи не показываются, как и в составе бесед.
pub(super) fn mod_involved_on(
    conn: &Connection,
    request_id: i64,
) -> Result<Vec<ModInvolvedRow>, AppError> {
    let mut stmt = conn
        .prepare(&format!(
            "SELECT u.id, u.full_name, \
                    u.is_active = 1 AND (u.role IN ('admin', 'manager') \
                      OR u.id = r.requested_by_user_id \
                      OR u.id IN (SELECT user_id FROM request_participants \
                                   WHERE request_id = ?1)) AS active \
               FROM users u JOIN requests r ON r.id = ?1 \
              WHERE u.is_system = 0 AND u.deleted_at_utc IS NULL AND u.id IN ({}) \
              ORDER BY active DESC, u.id = r.requested_by_user_id DESC, u.full_name, u.id",
            acted_sql("?1")
        ))
        .map_err(map_rusqlite)?;
    let rows = stmt
        .query_map([request_id], |r| {
            Ok(ModInvolvedRow {
                user_id: r.get(0)?,
                full_name: r.get(1)?,
                active: r.get(2)?,
            })
        })
        .map_err(map_rusqlite)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
}

/// Условие поиска заявки `r` в модерации: номер по шаблону `number` (NULL - запрос не
/// номер) либо ФИО участвующего по свёрнутому шаблону `like`.
pub(super) fn mod_match_sql(number: &str, like: &str) -> String {
    format!(
        "(CAST(r.id AS TEXT) LIKE {number} \
          OR EXISTS (SELECT 1 FROM ({}) acted \
                      WHERE acted.user_id IN (SELECT id FROM users WHERE is_system = 0 \
                                               AND tr_fold(full_name) LIKE {like} ESCAPE '\\')))",
        acted_sql("r.id")
    )
}

/// Запрос как номер заявки -> шаблон по началу номера: «12», «№12», «Заявка №12».
pub(super) fn number_pattern(query: &str) -> Option<String> {
    number_digits(query).map(|q| format!("{q}%"))
}

/// Цифры номера, если весь запрос - номер заявки.
pub(super) fn number_digits(query: &str) -> Option<String> {
    let q = query.trim().to_lowercase();
    let q = q.strip_prefix("заявка").unwrap_or(&q).trim_start();
    let q = q.strip_prefix(['№', '#']).unwrap_or(q).trim_start();
    (!q.is_empty() && q.bytes().all(|b| b.is_ascii_digit())).then(|| q.to_string())
}

/// Заявка для шапки и полосы состояния в расследовании; удалённая тоже.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModRequestRow {
    pub id: i64,
    pub request_type: String,
    pub status: String,
    pub resolution_notes: Option<String>,
    pub deleted: bool,
    pub author_name: String,
    /// Где устройство сейчас; только у ремонта.
    pub place_path: Option<String>,
    /// Место открытого захода в сервис.
    pub service_place_path: Option<String>,
}

/// Заявка беседы `conversation_id`; `None` - беседа другого вида.
pub fn mod_request_on(
    conn: &Connection,
    conversation_id: i64,
) -> Result<Option<ModRequestRow>, AppError> {
    conn.query_row(
        "SELECT r.id, r.request_type, r.status, r.resolution_notes, \
                r.deleted_at_utc IS NOT NULL, COALESCE(u.full_name, ''), \
                (SELECT p.full_path FROM devices d \
                   JOIN place_full_paths p ON p.place_id = d.place_id \
                  WHERE d.id = r.printer_device_id AND r.request_type = 'repair'), \
                (SELECT p.full_path FROM repair_visits v \
                   JOIN place_full_paths p ON p.place_id = v.service_place_id \
                  WHERE v.request_id = r.id AND v.returned_at_utc IS NULL \
                  ORDER BY v.seq LIMIT 1) \
           FROM im_conversations c \
           JOIN requests r ON r.id = c.request_id \
           LEFT JOIN users u ON u.id = r.requested_by_user_id \
          WHERE c.id = ?1 AND c.kind = 'request'",
        [conversation_id],
        |r| {
            Ok(ModRequestRow {
                id: r.get(0)?,
                request_type: r.get(1)?,
                status: r.get(2)?,
                resolution_notes: r.get(3)?,
                deleted: r.get(4)?,
                author_name: r.get(5)?,
                place_path: r.get(6)?,
                service_place_path: r.get(7)?,
            })
        },
    )
    .optional()
    .map_err(map_rusqlite)
}

// ------------------------------------------------------------ «другая сторона»

/// Кем человек приходится заявке, когда пишет в её чат (D-08, DSN-08). Роль - текущая.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RequestSide {
    /// Сотрудник: ✓✓ даёт чтение любым специалистом.
    Employee,
    /// Специалист (Менеджер или Администратор), не автор и не участник: ✓✓ дают они.
    Specialist,
    /// Специалист, который сам автор или участник: ✓✓ даёт ещё и другой специалист.
    SpecialistParty,
}

impl RequestSide {
    /// Код пояснения в «Информации о сообщении».
    pub fn code(self) -> &'static str {
        match self {
            Self::Employee => "employee",
            Self::Specialist => "specialist",
            Self::SpecialistParty => "specialistParty",
        }
    }

    /// Менеджер или Администратор.
    pub fn is_staff(self) -> bool {
        match self {
            Self::Employee => false,
            Self::Specialist | Self::SpecialistParty => true,
        }
    }

    /// Условие на строку `users u`: человек с другой стороны от `?2` в заявке `?1`.
    /// Отключённые и удалённые не отсеиваются: их чтение уже состоялось.
    fn other_side_sql(self) -> &'static str {
        match self {
            Self::Employee => "(u.id <> ?2 AND u.role IN ('admin', 'manager'))",
            Self::Specialist => {
                "(u.id <> ?2 AND ( \
                   u.id = (SELECT requested_by_user_id FROM requests WHERE id = ?1) \
                   OR u.id IN (SELECT user_id FROM request_participants WHERE request_id = ?1)))"
            }
            Self::SpecialistParty => {
                "(u.id <> ?2 AND (u.role IN ('admin', 'manager') \
                   OR u.id = (SELECT requested_by_user_id FROM requests WHERE id = ?1) \
                   OR u.id IN (SELECT user_id FROM request_participants WHERE request_id = ?1)))"
            }
        }
    }
}

/// Сторона пользователя в заявке. Доступ не проверяется.
pub fn side_on(conn: &Connection, request_id: i64, user_id: i64) -> Result<RequestSide, AppError> {
    let (staff, party): (bool, bool) = conn
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM users WHERE id = ?2 AND role IN ('admin', 'manager')), \
                    EXISTS (SELECT 1 FROM requests WHERE id = ?1 AND requested_by_user_id = ?2) \
                 OR EXISTS (SELECT 1 FROM request_participants \
                             WHERE request_id = ?1 AND user_id = ?2)",
            params![request_id, user_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(map_rusqlite)?;
    Ok(match (staff, party) {
        (false, _) => RequestSide::Employee,
        (true, false) => RequestSide::Specialist,
        (true, true) => RequestSide::SpecialistParty,
    })
}

/// Чьё прочтение ставит ✓✓ на сообщениях `me`, по возрастанию id; самого `me` нет.
pub fn other_side_user_ids_on(
    conn: &Connection,
    request_id: i64,
    me: i64,
) -> Result<Vec<i64>, AppError> {
    let sql = format!(
        "SELECT u.id FROM users u WHERE {} ORDER BY u.id",
        side_on(conn, request_id, me)?.other_side_sql()
    );
    let mut stmt = conn.prepare(&sql).map_err(map_rusqlite)?;
    let rows = stmt
        .query_map(params![request_id, me], |r| r.get(0))
        .map_err(map_rusqlite)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite)?;
    Ok(rows)
}

/// До какого `seq` дочитала другая сторона; `None` - никто не читал.
pub fn other_side_read_seq_on(
    conn: &Connection,
    conversation_id: i64,
    request_id: i64,
    me: i64,
) -> Result<Option<i64>, AppError> {
    conn.query_row(
        &format!(
            "SELECT MAX(rs.last_read_seq) FROM im_reader_state rs \
               JOIN users u ON u.id = rs.user_id \
              WHERE rs.conversation_id = ?3 AND rs.last_read_seq > 0 AND {}",
            side_on(conn, request_id, me)?.other_side_sql()
        ),
        params![request_id, me, conversation_id],
        |r| r.get(0),
    )
    .map_err(map_rusqlite)
}

/// Какие из сообщений `ids` пользователя `me` другая сторона прочитала поимённо, хотя
/// её курсор до них не дошёл. В беседе другого вида - никакие.
pub fn read_by_other_on(
    conn: &Connection,
    conversation_id: i64,
    me: i64,
    ids: &[i64],
) -> Result<HashSet<i64>, AppError> {
    let mut out = HashSet::new();
    if ids.is_empty() {
        return Ok(out);
    }
    let request_id: Option<i64> = conn
        .query_row(
            "SELECT request_id FROM im_conversations WHERE id = ?1",
            [conversation_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_rusqlite)?
        .flatten();
    let Some(request_id) = request_id else {
        return Ok(out);
    };
    let cursor = other_side_read_seq_on(conn, conversation_id, request_id, me)?.unwrap_or(0);
    let mut stmt = conn
        .prepare(&format!(
            "SELECT EXISTS (SELECT 1 FROM im_messages m \
               JOIN im_message_reads mr ON mr.message_id = m.id \
               JOIN users u ON u.id = mr.user_id \
              WHERE m.id = ?3 AND m.author_user_id = ?2 AND m.seq > ?4 AND {})",
            side_on(conn, request_id, me)?.other_side_sql()
        ))
        .map_err(map_rusqlite)?;
    for id in ids {
        if stmt
            .query_row(params![request_id, me, id, cursor], |r| r.get(0))
            .map_err(map_rusqlite)?
        {
            out.insert(*id);
        }
    }
    Ok(out)
}

// --------------------------------------------------------------- непрочитанное

/// Заявки, которые пользователь заглушил, по возрастанию id; недоступные не отдаются.
pub fn muted_request_ids_on(
    conn: &Connection,
    user_id: i64,
    staff: bool,
) -> Result<Vec<i64>, AppError> {
    let sql = format!(
        "SELECT r.id FROM im_reader_state rs \
           JOIN im_conversations c ON c.id = rs.conversation_id \
           JOIN requests r ON r.id = c.request_id \
          WHERE rs.user_id = ?1 AND rs.muted = 1 \
            AND r.deleted_at_utc IS NULL AND r.request_type <> 'ad_register'{} \
          ORDER BY r.id",
        visibility_sql(staff)
    );
    let mut stmt = conn.prepare(&sql).map_err(map_rusqlite)?;
    let rows = stmt
        .query_map([user_id], |r| r.get(0))
        .map_err(map_rusqlite)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite)?;
    Ok(rows)
}

/// Непрочитанное по заявкам: `(request_id, сообщения + события)`, только больше нуля.
/// Своё не считается; не-персоналу видны лишь свои заявки (T-56-02-02).
pub fn unread_summary_on(
    conn: &Connection,
    user_id: i64,
    staff: bool,
) -> Result<Vec<(i64, i64)>, AppError> {
    query_counts(conn, &unread_sql(staff, ""), params![user_id])
}

/// Непрочитанное одной заявки для значков и сводки Link (Phase 57, D-15).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnreadItem {
    pub request_id: i64,
    pub request_type: String,
    /// Пользователь - автор или участник заявки.
    pub involved: bool,
    /// То же число, что в [`unread_summary_on`].
    pub count: i64,
    pub mentions: i64,
    pub reactions: i64,
    /// Наибольшие среди непрочитанных чужих сообщений и событий; 0 - таких нет.
    pub last_seq: i64,
    pub last_audit_id: i64,
}

/// [`unread_summary_on`] с упоминаниями, реакциями и границами. Входят и заявки с `count` 0:
/// упоминание, добавленное правкой прочитанного, и реакция непрочитанными сообщениями не
/// считаются. Звать в одной читающей транзакции.
pub fn unread_items_on(
    conn: &Connection,
    user_id: i64,
    staff: bool,
) -> Result<Vec<UnreadItem>, AppError> {
    let counts: HashMap<i64, i64> = unread_summary_on(conn, user_id, staff)?
        .into_iter()
        .collect();
    let counted = serde_json::Value::from(counts.keys().copied().collect::<Vec<_>>()).to_string();
    // Новое упоминание всегда есть и в `counts`: это непрочитанное сообщение.
    let sql = format!(
        "SELECT r.id, r.request_type, ({involved}), c.id, COALESCE(rs.last_read_seq, 0), \
                {last_seq}, \
                (SELECT COALESCE(MAX(a.id), 0) FROM audit_log a \
                  WHERE a.entity_id = r.id AND {events} \
                    AND a.user_id IS NOT ?1 \
                    AND a.id > COALESCE(rs.last_audit_id, {BASELINE_SQL})), \
                ({addressed} OR {MARKED_SQL}) \
           FROM requests r \
           LEFT JOIN im_conversations c ON c.request_id = r.id \
           LEFT JOIN im_reader_state rs ON rs.conversation_id = c.id AND rs.user_id = ?1 \
          WHERE r.deleted_at_utc IS NULL AND r.request_type <> 'ad_register'{visibility} \
            AND (r.id IN (SELECT value FROM json_each(?2)) OR {MARKED_SQL}) \
          ORDER BY r.id",
        involved = request_visibility_clause("?1"),
        last_seq = unread_messages_sql("COALESCE(MAX(m.seq), 0)"),
        addressed = unread_messages_sql(MAY_ADDRESS_ME_SQL),
        events = event_filter(),
        visibility = visibility_sql(staff),
    );
    let mut stmt = conn.prepare(&sql).map_err(map_rusqlite)?;
    let rows = stmt
        .query_map(params![user_id, counted], |r| {
            let request_id = r.get(0)?;
            let item = UnreadItem {
                request_id,
                request_type: r.get(1)?,
                involved: r.get(2)?,
                count: counts.get(&request_id).copied().unwrap_or(0),
                mentions: 0,
                reactions: 0,
                last_seq: r.get(5)?,
                last_audit_id: r.get(6)?,
            };
            // Без ответов, упоминаний и меток считать нечего: на заявку это три запроса.
            let marked = r.get::<_, Option<bool>>(7)?.unwrap_or(false);
            let conv = r.get::<_, Option<i64>>(3)?.filter(|_| marked);
            Ok((item, conv, r.get::<_, i64>(4)?))
        })
        .map_err(map_rusqlite)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite)?;

    let mut out = Vec::with_capacity(rows.len());
    for (mut item, conv, last_read_seq) in rows {
        if let Some(conv) = conv {
            item.mentions = SqliteImRepository.unread_mention_count_on(
                conn,
                conv,
                user_id,
                last_read_seq,
                0,
            )?;
            item.reactions = reaction_unread_count_on(conn, user_id, conv, 0)?;
        }
        // Метка могла остаться у удалённого сообщения.
        if item.count > 0 || item.mentions > 0 || item.reactions > 0 {
            out.push(item);
        }
    }
    Ok(out)
}

/// У беседы `c` есть метка упоминания от правки прочитанного или реакции на моё.
const MARKED_SQL: &str = "(c.id IN (SELECT conversation_id FROM im_mention_unread \
                                     WHERE user_id = ?1) \
     OR c.id IN (SELECT conversation_id FROM im_reaction_unread WHERE owner_user_id = ?1))";

/// Есть ли среди непрочитанных ответ (кому угодно) или упоминание меня. Шире, чем
/// `unread_mention_count_on`: число считает он, здесь только отсев заявок без них.
const MAY_ADDRESS_ME_SQL: &str = "COALESCE(MAX(m.reply_to_id IS NOT NULL OR EXISTS ( \
     SELECT 1 FROM im_mentions x WHERE x.message_id = m.id AND x.user_id IN (?1, 0))), 0)";

/// Другой итог по условию [`UNREAD_MESSAGES_SQL`]: второго списка условий нет.
fn unread_messages_sql(select: &str) -> String {
    const COUNTED: &str = "COUNT(DISTINCT COALESCE(m.legacy_chat_id, -m.id))";
    debug_assert!(UNREAD_MESSAGES_SQL.contains(COUNTED));
    UNREAD_MESSAGES_SQL.replacen(COUNTED, select, 1)
}

/// Последняя запись всего журнала: события не новее её клиент считает старыми.
pub fn journal_max_id_on(conn: &Connection) -> Result<i64, AppError> {
    conn.query_row("SELECT COALESCE(MAX(id), 0) FROM audit_log", [], |r| {
        r.get(0)
    })
    .map_err(map_rusqlite)
}

/// [`unread_summary_on`] только по заявкам `ids`: строкам ленты незачем считать все.
pub(super) fn unread_of_on(
    conn: &Connection,
    user_id: i64,
    staff: bool,
    ids_json: &str,
) -> Result<Vec<(i64, i64)>, AppError> {
    let sql = unread_sql(staff, " AND r.id IN (SELECT value FROM json_each(?2))");
    query_counts(conn, &sql, params![user_id, ids_json])
}

/// Единственный запрос непрочитанного по заявкам; `only` сужает набор заявок `r`.
fn unread_sql(staff: bool, only: &str) -> String {
    format!(
        "SELECT id, cnt FROM ( \
           SELECT r.id AS id, \
             {UNREAD_MESSAGES_SQL} \
           + (SELECT COUNT(*) FROM audit_log a \
               WHERE a.entity_id = r.id AND {events} \
                 AND a.user_id IS NOT ?1 \
                 AND a.id > COALESCE(rs.last_audit_id, {BASELINE_SQL})) AS cnt \
             FROM requests r \
             LEFT JOIN im_conversations c ON c.request_id = r.id \
             LEFT JOIN im_reader_state rs ON rs.conversation_id = c.id AND rs.user_id = ?1 \
            WHERE r.deleted_at_utc IS NULL AND r.request_type <> 'ad_register'{visibility}{only} \
         ) WHERE cnt > 0 ORDER BY id",
        events = event_filter(),
        visibility = visibility_sql(staff),
    )
}

/// Непрочитанные сообщения одной беседы для её сводки: то же условие, что в
/// [`unread_summary_on`], без событий - у них свой курсор. Доступ проверяет вызывающий.
pub fn request_unread_count_on(
    conn: &Connection,
    conversation_id: i64,
    user_id: i64,
) -> Result<i64, AppError> {
    let count: Option<i64> = conn
        .query_row(
            &format!(
                "SELECT {UNREAD_MESSAGES_SQL} FROM im_conversations c \
                 LEFT JOIN im_reader_state rs ON rs.conversation_id = c.id AND rs.user_id = ?1 \
                 WHERE c.id = ?2"
            ),
            params![user_id, conversation_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_rusqlite)?;
    Ok(count.unwrap_or(0))
}

/// Счётчики старой модели (`chat_*`): перенос сверяет с ними новые (D-32). От прежнего
/// запроса отличается только [`MESSAGE_FILE_FILTER`] и [`PURGED_FILE_FILTER`] - они нужны обеим
/// сторонам сверки.
/// Больше ни для чего не нужна.
pub fn legacy_unread_summary_on(
    conn: &Connection,
    user_id: i64,
    staff: bool,
) -> Result<Vec<(i64, i64)>, AppError> {
    let sql = format!(
        "SELECT id, cnt FROM ( \
           SELECT r.id AS id, \
             (SELECT COUNT(*) FROM chat_messages m \
               WHERE m.request_id = r.id \
                 AND m.author_user_id IS NOT ?1 \
                 AND m.id > COALESCE(cr.last_message_id, 0)) \
           + (SELECT COUNT(*) FROM audit_log a \
               WHERE a.entity_type = 'request' AND a.entity_id = r.id \
                 AND a.action NOT IN ('list', 'get') \
                 AND a.user_id IS NOT ?1 \
                 AND a.id > COALESCE(cr.last_audit_id, {BASELINE_SQL}) \
                 AND {PURGED_FILE_FILTER} \
                 AND {MESSAGE_MARKER_FILTER} AND {MESSAGE_FILE_FILTER}) AS cnt \
             FROM requests r \
             LEFT JOIN chat_reads cr ON cr.request_id = r.id AND cr.user_id = ?1 \
            WHERE r.deleted_at_utc IS NULL AND r.request_type <> 'ad_register'{visibility} \
         ) WHERE cnt > 0 ORDER BY id",
        visibility = visibility_sql(staff),
    );
    query_counts(conn, &sql, params![user_id])
}

// ------------------------------------------------------------------------- поиск

/// Совпадение поиска по сообщениям заявок (D-16).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestSearchHit {
    pub message_id: i64,
    pub request_id: i64,
    pub request_type: String,
    pub seq: i64,
    pub author_name: Option<String>,
    pub created_at_utc: i64,
    pub body_text: String,
}

/// Поиск по сообщениям доступных заявок, сначала новые: от 3 знаков - по индексу, 2 знака -
/// просмотром последних [`SEARCH_SHORT_SCAN_MAX`] сообщений, как в поиске по беседам. `true` -
/// просмотр упёрся в этот предел. `staff` определяет вызывающий по роли из БД.
pub fn search_on(
    conn: &Connection,
    user_id: i64,
    staff: bool,
    query: &str,
    before_id: Option<i64>,
    limit: i64,
) -> Result<(Vec<RequestSearchHit>, bool), AppError> {
    const COLS: &str = "m.id AS id, r.id AS request_id, r.request_type AS request_type, \
                        m.seq AS seq, u.full_name AS author_name, \
                        m.created_at_utc AS created_at_utc, m.body_text AS body_text";
    let q = query.trim();
    let chars = q.chars().count();
    if chars < SEARCH_MIN_CHARS || limit <= 0 {
        return Ok((Vec::new(), false));
    }
    let visible = format!(
        "JOIN im_conversations c ON c.id = m.conversation_id AND c.kind = 'request' \
         JOIN requests r ON r.id = c.request_id \
         LEFT JOIN users u ON u.id = m.author_user_id \
         WHERE m.kind = 'text' AND m.deleted_at_utc IS NULL AND m.purged_at_utc IS NULL \
         AND r.deleted_at_utc IS NULL AND r.request_type <> 'ad_register'{} \
         AND (?2 IS NULL OR m.id < ?2)",
        visibility_sql(staff)
    );
    if chars >= 3 {
        let sql = format!(
            "SELECT {COLS} FROM im_messages_fts f JOIN im_messages m ON m.id = f.rowid \
             {visible} AND im_messages_fts MATCH ?3 ORDER BY m.id DESC LIMIT ?4"
        );
        let hits = query_hits(
            conn,
            &sql,
            params![user_id, before_id, fts_phrase(q), limit],
        )?;
        return Ok((hits, false));
    }
    let scanned: i64 = conn
        .query_row(
            &format!(
                "SELECT COUNT(*) FROM (SELECT 1 FROM im_messages m {visible} \
                 ORDER BY m.id DESC LIMIT ?3)"
            ),
            params![user_id, before_id, SEARCH_SHORT_SCAN_MAX],
            |r| r.get(0),
        )
        .map_err(map_rusqlite)?;
    let like = format!("%{}%", escape_like(&fold_name(&norm_fts(q))));
    let sql = format!(
        "SELECT * FROM (SELECT {COLS} FROM im_messages m {visible} \
                        ORDER BY m.id DESC LIMIT ?3) s \
         WHERE tr_fold(s.body_text) LIKE ?4 ESCAPE '\\' ORDER BY s.id DESC LIMIT ?5"
    );
    let hits = query_hits(
        conn,
        &sql,
        params![user_id, before_id, SEARCH_SHORT_SCAN_MAX, like, limit],
    )?;
    Ok((hits, scanned >= SEARCH_SHORT_SCAN_MAX))
}

fn query_hits(
    conn: &Connection,
    sql: &str,
    params: &[&dyn rusqlite::ToSql],
) -> Result<Vec<RequestSearchHit>, AppError> {
    let mut stmt = conn.prepare(sql).map_err(map_rusqlite)?;
    let rows = stmt
        .query_map(params, |r| {
            Ok(RequestSearchHit {
                message_id: r.get("id")?,
                request_id: r.get("request_id")?,
                request_type: r.get("request_type")?,
                seq: r.get("seq")?,
                author_name: r.get("author_name")?,
                created_at_utc: r.get("created_at_utc")?,
                body_text: r.get("body_text")?,
            })
        })
        .map_err(map_rusqlite)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite)?;
    Ok(rows)
}

/// Видимость заявки `r` пользователю `?1`: персоналу без ограничений.
pub(super) fn visibility_sql(staff: bool) -> String {
    if staff {
        String::new()
    } else {
        format!(" AND {}", request_visibility_clause("?1"))
    }
}

fn query_counts(
    conn: &Connection,
    sql: &str,
    params: &[&dyn rusqlite::ToSql],
) -> Result<Vec<(i64, i64)>, AppError> {
    let mut stmt = conn.prepare(sql).map_err(map_rusqlite)?;
    let rows = stmt
        .query_map(params, |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(map_rusqlite)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite)?;
    Ok(rows)
}
