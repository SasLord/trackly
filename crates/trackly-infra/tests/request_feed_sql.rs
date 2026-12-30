//! Integration test: `repos::request_feed` - порядок, страницы и доступ ленты заявок
//! (Phase 57 Plan 03, LRQ-01, LRQ-06). Только вымышленные данные.

use rusqlite::Connection;
use tempfile::TempDir;

use trackly_infra::db::migrations;
use trackly_infra::db::pragmas::apply_writer_pragmas;
use trackly_infra::repos::im_ops::upsert_draft_on;
use trackly_infra::repos::request_chat::{set_migrated_flag_on, unread_summary_on, LastEvent};
use trackly_infra::repos::request_feed::{
    feed_page_on, feed_rows_by_ids_on, FeedCursor, FeedGroup, FeedLast, FeedMessage, FeedRow,
};

const NOW: i64 = 1_700_000_000;

const ADMIN: i64 = 1;
const PETROV: i64 = 2;
const SIDOROV: i64 = 3;

/// Беседа заявки `r` имеет id `100 + r`: числа заявок и бесед не совпадают.
const CONV: i64 = 100;

/// Пустая база с тремя пользователями; переписка считается перенесённой.
fn fresh_db() -> (Connection, TempDir) {
    let dir = TempDir::new().expect("tempdir");
    let mut conn = Connection::open(dir.path().join("request-feed.db")).expect("open");
    apply_writer_pragmas(&conn).expect("pragmas");
    migrations::run(&mut conn).expect("migrate");
    conn.execute_batch(&format!(
        "INSERT INTO users (id, login, full_name, role, created_at_utc, updated_at_utc) VALUES
           ({ADMIN}, 'ivanov', 'Иванов И.И.', 'admin', {NOW}, {NOW}),
           ({PETROV}, 'petrov', 'Петров П.П.', 'employee', {NOW}, {NOW}),
           ({SIDOROV}, 'sidorov', 'Сидоров С.С.', 'employee', {NOW}, {NOW});
         UPDATE app_settings SET value = '0' WHERE key = 'chat_unread_baseline_audit_id';"
    ))
    .expect("seed");
    set_migrated_flag_on(&conn, NOW).expect("flag");
    (conn, dir)
}

/// Заявка с беседой, созданная в `NOW + at`.
fn request_of(c: &Connection, id: i64, author: i64, kind: &str, status: &str, at: i64) {
    c.execute(
        "INSERT INTO requests (id, request_type, status, requested_by_user_id, description,
                               created_at_utc, updated_at_utc)
         VALUES (?1, ?2, ?3, ?4, 'вопрос', ?5, ?5)",
        rusqlite::params![id, kind, status, author, NOW + at],
    )
    .unwrap();
    c.execute(
        "INSERT INTO im_conversations (id, kind, request_id, created_by_user_id, created_at_utc)
         VALUES (?1, 'request', ?2, ?3, ?4)",
        [CONV + id, id, author, NOW + at],
    )
    .unwrap();
}

fn request(c: &Connection, id: i64, at: i64) {
    request_of(c, id, PETROV, "free_form", "open", at);
}

/// Сообщение в конец беседы заявки; возвращает его id.
fn msg(c: &Connection, req: i64, author: i64, text: &str, at: i64) -> i64 {
    let seq: i64 = c
        .query_row(
            "UPDATE im_conversations SET last_seq = last_seq + 1 WHERE id = ?1 RETURNING last_seq",
            [CONV + req],
            |r| r.get(0),
        )
        .unwrap();
    c.execute(
        "INSERT INTO im_messages (conversation_id, seq, rev, kind, author_user_id, body_json,
                                  body_text, created_at_utc)
         VALUES (?1, ?2, ?2, 'text', ?3, '{}', ?4, ?5)",
        rusqlite::params![CONV + req, seq, author, text, NOW + at],
    )
    .unwrap();
    c.last_insert_rowid()
}

