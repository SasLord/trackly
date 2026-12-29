//! Объединение двух заявок: беседа источника вливается в беседу цели (Phase 56, D-29).
//!
//! Всё идёт в транзакции вызывающего. Ничего не публикуется: сигналы шлёт сервис по
//! возвращённым [`ImEffect`] после коммита. `im_moderation_log` не меняется, черновики
//! источника стирает закрытие заявки (`set_request_status_in_tx`) в той же транзакции.
//!
//! Все сообщения обеих бесед получают новые номера выше прежних в обеих: порядок
//! ленты - по времени, а старые ревизии остаются ниже нового `rev` своего сообщения.

use std::collections::{BTreeSet, HashMap, HashSet};

use rusqlite::{params, Connection, Transaction};
use trackly_core::domain::attachments::ParentKind;
use trackly_core::error::AppError;

use super::attachments_sqlite::SqliteAttachmentRepository;
use super::im_ops::{effect_at_on, keep_referenced_files_on, ImEffect};
use super::request_chat::{conversation_id_on, split_read};
use crate::error_conversions::map_rusqlite;

/// Итог слияния для сигналов.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedConversations {
    pub source: ImEffect,
    pub target: ImEffect,
    /// Сколько файлов сообщений переехало вместе с ними.
    pub moved_files: usize,
    /// Те из них, что видны во «Вложениях»: о них пишется «История» цели.
    pub listed_files: Vec<MovedFile>,
}

/// Файл сообщения, перешедший в целевую заявку той же строкой.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MovedFile {
    pub attachment_id: i64,
    pub name: String,
    pub message_id: i64,
}

struct Message {
    id: i64,
    /// Беседа и номер до слияния.
    conv: i64,
    seq: i64,
    author: Option<i64>,
    client_msg_id: Option<String>,
}

/// Личное состояние в беседе до слияния.
#[derive(Clone, Copy, Default)]
struct ReaderState {
    cursor: i64,
    read_at: Option<i64>,
    muted: bool,
}

/// Продвижение курсора: до какого `seq` и когда (`None` - время неизвестно).
type Advance = (i64, Option<i64>);

/// Прочтения обеих бесед до слияния; ключ - (беседа, пользователь).
struct Reads {
    states: HashMap<(i64, i64), ReaderState>,
    /// По возрастанию `seq`.
    advances: HashMap<(i64, i64), Vec<Advance>>,
    /// (сообщение, пользователь) -> время поимённого прочтения.
    named: HashMap<(i64, i64), Option<i64>>,
}

impl Reads {
    fn cursor(&self, conv: i64, user: i64) -> i64 {
        self.states.get(&(conv, user)).map_or(0, |s| s.cursor)
    }

    fn is_read(&self, m: &Message, user: i64) -> bool {
        m.seq <= self.cursor(m.conv, user) || self.named.contains_key(&(m.id, user))
    }

    /// Время самого раннего продвижения, дошедшего до сообщения: правило `read_times_on`.
    fn time_by_cursor(&self, m: &Message, user: i64) -> Option<i64> {
        let rows = self.advances.get(&(m.conv, user))?;
        let at = rows.partition_point(|(up_to, _)| *up_to < m.seq);
        rows.get(at).and_then(|(_, time)| *time)
    }

    fn users(&self) -> BTreeSet<i64> {
        self.states
            .keys()
            .chain(self.named.keys())
            .map(|(_, user)| *user)
            .collect()
    }
}

