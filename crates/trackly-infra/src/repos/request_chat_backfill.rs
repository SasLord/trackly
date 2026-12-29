//! Разовый перенос переписки заявок `chat_*` -> `im_*` (Phase 56, RCH-03).
//!
//! Всё идёт в транзакции вызывающего: ошибка откатывает перенос целиком (D-26).
//! `chat_*` и `audit_log` не меняются. Ничего не публикуется, `im_mentions` и
//! `im_mention_unread` не пишутся. В ошибках только id и коды: ни текстов, ни имён.
//!
//! Номера старых и новых сообщений и вложений пересекаются, поэтому соответствие
//! берётся только из `legacy_chat_id` и id, полученного при вставке.

use std::collections::HashSet;

use rusqlite::{params, OptionalExtension, Transaction};
use serde_json::{json, Value};
use trackly_core::domain::attachments::PHOTO_MIMES;
use trackly_core::domain::im::{body_doc_json, EMPTY_DOC_JSON};
use trackly_core::domain::im_doc::{strip_spoofing, validate_doc, MAX_MEDIA};
use trackly_core::error::AppError;

use super::im_sqlite::ImMessageNew;
use super::request_chat::{migrated_flag_on, set_migrated_flag_on, split_read};
use super::request_chat_verify::{snapshot_before, verify_after};
use super::SqliteImRepository;
use crate::error_conversions::map_rusqlite;

/// Итог переноса.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackfillReport {
    /// Перенос выполнен раньше, база не менялась.
    AlreadyDone,
    Done(BackfillStats),
}

/// Счётчики для журнала.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BackfillStats {
    /// Заведено бесед.
    pub conversations: usize,
    /// Перенесено старых сообщений.
    pub messages: usize,
    /// Вставлено строк `im_messages`: больше `messages`, если файлов было больше 10.
    pub parts: usize,
    /// Переподчинено вложений, включая мягко удалённые.
    pub attachments: usize,
    /// Удалено строк черновиков `message_draft`.
    pub drafts_deleted: usize,
    /// Автора нет в `users`: сообщение перенесено без автора.
    pub missing_authors: usize,
    /// Повторный `client_msg_id` автора в заявке заменён на NULL.
    pub dropped_client_ids: usize,
    /// Сообщения с несуществующей заявкой: остались в `chat_messages`.
    pub orphan_messages: usize,
    /// Сообщения заявок `ad_register`, где чата нет: остались в `chat_messages`.
    pub ad_register_messages: usize,
    /// Перенесено отметок прочтения (человек и заявка).
    pub reads: usize,
    /// Перенесено заглушений.
    pub mutes: usize,
}

struct LegacyMessage {
    id: i64,
    author: Option<i64>,
    body: String,
    created_at_utc: i64,
    moved_from: Option<i64>,
    client_msg_id: Option<String>,
}

struct LegacyFile {
    id: i64,
    photo: bool,
}

/// Одно новое сообщение: часть старого.
struct Part<'a> {
    body_json: String,
    body_text: String,
    files: &'a [LegacyFile],
}

/// Переносит всю переписку заявок и сверяет итог со снимком «до». Фиксирует или откатывает вызывающий.
pub fn run_on(tx: &Transaction<'_>, now: i64) -> Result<BackfillReport, AppError> {
    if migrated_flag_on(tx)? {
        return Ok(BackfillReport::AlreadyDone);
    }
    let before = snapshot_before(tx)?;
    let stats = transfer_unverified_on(tx)?;
    verify_after(tx, &before)?;
    set_migrated_flag_on(tx, now)?;
    Ok(BackfillReport::Done(stats))
}

/// Перенос без сверки и без признака. Открыта только тестам: они портят результат
/// и проверяют, что сверка это видит. Боевой путь один - [`run_on`].
#[doc(hidden)]
pub fn transfer_unverified_on(tx: &Transaction<'_>) -> Result<BackfillStats, AppError> {
    let mut stats = BackfillStats::default();
    transfer_messages_on(tx, &mut stats)?;
    stats.reads = transfer_reads_on(tx)?;
    stats.mutes = transfer_mutes_on(tx)?;
    Ok(stats)
}