fn audit(c: &Connection, req: i64, action: &str, user: i64, payload: Option<&str>, at: i64) -> i64 {
    c.execute(
        "INSERT INTO audit_log (entity_type, entity_id, action, user_id, payload_json,
                                created_at_utc) VALUES ('request', ?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![req, action, user, payload, NOW + at],
    )
    .unwrap();
    c.last_insert_rowid()
}

fn file(c: &Connection, message: i64, name: &str) {
    c.execute(
        "INSERT INTO attachments (parent_kind, parent_id, original_name, mime,
                                  size_bytes, content_hash, created_at_utc)
         VALUES ('im_message', ?1, ?2, 'application/pdf', 10, 'hash', ?3)",
        rusqlite::params![message, name, NOW],
    )
    .unwrap();
}

fn page(c: &Connection, cursor: Option<FeedCursor>, limit: i64) -> (Vec<FeedRow>, bool) {
    feed_page_on(c, ADMIN, true, FeedGroup::All, cursor, limit).unwrap()
}

fn ids(rows: &[FeedRow]) -> Vec<i64> {
    rows.iter().map(|r| r.request.id).collect()
}

fn order(c: &Connection) -> Vec<i64> {
    ids(&page(c, None, 50).0)
}

fn after(rows: &[FeedRow]) -> Option<FeedCursor> {
    rows.last().map(|r| FeedCursor {
        activity_at_utc: r.activity_at_utc,
        id: r.request.id,
    })
}

fn one(c: &Connection, user: i64, staff: bool, id: i64) -> FeedRow {
    let mut rows = feed_rows_by_ids_on(c, user, staff, &[id]).unwrap();
    assert_eq!(rows.len(), 1);
    rows.remove(0)
}

fn message(row: FeedRow) -> FeedMessage {
    match row.last {
        Some(FeedLast::Message(m)) => m,
        other => panic!("ожидалось сообщение: {other:?}"),
    }
}

// --------------------------------------------------------------------- порядок

#[test]
fn message_raises_request_above_newer_one() {
    let (c, _g) = fresh_db();
    request(&c, 1, 0);
    request(&c, 2, 10);
    assert_eq!(order(&c), [2, 1]);
    msg(&c, 1, PETROV, "заберу завтра", 20);
    assert_eq!(order(&c), [1, 2]);
    let row = one(&c, ADMIN, true, 1);
    assert_eq!(row.activity_at_utc, NOW + 20);
    let m = message(row);
    assert_eq!(m.author_user_id, Some(PETROV));
    assert_eq!(m.author_name.as_deref(), Some("Петров П.П."));
    assert_eq!((m.at_utc, m.text.as_str()), (NOW + 20, "заберу завтра"));
    assert!(!m.deleted);
}

#[test]
fn event_raises_request_and_file_event_too() {
    let (c, _g) = fresh_db();
    request(&c, 1, 0);
    request(&c, 2, 10);
    let id = audit(&c, 1, "custom:accept", ADMIN, None, 20);
    assert_eq!(order(&c), [1, 2]);
    match one(&c, ADMIN, true, 1).last {
        Some(FeedLast::Event(LastEvent::Request(e))) => {
            assert_eq!(e.audit_id, id);
            assert_eq!(e.user_id, Some(ADMIN));
            assert_eq!(e.user_name.as_deref(), Some("Иванов И.И."));
            assert_eq!(e.created_at_utc, NOW + 20);
        }
        other => panic!("ожидалось событие: {other:?}"),
    }
    let added = audit(&c, 2, "custom:attachment_added", PETROV, Some("{}"), 30);
    assert_eq!(order(&c), [2, 1]);
    match one(&c, ADMIN, true, 2).last {
        Some(FeedLast::Event(LastEvent::File(f))) => assert_eq!(f.audit_id, Some(added)),
        other => panic!("ожидалось событие о файле: {other:?}"),
    }
}

