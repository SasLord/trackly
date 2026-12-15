//! Репозиторный слой операций над сообщениями (Phase 50 Plan 02): видимость,
//! окно вышедшего (D-10, D-30), FTS-помощники, время прочтения. Данные вымышленные.

use rusqlite::Connection;
use trackly_core::domain::im::member_window;
use trackly_infra::repos::im_ops::{advance_read_on, fts_delete_on, fts_update_on};
use trackly_infra::repos::im_sqlite::HistoryPointer;
use trackly_infra::repos::SqliteImRepository;
use trackly_infra::test_support::test_db;

const NOW: i64 = 1_700_000_000;

/// Комната 1 с шестью сообщениями seq 1..=6 (rev = seq); автор 1, читатель 2.
fn world() -> (Connection, tempfile::TempDir) {
    let (conn, dir) = test_db();
    for (login, name) in [("ivanov", "Иванов И.И."), ("petrov", "Петров П.П.")] {
        conn.execute(
            "INSERT INTO users (login, full_name, role, created_at_utc, updated_at_utc) \
             VALUES (?1, ?2, 'admin', ?3, ?3)",
            rusqlite::params![login, name, NOW],
        )
        .unwrap();
    }
    conn.execute(
        "INSERT INTO im_conversations (id, kind, title, created_by_user_id, created_at_utc, last_seq) \
         VALUES (1, 'room', 'Тест', 1, ?1, 6)",
        [NOW],
    )
    .unwrap();
    for (u, role) in [(1, "creator"), (2, "member")] {
        conn.execute(
            "INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc) \
             VALUES (1, ?1, ?2, ?3)",
            rusqlite::params![u, role, NOW],
        )
        .unwrap();
    }
    for seq in 1..=6 {
        conn.execute(
            "INSERT INTO im_messages (id, conversation_id, seq, rev, kind, author_user_id, \
             body_json, body_text, created_at_utc) \
             VALUES (?1, 1, ?1, ?1, 'text', 1, '{\"v\":1}', ?2, ?3)",
            rusqlite::params![seq, format!("текст {seq}"), NOW],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO im_messages_fts(rowid, body_norm) VALUES (?1, ?2)",
            rusqlite::params![seq, format!("текст {seq}")],
        )
        .unwrap();
    }
    (conn, dir)
}

/// Что вышедший (left_seq=5) видит в сообщении seq 3.
fn left_view_of_3(conn: &Connection) -> trackly_infra::repos::im_sqlite::ImMessageRow {
    let w = member_window(1, Some(5));
    let (rows, _, _) = SqliteImRepository
        .history_page_on(conn, 1, &w, HistoryPointer::Last, 50)
        .unwrap();
    rows.into_iter().find(|r| r.seq == 3).unwrap()
}

fn delete_after_leave(conn: &Connection, id: i64) {
    conn.execute(
        "UPDATE im_messages SET rev = 9, deleted_at_utc = ?2, body_text = '' WHERE id = ?1",
        rusqlite::params![id, NOW + 5],
    )
    .unwrap();
}

#[test]
fn left_member_sees_message_deleted_after_leaving_as_alive() {
    let (c, _d) = world();
    SqliteImRepository
        .snapshot_message_revision_on(&c, 3, NOW + 1)
        .unwrap();
    delete_after_leave(&c, 3);
    let r = left_view_of_3(&c);
    assert!(!r.deleted);
    assert_eq!(r.body_text, "текст 3");
}

#[test]
fn left_member_sees_tombstone_when_snapshot_is_deleted() {
    let (c, _d) = world();
    c.execute(
        "UPDATE im_messages SET deleted_at_utc = ?1, rev = 4 WHERE id = 3",
        [NOW],
    )
    .unwrap();
    SqliteImRepository
        .snapshot_message_revision_on(&c, 3, NOW + 1)
        .unwrap();
    c.execute("UPDATE im_messages SET rev = 9 WHERE id = 3", [])
        .unwrap();
    let r = left_view_of_3(&c);
    assert!(r.deleted);
}

#[test]
fn rev_bump_with_snapshot_does_not_make_false_tombstone() {
    let (c, _d) = world();
    let repo = SqliteImRepository;
    repo.snapshot_message_revision_on(&c, 3, NOW + 1).unwrap();
    c.execute("UPDATE im_messages SET rev = 9 WHERE id = 3", [])
        .unwrap();
    repo.snapshot_message_revision_on(&c, 3, NOW + 2).unwrap();
    let r = left_view_of_3(&c);
    assert!(!r.deleted);
    assert_eq!(r.body_text, "текст 3");
}