/// Текст старого сообщения в том виде, в каком его принимает новая модель: переводы
/// строк - LF, без невидимых и управляющих знаков (кроме `\t` и `\n`) и без пробелов
/// по краям. Обрезка последняя: удалённый знак мог закрывать собой крайний пробел.
pub fn normalize_legacy_text(raw: &str) -> String {
    let unified = raw.replace("\r\n", "\n").replace('\r', "\n");
    strip_spoofing(&unified)
        .chars()
        .filter(|c| !c.is_control() || matches!(c, '\t' | '\n'))
        .collect::<String>()
        .trim()
        .to_string()
}

fn failed(message_id: i64, code: &str) -> AppError {
    AppError::Internal {
        source_chain: format!("перенос чата заявок: сообщение {message_id}: {code}"),
    }
}

// ------------------------------------------------- беседы, сообщения, файлы

fn transfer_messages_on(tx: &Transaction<'_>, stats: &mut BackfillStats) -> Result<(), AppError> {
    let users: HashSet<i64> = ids_on(tx, "SELECT id FROM users")?.into_iter().collect();
    let requests: Vec<(i64, i64, i64)> = tx
        .prepare(
            "SELECT id, requested_by_user_id, created_at_utc FROM requests \
             WHERE request_type <> 'ad_register' ORDER BY id",
        )
        .map_err(map_rusqlite)?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(map_rusqlite)?
        .collect::<Result<_, _>>()
        .map_err(map_rusqlite)?;
    for (request_id, author, created_at) in requests {
        let conv = conversation_on(tx, request_id, author, created_at, stats)?;
        transfer_request_on(tx, request_id, conv, &users, stats)?;
    }
    stats.drafts_deleted = tx
        .execute(
            "DELETE FROM attachments WHERE parent_kind = 'message_draft'",
            [],
        )
        .map_err(map_rusqlite)?;
    stats.orphan_messages = ids_on(
        tx,
        "SELECT id FROM chat_messages WHERE request_id NOT IN (SELECT id FROM requests)",
    )?
    .len();
    stats.ad_register_messages = ids_on(
        tx,
        "SELECT m.id FROM chat_messages m JOIN requests r ON r.id = m.request_id \
         WHERE r.request_type = 'ad_register'",
    )?
    .len();
    Ok(())
}

fn ids_on(tx: &Transaction<'_>, sql: &str) -> Result<Vec<i64>, AppError> {
    let mut st = tx.prepare(sql).map_err(map_rusqlite)?;
    let rows = st.query_map([], |r| r.get(0)).map_err(map_rusqlite)?;
    rows.collect::<Result<_, _>>().map_err(map_rusqlite)
}

