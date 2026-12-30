//! Лента заявок по активности для Link (Phase 57, D-06..D-09) и поиск заявок по данным
//! (D-10, D-13).
//!
//! Правила те же, что у чата заявки: видимые события, доступ и непрочитанное берутся из
//! [`super::request_chat`]. Звать в одной читающей транзакции: страница и поля её строк
//! читаются разными запросами. `staff` определяет вызывающий по роли из БД.

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension};
use trackly_core::domain::chat::can_post_status;
use trackly_core::domain::im::{fold_name, preview_text};
use trackly_core::domain::requests::RequestRow;
use trackly_core::error::AppError;
use trackly_core::ports::requests::RequestRepository;

use super::im_ops::{
    attachments_of_messages_on, draft_on, reaction_unread_count_on, ImDraftRow,
    MessageAttachmentRow,
};
use super::im_sqlite::escape_like;
use super::request_chat::{
    event_filter, last_event_on, migrated_flag_on, muted_request_ids_on, number_digits,
    unread_of_on, visibility_sql, LastEvent,
};
use super::{SqliteImRepository, SqliteRequestRepository};
use crate::error_conversions::map_rusqlite;

/// Какие заявки показать (D-08).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedGroup {
    Active,
    Closed,
    All,
}

impl FeedGroup {
    fn sql(self) -> &'static str {
        match self {
            Self::Active => " AND r.status IN ('open', 'in_progress', 'in_repair')",
            Self::Closed => " AND r.status IN ('completed', 'rejected', 'cancelled')",
            Self::All => "",
        }
    }
}

/// Последняя строка полученной страницы; следующая начинается сразу за ней.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FeedCursor {
    pub activity_at_utc: i64,
    pub id: i64,
}

/// Последнее сообщение заявки.
#[derive(Debug, Clone)]
pub struct FeedMessage {
    pub id: i64,
    pub author_user_id: Option<i64>,
    pub author_name: Option<String>,
    pub at_utc: i64,
    /// Текст предпросмотра; у удалённого пуст.
    pub text: String,
    /// Сообщение удалено: текст и файлы не читаются.
    pub deleted: bool,
    /// Живые файлы сообщения.
    pub files: Vec<MessageAttachmentRow>,
}

/// Последнее, что произошло в заявке (D-06).
#[derive(Debug, Clone)]
pub enum FeedLast {
    Message(FeedMessage),
    /// Автор, его имя и время - в самой записи аудита.
    Event(LastEvent),
}

/// Строка ленты.
#[derive(Debug, Clone)]
pub struct FeedRow {
    pub request: RequestRow,
    pub activity_at_utc: i64,
    pub last: Option<FeedLast>,
    /// Непрочитанные сообщения и события, как в `unread_summary_on`.
    pub unread: i64,
    pub mentions: i64,
    pub reactions: i64,
    pub muted: bool,
    /// У закрытой заявки черновика нет: писать в неё нельзя.
    pub draft: Option<ImDraftRow>,
    /// Пользователь - автор или участник заявки.
    pub involved: bool,
}

/// Последнее сообщение беседы `c`. Удалённое берётся: удаление не должно опускать строку.
/// Стёртое навсегда - нет: его не показывает и лента чата.
const LAST_MESSAGE_SQL: &str = "FROM im_messages m \
     WHERE m.conversation_id = c.id AND m.kind = 'text' AND m.purged_at_utc IS NULL \
     ORDER BY m.seq DESC LIMIT 1";

/// Страница ленты по убыванию `(активность, id)` и признак, что дальше есть ещё.
///
/// Заявка, поднявшаяся между запросами, на следующих страницах не повторится, остальные не
/// сдвинутся: граница - ключ, а не номер строки.
pub fn feed_page_on(
    conn: &Connection,
    user_id: i64,
    staff: bool,
    group: FeedGroup,
    cursor: Option<FeedCursor>,
    limit: i64,
) -> Result<(Vec<FeedRow>, bool), AppError> {
    if limit <= 0 {
        return Ok((Vec::new(), false));
    }
    let migrated = migrated_flag_on(conn)?;
    let sql = format!(
        "{} WHERE ?2 IS NULL OR (activity, id) < (?2, ?3) \
         ORDER BY activity DESC, id DESC LIMIT ?4",
        activity_sql(staff, false, migrated, group.sql())
    );
    let mut keys = query_keys(
        conn,
        &sql,
        params![
            user_id,
            cursor.map(|c| c.activity_at_utc),
            cursor.map(|c| c.id),
            limit.saturating_add(1)
        ],
    )?;
    let has_more = keys.len() as i64 > limit;
    keys.truncate(limit as usize);
    Ok((rows_on(conn, user_id, staff, migrated, keys)?, has_more))
}