/// Переносит переписку заявки `source_request` в беседу `target_request`. Звать только
/// после переноса `chat_*` -> `im_*` (`migrated_flag_on`), до закрытия источника.
pub fn merge_request_conversations_on(
    tx: &Transaction<'_>,
    source_request: i64,
    target_request: i64,
) -> Result<MergedConversations, AppError> {
    let source = conversation_of(tx, source_request)?;
    let target = conversation_of(tx, target_request)?;
    if source == target {
        return Err(failed(target_request, "заявка сливается сама с собой"));
    }
    let messages = messages_on(tx, source, target)?;
    let reads = reads_on(tx, source, target)?;
    let moved_files: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM attachments a JOIN im_messages m ON m.id = a.parent_id \
              WHERE a.parent_kind = 'im_message' AND m.conversation_id = ?1",
            [source],
            |r| r.get(0),
        )
        .map_err(map_rusqlite)?;
    let listed_files = listed_files_on(tx, source_request)?;
    let source_last = last_seq_on(tx, source)?;
    let base = source_last.max(last_seq_on(tx, target)?);
    let last = base + messages.len() as i64;

    let taken: HashSet<(i64, &str)> = messages
        .iter()
        .filter(|m| m.conv == target)
        .filter_map(|m| Some((m.author?, m.client_msg_id.as_deref()?)))
        .collect();
    let mut renumber = tx
        .prepare(
            "UPDATE im_messages SET conversation_id = ?2, seq = ?3, rev = ?3, \
             moved_from_request_id = COALESCE(?4, moved_from_request_id), \
             client_msg_id = CASE WHEN ?5 THEN NULL ELSE client_msg_id END WHERE id = ?1",
        )
        .map_err(map_rusqlite)?;
    for (seq, m) in (base + 1..).zip(&messages) {
        let moved = m.conv == source;
        let repeated = moved
            && matches!((m.author, m.client_msg_id.as_deref()),
                (Some(a), Some(c)) if taken.contains(&(a, c)));
        renumber
            .execute(params![
                m.id,
                target,
                seq,
                moved.then_some(source_request),
                repeated
            ])
            .map_err(map_rusqlite)?;
    }
    move_copies_on(tx, source, target)?;
    write_reads_on(tx, source, target, base, &messages, &reads)?;
    move_pin_on(tx, source, target)?;
    // Номер источника тоже растёт: открытая у кого-то лента должна заметить изменение.
    for (conv, seq) in [(source, source_last + 1), (target, last)] {
        tx.execute(
            "UPDATE im_conversations SET last_seq = ?2 WHERE id = ?1",
            params![conv, seq],
        )
        .map_err(map_rusqlite)?;
    }
    Ok(MergedConversations {
        source: effect_at_on(tx, source, source_last + 1)?,
        target: effect_at_on(tx, target, last)?,
        moved_files: moved_files as usize,
        listed_files,
    })
}

/// Живые файлы сообщений заявки, без убранных правкой; читать до переноса сообщений.
fn listed_files_on(tx: &Transaction<'_>, request_id: i64) -> Result<Vec<MovedFile>, AppError> {
    let rows = SqliteAttachmentRepository.list_request_files_on(tx, request_id, false)?;
    Ok(keep_referenced_files_on(tx, rows)?
        .into_iter()
        .filter(|a| a.parent_kind == ParentKind::ImMessage.as_str())
        .map(|a| MovedFile {
            attachment_id: a.id,
            name: a.original_name,
            message_id: a.parent_id,
        })
        .collect())
}

/// Объединение до переноса (D-33): сообщения заявки `from_request` в `chat_messages` уходят
/// заявке `to_request` со своими id и временем, `moved_from_request_id` хранит источник.
/// Кроме неё, в `chat_*` пишет только стирание навсегда: `legacy_chat_write_gate`.
pub fn legacy_move_messages_on(
    conn: &Connection,
    from_request: i64,
    to_request: i64,
) -> Result<usize, AppError> {
    conn.execute(
        "UPDATE chat_messages SET request_id = ?2, moved_from_request_id = ?1 \
         WHERE request_id = ?1",
        params![from_request, to_request],
    )
    .map_err(map_rusqlite)
}

fn failed(request_id: i64, code: &str) -> AppError {
    AppError::Internal {
        source_chain: format!("объединение чатов заявок: заявка {request_id}: {code}"),
    }
}

fn conversation_of(tx: &Transaction<'_>, request_id: i64) -> Result<i64, AppError> {
    conversation_id_on(tx, request_id)?.ok_or_else(|| failed(request_id, "нет беседы"))
}

fn last_seq_on(tx: &Transaction<'_>, conv: i64) -> Result<i64, AppError> {
    tx.query_row(
        "SELECT last_seq FROM im_conversations WHERE id = ?1",
        [conv],
        |r| r.get(0),
    )
    .map_err(map_rusqlite)
}

