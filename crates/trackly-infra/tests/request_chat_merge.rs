//! Integration test: слияние бесед при объединении заявок (Phase 56 Plan 15, D-29).
//! Только вымышленные данные.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{params, Connection, OptionalExtension};
use tempfile::TempDir;

use trackly_infra::db::migrations;
use trackly_infra::db::pragmas::apply_writer_pragmas;
use trackly_infra::repos::im_ops::edit_message_on;
use trackly_infra::repos::request_chat::{
    advance_request_read_on, events_cursor_on, message_readers_on, request_unread_count_on,
};
use trackly_infra::repos::request_chat_merge::{
    merge_request_conversations_on, MergedConversations,
};
use trackly_infra::repos::SqliteImRepository;

const NOW: i64 = 1_700_000_000;

const ADMIN: i64 = 1;
/// Автор цели.
const PETROV: i64 = 2;
/// Автор источника, участник цели.
const SIDOROV: i64 = 3;
const MANAGER: i64 = 4;
const USERS: [i64; 4] = [ADMIN, PETROV, SIDOROV, MANAGER];

const SOURCE: i64 = 10;
const TARGET: i64 = 20;
/// Посторонняя заявка: слияние её не касается.
const OTHER: i64 = 30;
/// Номера бесед и заявок не совпадают; у цели номер беседы больше, чем у источника.
const CONV: i64 = 500;
const S: i64 = CONV + SOURCE;
const T: i64 = CONV + TARGET;
const O: i64 = CONV + OTHER;

fn fresh_db() -> (Connection, TempDir) {
    let dir = TempDir::new().expect("tempdir");
    let mut c = Connection::open(dir.path().join("merge.db")).expect("open");
    apply_writer_pragmas(&c).expect("pragmas");
    migrations::run(&mut c).expect("migrate");
    c.execute_batch(&format!(
        "INSERT INTO users (id, login, full_name, role, created_at_utc, updated_at_utc) VALUES
           ({ADMIN}, 'ivanov', 'Иванов И.И.', 'admin', {NOW}, {NOW}),
           ({PETROV}, 'petrov', 'Петров П.П.', 'employee', {NOW}, {NOW}),
           ({SIDOROV}, 'sidorov', 'Сидоров С.С.', 'employee', {NOW}, {NOW}),
           ({MANAGER}, 'smirnov', 'Смирнов С.С.', 'manager', {NOW}, {NOW});
         INSERT INTO requests (id, request_type, status, requested_by_user_id, description,
                               created_at_utc, updated_at_utc) VALUES
           ({SOURCE}, 'repair', 'in_progress', {SIDOROV}, 'шумит', {NOW}, {NOW}),
           ({TARGET}, 'repair', 'in_progress', {PETROV}, 'не включается', {NOW}, {NOW}),
           ({OTHER}, 'repair', 'in_progress', {PETROV}, 'другая', {NOW}, {NOW});
         INSERT INTO request_participants (request_id, user_id, joined_at_utc)
           VALUES ({TARGET}, {SIDOROV}, {NOW});
         INSERT INTO im_conversations (id, kind, request_id, created_by_user_id, created_at_utc)
           SELECT {CONV} + id, 'request', id, requested_by_user_id, {NOW} FROM requests;"
    ))
    .expect("seed");
    (c, dir)
}

/// Сообщение в конец беседы; время - смещение от [`NOW`].
fn msg(c: &Connection, conv: i64, author: Option<i64>, at: i64) -> i64 {
    let seq = SqliteImRepository.bump_last_seq_on(c, conv).unwrap();
    c.execute(
        "INSERT INTO im_messages (conversation_id, seq, rev, kind, author_user_id, body_json,
                                  body_text, created_at_utc)
         VALUES (?1, ?2, ?2, 'text', ?3, '{}', ?4, ?5)",
        params![conv, seq, author, format!("текст {conv}/{seq}"), NOW + at],
    )
    .unwrap();
    c.last_insert_rowid()
}