/// Строки названных заявок в порядке ленты; недоступные молча пропускаются.
pub fn feed_rows_by_ids_on(
    conn: &Connection,
    user_id: i64,
    staff: bool,
    ids: &[i64],
) -> Result<Vec<FeedRow>, AppError> {
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    let migrated = migrated_flag_on(conn)?;
    let sql = format!(
        "{} ORDER BY activity DESC, id DESC",
        activity_sql(
            staff,
            false,
            migrated,
            " AND r.id IN (SELECT value FROM json_each(?2))"
        )
    );
    let keys = query_keys(conn, &sql, params![user_id, ids_json(ids)])?;
    rows_on(conn, user_id, staff, migrated, keys)
}

/// Поле, в котором нашлось совпадение (D-10).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchField {
    Number,
    /// Устройство или принтер.
    Subject,
    Description,
    Inventory,
    Author,
    Category,
    /// Комментарий специалиста.
    Resolution,
}

/// Поля поиска; при нескольких совпадениях называется первое по порядку.
const SEARCH_FIELDS: [(SearchField, &str); 7] = [
    (SearchField::Number, "CAST(r.id AS TEXT)"),
    (SearchField::Subject, "d.name"),
    (SearchField::Description, "r.description"),
    (SearchField::Inventory, "d.inventory_number"),
    (SearchField::Author, "u.full_name"),
    (SearchField::Category, "rc.name"),
    (SearchField::Resolution, "r.resolution_notes"),
];

const SEARCH_FROM: &str = "FROM requests r \
     LEFT JOIN users u ON u.id = r.requested_by_user_id \
     LEFT JOIN devices d ON d.id = r.printer_device_id \
     LEFT JOIN request_categories rc ON rc.id = r.category_id";

/// Кто и что ищет.
#[derive(Debug, Clone, Copy)]
pub struct RequestSearch<'a> {
    pub user_id: i64,
    pub staff: bool,
    /// Искать и среди `ad_register`; решает вызывающий по роли из БД.
    pub include_ad: bool,
    pub query: &'a str,
    pub cursor: Option<FeedCursor>,
    pub limit: i64,
}

/// Найденная заявка.
#[derive(Debug, Clone)]
pub struct SearchHit {
    pub row: FeedRow,
    pub field: SearchField,
    /// Полный текст поля.
    pub text: String,
}

#[derive(Debug, Clone, Default)]
pub struct SearchPage {
    pub hits: Vec<SearchHit>,
    pub next: Option<FeedCursor>,
    /// Что искалось: у запроса-номера только цифры.
    pub needle: String,
}

/// Заявки, в данных которых есть подстрока запроса. Заявка с точно таким номером стоит
/// первой на первой странице и на следующих не повторяется; остальные идут как в ленте.
pub fn search_requests_on(conn: &Connection, s: RequestSearch<'_>) -> Result<SearchPage, AppError> {
    let number = number_digits(s.query);
    let needle = number.clone().unwrap_or_else(|| s.query.trim().to_string());
    if needle.is_empty() || s.limit <= 0 {
        return Ok(SearchPage::default());
    }
    let migrated = migrated_flag_on(conn)?;
    let select = |filter: &str| activity_sql(s.staff, s.include_ad, migrated, filter);

    let mut keys = match (&number, s.cursor) {
        (Some(n), None) => query_keys(
            conn,
            &select(" AND CAST(r.id AS TEXT) = ?2"),
            params![s.user_id, n],
        )?,
        _ => Vec::new(),
    };
    let take = s.limit as usize - keys.len();

    let like = format!("%{}%", escape_like(&fold_name(&needle)));
    let any = SEARCH_FIELDS
        .map(|(_, sql)| matches_sql(sql, "?2"))
        .join(" OR ");
    let sql = format!(
        "{} WHERE ?4 IS NULL OR (activity, id) < (?4, ?5) \
         ORDER BY activity DESC, id DESC LIMIT ?6",
        select(&format!(
            " AND (?3 IS NULL OR CAST(r.id AS TEXT) <> ?3) \
              AND r.id IN (SELECT r.id {SEARCH_FROM} WHERE {any})"
        ))
    );
    let mut rest = query_keys(
        conn,
        &sql,
        params![
            s.user_id,
            like,
            number,
            s.cursor.map(|c| c.activity_at_utc),
            s.cursor.map(|c| c.id),
            take as i64 + 1
        ],
    )?;
    let next = (rest.len() > take).then(|| match take {
        // Страницу занял точный номер: он вне порядка активности, поэтому граница ставится
        // перед первой непоказанной заявкой.
        0 => FeedCursor {
            id: rest[0].id + 1,
            ..rest[0]
        },
        n => rest[n - 1],
    });
    rest.truncate(take);
    keys.append(&mut rest);

    let mut found = found_in_on(conn, &keys, &like)?;
    let hits = rows_on(conn, s.user_id, s.staff, migrated, keys)?
        .into_iter()
        .filter_map(|row| {
            let (field, text) = found.remove(&row.request.id)?;
            Some(SearchHit { row, field, text })
        })
        .collect();
    Ok(SearchPage { hits, next, needle })
}

