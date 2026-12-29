//! Проверка переноса переписки заявок «до и после» (Phase 56, RCH-03, D-26, D-32).
//!
//! Снимок берётся до первой записи, сверка идёт в той же транзакции перед
//! признаком переноса: любое расхождение - ошибка, и вызывающий откатывает всё.
//! Запросы свои, не из кода переноса, кроме нормализации текста и разбора документа.
//! В ошибке код `INV-N`, число расхождений и до пяти id: ни текстов, ни имён.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Display;

use rusqlite::{Connection, Row};
use trackly_core::domain::im::EMPTY_DOC_JSON;
use trackly_core::domain::im_doc::{validate_doc, MAX_MEDIA};
use trackly_core::error::AppError;

use super::request_chat::{legacy_unread_summary_on, unread_summary_on};
use super::request_chat_backfill::normalize_legacy_text;
use crate::error_conversions::map_rusqlite;

/// Сколько id попадает в ошибку.
const MAX_IDS: usize = 5;

/// Сообщения `m`, у которых есть заявка с чатом: остальные не переносятся.
const LEGACY_FROM: &str = "FROM chat_messages m JOIN requests r ON r.id = m.request_id \
    AND r.request_type <> 'ad_register'";

/// Перенесённые сообщения `m` вместе с беседой `c`.
const NEW_FROM: &str = "FROM im_messages m JOIN im_conversations c ON c.id = m.conversation_id \
    WHERE m.legacy_chat_id IS NOT NULL";

type Unread = BTreeMap<(i64, i64), i64>;

/// Счётчики одного человека: `(соединение, пользователь, персонал)`.
type UnreadQuery = fn(&Connection, i64, bool) -> Result<Vec<(i64, i64)>, AppError>;

/// Файл сообщения: `(старое сообщение, время мягкого удаления)`.
type FileState = (i64, Option<i64>);

/// Состояние базы до переноса.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// Файлы сообщений по id.
    files: BTreeMap<i64, FileState>,
    /// `(пользователь, заявка)` -> непрочитанные сообщения и события.
    unread: Unread,
    /// `(пользователь, заявка)` заглушений.
    mutes: BTreeSet<(i64, i64)>,
    /// Старые таблицы: `(имя, число строк, наибольший id)`.
    old_tables: Vec<(String, i64, i64)>,
}

/// Снимок до первой записи переноса.
pub fn snapshot_before(conn: &Connection) -> Result<Snapshot, AppError> {
    Ok(Snapshot {
        files: map_on(
            conn,
            &format!(
                "SELECT a.id, a.message_id, a.deleted_at_utc {LEGACY_FROM} \
                 JOIN attachments a ON a.message_id = m.id AND a.parent_kind = 'request'"
            ),
            |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))),
        )?,
        unread: unread_on(conn, legacy_unread_summary_on)?,
        mutes: rows_on(
            conn,
            "SELECT m.user_id, m.request_id FROM chat_mutes m JOIN requests r \
             ON r.id = m.request_id AND r.request_type <> 'ad_register'",
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?
        .into_iter()
        .collect(),
        old_tables: old_tables_on(conn)?,
    })
}

/// Сверяет базу после переноса со снимком. Первое же нарушение - ошибка.
pub fn verify_after(conn: &Connection, before: &Snapshot) -> Result<(), AppError> {
    check_counts(conn, before)?;
    let docs = check_contents(conn)?;
    check_order(conn)?;
    check_files(conn, before, &docs)?;
    let unread = unread_on(conn, unread_summary_on)?;
    ensure(
        "INV-5",
        "непрочитанное, пользователь:заявка",
        &pairs(diff(&before.unread, &unread)),
    )?;
    check_mutes(conn, before)?;
    check_conversations(conn)?;
    check_old_tables(conn, before)
}

// ------------------------------------------------------------------ инварианты