#[test]
fn hidden_audit_records_do_not_raise() {
    let (c, _g) = fresh_db();
    request(&c, 1, 0);
    request(&c, 2, 10);
    audit(&c, 1, "get", ADMIN, None, 20);
    audit(&c, 1, "custom:attachment_purged", ADMIN, None, 21);
    let payload = Some(r#"{"message_id":5}"#);
    audit(&c, 1, "custom:attachment_added", ADMIN, payload, 22);
    assert_eq!(order(&c), [2, 1]);
    assert!(one(&c, ADMIN, true, 1).last.is_none());
}

#[test]
fn later_of_message_and_event_wins_and_tie_goes_to_message() {
    let (c, _g) = fresh_db();
    request(&c, 1, 0);
    msg(&c, 1, PETROV, "первое", 10);
    audit(&c, 1, "custom:accept", ADMIN, None, 10);
    assert_eq!(message(one(&c, ADMIN, true, 1)).text, "первое");
    audit(&c, 1, "custom:reject", ADMIN, None, 11);
    assert!(matches!(
        one(&c, ADMIN, true, 1).last,
        Some(FeedLast::Event(LastEvent::Request(e))) if e.action == "custom:reject"
    ));
    msg(&c, 1, PETROV, "второе", 12);
    assert_eq!(message(one(&c, ADMIN, true, 1)).text, "второе");
}

#[test]
fn read_draft_and_mute_keep_order() {
    let (c, _g) = fresh_db();
    request(&c, 1, 0);
    request(&c, 2, 1);
    request(&c, 3, 2);
    msg(&c, 1, PETROV, "вопрос", 3);
    let before = order(&c);
    c.execute(
        "INSERT INTO im_reader_state (conversation_id, user_id, last_read_seq, last_read_at_utc,
                                      muted) VALUES (?1, ?2, 1, ?3, 1)",
        [CONV + 1, ADMIN, NOW + 100],
    )
    .unwrap();
    upsert_draft_on(&c, ADMIN, CONV + 2, "не забыть", "text", NOW + 100).unwrap();
    assert_eq!(order(&c), before);
    assert_eq!(before, [1, 3, 2]);
    let read = one(&c, ADMIN, true, 1);
    assert!(read.muted);
    assert_eq!(read.unread, 0);
    let row = one(&c, ADMIN, true, 2);
    assert!(!row.muted);
    assert_eq!(row.draft.map(|d| d.body).as_deref(), Some("не забыть"));
    // Чужой черновик не отдаётся.
    assert!(one(&c, PETROV, false, 2).draft.is_none());
}

// -------------------------------------------------------------------- страницы

#[test]
fn equal_activity_on_page_border_comes_once() {
    let (c, _g) = fresh_db();
    for id in 1..=3 {
        request(&c, id, 0);
    }
    let (first, more) = page(&c, None, 2);
    assert_eq!((ids(&first), more), (vec![3, 2], true));
    let (second, more) = page(&c, after(&first), 2);
    assert_eq!((ids(&second), more), (vec![1], false));
    let (rest, more) = page(&c, after(&second), 2);
    assert_eq!((ids(&rest), more), (vec![], false));
}

#[test]
fn request_raised_between_pages_loses_nobody() {
    let (c, _g) = fresh_db();
    for id in 1..=5 {
        request(&c, id, id);
    }
    let (first, _) = page(&c, None, 2);
    assert_eq!(ids(&first), [5, 4]);
    msg(&c, 1, PETROV, "поднялась", 50);
    let (second, more) = page(&c, after(&first), 2);
    assert_eq!((ids(&second), more), (vec![3, 2], false));
    // Поднявшаяся приходит с первой страницей.
    assert_eq!(order(&c), [1, 5, 4, 3, 2]);
}

#[test]
fn exact_page_has_no_more() {
    let (c, _g) = fresh_db();
    request(&c, 1, 0);
    request(&c, 2, 0);
    assert!(!page(&c, None, 2).1);
    assert!(page(&c, None, 1).1);
    assert!(page(&c, None, 0).0.is_empty());
}

// ---------------------------------------------------------------- отбор и доступ