fn matches_sql(field: &str, like: &str) -> String {
    format!("tr_fold({field}) LIKE {like} ESCAPE '\\'")
}

/// Первое поле с совпадением и его текст.
fn found_in_on(
    conn: &Connection,
    keys: &[FeedCursor],
    like: &str,
) -> Result<HashMap<i64, (SearchField, String)>, AppError> {
    let (mut index, mut text) = (String::new(), String::new());
    for (i, (_, sql)) in SEARCH_FIELDS.iter().enumerate() {
        let hit = matches_sql(sql, "?2");
        index += &format!(" WHEN {hit} THEN {i}");
        text += &format!(" WHEN {hit} THEN {sql}");
    }
    let mut stmt = conn
        .prepare(&format!(
            "SELECT CASE{index} END, CASE{text} END {SEARCH_FROM} WHERE r.id = ?1"
        ))
        .map_err(map_rusqlite)?;
    let mut out = HashMap::with_capacity(keys.len());
    for key in keys {
        let (i, text): (u8, String) = stmt
            .query_row(params![key.id, like], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(map_rusqlite)?;
        out.insert(key.id, (SEARCH_FIELDS[usize::from(i)].0, text));
    }
    Ok(out)
}

/// `SELECT id, activity` по доступным пользователю `?1` заявкам; `filter` сужает `r`.
/// До переноса переписки сообщений нет (D-26 фазы 56), остаются создание и события.
/// `ad_register` попадает в выборку только с `include_ad`.
fn activity_sql(staff: bool, include_ad: bool, migrated: bool, filter: &str) -> String {
    let types = if include_ad {
        ""
    } else {
        " AND r.request_type <> 'ad_register'"
    };
    let message_at = if migrated {
        format!("COALESCE((SELECT m.created_at_utc {LAST_MESSAGE_SQL}), 0)")
    } else {
        "0".to_string()
    };
    format!(
        "SELECT id, activity FROM ( \
           SELECT r.id AS id, MAX(r.created_at_utc, {message_at}, \
             COALESCE((SELECT a.created_at_utc FROM audit_log a \
                        WHERE a.entity_id = r.id AND {events} \
                        ORDER BY a.created_at_utc DESC, a.id DESC LIMIT 1), 0)) AS activity \
             FROM requests r \
             LEFT JOIN im_conversations c ON c.request_id = r.id \
            WHERE r.deleted_at_utc IS NULL{types}{visibility}{filter})",
        events = event_filter(),
        visibility = visibility_sql(staff),
    )
}

fn query_keys(
    conn: &Connection,
    sql: &str,
    params: &[&dyn rusqlite::ToSql],
) -> Result<Vec<FeedCursor>, AppError> {
    let mut stmt = conn.prepare(sql).map_err(map_rusqlite)?;
    let rows = stmt
        .query_map(params, |r| {
            Ok(FeedCursor {
                id: r.get(0)?,
                activity_at_utc: r.get(1)?,
            })
        })
        .map_err(map_rusqlite)?;
    rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
}

fn ids_json(ids: &[i64]) -> String {
    serde_json::Value::from(ids.to_vec()).to_string()
}

/// Личное состояние и последнее сообщение беседы заявки.
struct ChatPart {
    conversation_id: i64,
    last_read_seq: i64,
    message: Option<FeedMessage>,
}

/// Дочитывает поля строк. `keys` уже прошли проверку доступа.
fn rows_on(
    conn: &Connection,
    user_id: i64,
    staff: bool,
    migrated: bool,
    keys: Vec<FeedCursor>,
) -> Result<Vec<FeedRow>, AppError> {
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<i64> = keys.iter().map(|k| k.id).collect();
    let ids = ids_json(&ids);
    let involved = involved_on(conn, user_id, &ids)?;
    let (mut chats, unread, muted) = if migrated {
        (
            chats_on(conn, user_id, &keys)?,
            unread_of_on(conn, user_id, staff, &ids)?
                .into_iter()
                .collect(),
            muted_request_ids_on(conn, user_id, staff)?
                .into_iter()
                .collect(),
        )
    } else {
        (HashMap::new(), HashMap::new(), HashSet::new())
    };

    let mut out = Vec::with_capacity(keys.len());
    for key in keys {
        let request = SqliteRequestRepository.get(conn, key.id)?;
        let chat = chats.remove(&key.id);
        let (mut mentions, mut reactions, mut draft) = (0, 0, None);
        if let Some(chat) = &chat {
            let conv = chat.conversation_id;
            mentions = SqliteImRepository.unread_mention_count_on(
                conn,
                conv,
                user_id,
                chat.last_read_seq,
                0,
            )?;
            reactions = reaction_unread_count_on(conn, user_id, conv, 0)?;
            if can_post_status(&request.status) {
                draft = draft_on(conn, user_id, conv)?;
            }
        }
        out.push(FeedRow {
            activity_at_utc: key.activity_at_utc,
            last: later(chat.and_then(|c| c.message), last_event_on(conn, key.id)?),
            unread: unread.get(&key.id).copied().unwrap_or(0),
            mentions,
            reactions,
            muted: muted.contains(&key.id),
            draft,
            involved: involved.contains(&key.id),
            request,
        });
    }
    Ok(out)
}

/// Что позже; при равном времени - сообщение.
fn later(message: Option<FeedMessage>, event: Option<LastEvent>) -> Option<FeedLast> {
    let event_at = event.as_ref().map(|e| match e {
        LastEvent::Request(e) => e.created_at_utc,
        LastEvent::File(f) => f.created_at_utc,
    });
    match message {
        Some(m) if event_at.is_none_or(|at| m.at_utc >= at) => Some(FeedLast::Message(m)),
        _ => event.map(FeedLast::Event),
    }
}

/// Из заявок `ids` те, где пользователь - автор или участник.
fn involved_on(conn: &Connection, user_id: i64, ids: &str) -> Result<HashSet<i64>, AppError> {
    // Видимость Сотрудника и есть «автор или участник».
    let sql = format!(
        "SELECT r.id FROM requests r WHERE r.id IN (SELECT value FROM json_each(?2)){}",
        visibility_sql(false)
    );
    let mut stmt = conn.prepare(&sql).map_err(map_rusqlite)?;
    let rows = stmt
        .query_map(params![user_id, ids], |r| r.get(0))
        .map_err(map_rusqlite)?;
    rows.collect::<Result<_, _>>().map_err(map_rusqlite)
}

fn chats_on(
    conn: &Connection,
    user_id: i64,
    keys: &[FeedCursor],
) -> Result<HashMap<i64, ChatPart>, AppError> {
    let mut state = conn
        .prepare(
            "SELECT c.id, COALESCE(rs.last_read_seq, 0) FROM im_conversations c \
               LEFT JOIN im_reader_state rs ON rs.conversation_id = c.id AND rs.user_id = ?1 \
              WHERE c.request_id = ?2",
        )
        .map_err(map_rusqlite)?;
    // Текст удалённого не выбирается вовсе.
    let mut last = conn
        .prepare(&format!(
            "SELECT m.id, m.author_user_id, u.full_name, m.created_at_utc, \
                    m.deleted_at_utc IS NOT NULL, \
                    CASE WHEN m.deleted_at_utc IS NULL THEN m.body_json ELSE '' END, \
                    CASE WHEN m.deleted_at_utc IS NULL THEN m.body_text ELSE '' END \
               FROM im_messages m LEFT JOIN users u ON u.id = m.author_user_id \
              WHERE m.id = (SELECT (SELECT m.id {LAST_MESSAGE_SQL}) \
                              FROM im_conversations c WHERE c.id = ?1)"
        ))
        .map_err(map_rusqlite)?;
    let mut out = HashMap::with_capacity(keys.len());
    for key in keys {
        let Some((conversation_id, last_read_seq)) = state
            .query_row([user_id, key.id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()
            .map_err(map_rusqlite)?
        else {
            continue;
        };
        let message = last
            .query_row([conversation_id], |r| {
                Ok(FeedMessage {
                    id: r.get(0)?,
                    author_user_id: r.get(1)?,
                    author_name: r.get(2)?,
                    at_utc: r.get(3)?,
                    deleted: r.get(4)?,
                    text: preview_text(&r.get::<_, String>(5)?, &r.get::<_, String>(6)?),
                    files: Vec::new(),
                })
            })
            .optional()
            .map_err(map_rusqlite)?;
        out.insert(
            key.id,
            ChatPart {
                conversation_id,
                last_read_seq,
                message,
            },
        );
    }
    let live: Vec<i64> = out
        .values()
        .filter_map(|c| c.message.as_ref())
        .filter(|m| !m.deleted)
        .map(|m| m.id)
        .collect();
    let mut files: HashMap<i64, Vec<MessageAttachmentRow>> = HashMap::new();
    for f in attachments_of_messages_on(conn, &live)? {
        files.entry(f.message_id).or_default().push(f);
    }
    for m in out.values_mut().filter_map(|c| c.message.as_mut()) {
        m.files = files.remove(&m.id).unwrap_or_default();
    }
    Ok(out)
}