fn seq_of(c: &Connection, id: i64) -> i64 {
    int(c, &format!("SELECT seq FROM im_messages WHERE id = {id}"))
}

fn int(c: &Connection, sql: &str) -> i64 {
    c.query_row(sql, [], |r| r.get(0)).expect(sql)
}

fn ints(c: &Connection, sql: &str) -> Vec<i64> {
    let mut st = c.prepare(sql).expect(sql);
    let rows = st.query_map([], |r| r.get(0)).expect(sql);
    rows.collect::<Result<_, _>>().expect(sql)
}

fn exec(c: &Connection, sql: &str) {
    c.execute_batch(sql).expect(sql);
}

fn read_up_to(c: &Connection, conv: i64, user: i64, id: i64, at: i64) {
    let moved = advance_request_read_on(c, conv, user, seq_of(c, id), NOW + at).unwrap();
    assert!(moved, "курсор не сдвинулся");
}

fn merge(c: &mut Connection) -> MergedConversations {
    merge_pair(c, SOURCE, TARGET)
}

fn merge_pair(c: &mut Connection, source: i64, target: i64) -> MergedConversations {
    let tx = c.transaction().unwrap();
    let done = merge_request_conversations_on(&tx, source, target).expect("слияние");
    tx.commit().unwrap();
    let (s, t) = (CONV + source, CONV + target);
    assert_eq!(
        ints(
            c,
            &format!("SELECT id FROM im_messages WHERE conversation_id = {s}")
        ),
        Vec::<i64>::new(),
        "сообщения остались у источника"
    );
    let last = int(
        c,
        &format!("SELECT last_seq FROM im_conversations WHERE id = {t}"),
    );
    if let Some(max) = c
        .query_row(
            "SELECT MAX(seq) FROM im_messages WHERE conversation_id = ?1",
            [t],
            |r| r.get::<_, Option<i64>>(0),
        )
        .unwrap()
    {
        assert_eq!(last, max, "last_seq");
    }
    assert_eq!(done.target.rev, last);
    assert_eq!(
        int(c, "SELECT COUNT(*) FROM (SELECT 1 FROM im_messages GROUP BY conversation_id, seq HAVING COUNT(*) > 1)"),
        0,
        "дубли seq"
    );
    assert_eq!(
        int(
            c,
            &format!("SELECT COUNT(*) FROM im_messages WHERE conversation_id = {t} AND rev <> seq")
        ),
        0
    );
    assert_eq!(
        int(
            c,
            "SELECT COUNT(*) FROM im_message_revisions r JOIN im_messages m ON m.id = r.message_id
              WHERE r.rev >= m.rev"
        ),
        0,
        "ревизия не ниже rev сообщения"
    );
    done
}

/// Прочитанное чужое, перебором: пары (пользователь, сообщение).
fn read_set(c: &Connection) -> BTreeSet<(i64, i64)> {
    let mut out = BTreeSet::new();
    let messages: Vec<(i64, i64, i64, Option<i64>)> = c
        .prepare("SELECT id, conversation_id, seq, author_user_id FROM im_messages")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    for user in USERS {
        for &(id, conv, seq, author) in &messages {
            let cursor: Option<i64> = c
                .query_row(
                    "SELECT last_read_seq FROM im_reader_state
                      WHERE conversation_id = ?1 AND user_id = ?2",
                    [conv, user],
                    |r| r.get(0),
                )
                .optional()
                .unwrap();
            let named = int(
                c,
                &format!(
                    "SELECT COUNT(*) FROM im_message_reads WHERE message_id = {id} AND user_id = {user}"
                ),
            ) > 0;
            if author != Some(user) && (cursor.is_some_and(|x| x >= seq) || named) {
                out.insert((user, id));
            }
        }
    }
    out
}