/// INV-1: столько же сообщений у каждой заявки и ровно нужное число частей.
fn check_counts(conn: &Connection, before: &Snapshot) -> Result<(), AppError> {
    let pair = |r: &Row<'_>| Ok((r.get(0)?, r.get(1)?));
    let old: BTreeMap<i64, i64> = map_on(
        conn,
        &format!("SELECT m.request_id, COUNT(*) {LEGACY_FROM} GROUP BY m.request_id"),
        pair,
    )?;
    let new: BTreeMap<i64, i64> = map_on(
        conn,
        &format!(
            "SELECT c.request_id, COUNT(DISTINCT m.legacy_chat_id) {NEW_FROM} GROUP BY c.request_id"
        ),
        pair,
    )?;
    ensure("INV-1", "число сообщений, заявки", &diff(&old, &new))?;

    let mut files_of: BTreeMap<i64, usize> = BTreeMap::new();
    for (message, _) in before.files.values() {
        *files_of.entry(*message).or_default() += 1;
    }
    let expected: BTreeMap<i64, usize> =
        rows_on(conn, &format!("SELECT m.id {LEGACY_FROM}"), |r| r.get(0))?
            .into_iter()
            .map(|id: i64| {
                let files = files_of.get(&id).copied().unwrap_or(0);
                (id, files.div_ceil(MAX_MEDIA).max(1))
            })
            .collect();
    let parts: BTreeMap<i64, usize> = map_on(
        conn,
        &format!("SELECT m.legacy_chat_id, COUNT(*) {NEW_FROM} GROUP BY m.legacy_chat_id"),
        |r| Ok((r.get(0)?, r.get::<_, u32>(1)? as usize)),
    )?;
    ensure("INV-1", "число частей, сообщения", &diff(&expected, &parts))
}

/// INV-2: заявка, автор, время, заявка-источник и текст каждой части. Возвращает
/// файлы, названные в документах: `(файл, старое сообщение, новое сообщение)`.
fn check_contents(conn: &Connection) -> Result<Vec<(i64, i64, i64)>, AppError> {
    let sql = "SELECT m.legacy_chat_id, m.id, m.body_json, m.body_text, o.body, \
            m.kind = 'text' AND c.request_id IS o.request_id AND m.author_user_id IS u.id \
            AND m.created_at_utc IS o.created_at_utc \
            AND m.moved_from_request_id IS o.moved_from_request_id \
          FROM im_messages m JOIN im_conversations c ON c.id = m.conversation_id \
          LEFT JOIN chat_messages o ON o.id = m.legacy_chat_id \
          LEFT JOIN users u ON u.id = o.author_user_id \
         WHERE m.legacy_chat_id IS NOT NULL ORDER BY m.legacy_chat_id, m.seq";
    let mut st = conn.prepare(sql).map_err(map_rusqlite)?;
    let mut rows = st.query([]).map_err(map_rusqlite)?;
    let mut docs = Vec::new();
    let mut wrong = BTreeSet::new();
    let mut previous = None;
    while let Some(r) = rows.next().map_err(map_rusqlite)? {
        let (legacy, id, json, text, old_body, same) = content_row(r).map_err(map_rusqlite)?;
        // Текст стоит только в первой части.
        let expected = match old_body {
            Some(body) if previous != Some(legacy) => normalize_legacy_text(&body),
            _ => String::new(),
        };
        previous = Some(legacy);
        // Документ разбирается заново: в ленте видно его, а не body_text.
        let doc_text = if json == EMPTY_DOC_JSON {
            Some(String::new())
        } else {
            validate_doc(&json).ok().map(|d| {
                docs.extend(d.attachment_ids.iter().map(|&file| (file, legacy, id)));
                d.plain_text
            })
        };
        // После текста проекция документа добавляет переводы строк перед файлами.
        if !same || text.trim() != expected || doc_text.as_deref() != Some(text.as_str()) {
            wrong.insert(legacy);
        }
    }
    ensure(
        "INV-2",
        "автор, время, источник или текст, сообщения",
        &wrong.into_iter().collect::<Vec<_>>(),
    )?;
    Ok(docs)
}

type ContentRow = (i64, i64, String, String, Option<String>, bool);