/// Сообщения обеих бесед в порядке новой ленты; при равном времени первыми идут свои.
fn messages_on(tx: &Transaction<'_>, source: i64, target: i64) -> Result<Vec<Message>, AppError> {
    let mut st = tx
        .prepare(
            "SELECT id, conversation_id, seq, author_user_id, client_msg_id FROM im_messages \
              WHERE conversation_id IN (?1, ?2) \
              ORDER BY created_at_utc, conversation_id = ?1, seq",
        )
        .map_err(map_rusqlite)?;
    let rows = st
        .query_map([source, target], |r| {
            Ok(Message {
                id: r.get(0)?,
                conv: r.get(1)?,
                seq: r.get(2)?,
                author: r.get(3)?,
                client_msg_id: r.get(4)?,
            })
        })
        .map_err(map_rusqlite)?;
    rows.collect::<Result<_, _>>().map_err(map_rusqlite)
}

/// Повторённые у соседних таблиц беседа и номер; остальное держится по `message_id`.
fn move_copies_on(tx: &Transaction<'_>, source: i64, target: i64) -> Result<(), AppError> {
    for table in ["im_mentions", "im_reaction_unread"] {
        tx.execute(
            &format!(
                "UPDATE {table} SET conversation_id = m.conversation_id, seq = m.seq \
                   FROM im_messages m \
                  WHERE m.id = {table}.message_id AND m.conversation_id = ?1"
            ),
            [target],
        )
        .map_err(map_rusqlite)?;
    }
    for table in ["im_mention_unread", "im_mention_absent"] {
        tx.execute(
            &format!("UPDATE {table} SET conversation_id = ?2 WHERE conversation_id = ?1"),
            [source, target],
        )
        .map_err(map_rusqlite)?;
    }
    Ok(())
}

/// Снимок прочтений; снимать до перенумерации.
fn reads_on(tx: &Transaction<'_>, source: i64, target: i64) -> Result<Reads, AppError> {
    let mut reads = Reads {
        states: HashMap::new(),
        advances: HashMap::new(),
        named: HashMap::new(),
    };
    let mut st = tx
        .prepare(
            "SELECT conversation_id, user_id, last_read_seq, last_read_at_utc, muted \
               FROM im_reader_state WHERE conversation_id IN (?1, ?2)",
        )
        .map_err(map_rusqlite)?;
    let mut rows = st.query([source, target]).map_err(map_rusqlite)?;
    while let Some(r) = rows.next().map_err(map_rusqlite)? {
        let read = || -> rusqlite::Result<_> {
            Ok((
                (r.get(0)?, r.get(1)?),
                ReaderState {
                    cursor: r.get(2)?,
                    read_at: r.get(3)?,
                    muted: r.get(4)?,
                },
            ))
        };
        let (key, state) = read().map_err(map_rusqlite)?;
        reads.states.insert(key, state);
    }
    let mut st = tx
        .prepare(
            "SELECT conversation_id, user_id, up_to_seq, \
                    CASE WHEN synthetic = 1 THEN NULL ELSE at_utc END \
               FROM im_read_advances WHERE conversation_id IN (?1, ?2) \
              ORDER BY up_to_seq, rowid",
        )
        .map_err(map_rusqlite)?;
    let rows = st
        .query_map([source, target], |r| {
            Ok(((r.get(0)?, r.get(1)?), (r.get(2)?, r.get(3)?)))
        })
        .map_err(map_rusqlite)?;
    for row in rows {
        let (key, advance) = row.map_err(map_rusqlite)?;
        reads.advances.entry(key).or_default().push(advance);
    }
    let mut st = tx
        .prepare(
            "SELECT mr.message_id, mr.user_id, mr.at_utc FROM im_message_reads mr \
               JOIN im_messages m ON m.id = mr.message_id \
              WHERE m.conversation_id IN (?1, ?2)",
        )
        .map_err(map_rusqlite)?;
    let rows = st
        .query_map([source, target], |r| {
            Ok(((r.get(0)?, r.get(1)?), r.get(2)?))
        })
        .map_err(map_rusqlite)?;
    for row in rows {
        let (key, at) = row.map_err(map_rusqlite)?;
        reads.named.insert(key, at);
    }
    Ok(reads)
}

