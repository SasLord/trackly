//! Тесты клиентского состояния мессенджера (Phase 48 Plan 02): курсор прочтения,
//! черновики, оформление, скрытие. Только вымышленные данные.

use rusqlite::Connection;
use trackly_core::error::AppError;
use trackly_infra::repos::im_ops::{
    add_members_on, advance_read_on, delete_draft_on, hide_on, list_drafts_on, prefs_get_on,
    prefs_set_on, upsert_draft_on,
};
use trackly_infra::repos::SqliteImRepository;
use trackly_infra::test_support::test_db;

const NOW: i64 = 1_700_000_000;

fn seed_user(conn: &Connection, login: &str, full: &str) -> i64 {
    conn.execute(
        "INSERT INTO users (login, full_name, role, created_at_utc, updated_at_utc) \
         VALUES (?1, ?2, 'admin', ?3, ?3)",
        rusqlite::params![login, full, NOW],
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// Комната (id 1) с last_seq = 10; автор и участник.
fn room() -> (Connection, tempfile::TempDir, i64, i64) {
    let (conn, dir) = test_db();
    let a = seed_user(&conn, "ivanov", "Иванов И.И.");
    let b = seed_user(&conn, "petrov", "Петров П.П.");
    conn.execute(
        "INSERT INTO im_conversations (id, kind, title, created_by_user_id, created_at_utc, last_seq) \
         VALUES (1, 'room', 'Тест', ?1, ?2, 10)",
        rusqlite::params![a, NOW],
    )
    .unwrap();
    for (u, role) in [(a, "creator"), (b, "member")] {
        conn.execute(
            "INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc) \
             VALUES (1, ?1, ?2, ?3)",
            rusqlite::params![u, role, NOW],
        )
        .unwrap();
    }
    (conn, dir, a, b)
}

fn read_state(conn: &Connection, u: i64) -> (i64, Option<i64>) {
    conn.query_row(
        "SELECT last_read_seq, last_read_at_utc FROM im_members WHERE conversation_id = 1 AND user_id = ?1",
        [u],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap()
}

fn leave(conn: &Connection, u: i64) {
    conn.execute(
        "UPDATE im_members SET left_at_utc = ?2, left_seq = 10 WHERE conversation_id = 1 AND user_id = ?1",
        rusqlite::params![u, NOW],
    )
    .unwrap();
}

#[test]
fn advance_read_is_monotonic_and_clamped() {
    let (conn, _d, _a, b) = room();
    assert!(advance_read_on(&conn, 1, b, 4, NOW + 1).unwrap());
    assert_eq!(read_state(&conn, b), (4, Some(NOW + 1)));
    // откат назад не меняет курсор
    assert!(!advance_read_on(&conn, 1, b, 2, NOW + 2).unwrap());
    assert_eq!(read_state(&conn, b), (4, Some(NOW + 1)));
    // up_to больше last_seq усекается
    assert!(advance_read_on(&conn, 1, b, 99, NOW + 3).unwrap());
    assert_eq!(read_state(&conn, b), (10, Some(NOW + 3)));
}

#[test]
fn advance_read_repeat_keeps_timestamp() {
    let (conn, _d, _a, b) = room();
    advance_read_on(&conn, 1, b, 5, NOW + 1).unwrap();
    assert!(!advance_read_on(&conn, 1, b, 5, NOW + 9).unwrap());
    assert_eq!(read_state(&conn, b), (5, Some(NOW + 1)));
}

#[test]
fn advance_read_ignores_departed_member() {
    let (conn, _d, _a, b) = room();
    leave(&conn, b);
    assert!(!advance_read_on(&conn, 1, b, 7, NOW + 1).unwrap());
    assert_eq!(read_state(&conn, b), (0, None));
    // и не-участник
    assert!(!advance_read_on(&conn, 1, 9999, 7, NOW + 1).unwrap());
}

#[test]
fn drafts_upsert_list_delete_and_isolation() {
    let (conn, _d, a, b) = room();
    upsert_draft_on(&conn, a, 1, "первое", "text", NOW).unwrap();
    upsert_draft_on(&conn, a, 1, "второе", "doc", NOW).unwrap();
    upsert_draft_on(&conn, b, 1, "чужое", "text", NOW).unwrap();
    let mine = list_drafts_on(&conn, a).unwrap();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].body, "второе");
    assert_eq!(mine[0].format, "doc");
    // тот же now: метка строго выросла
    assert_eq!(mine[0].updated_at_utc, NOW + 1);
    assert_eq!(delete_draft_on(&conn, a, 1).unwrap(), 1);
    assert_eq!(delete_draft_on(&conn, a, 1).unwrap(), 0);
    assert_eq!(list_drafts_on(&conn, b).unwrap().len(), 1);
    assert!(matches!(
        upsert_draft_on(&conn, a, 1, "x", "html", NOW),
        Err(AppError::Validation { .. })
    ));
}

#[test]
fn prefs_defaults_partial_update_and_whitelist() {
    let (conn, _d, a, _b) = room();
    assert_eq!(prefs_get_on(&conn, a).unwrap(), ("A".to_string(), 3));
    prefs_set_on(&conn, a, Some("B"), None, NOW).unwrap();
    assert_eq!(prefs_get_on(&conn, a).unwrap(), ("B".to_string(), 3));
    prefs_set_on(&conn, a, None, Some(1), NOW).unwrap();
    assert_eq!(prefs_get_on(&conn, a).unwrap(), ("B".to_string(), 1));
    assert!(prefs_set_on(&conn, a, Some("X"), None, NOW).is_err());
    assert!(prefs_set_on(&conn, a, None, Some(4), NOW).is_err());
    assert_eq!(prefs_get_on(&conn, a).unwrap(), ("B".to_string(), 1));
}

fn hidden(conn: &Connection, u: i64) -> Option<i64> {
    conn.query_row(
        "SELECT hidden_at_utc FROM im_members WHERE conversation_id = 1 AND user_id = ?1",
        [u],
        |r| r.get(0),
    )
    .unwrap()
}

#[test]
fn hide_only_for_departed_and_idempotent() {
    let (conn, _d, _a, b) = room();
    assert!(!hide_on(&conn, 1, b, NOW + 1).unwrap());
    assert_eq!(hidden(&conn, b), None);
    leave(&conn, b);
    assert!(hide_on(&conn, 1, b, NOW + 2).unwrap());
    assert!(!hide_on(&conn, 1, b, NOW + 3).unwrap());
    assert_eq!(hidden(&conn, b), Some(NOW + 2));
}

#[test]
fn rejoin_and_add_members_reset_hidden() {
    let (conn, _d, a, b) = room();
    leave(&conn, b);
    hide_on(&conn, 1, b, NOW + 1).unwrap();
    // возврат через add_members_on (путь rejoin_member_on)
    add_members_on(&conn, a, 1, &[b], NOW + 5).unwrap();
    assert_eq!(hidden(&conn, b), None);
    // прямой rejoin
    leave(&conn, b);
    hide_on(&conn, 1, b, NOW + 6).unwrap();
    SqliteImRepository
        .rejoin_member_on(&conn, 1, b, NOW + 7)
        .unwrap();
    assert_eq!(hidden(&conn, b), None);
    // новый участник входит с NULL
    let c = seed_user(&conn, "sidorov", "Сидоров С.С.");
    SqliteImRepository
        .insert_member_joined_on(&conn, 1, c, "member", NOW + 8)
        .unwrap();
    assert_eq!(hidden(&conn, c), None);
}
