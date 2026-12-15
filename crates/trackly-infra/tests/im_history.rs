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

// --- Plan 06: страницы вышедшего (left_view_page_on), D-13 ---

const SRC: &str = include_str!("../src/repos/im_sqlite.rs");

fn left_page(conn: &Connection, hi: i64, p: HistoryPointer, limit: i64) -> (Vec<i64>, bool, bool) {
    let w = member_window(1, Some(hi));
    let (rows, o, n) = SqliteImRepository
        .left_view_page_on(conn, 1, &w, p, limit)
        .unwrap();
    (rows.iter().map(|r| r.seq).collect(), o, n)
}

/// Комната из 30 сообщений, участник вышел при 20, сообщение 15 правлено после выхода.
fn left_room() -> (Connection, tempfile::TempDir) {
    let (c, d) = room(30);
    SqliteImRepository
        .snapshot_message_revision_on(&c, msg_id(&c, 15), NOW)
        .unwrap();
    c.execute(
        "UPDATE im_messages SET rev = 25, body_text = 'секрет', body_json = '{\"v\":1,\"s\":1}' \
         WHERE seq = 15",
        [],
    )
    .unwrap();
    (c, d)
}

fn msg_id(c: &Connection, seq: i64) -> i64 {
    c.query_row("SELECT id FROM im_messages WHERE seq = ?1", [seq], |r| {
        r.get(0)
    })
    .unwrap()
}

#[test]
fn left_last_page_stops_at_left_seq_and_shows_snapshot() {
    let (c, _d) = left_room();
    let w = member_window(1, Some(20));
    let (rows, o, n) = SqliteImRepository
        .left_view_page_on(&c, 1, &w, HistoryPointer::Last, 50)
        .unwrap();
    assert_eq!(rows.iter().map(|r| r.seq).collect::<Vec<_>>(), range(1, 20));
    assert!(!o && !n);
    let m15 = rows.iter().find(|r| r.seq == 15).unwrap();
    assert_eq!(m15.body_text, "x");
    assert!(!m15.body_json.contains("\"s\":1"));
    assert!(m15.rev <= 20);
}

#[test]
fn left_before_and_around_never_exceed_left_seq() {
    let (c, _d) = left_room();
    let (s, o, n) = left_page(&c, 20, HistoryPointer::Before(10), 50);
    assert_eq!(s, range(1, 9));
    assert!(!o && !n);
    let (s, _, n) = left_page(&c, 20, HistoryPointer::Around(15), 50);
    assert_eq!(s, range(1, 20));
    assert!(!n);
    let (s, _, _) = left_page(&c, 20, HistoryPointer::Around(28), 10);
    assert!(s.iter().all(|x| *x <= 20), "{s:?}");
}

#[test]
fn left_after_pointer_ends_at_left_seq_without_newer() {
    let (c, _d) = left_room();
    let (s, o, n) = left_page(&c, 20, HistoryPointer::After(18), 50);
    assert_eq!(s, vec![19, 20]);
    assert!(o && !n);
    let (s, _, n) = left_page(&c, 20, HistoryPointer::After(25), 50);
    assert!(s.is_empty() && !n);
}

#[test]
fn left_edited_without_snapshot_is_tombstone() {
    let (c, _d) = room(30);
    c.execute(
        "UPDATE im_messages SET rev = 25, body_text = 'секрет' WHERE seq = 15",
        [],
    )
    .unwrap();
    let w = member_window(1, Some(20));
    let (rows, _, _) = SqliteImRepository
        .left_view_page_on(&c, 1, &w, HistoryPointer::Last, 50)
        .unwrap();
    let m15 = rows.iter().find(|r| r.seq == 15).unwrap();
    assert_eq!(
        m15.body_json,
        r#"{"v":1,"doc":{"type":"doc","content":[]}}"#
    );
    assert_eq!(m15.body_text, "");
}

#[test]
fn left_view_rejects_window_without_left_seq() {
    let (c, _d) = room(5);
    let w = member_window(1, None);
    assert!(SqliteImRepository
        .left_view_page_on(&c, 1, &w, HistoryPointer::Last, 10)
        .is_err());
}

/// Мутант 1: граница left_seq снята (окно без hi) — те же запросы протекают.
/// Тест красен именно на ослабленной границе, значит защищает её.
#[test]
fn mutant_unbounded_window_leaks_and_is_detected() {
    let (c, _d) = left_room();
    let leaky = member_window(1, None);
    let (rows, _, _) = SqliteImRepository
        .history_page_on(&c, 1, &leaky, HistoryPointer::Before(28), 50)
        .unwrap();
    assert!(rows.iter().any(|r| r.seq > 20), "мутант обязан протекать");
    let (s, _, _) = left_page(&c, 20, HistoryPointer::Before(28), 50);
    assert!(
        s.iter().all(|x| *x <= 20),
        "настоящая страница не протекает"
    );
}

/// Мутант 2: подмена снимка текущим содержимым — отличимо по тексту.
#[test]
fn mutant_current_content_instead_of_snapshot_is_detected() {
    let (c, _d) = left_room();
    let cur: String = c
        .query_row(
            "SELECT body_text FROM im_messages WHERE seq = 15",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(cur, "секрет");
    let w = member_window(1, Some(20));
    let (rows, _, _) = SqliteImRepository
        .left_view_page_on(&c, 1, &w, HistoryPointer::Around(15), 50)
        .unwrap();
    let shown = &rows.iter().find(|r| r.seq == 15).unwrap().body_text;
    assert_ne!(shown, &cur, "вышедшему отдан текущий текст вместо снимка");
}

/// Якоря защиты в исходнике уникальны: снятие любого из них ловится сквозными тестами выше.
#[test]
fn mutation_anchors_are_unique_in_source() {
    for a in [
        "*r = self.left_effective_on(conn, r.clone(), hi)?;",
        "let hi = w.hi_seq.map_or(hi, |h| h.min(hi));\n        if lo > hi || limit <= 0 {",
        "Ok((rows, has_older, false))",
    ] {
        assert_eq!(SRC.matches(a).count(), 1, "якорь не уникален: {a}");
    }
}

#[test]
fn left_history_keeps_message_deleted_after_exit_alive_d30() {
    let (c, _d) = room(10);
    SqliteImRepository
        .snapshot_message_revision_on(&c, 4, NOW + 1)
        .unwrap();
    c.execute(
        "UPDATE im_messages SET rev = 20, deleted_at_utc = ?1, body_text = '' WHERE id = 4",
        [NOW + 2],
    )
    .unwrap();
    let w = member_window(1, Some(8));
    let (rows, _, _) = SqliteImRepository
        .history_page_on(&c, 1, &w, HistoryPointer::Last, 50)
        .unwrap();
    let r = rows.iter().find(|r| r.seq == 4).unwrap();
    assert!(!r.deleted);
    assert_eq!(r.body_text, "x");
}