/// Записывает прочтения в новой нумерации: у каждого то же множество прочитанного и то же
/// время каждого сообщения. Курсор событий цели не трогается: события источника остаются
/// у источника. Выбор «без уведомлений» в цели важнее, из источника он берётся тому, у кого
/// в цели строки нет.
fn write_reads_on(
    tx: &Transaction<'_>,
    source: i64,
    target: i64,
    base: i64,
    messages: &[Message],
    reads: &Reads,
) -> Result<(), AppError> {
    tx.execute(
        "DELETE FROM im_read_advances WHERE conversation_id IN (?1, ?2)",
        [source, target],
    )
    .map_err(map_rusqlite)?;
    for user in reads.users() {
        let rows: Vec<(i64, i64, bool, bool)> = (base + 1..)
            .zip(messages)
            .map(|(seq, m)| (seq, m.id, m.author != Some(user), reads.is_read(m, user)))
            .collect();
        let (cursor, above) = split_read(&rows);

        let inherited = reads
            .states
            .get(&(source, user))
            .copied()
            .unwrap_or_default();
        tx.execute(
            "INSERT INTO im_reader_state \
               (conversation_id, user_id, last_read_seq, last_read_at_utc, muted) \
             VALUES (?1, ?2, ?3, ?4, ?5) \
             ON CONFLICT (conversation_id, user_id) DO UPDATE SET \
               last_read_seq = excluded.last_read_seq",
            params![target, user, cursor, inherited.read_at, inherited.muted],
        )
        .map_err(map_rusqlite)?;

        for (up_to, at) in advances_of(cursor, base, messages, reads, user) {
            tx.execute(
                "INSERT INTO im_read_advances \
                   (conversation_id, user_id, up_to_seq, at_utc, synthetic) \
                 VALUES (?1, ?2, ?3, ?4, 0)",
                params![target, user, up_to, at],
            )
            .map_err(map_rusqlite)?;
        }

        let above: HashSet<i64> = above.into_iter().collect();
        for m in messages.iter().filter(|m| above.contains(&m.id)) {
            // Прежняя поимённая строка со своим временем остаётся.
            tx.execute(
                "INSERT OR IGNORE INTO im_message_reads (message_id, user_id, at_utc) \
                 VALUES (?1, ?2, ?3)",
                params![m.id, user, reads.time_by_cursor(m, user)],
            )
            .map_err(map_rusqlite)?;
        }
    }
    Ok(())
}

/// Продвижения до курсора: по одному на каждый отрезок сообщений с общим временем.
/// Поимённо прочитанные и свои сообщения времени продвижения не используют.
fn advances_of(
    cursor: i64,
    base: i64,
    messages: &[Message],
    reads: &Reads,
    user: i64,
) -> Vec<Advance> {
    let mut out: Vec<Advance> = Vec::new();
    for (seq, m) in (base + 1..=cursor).zip(messages) {
        if m.author == Some(user) || reads.named.contains_key(&(m.id, user)) {
            continue;
        }
        let at = reads.time_by_cursor(m, user);
        match out.last_mut() {
            Some(run) if run.1 == at => run.0 = seq,
            _ => out.push((seq, at)),
        }
    }
    match out.last_mut() {
        Some(run) => run.0 = cursor,
        None if cursor > 0 => out.push((cursor, None)),
        None => {}
    }
    out
}

/// Закреп цели остаётся; если его нет, переходит закреп источника.
fn move_pin_on(tx: &Transaction<'_>, source: i64, target: i64) -> Result<(), AppError> {
    tx.execute(
        "UPDATE im_conversations SET pinned_message_id = s.pinned_message_id, \
                pinned_by_user_id = s.pinned_by_user_id, pinned_at_utc = s.pinned_at_utc \
           FROM im_conversations s \
          WHERE im_conversations.id = ?2 AND im_conversations.pinned_message_id IS NULL \
            AND s.id = ?1",
        [source, target],
    )
    .map_err(map_rusqlite)?;
    tx.execute(
        "UPDATE im_conversations SET pinned_message_id = NULL, pinned_by_user_id = NULL, \
         pinned_at_utc = NULL WHERE id = ?1",
        [source],
    )
    .map_err(map_rusqlite)?;
    Ok(())
}