#[test]
fn groups_split_all_statuses() {
    let (c, _g) = fresh_db();
    let statuses = [
        "open",
        "in_progress",
        "in_repair",
        "completed",
        "rejected",
        "cancelled",
    ];
    for (i, status) in statuses.iter().enumerate() {
        let id = i as i64 + 1;
        request_of(&c, id, PETROV, "repair", status, id);
    }
    let group = |g| ids(&feed_page_on(&c, ADMIN, true, g, None, 50).unwrap().0);
    assert_eq!(group(FeedGroup::Active), [3, 2, 1]);
    assert_eq!(group(FeedGroup::Closed), [6, 5, 4]);
    assert_eq!(group(FeedGroup::All), [6, 5, 4, 3, 2, 1]);
}

#[test]
fn employee_sees_own_and_joined_only() {
    let (c, _g) = fresh_db();
    request_of(&c, 1, PETROV, "free_form", "open", 1);
    request_of(&c, 2, SIDOROV, "repair", "open", 2);
    request_of(&c, 3, SIDOROV, "free_form", "open", 3);
    c.execute(
        "INSERT INTO request_participants (request_id, user_id, joined_at_utc) VALUES (2, ?1, ?2)",
        [PETROV, NOW],
    )
    .unwrap();
    for group in [FeedGroup::All, FeedGroup::Active] {
        let (rows, more) = feed_page_on(&c, PETROV, false, group, None, 50).unwrap();
        assert_eq!((ids(&rows), more), (vec![2, 1], false));
        assert!(rows.iter().all(|r| r.involved));
    }
    let rows = feed_rows_by_ids_on(&c, PETROV, false, &[1, 2, 3, 99]).unwrap();
    assert_eq!(ids(&rows), [2, 1]);
    // Персоналу видны все, но участником он от этого не становится.
    let (rows, _) = page(&c, None, 50);
    assert_eq!(ids(&rows), [3, 2, 1]);
    assert!(rows.iter().all(|r| !r.involved));
}

#[test]
fn ad_register_and_deleted_never_come() {
    let (c, _g) = fresh_db();
    request(&c, 1, 0);
    request_of(&c, 2, PETROV, "ad_register", "open", 1);
    request(&c, 3, 2);
    c.execute(
        "UPDATE requests SET deleted_at_utc = ?1 WHERE id = 3",
        [NOW],
    )
    .unwrap();
    for (user, staff) in [(ADMIN, true), (PETROV, false)] {
        for group in [FeedGroup::All, FeedGroup::Active] {
            let (rows, _) = feed_page_on(&c, user, staff, group, None, 50).unwrap();
            assert_eq!(ids(&rows), [1]);
        }
        let rows = feed_rows_by_ids_on(&c, user, staff, &[1, 2, 3]).unwrap();
        assert_eq!(ids(&rows), [1]);
    }
}

// ------------------------------------------------------------------ содержимое

#[test]
fn deleted_last_message_comes_without_text_and_files() {
    let (c, _g) = fresh_db();
    request(&c, 1, 0);
    request(&c, 2, 10);
    msg(&c, 1, PETROV, "прежнее", 5);
    let last = msg(&c, 1, PETROV, "секрет", 20);
    file(&c, last, "акт.pdf");
    let live = message(one(&c, ADMIN, true, 1));
    assert_eq!((live.text.as_str(), live.files.len()), ("секрет", 1));
    assert_eq!(live.files[0].name, "акт.pdf");

    c.execute(
        "UPDATE im_messages SET deleted_at_utc = ?1 WHERE id = ?2",
        [NOW + 30, last],
    )
    .unwrap();
    assert_eq!(order(&c), [1, 2], "удаление не опускает строку");
    let row = one(&c, ADMIN, true, 1);
    assert!(!format!("{row:?}").contains("секрет"));
    let m = message(row);
    assert_eq!((m.id, m.deleted, m.text.as_str()), (last, true, ""));
    assert!(m.files.is_empty());

    // Стёртое навсегда не показывает и чат: последним становится прежнее.
    c.execute(
        "UPDATE im_messages SET purged_at_utc = ?1 WHERE id = ?2",
        [NOW + 40, last],
    )
    .unwrap();
    assert_eq!(message(one(&c, ADMIN, true, 1)).text, "прежнее");
    assert_eq!(order(&c), [2, 1]);
}