fn content_row(r: &Row<'_>) -> rusqlite::Result<ContentRow> {
    Ok((
        r.get(0)?,
        r.get(1)?,
        r.get(2)?,
        r.get(3)?,
        r.get(4)?,
        r.get(5)?,
    ))
}

/// INV-3: порядок ленты прежний, части одного сообщения стоят подряд.
fn check_order(conn: &Connection) -> Result<(), AppError> {
    let pair = |r: &Row<'_>| Ok((r.get(0)?, r.get(1)?));
    let old: Vec<(i64, i64)> = rows_on(
        conn,
        &format!(
            "SELECT m.request_id, m.id {LEGACY_FROM} ORDER BY m.request_id, m.created_at_utc, m.id"
        ),
        pair,
    )?;
    let mut new: Vec<(i64, i64)> = rows_on(
        conn,
        &format!("SELECT c.request_id, m.legacy_chat_id {NEW_FROM} ORDER BY c.request_id, m.seq"),
        pair,
    )?;
    new.dedup();
    let mut wrong: Vec<i64> = old
        .iter()
        .zip(&new)
        .filter(|(o, n)| o != n)
        .map(|(o, _)| o.1)
        .collect();
    // Лишние строки - части, разорванные чужим сообщением.
    wrong.extend(new.iter().skip(old.len()).map(|n| n.1));
    ensure("INV-3", "порядок, сообщения", &wrong)
}

/// INV-4: каждый файл, живой и удалённый, назван ровно в одном документе своего
/// сообщения и подчинён именно этой части.
fn check_files(
    conn: &Connection,
    before: &Snapshot,
    docs: &[(i64, i64, i64)],
) -> Result<(), AppError> {
    let table: BTreeMap<i64, (FileState, i64)> = map_on(
        conn,
        "SELECT id, message_id, deleted_at_utc, parent_id FROM attachments \
          WHERE parent_kind = 'im_message' AND message_id IS NOT NULL",
        |r| Ok((r.get(0)?, ((r.get(1)?, r.get(2)?), r.get(3)?))),
    )?;
    let mut expected = BTreeMap::new();
    let mut wrong = BTreeSet::new();
    for &(file, legacy, part) in docs {
        let state = before.files.get(&file).copied();
        let known = state.filter(|s| s.0 == legacy);
        if known.map(|s| expected.insert(file, (s, part))) != Some(None) {
            wrong.insert(file);
        }
    }
    wrong.extend(before.files.keys().filter(|f| !expected.contains_key(f)));
    wrong.extend(diff(&expected, &table));
    ensure(
        "INV-4",
        "вложения, файлы",
        &wrong.into_iter().collect::<Vec<_>>(),
    )
}

