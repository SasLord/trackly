//! Страничная выборка истории беседы (Phase 48 Plan 05, CHT-08). Данные вымышленные.

use rusqlite::Connection;
use trackly_core::domain::im::{member_window, VisibleWindow};
use trackly_infra::repos::im_sqlite::{HistoryPointer, HISTORY_PAGE_MAX};
use trackly_infra::repos::SqliteImRepository;
use trackly_infra::test_support::test_db;

const NOW: i64 = 1_700_000_000;

/// Комната с `n` сообщениями seq 1..=n (rev = seq).
fn room(n: i64) -> (Connection, tempfile::TempDir) {
    let (conn, dir) = test_db();
    conn.execute(
        "INSERT INTO users (login, full_name, role, created_at_utc, updated_at_utc) \
         VALUES ('ivanov', 'Иванов И.И.', 'admin', ?1, ?1)",
        [NOW],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO im_conversations (id, kind, title, created_by_user_id, created_at_utc, last_seq) \
         VALUES (1, 'room', 'Тест', 1, ?1, ?2)",
        rusqlite::params![NOW, n],
    )
    .unwrap();
    for seq in 1..=n {
        conn.execute(
            "INSERT INTO im_messages (conversation_id, seq, rev, author_user_id, body_json, \
             body_text, created_at_utc) VALUES (1, ?1, ?1, 1, '{}', 'x', ?2)",
            rusqlite::params![seq, NOW],
        )
        .unwrap();
    }
    (conn, dir)
}

fn page(
    conn: &Connection,
    w: &VisibleWindow,
    p: HistoryPointer,
    limit: i64,
) -> (Vec<i64>, bool, bool) {
    let (rows, older, newer) = SqliteImRepository
        .history_page_on(conn, 1, w, p, limit)
        .unwrap();
    (rows.iter().map(|r| r.seq).collect(), older, newer)
}

fn range(a: i64, b: i64) -> Vec<i64> {
    (a..=b).collect()
}

#[test]
fn last_page_is_tail_ascending() {
    let (c, _d) = room(120);
    let w = member_window(1, None);
    let (s, o, n) = page(&c, &w, HistoryPointer::Last, 50);
    assert_eq!(s, range(71, 120));
    assert!(o && !n);
}

#[test]
fn before_pages_walk_up_to_the_start() {
    let (c, _d) = room(120);
    let w = member_window(1, None);
    let (s, o, n) = page(&c, &w, HistoryPointer::Before(71), 50);
    assert_eq!(s, range(21, 70));
    assert!(o && n);
    let (s, o, _) = page(&c, &w, HistoryPointer::Before(21), 50);
    assert_eq!(s, range(1, 20));
    assert!(!o);
}

#[test]
fn after_page_reaches_the_tail() {
    let (c, _d) = room(120);
    let w = member_window(1, None);
    let (s, o, n) = page(&c, &w, HistoryPointer::After(100), 50);
    assert_eq!(s, range(101, 120));
    assert!(o && !n);
}

#[test]
fn around_splits_page_in_half() {
    let (c, _d) = room(120);
    let w = member_window(1, None);
    let (s, o, n) = page(&c, &w, HistoryPointer::Around(60), 50);
    assert_eq!(s, range(35, 84));
    assert!(o && n);
}

#[test]
fn around_near_edges_tops_up_from_other_side() {
    let (c, _d) = room(120);
    let w = member_window(1, None);
    let (s, o, n) = page(&c, &w, HistoryPointer::Around(5), 50);
    assert_eq!(s, range(1, 50));
    assert!(!o && n);
    let (s, o, n) = page(&c, &w, HistoryPointer::Around(118), 50);
    assert_eq!(s, range(71, 120));
    assert!(o && !n);
}

#[test]
fn lower_window_bound_hides_older_messages() {
    let (c, _d) = room(120);
    let w = member_window(30, None);
    let (s, o, _) = page(&c, &w, HistoryPointer::Before(40), 50);
    assert_eq!(s, range(30, 39));
    assert!(!o);
    let (s, o, _) = page(&c, &w, HistoryPointer::Around(32), 50);
    assert!(s.iter().all(|x| *x >= 30));
    assert!(!o);
}

#[test]
fn left_upper_bound_hides_newer_messages() {
    let (c, _d) = room(120);
    let w = member_window(1, Some(100));
    let (s, o, n) = page(&c, &w, HistoryPointer::Last, 50);
    assert_eq!(s, range(51, 100));
    assert!(o && !n);
    let (s, _, n) = page(&c, &w, HistoryPointer::After(90), 50);
    assert_eq!(s, range(91, 100));
    assert!(!n);
}

#[test]
fn limit_is_clamped_and_empty_page_has_flags() {
    let (c, _d) = room(300);
    let w = member_window(1, None);
    let (s, _, _) = page(&c, &w, HistoryPointer::Last, 1000);
    assert_eq!(s.len() as i64, HISTORY_PAGE_MAX);
    let (s, _, _) = page(&c, &w, HistoryPointer::Last, 0);
    assert_eq!(s, vec![300]);
    let (s, o, n) = page(&c, &w, HistoryPointer::After(300), 50);
    assert!(s.is_empty() && o && !n);
    let (s, o, n) = page(&c, &w, HistoryPointer::Before(1), 50);
    assert!(s.is_empty() && !o && n);
}