#[test]
fn unread_equals_summary() {
    let (c, _g) = fresh_db();
    request(&c, 1, 0);
    request(&c, 2, 0);
    request(&c, 3, 0);
    msg(&c, 1, ADMIN, "раз", 1);
    msg(&c, 1, ADMIN, "два", 2);
    msg(&c, 1, PETROV, "своё", 3);
    audit(&c, 1, "custom:accept", ADMIN, None, 4);
    audit(&c, 2, "custom:accept", ADMIN, None, 5);
    c.execute(
        "INSERT INTO im_reader_state (conversation_id, user_id, last_read_seq) VALUES (?1, ?2, 1)",
        [CONV + 1, PETROV],
    )
    .unwrap();
    for (user, staff) in [(PETROV, false), (ADMIN, true)] {
        let summary = unread_summary_on(&c, user, staff).unwrap();
        for id in 1..=3 {
            let expected = summary.iter().find(|(r, _)| *r == id).map_or(0, |x| x.1);
            assert_eq!(one(&c, user, staff, id).unread, expected, "{user} {id}");
        }
    }
    assert_eq!(one(&c, PETROV, false, 1).unread, 2);
    assert_eq!(one(&c, PETROV, false, 2).unread, 1);
}

#[test]
fn mentions_and_reactions_are_counted_for_reader() {
    let (c, _g) = fresh_db();
    request(&c, 1, 0);
    let own = msg(&c, 1, PETROV, "вопрос", 1);
    let call = msg(&c, 1, ADMIN, "ответ", 2);
    c.execute(
        "INSERT INTO im_mentions (message_id, conversation_id, seq, user_id, rev, created_at_utc)
         VALUES (?1, ?2, 2, ?3, 2, ?4)",
        [call, CONV + 1, PETROV, NOW],
    )
    .unwrap();
    c.execute(
        "INSERT INTO im_reaction_unread (message_id, owner_user_id, conversation_id, seq,
                                         reactor_user_id, emoji, created_at_utc)
         VALUES (?1, ?2, ?3, 1, ?4, '👍', ?5)",
        [own, PETROV, CONV + 1, ADMIN, NOW],
    )
    .unwrap();
    let row = one(&c, PETROV, false, 1);
    assert_eq!((row.mentions, row.reactions), (1, 1));
    let row = one(&c, ADMIN, true, 1);
    assert_eq!((row.mentions, row.reactions), (0, 0));
    c.execute(
        "INSERT INTO im_reader_state (conversation_id, user_id, last_read_seq) VALUES (?1, ?2, 2)",
        [CONV + 1, PETROV],
    )
    .unwrap();
    assert_eq!(one(&c, PETROV, false, 1).mentions, 0, "прочитано");
}

#[test]
fn closed_request_has_no_draft() {
    let (c, _g) = fresh_db();
    request_of(&c, 1, PETROV, "repair", "completed", 0);
    upsert_draft_on(&c, PETROV, CONV + 1, "поздно", "text", NOW).unwrap();
    assert!(one(&c, PETROV, false, 1).draft.is_none());
}

#[test]
fn before_migration_requests_and_events_only() {
    let (c, _g) = fresh_db();
    request(&c, 1, 0);
    request(&c, 2, 10);
    msg(&c, 1, ADMIN, "рано", 50);
    audit(&c, 2, "custom:accept", ADMIN, None, 20);
    upsert_draft_on(&c, PETROV, CONV + 1, "рано", "text", NOW).unwrap();
    c.execute(
        "UPDATE app_settings SET value = '0' WHERE key = 'request_chat_im_migrated'",
        [],
    )
    .unwrap();
    let (rows, more) = feed_page_on(&c, PETROV, false, FeedGroup::Active, None, 50).unwrap();
    assert_eq!((ids(&rows), more), (vec![2, 1], false));
    assert!(matches!(rows[0].last, Some(FeedLast::Event(_))));
    assert!(rows[1].last.is_none());
    assert!(rows
        .iter()
        .all(|r| r.unread == 0 && r.draft.is_none() && !r.muted && r.involved));
}