/// Беседа заявки: готовая или новая со временем создания самой заявки.
fn conversation_on(
    tx: &Transaction<'_>,
    request_id: i64,
    author: i64,
    created_at: i64,
    stats: &mut BackfillStats,
) -> Result<i64, AppError> {
    let existing = tx
        .query_row(
            "SELECT id FROM im_conversations WHERE request_id = ?1",
            [request_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(map_rusqlite)?;
    if let Some(id) = existing {
        return Ok(id);
    }
    stats.conversations += 1;
    SqliteImRepository.create_request_conversation_on(tx, request_id, author, created_at)
}

fn transfer_request_on(
    tx: &Transaction<'_>,
    request_id: i64,
    conv: i64,
    users: &HashSet<i64>,
    stats: &mut BackfillStats,
) -> Result<(), AppError> {
    // Пары (автор, client_msg_id) этой беседы: в новой модели они уникальны.
    let mut client_ids: HashSet<(i64, String)> = HashSet::new();
    for m in legacy_messages_on(tx, request_id)? {
        let author = m.author.filter(|a| users.contains(a));
        if author.is_none() && m.author.is_some() {
            stats.missing_authors += 1;
        }
        let mut client_msg_id = m.client_msg_id.as_deref();
        if let (Some(a), Some(cid)) = (author, client_msg_id) {
            if !client_ids.insert((a, cid.to_string())) {
                client_msg_id = None;
                stats.dropped_client_ids += 1;
            }
        }
        let files = legacy_files_on(tx, m.id)?;
        for part in parts_of(&m, &files)? {
            let seq = SqliteImRepository.bump_last_seq_on(tx, conv)?;
            let id = SqliteImRepository.insert_message_on(
                tx,
                &ImMessageNew {
                    conversation_id: conv,
                    seq,
                    rev: seq,
                    kind: "text",
                    author_user_id: author,
                    // Ключ повтора отправки принадлежит первой части.
                    client_msg_id: client_msg_id.take(),
                    body_json: &part.body_json,
                    body_text: &part.body_text,
                    created_at_utc: m.created_at_utc,
                    fwd_author_user_id: None,
                    fwd_author_name: None,
                },
            )?;
            tag_legacy_message_on(tx, id, m.id, m.moved_from)?;
            for f in part.files {
                stats.attachments += reparent_file_on(tx, f.id, id)?;
            }
            stats.parts += 1;
        }
        stats.messages += 1;
    }
    Ok(())
}

/// Сообщения заявки в порядке старой ленты.
fn legacy_messages_on(
    tx: &Transaction<'_>,
    request_id: i64,
) -> Result<Vec<LegacyMessage>, AppError> {
    let mut st = tx
        .prepare_cached(
            "SELECT id, author_user_id, body, created_at_utc, moved_from_request_id, \
                    client_msg_id \
               FROM chat_messages WHERE request_id = ?1 ORDER BY created_at_utc, id",
        )
        .map_err(map_rusqlite)?;
    let rows = st
        .query_map([request_id], |r| {
            Ok(LegacyMessage {
                id: r.get(0)?,
                author: r.get(1)?,
                body: r.get(2)?,
                created_at_utc: r.get(3)?,
                moved_from: r.get(4)?,
                client_msg_id: r.get(5)?,
            })
        })
        .map_err(map_rusqlite)?;
    rows.collect::<Result<_, _>>().map_err(map_rusqlite)
}

/// Файлы старого сообщения, включая мягко удалённые. Заявка-родитель не сверяется:
/// удалённый файл при объединении остаётся у поглощённой заявки, а сообщение уходит.
fn legacy_files_on(tx: &Transaction<'_>, message_id: i64) -> Result<Vec<LegacyFile>, AppError> {
    let mut st = tx
        .prepare_cached(
            "SELECT id, mime FROM attachments \
             WHERE parent_kind = 'request' AND message_id = ?1 ORDER BY id",
        )
        .map_err(map_rusqlite)?;
    let rows = st
        .query_map([message_id], |r| {
            Ok(LegacyFile {
                id: r.get(0)?,
                photo: PHOTO_MIMES.contains(&r.get::<_, String>(1)?.as_str()),
            })
        })
        .map_err(map_rusqlite)?;
    rows.collect::<Result<_, _>>().map_err(map_rusqlite)
}

/// Документ вмещает `MAX_MEDIA` файлов, старое сообщение - сколько угодно: лишние
/// уходят в следующие части. Текст только в первой.
fn parts_of<'a>(m: &LegacyMessage, files: &'a [LegacyFile]) -> Result<Vec<Part<'a>>, AppError> {
    let text = normalize_legacy_text(&m.body);
    if text.is_empty() && files.is_empty() {
        // Файлы стёрты, текста не было. Валидатор пустой документ отвергает.
        return Ok(vec![Part {
            body_json: EMPTY_DOC_JSON.to_string(),
            body_text: String::new(),
            files: &[],
        }]);
    }
    if files.is_empty() {
        return Ok(vec![part_of(m.id, &text, &[])?]);
    }
    files
        .chunks(MAX_MEDIA)
        .enumerate()
        .map(|(n, chunk)| part_of(m.id, if n == 0 { &text } else { "" }, chunk))
        .collect()
}

fn part_of<'a>(message_id: i64, text: &str, files: &'a [LegacyFile]) -> Result<Part<'a>, AppError> {
    let base = if text.is_empty() {
        EMPTY_DOC_JSON.to_string()
    } else {
        body_doc_json(text)
    };
    let mut doc: Value =
        serde_json::from_str(&base).map_err(|_| failed(message_id, "шаблон документа"))?;
    doc.pointer_mut("/doc/content")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| failed(message_id, "шаблон документа"))?
        .extend(files.iter().map(|f| {
            json!({
                "type": if f.photo { "image" } else { "attachment" },
                "attrs": { "attachmentId": f.id },
            })
        }));
    let valid = validate_doc(&doc.to_string()).map_err(|e| failed(message_id, e.code))?;
    Ok(Part {
        body_json: valid.canonical_json,
        body_text: valid.plain_text,
        files,
    })
}