#[test]
fn no_snapshot_after_hi_gives_deleted_tombstone() {
    let (c, _d) = world();
    delete_after_leave(&c, 3);
    let r = left_view_of_3(&c);
    assert!(r.deleted);
    assert_eq!(r.body_json, r#"{"v":1,"doc":{"type":"doc","content":[]}}"#);
    assert!(r.body_text.is_empty());
}

#[test]
fn unread_count_skips_deleted_messages() {
    let (c, _d) = world();
    let repo = SqliteImRepository;
    assert_eq!(repo.unread_count_on(&c, 1, 2, 0, 1).unwrap(), 6);
    c.execute(
        "UPDATE im_messages SET deleted_at_utc = ?1 WHERE id IN (2, 4)",
        [NOW],
    )
    .unwrap();
    assert_eq!(repo.unread_count_on(&c, 1, 2, 0, 1).unwrap(), 4);
}

#[test]
fn snapshot_carries_edited_at() {
    let (c, _d) = world();
    let repo = SqliteImRepository;
    c.execute(
        "UPDATE im_messages SET edited_at_utc = ?1 WHERE id = 3",
        [NOW + 7],
    )
    .unwrap();
    repo.snapshot_message_revision_on(&c, 3, NOW + 8).unwrap();
    let rev = repo.revision_as_of_on(&c, 3, 3).unwrap().unwrap();
    assert_eq!(rev.edited_at_utc, Some(NOW + 7));
}

#[test]
fn live_window_check_excludes_deleted() {
    let (c, _d) = world();
    let repo = SqliteImRepository;
    let w = member_window(1, None);
    assert!(repo.message_live_in_window_on(&c, 1, 3, &w).unwrap());
    c.execute(
        "UPDATE im_messages SET deleted_at_utc = ?1 WHERE id = 3",
        [NOW],
    )
    .unwrap();
    assert!(!repo.message_live_in_window_on(&c, 1, 3, &w).unwrap());
    assert!(repo.message_in_window_on(&c, 1, 3, &w).unwrap());
}

fn fts_hits(c: &Connection, q: &str) -> i64 {
    c.query_row(
        "SELECT COUNT(*) FROM im_messages_fts WHERE im_messages_fts MATCH ?1",
        [format!("\"{q}\"")],
        |r| r.get(0),
    )
    .unwrap()
}

#[test]
fn fts_update_replaces_indexed_text() {
    let (c, _d) = world();
    assert_eq!(fts_hits(&c, "текст 3"), 1);
    fts_update_on(&c, 3, "Совсем другое").unwrap();
    assert_eq!(fts_hits(&c, "текст 3"), 0);
    assert_eq!(fts_hits(&c, "другое"), 1);
}

#[test]
fn fts_delete_removes_row() {
    let (c, _d) = world();
    fts_delete_on(&c, 3).unwrap();
    assert_eq!(fts_hits(&c, "текст 3"), 0);
}

fn advances(c: &Connection, user: i64) -> Vec<(i64, Option<i64>)> {
    let mut st = c
        .prepare(
            "SELECT up_to_seq, at_utc FROM im_read_advances \
             WHERE conversation_id = 1 AND user_id = ?1 ORDER BY rowid",
        )
        .unwrap();
    st.query_map([user], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(|x| x.unwrap())
        .collect()
}

#[test]
fn advance_read_records_time_only_on_progress() {
    let (c, _d) = world();
    assert!(advance_read_on(&c, 1, 2, 4, NOW + 1).unwrap());
    assert_eq!(advances(&c, 2), vec![(4, Some(NOW + 1))]);
    assert!(!advance_read_on(&c, 1, 2, 4, NOW + 2).unwrap());
    assert!(!advance_read_on(&c, 1, 2, 2, NOW + 3).unwrap());
    assert_eq!(advances(&c, 2).len(), 1);
}

#[test]
fn left_member_gets_no_read_advance() {
    let (c, _d) = world();
    c.execute(
        "UPDATE im_members SET left_at_utc = ?1, left_seq = 5 WHERE user_id = 2",
        [NOW],
    )
    .unwrap();
    assert!(!advance_read_on(&c, 1, 2, 6, NOW + 1).unwrap());
    assert!(advances(&c, 2).is_empty());
}
