//! Чат заявки на модели `im_*`: правила прочтения, события, непрочитанное (Phase 56).
//!
//! Одно место для переноса, объединения заявок и сервиса. Функции берут
//! `&Connection` (`Transaction` разыменовывается). `audit_log` только читается:
//! события в сообщения не копируются (D-06).

use rusqlite::{params, Connection, OptionalExtension};
use trackly_core::error::AppError;

use super::im_access::access_on;
use super::repairs_sqlite::request_visibility_clause;
use super::SqliteRepairRepository;
use crate::error_conversions::map_rusqlite;

/// Признак выполненного переноса `chat_*` -> `im_*`; пишется в его транзакции.
const MIGRATED_KEY: &str = "request_chat_im_migrated";

/// События аудита до появления чата заявок непрочитанными не считаются.
const BASELINE_SQL: &str = "COALESCE((SELECT CAST(value AS INTEGER) FROM app_settings \
    WHERE key = 'chat_unread_baseline_audit_id'), 0)";

/// Событие с `message_id` - файл сообщения: оно видно в самом сообщении.
const MESSAGE_MARKER_FILTER: &str = "COALESCE(a.payload_json, '') NOT LIKE '%\"message_id\"%'";

/// Запись аудита видна в чате заявки (и рядовые события, и вложения).
fn event_filter() -> String {
    format!(
        "a.entity_type = 'request' AND a.action NOT IN ('list', 'get') AND {MESSAGE_MARKER_FILTER}"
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

pub fn set_migrated_flag_on(conn: &Connection, now: i64) -> Result<(), AppError> {
    SqliteRepairRepository.upsert_setting(conn, MIGRATED_KEY, "1", now)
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
    pub action: String,
    pub created_at_utc: i64,
    pub payload_json: Option<String>,
}

/// События заявки без вложений, по возрастанию времени.
pub fn list_events_on(
    conn: &Connection,
    request_id: i64,
) -> Result<Vec<RequestEventRow>, AppError> {
    let sql = format!(
        "SELECT a.id, a.action, a.user_id, u.full_name, a.payload_json, a.created_at_utc \
           FROM audit_log a \
           LEFT JOIN users u ON u.id = a.user_id \
          WHERE a.entity_id = ?1 AND {} \
            AND a.action NOT LIKE 'custom:attachment_%' \
          ORDER BY a.created_at_utc ASC, a.id ASC",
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
    let sql = format!(
        "SELECT a.id, a.user_id, a.action, a.created_at_utc, a.payload_json \
           FROM audit_log a \
          WHERE a.entity_id = ?1 AND {} \
            AND a.action LIKE 'custom:attachment_%' \
          ORDER BY a.created_at_utc ASC, a.id ASC",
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
            })
        })
        .map_err(map_rusqlite)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite)?;
    Ok(rows)
}

// --------------------------------------------------------------- непрочитанное

/// Непрочитанное по заявкам: `(request_id, сообщения + события)`, только больше нуля.
/// Своё не считается; не-персоналу видны лишь свои заявки (T-56-02-02).
pub fn unread_summary_on(
    conn: &Connection,
    user_id: i64,
    staff: bool,
) -> Result<Vec<(i64, i64)>, AppError> {
    let sql = format!(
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
            WHERE r.deleted_at_utc IS NULL AND r.request_type <> 'ad_register'{visibility} \
         ) WHERE cnt > 0 ORDER BY id",
        events = event_filter(),
        visibility = visibility_sql(staff),
    );
    query_counts(conn, &sql, user_id)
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

/// Счётчики старой модели (`chat_*`), дословная копия прежнего запроса: перенос
/// сверяет с ними новые (D-32). Больше ни для чего не нужна.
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
                 AND {MESSAGE_MARKER_FILTER}) AS cnt \
             FROM requests r \
             LEFT JOIN chat_reads cr ON cr.request_id = r.id AND cr.user_id = ?1 \
            WHERE r.deleted_at_utc IS NULL AND r.request_type <> 'ad_register'{visibility} \
         ) WHERE cnt > 0 ORDER BY id",
        visibility = visibility_sql(staff),
    );
    query_counts(conn, &sql, user_id)
}

fn visibility_sql(staff: bool) -> String {
    if staff {
        String::new()
    } else {
        format!(" AND {}", request_visibility_clause("?1"))
    }
}

fn query_counts(conn: &Connection, sql: &str, user_id: i64) -> Result<Vec<(i64, i64)>, AppError> {
    let mut stmt = conn.prepare(sql).map_err(map_rusqlite)?;
    let rows = stmt
        .query_map(params![user_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(map_rusqlite)?
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_rusqlite)?;
    Ok(rows)
}