/// Пометка происхождения только что вставленного сообщения: тело и `rev` не меняются.
fn tag_legacy_message_on(
    tx: &Transaction<'_>,
    message_id: i64,
    legacy_chat_id: i64,
    moved_from_request_id: Option<i64>,
) -> Result<(), AppError> {
    tx.execute(
        "UPDATE im_messages SET legacy_chat_id = ?2, moved_from_request_id = ?3 WHERE id = ?1",
        params![message_id, legacy_chat_id, moved_from_request_id],
    )
    .map_err(map_rusqlite)?;
    Ok(())
}

/// Файл переходит от заявки к той части сообщения, в документе которой он указан.
fn reparent_file_on(
    tx: &Transaction<'_>,
    attachment_id: i64,
    message_id: i64,
) -> Result<usize, AppError> {
    tx.execute(
        "UPDATE attachments SET parent_kind = 'im_message', parent_id = ?2 WHERE id = ?1",
        params![attachment_id, message_id],
    )
    .map_err(map_rusqlite)
}

// ------------------------------------------------- прочтения и заглушения

/// Старая отметка «прочитаны чужие с id не больше L» -> курсор по `seq` и имена
/// прочитанного выше него. Время нигде не пишется: старая модель его не знала (D-27).
/// Без отметки строк нет: иначе человек выглядел бы прочитавшим.
/// Отметки заявок без беседы (`ad_register`, несуществующие) не нужны никому.
fn transfer_reads_on(tx: &Transaction<'_>) -> Result<usize, AppError> {
    let marks: Vec<(i64, i64, i64, i64)> = tx
        .prepare(
            "SELECT c.id, r.user_id, r.last_message_id, r.last_audit_id \
               FROM chat_reads r JOIN im_conversations c ON c.request_id = r.request_id \
              ORDER BY c.id, r.user_id",
        )
        .map_err(map_rusqlite)?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .map_err(map_rusqlite)?
        .collect::<Result<_, _>>()
        .map_err(map_rusqlite)?;
    for &(conv, user, last_message, last_audit) in &marks {
        let (cursor, above) = split_read(&read_rows_on(tx, conv, user, last_message)?);
        tx.execute(
            "INSERT INTO im_reader_state (conversation_id, user_id, last_read_seq, last_audit_id) \
             VALUES (?1, ?2, ?3, ?4) \
             ON CONFLICT (conversation_id, user_id) DO UPDATE SET \
               last_read_seq = excluded.last_read_seq, last_audit_id = excluded.last_audit_id",
            params![conv, user, cursor, last_audit],
        )
        .map_err(map_rusqlite)?;
        if cursor > 0 {
            tx.execute(
                "INSERT INTO im_read_advances \
                   (conversation_id, user_id, up_to_seq, at_utc, synthetic) \
                 VALUES (?1, ?2, ?3, NULL, 0)",
                params![conv, user, cursor],
            )
            .map_err(map_rusqlite)?;
        }
        for message_id in above {
            tx.execute(
                "INSERT INTO im_message_reads (message_id, user_id, at_utc) VALUES (?1, ?2, NULL)",
                params![message_id, user],
            )
            .map_err(map_rusqlite)?;
        }
    }
    Ok(marks.len())
}

/// Строки для [`split_read`]: `(seq, id, чужое, прочитано)`. Автор NULL - чужой.
fn read_rows_on(
    tx: &Transaction<'_>,
    conv: i64,
    user: i64,
    last_message: i64,
) -> Result<Vec<(i64, i64, bool, bool)>, AppError> {
    let mut st = tx
        .prepare_cached(
            "SELECT seq, id, author_user_id IS NOT ?2, legacy_chat_id <= ?3 \
               FROM im_messages WHERE conversation_id = ?1 AND legacy_chat_id IS NOT NULL \
              ORDER BY seq",
        )
        .map_err(map_rusqlite)?;
    let rows = st
        .query_map(params![conv, user, last_message], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
        })
        .map_err(map_rusqlite)?;
    rows.collect::<Result<_, _>>().map_err(map_rusqlite)
}

/// Заглушение не зависит от прочтения: строки состояния могло не быть (D-11).
fn transfer_mutes_on(tx: &Transaction<'_>) -> Result<usize, AppError> {
    tx.execute(
        "INSERT INTO im_reader_state (conversation_id, user_id, muted) \
         SELECT c.id, m.user_id, 1 \
           FROM chat_mutes m JOIN im_conversations c ON c.request_id = m.request_id \
          WHERE true \
         ON CONFLICT (conversation_id, user_id) DO UPDATE SET muted = 1",
        [],
    )
    .map_err(map_rusqlite)
}