/// Кто и когда прочитал каждое сообщение, глазами «Информации о сообщении».
fn readers(c: &Connection) -> BTreeMap<i64, Vec<(i64, Option<i64>)>> {
    ints(c, "SELECT id FROM im_messages")
        .into_iter()
        .map(|id| {
            let (conv, seq, author) = c
                .query_row(
                    "SELECT conversation_id, seq, author_user_id FROM im_messages WHERE id = ?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .unwrap();
            let who = message_readers_on(c, conv, id, seq, author).unwrap();
            (
                id,
                who.into_iter()
                    .map(|r| (r.user_id, r.read_at_utc))
                    .collect(),
            )
        })
        .collect()
}

/// Непрочитанное и личные упоминания пользователя в обеих беседах вместе.
fn counters(c: &Connection, user: i64) -> (i64, i64) {
    [S, T].iter().fold((0, 0), |(unread, mentions), conv| {
        let cursor = c
            .query_row(
                "SELECT last_read_seq FROM im_reader_state WHERE conversation_id = ?1 AND user_id = ?2",
                [*conv, user],
                |r| r.get(0),
            )
            .optional()
            .unwrap()
            .unwrap_or(0);
        (
            unread + request_unread_count_on(c, *conv, user).unwrap(),
            mentions
                + SqliteImRepository
                    .unread_mention_count_on(c, *conv, user, cursor, 0)
                    .unwrap(),
        )
    })
}

/// Все строки таблицы текстом: побайтная сверка «до и после».
fn dump(c: &Connection, table: &str) -> Vec<String> {
    let mut st = c.prepare(&format!("SELECT * FROM {table}")).unwrap();
    let n = st.column_count();
    let rows = st
        .query_map([], |r| {
            (0..n)
                .map(|i| Ok(format!("{:?}", r.get::<_, rusqlite::types::Value>(i)?)))
                .collect::<rusqlite::Result<Vec<_>>>()
        })
        .unwrap();
    let mut out: Vec<String> = rows.map(|r| r.unwrap().join("|")).collect();
    out.sort();
    out
}

// ------------------------------------------------------------------- сообщения

#[test]
fn messages_interleave_by_time_and_keep_origin() {
    let (mut c, _d) = fresh_db();
    let t1 = msg(&c, T, Some(PETROV), 100);
    let s1 = msg(&c, S, Some(SIDOROV), 50);
    let s2 = msg(&c, S, None, 100);
    let s3 = msg(&c, S, Some(SIDOROV), 100);
    let t2 = msg(&c, T, Some(MANAGER), 300);
    let o1 = msg(&c, O, Some(PETROV), 60);
    // Пришло ещё раньше из другой заявки: побеждает последний источник.
    exec(
        &c,
        &format!("UPDATE im_messages SET moved_from_request_id = 7 WHERE id IN ({s3}, {t2})"),
    );
    let texts = "SELECT id FROM im_messages ORDER BY body_text, body_json, created_at_utc, id";
    let before = ints(&c, texts);

    let done = merge(&mut c);
    // Равное время: сначала сообщения цели, затем источника в своём порядке.
    let order = format!("SELECT id FROM im_messages WHERE conversation_id = {T} ORDER BY seq");
    assert_eq!(ints(&c, &order), [s1, t1, s2, s3, t2]);
    // max(3, 2) + 1 и дальше подряд.
    assert_eq!(seq_of(&c, s1), 4);
    assert_eq!(done.target.rev, 8);
    let from = |id: i64| -> Option<i64> {
        c.query_row(
            "SELECT moved_from_request_id FROM im_messages WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(
        [s1, s2, s3, t1, t2].map(from),
        [Some(SOURCE), Some(SOURCE), Some(SOURCE), None, Some(7)]
    );
    assert_eq!(ints(&c, texts), before, "тексты и время прежние");
    assert_eq!(seq_of(&c, o1), 1, "посторонняя беседа");

    assert_eq!(done.source.conversation_id, S);
    assert_eq!(done.source.rev, 4, "ревизия источника выросла");
    assert_eq!(done.source.request.unwrap().request_id, SOURCE);
    let audience = done.target.request.unwrap();
    assert_eq!(audience.request_id, TARGET);
    assert_eq!(audience.participant_user_ids, [SIDOROV]);
    assert_eq!(done.moved_files, 0);
}

#[test]
fn empty_conversations_merge() {
    let (mut c, _d) = fresh_db();
    let done = merge(&mut c);
    assert_eq!((done.source.rev, done.target.rev), (1, 0));

    let s1 = msg(&c, S, Some(SIDOROV), 1);
    merge(&mut c);
    assert_eq!(seq_of(&c, s1), 3, "источник уже дорос до 2");
}

#[test]
fn repeated_client_id_is_dropped_only_on_conflict() {
    let (mut c, _d) = fresh_db();
    let t1 = msg(&c, T, Some(SIDOROV), 1);
    let same = msg(&c, S, Some(SIDOROV), 2);
    let own = msg(&c, S, Some(SIDOROV), 3);
    let foreign = msg(&c, S, Some(MANAGER), 4);
    exec(
        &c,
        &format!(
            "UPDATE im_messages SET client_msg_id = 'c-1' WHERE id IN ({t1}, {same}, {foreign});
             UPDATE im_messages SET client_msg_id = 'c-2' WHERE id = {own};"
        ),
    );
    merge(&mut c);
    let cid = |id: i64| -> Option<String> {
        c.query_row(
            "SELECT client_msg_id FROM im_messages WHERE id = ?1",
            [id],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(cid(t1).as_deref(), Some("c-1"));
    assert_eq!(cid(same), None);
    assert_eq!(cid(own).as_deref(), Some("c-2"));
    assert_eq!(cid(foreign).as_deref(), Some("c-1"), "другой автор");
}

#[test]
fn replies_reactions_files_and_mentions_follow_the_message() {
    let (mut c, _d) = fresh_db();
    let t1 = msg(&c, T, Some(PETROV), 10);
    let s1 = msg(&c, S, Some(SIDOROV), 5);
    let s2 = msg(&c, S, Some(MANAGER), 20);
    exec(
        &c,
        &format!(
            "UPDATE im_messages SET reply_to_id = {s1} WHERE id = {s2};
             INSERT INTO im_reactions (message_id, user_id, emoji, rev, created_at_utc) VALUES
               ({s1}, {MANAGER}, '👍', 1, {NOW}), ({t1}, {MANAGER}, '👍', 1, {NOW});
             INSERT INTO im_reaction_unread (message_id, owner_user_id, conversation_id, seq,
                                             reactor_user_id, emoji, created_at_utc) VALUES
               ({s1}, {SIDOROV}, {S}, 1, {MANAGER}, '👍', {NOW}),
               ({t1}, {PETROV}, {T}, 1, {MANAGER}, '👍', {NOW});
             INSERT INTO im_mentions (message_id, conversation_id, seq, user_id, rev, created_at_utc)
               VALUES ({s2}, {S}, 2, {SIDOROV}, 2, {NOW}), ({t1}, {T}, 1, {ADMIN}, 1, {NOW});
             INSERT INTO im_mention_unread (conversation_id, user_id, message_id, rev)
               VALUES ({S}, {SIDOROV}, {s2}, 2);
             INSERT INTO im_mention_absent (message_id, conversation_id, user_id)
               VALUES ({s2}, {S}, {ADMIN});
             INSERT INTO attachments (parent_kind, parent_id, original_name, mime, size_bytes,
                                      content_hash, uploaded_by_user_id, created_at_utc) VALUES
               ('im_message', {s1}, 'фото.png', 'image/png', 1, 'aa', {SIDOROV}, {NOW}),
               ('im_message', {t1}, 'план.png', 'image/png', 1, 'bb', {PETROV}, {NOW});"
        ),
    );
    let same = ["im_reactions", "attachments", "im_message_revisions"];
    let before = same.map(|t| dump(&c, t));

    let done = merge(&mut c);
    assert_eq!(done.moved_files, 1);
    assert_eq!(same.map(|t| dump(&c, t)), before);
    assert_eq!(
        int(
            &c,
            &format!("SELECT reply_to_id FROM im_messages WHERE id = {s2}")
        ),
        s1
    );
    for table in ["im_mentions", "im_reaction_unread"] {
        assert_eq!(
            int(
                &c,
                &format!(
                    "SELECT COUNT(*) FROM {table} x JOIN im_messages m ON m.id = x.message_id
                      WHERE x.conversation_id = {T} AND x.seq = m.seq"
                )
            ),
            2,
            "{table}"
        );
    }
    for table in ["im_mention_unread", "im_mention_absent"] {
        assert_eq!(
            ints(&c, &format!("SELECT conversation_id FROM {table}")),
            [T],
            "{table}"
        );
    }
}

/// Новая таблица с `conversation_id` обязана получить здесь решение.
#[test]
fn every_table_with_a_conversation_has_a_verdict() {
    let verdicts = [
        ("im_added_notice", "только комнаты"),
        ("im_drafts", "источника стирает закрытие заявки"),
        ("im_members", "у заявок строк нет"),
        ("im_mention_absent", "переезжает"),
        ("im_mention_unread", "переезжает"),
        ("im_mentions", "переезжает, seq новый"),
        ("im_messages", "переезжает, seq и rev новые"),
        ("im_moderation_log", "журнал не меняется"),
        ("im_pins", "личный закреп бесед, заявок там нет"),
        ("im_reaction_unread", "переезжает, seq новый"),
        ("im_read_advances", "пересобирается"),
        ("im_reader_state", "курсор пересчитан, у источника остаётся"),
    ];
    let (c, _d) = fresh_db();
    let with = |column: &str| -> Vec<String> {
        c.prepare(
            "SELECT t.name FROM sqlite_schema t JOIN pragma_table_info(t.name) i
              WHERE t.type = 'table' AND i.name = ?1 ORDER BY t.name",
        )
        .unwrap()
        .query_map([column], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
    };
    assert_eq!(with("conversation_id"), verdicts.map(|v| v.0));
    let seq_only: Vec<String> = with("seq")
        .into_iter()
        .filter(|t| t.starts_with("im_") && !verdicts.iter().any(|v| v.0 == t))
        .collect();
    assert_eq!(seq_only, Vec::<String>::new());
}

// ------------------------------------------------------------------- прочтения

#[test]
fn read_state_survives_interleaving_with_known_times() {
    let (mut c, _d) = fresh_db();
    let t1 = msg(&c, T, Some(PETROV), 10);
    let s1 = msg(&c, S, Some(SIDOROV), 20);
    let t2 = msg(&c, T, Some(PETROV), 30);
    let s2 = msg(&c, S, Some(SIDOROV), 40);
    // Менеджер: источник прочитан целиком в два приёма, в цели - ничего.
    read_up_to(&c, S, MANAGER, s1, 100);
    read_up_to(&c, S, MANAGER, s2, 200);
    // Администратор: цель целиком, из источника - только первое.
    read_up_to(&c, T, ADMIN, t2, 300);
    read_up_to(&c, S, ADMIN, s1, 400);
    let (set, times) = (read_set(&c), readers(&c));
    let counts = USERS.map(|u| counters(&c, u));

    merge(&mut c);
    assert_eq!(read_set(&c), set);
    assert_eq!(readers(&c), times);
    assert_eq!(USERS.map(|u| counters(&c, u)), counts);
    let cursor = |user: i64| {
        int(
            &c,
            &format!("SELECT last_read_seq FROM im_reader_state WHERE conversation_id = {T} AND user_id = {user}"),
        )
    };
    // t1 Менеджер не читал: курсор до него, прочитанное названо поимённо.
    assert_eq!(cursor(MANAGER), 0);
    assert_eq!(cursor(ADMIN), seq_of(&c, t2));
    assert_eq!(
        times[&s1],
        [(ADMIN, Some(NOW + 400)), (MANAGER, Some(NOW + 100))]
    );
    assert_eq!(times[&t1], [(ADMIN, Some(NOW + 300))]);
    assert_eq!(
        int(
            &c,
            &format!("SELECT COUNT(*) FROM im_read_advances WHERE conversation_id = {S}")
        ),
        0
    );
}

#[test]
fn unknown_time_stays_unknown() {
    let (mut c, _d) = fresh_db();
    let s1 = msg(&c, S, Some(SIDOROV), 10);
    let s2 = msg(&c, S, Some(SIDOROV), 20);
    exec(
        &c,
        &format!(
            "INSERT INTO im_reader_state (conversation_id, user_id, last_read_seq)
               VALUES ({S}, {MANAGER}, 2), ({S}, {ADMIN}, 2);
             INSERT INTO im_read_advances (conversation_id, user_id, up_to_seq, at_utc, synthetic)
               VALUES ({S}, {MANAGER}, 1, NULL, 0), ({S}, {MANAGER}, 2, {NOW} + 5, 0),
                      ({S}, {ADMIN}, 2, {NOW} + 6, 1);"
        ),
    );
    merge(&mut c);
    let after = readers(&c);
    assert_eq!(after[&s1], [(ADMIN, None), (MANAGER, None)]);
    assert_eq!(after[&s2], [(ADMIN, None), (MANAGER, Some(NOW + 5))]);
}

/// Случайные беседы: множество прочитанного, время и счётчики у каждого прежние.
#[test]
fn random_conversations_keep_every_read_and_counter() {
    let mut state = 20_261_229_u64;
    let mut roll = move |n: u64| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((state >> 33) % n) as i64
    };
    let (mut partial, mut named_rows) = (0, 0);
    for round in 0..40 {
        let (mut c, _d) = fresh_db();
        for _ in 0..(4 + roll(14)) {
            let conv = if roll(2) == 0 { S } else { T };
            let author = [None, Some(PETROV), Some(SIDOROV), Some(MANAGER)][roll(4) as usize];
            let id = msg(&c, conv, author, roll(30));
            if roll(6) == 0 {
                let mark = ["deleted_at_utc", "purged_at_utc"][roll(2) as usize];
                exec(
                    &c,
                    &format!("UPDATE im_messages SET {mark} = {NOW} WHERE id = {id}"),
                );
            }
            if roll(3) == 0 {
                exec(
                    &c,
                    &format!(
                        "INSERT INTO im_mentions (message_id, conversation_id, seq, user_id, rev,
                                                  created_at_utc)
                         SELECT id, conversation_id, seq, {ADMIN}, rev, {NOW} FROM im_messages
                          WHERE id = {id}"
                    ),
                );
            }
        }
        for user in USERS {
            for conv in [S, T] {
                for step in 0..roll(4) {
                    let up_to = roll(12);
                    advance_request_read_on(&c, conv, user, up_to, NOW + 1000 * step + roll(9))
                        .unwrap();
                }
            }
            for id in ints(&c, "SELECT id FROM im_messages") {
                if roll(5) == 0 {
                    let at = [None, Some(NOW + roll(500))][roll(2) as usize];
                    c.execute(
                        "INSERT INTO im_message_reads (message_id, user_id, at_utc)
                         SELECT id, ?2, ?3 FROM im_messages
                          WHERE id = ?1 AND author_user_id IS NOT ?2",
                        params![id, user, at],
                    )
                    .unwrap();
                }
            }
        }
        let (set, times) = (read_set(&c), readers(&c));
        let counts = USERS.map(|u| counters(&c, u));
        let rows = int(&c, "SELECT COUNT(*) FROM im_message_reads");
        merge(&mut c);
        assert_eq!(read_set(&c), set, "круг {round}");
        assert_eq!(readers(&c), times, "круг {round}");
        assert_eq!(USERS.map(|u| counters(&c, u)), counts, "круг {round}");
        partial += i64::from(counts.iter().any(|n| n.0 > 0) && !set.is_empty());
        named_rows += int(&c, "SELECT COUNT(*) FROM im_message_reads") - rows;
    }
    // Проверка не пустая: прочтения были частичными, курсор не справлялся один.
    assert!(partial > 20 && named_rows > 20, "{partial} {named_rows}");
}

#[test]
fn mute_of_the_target_wins_and_events_cursor_stays() {
    let (mut c, _d) = fresh_db();
    exec(
        &c,
        &format!(
            "INSERT INTO im_reader_state (conversation_id, user_id, muted, last_audit_id) VALUES
               ({S}, {ADMIN}, 1, 90), ({T}, {ADMIN}, 0, 40),
               ({S}, {PETROV}, 0, 90), ({T}, {PETROV}, 1, 41),
               ({S}, {MANAGER}, 1, 90);"
        ),
    );
    let baseline = events_cursor_on(&c, T, MANAGER).unwrap();
    merge(&mut c);
    let muted = |user: i64| {
        int(
            &c,
            &format!("SELECT muted FROM im_reader_state WHERE conversation_id = {T} AND user_id = {user}"),
        )
    };
    assert_eq!([ADMIN, PETROV, MANAGER].map(muted), [0, 1, 1]);
    assert_eq!(events_cursor_on(&c, T, ADMIN).unwrap(), 40);
    assert_eq!(events_cursor_on(&c, T, PETROV).unwrap(), 41);
    assert_eq!(events_cursor_on(&c, T, MANAGER).unwrap(), baseline);
    assert_eq!(events_cursor_on(&c, S, MANAGER).unwrap(), 90);
}

// ------------------------------------------------------------------- закреп

type Pin = (Option<i64>, Option<i64>, Option<i64>);

fn pin_of(c: &Connection, conv: i64) -> Pin {
    c.query_row(
        "SELECT pinned_message_id, pinned_by_user_id, pinned_at_utc FROM im_conversations
          WHERE id = ?1",
        [conv],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .unwrap()
}

fn pinned_merge(source: bool, target: bool) -> (Pin, Pin, Pin) {
    let (mut c, _d) = fresh_db();
    let (s, t) = (msg(&c, S, Some(SIDOROV), 1), msg(&c, T, Some(PETROV), 2));
    for (on, conv, id, by) in [(source, S, s, MANAGER), (target, T, t, ADMIN)] {
        if on {
            c.execute(
                "UPDATE im_conversations SET pinned_message_id = ?2, pinned_by_user_id = ?3,
                        pinned_at_utc = ?4 WHERE id = ?1",
                params![conv, id, by, NOW + by],
            )
            .unwrap();
        }
    }
    let (of_source, of_target) = (pin_of(&c, S), pin_of(&c, T));
    merge(&mut c);
    assert_eq!(pin_of(&c, S), (None, None, None), "у источника закрепа нет");
    (of_source, of_target, pin_of(&c, T))
}

#[test]
fn pin_of_both_keeps_the_target() {
    let (_, target, after) = pinned_merge(true, true);
    assert!(target.0.is_some());
    assert_eq!(after, target);
}

#[test]
fn pin_of_the_source_moves() {
    let (source, _, after) = pinned_merge(true, false);
    assert!(source.0.is_some());
    assert_eq!(after, source);
}

#[test]
fn no_pin_stays_no_pin() {
    let (_, _, after) = pinned_merge(false, false);
    assert_eq!(after, (None, None, None));
}

// ------------------------------------------------------------------- ревизии

#[test]
fn long_edited_source_into_short_target() {
    let (mut c, _d) = fresh_db();
    for at in [500, 600] {
        msg(&c, T, Some(PETROV), at);
    }
    let ids: Vec<i64> = (0..40)
        .map(|at| msg(&c, S, Some(SIDOROV), at * 20))
        .collect();
    let edit = |c: &Connection, conv: i64, id: i64, text: &str, at: i64| {
        let json = format!("{{\"v\":\"{text}\"}}");
        let done = edit_message_on(c, conv, id, SIDOROV, &json, text, &[], true, NOW + at)
            .expect("правка");
        assert!(done.changed);
    };
    let edited = ids[1];
    for n in 0..3 {
        for id in [edited, ids[30]] {
            edit(&c, S, id, &format!("правка {n}"), 1_000 + n);
        }
    }
    let versions = |c: &Connection| -> Vec<(i64, String)> {
        c.prepare(
            "SELECT rev, body_text FROM im_message_revisions WHERE message_id = ?1 ORDER BY rev",
        )
        .unwrap()
        .query_map([edited], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
    };
    let old = versions(&c);
    assert_eq!(old.len(), 3);
    assert!(old.iter().all(|(rev, _)| *rev <= 46));
    let before = dump(&c, "im_message_revisions");

    merge(&mut c);
    assert_eq!(dump(&c, "im_message_revisions"), before, "побайтно те же");

    let rev = |c: &Connection| {
        int(
            c,
            &format!("SELECT rev FROM im_messages WHERE id = {edited}"),
        )
    };
    let merged_rev = rev(&c);
    // Счёт от одной цели (last_seq = 2) поставил бы rev ниже старых ревизий.
    assert!(merged_rev - 46 + 2 < old[2].0);
    edit(&c, T, edited, "после объединения", 2_000);
    let new = versions(&c);
    assert_eq!(new[..3], old[..]);
    assert_eq!(new.len(), 4, "добавилась ровно одна");
    assert_eq!(new[3], (merged_rev, "правка 2".to_string()));
    assert!(new.iter().all(|(r, _)| *r < rev(&c)));
    let shown = SqliteImRepository.revisions_for_on(&c, T, edited).unwrap();
    let texts: Vec<&str> = shown
        .versions
        .iter()
        .map(|v| v.body_text.as_str())
        .collect();
    let first = format!("текст {S}/2");
    let mut want = vec![
        first.as_str(),
        "правка 0",
        "правка 1",
        "правка 2",
        "после объединения",
    ];
    if texts.first() != want.first() {
        want.reverse();
    }
    assert_eq!(texts, want);
}

// ------------------------------------------------------------------- отказы

#[test]
fn missing_conversation_or_same_request_is_an_error() {
    let (mut c, _d) = fresh_db();
    let id = msg(&c, S, Some(SIDOROV), 1);
    exec(&c, &format!("DELETE FROM im_conversations WHERE id = {T}"));
    let tx = c.transaction().unwrap();
    assert!(merge_request_conversations_on(&tx, SOURCE, TARGET).is_err());
    assert!(merge_request_conversations_on(&tx, TARGET, SOURCE).is_err());
    assert!(merge_request_conversations_on(&tx, SOURCE, SOURCE).is_err());
    assert_eq!(seq_of(&tx, id), 1);
}

/// Цепочка: первая вливается во вторую, вторая в третью.
#[test]
fn chain_of_two_merges() {
    let (mut c, _d) = fresh_db();
    let s1 = msg(&c, S, Some(SIDOROV), 30);
    let t1 = msg(&c, T, Some(PETROV), 20);
    let o1 = msg(&c, O, Some(MANAGER), 25);
    read_up_to(&c, S, MANAGER, s1, 100);
    let (set, times) = (read_set(&c), readers(&c));
    merge(&mut c);
    merge_pair(&mut c, TARGET, OTHER);
    let order = format!("SELECT id FROM im_messages WHERE conversation_id = {O} ORDER BY seq");
    assert_eq!(ints(&c, &order), [t1, o1, s1]);
    let from = "SELECT COALESCE(moved_from_request_id, 0) FROM im_messages ORDER BY seq";
    assert_eq!(ints(&c, from), [TARGET, 0, TARGET], "последний источник");
    assert_eq!(read_set(&c), set);
    assert_eq!(readers(&c), times);
}