/// INV-6: заглушили те же люди те же заявки.
fn check_mutes(conn: &Connection, before: &Snapshot) -> Result<(), AppError> {
    let after: BTreeSet<(i64, i64)> = rows_on(
        conn,
        "SELECT s.user_id, c.request_id FROM im_reader_state s JOIN im_conversations c \
         ON c.id = s.conversation_id WHERE c.kind = 'request' AND s.muted <> 0",
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?
    .into_iter()
    .collect();
    let wrong = before.mutes.symmetric_difference(&after).copied().collect();
    ensure("INV-6", "заглушения, пользователь:заявка", &pairs(wrong))
}

/// INV-7: поиск знает каждое перенесённое сообщение, `last_seq` верен, беседа есть
/// ровно у тех заявок, у которых бывает чат.
fn check_conversations(conn: &Connection) -> Result<(), AppError> {
    let ids = |sql: &str| rows_on(conn, sql, |r| r.get::<_, i64>(0));
    ensure(
        "INV-7",
        "нет в поиске, сообщения",
        &ids(
            "SELECT m.legacy_chat_id FROM im_messages m WHERE m.legacy_chat_id IS NOT NULL \
             AND NOT EXISTS (SELECT 1 FROM im_messages_fts f WHERE f.rowid = m.id) ORDER BY 1",
        )?,
    )?;
    ensure(
        "INV-7",
        "последний номер, заявки",
        &ids(
            "SELECT c.request_id FROM im_conversations c WHERE c.kind = 'request' \
             AND c.last_seq <> (SELECT COALESCE(MAX(m.seq), 0) FROM im_messages m \
                                 WHERE m.conversation_id = c.id) ORDER BY 1",
        )?,
    )?;
    ensure(
        "INV-7",
        "число бесед, заявки",
        &ids(
            "SELECT r.id FROM requests r WHERE (r.request_type <> 'ad_register') <> \
             (SELECT COUNT(*) FROM im_conversations c \
               WHERE c.kind = 'request' AND c.request_id = r.id) ORDER BY 1",
        )?,
    )
}

/// INV-8: старые таблицы не тронуты.
fn check_old_tables(conn: &Connection, before: &Snapshot) -> Result<(), AppError> {
    let after = old_tables_on(conn)?;
    let changed: Vec<&str> = before
        .old_tables
        .iter()
        .zip(&after)
        .filter(|(b, a)| b != a)
        .map(|(b, _)| b.0.as_str())
        .collect();
    ensure("INV-8", "изменились старые таблицы", &changed)
}

// --------------------------------------------------------------------- подсчёт

fn old_tables_on(conn: &Connection) -> Result<Vec<(String, i64, i64)>, AppError> {
    // У chat_messages rowid и есть id; у двух других таблиц своего id нет.
    ["chat_messages", "chat_reads", "chat_mutes"]
        .into_iter()
        .map(|table| {
            conn.query_row(
                &format!("SELECT COUNT(*), COALESCE(MAX(rowid), 0) FROM {table}"),
                [],
                |r| Ok((table.to_string(), r.get(0)?, r.get(1)?)),
            )
            .map_err(map_rusqlite)
        })
        .collect()
}

/// Непрочитанное каждого активного пользователя, в том числе без единой отметки.
fn unread_on(conn: &Connection, summary: UnreadQuery) -> Result<Unread, AppError> {
    let users: Vec<(i64, bool)> = rows_on(
        conn,
        "SELECT id, role IN ('admin', 'manager') FROM users \
          WHERE is_active = 1 AND deleted_at_utc IS NULL",
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let mut out = Unread::new();
    for (user, staff) in users {
        for (request, count) in summary(conn, user, staff)? {
            out.insert((user, request), count);
        }
    }
    Ok(out)
}

fn rows_on<T>(
    conn: &Connection,
    sql: &str,
    read: impl FnMut(&Row<'_>) -> rusqlite::Result<T>,
) -> Result<Vec<T>, AppError> {
    let mut st = conn.prepare(sql).map_err(map_rusqlite)?;
    let rows = st.query_map([], read).map_err(map_rusqlite)?;
    rows.collect::<Result<_, _>>().map_err(map_rusqlite)
}

fn map_on<K: Ord, V>(
    conn: &Connection,
    sql: &str,
    read: impl FnMut(&Row<'_>) -> rusqlite::Result<(K, V)>,
) -> Result<BTreeMap<K, V>, AppError> {
    Ok(rows_on(conn, sql, read)?.into_iter().collect())
}

/// Ключи, значения которых различаются или есть только с одной стороны.
fn diff<K: Ord + Copy, V: PartialEq>(a: &BTreeMap<K, V>, b: &BTreeMap<K, V>) -> Vec<K> {
    let keys: BTreeSet<K> = a.keys().chain(b.keys()).copied().collect();
    keys.into_iter().filter(|k| a.get(k) != b.get(k)).collect()
}

fn pairs(keys: Vec<(i64, i64)>) -> Vec<String> {
    keys.into_iter().map(|(a, b)| format!("{a}:{b}")).collect()
}

fn ensure<T: Display>(code: &str, what: &str, wrong: &[T]) -> Result<(), AppError> {
    if wrong.is_empty() {
        return Ok(());
    }
    let ids: Vec<String> = wrong.iter().take(MAX_IDS).map(T::to_string).collect();
    Err(AppError::Internal {
        source_chain: format!(
            "перенос чата заявок: {code}: расхождений {} ({what}: {})",
            wrong.len(),
            ids.join(", ")
        ),
    })
}
