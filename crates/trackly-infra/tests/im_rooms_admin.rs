//! Операции администратора над комнатами: назначение Автора, архив, возврат
//! (Фаза 52, D-15, D-16). Только вымышленные данные.

use rusqlite::Connection;
use trackly_core::error::AppError;
use trackly_infra::repos::im_ops::{
    archive_room_on, assign_author_on, create_room_on, leave_on, unarchive_room_on,
};
use trackly_infra::test_support::test_db;

const NOW: i64 = 1_700_000_000;

fn seed(conn: &Connection, login: &str, full: &str, active: i64, system: i64) -> i64 {
    conn.execute(
        "INSERT INTO users (login, full_name, role, is_active, is_system, created_at_utc, \
         updated_at_utc) VALUES (?1, ?2, 'admin', ?3, ?4, ?5, ?5)",
        rusqlite::params![login, full, active, system, NOW],
    )
    .unwrap();
    conn.last_insert_rowid()
}

struct Env {
    conn: Connection,
    _dir: tempfile::TempDir,
    adm: i64,
    pe: i64,
    si: i64,
    off: i64,
    conv: i64,
}

fn env() -> Env {
    let (conn, dir) = test_db();
    let adm = seed(&conn, "ivanov", "Иванов И.И.", 1, 0);
    let pe = seed(&conn, "petrov", "Петров П.П.", 1, 0);
    let si = seed(&conn, "sidorova", "Сидорова А.В.", 1, 0);
    let off = seed(&conn, "sidorov", "Сидоров С.С.", 0, 0);
    let conv = create_room_on(&conn, pe, "Отдел снабжения", &[], NOW)
        .unwrap()
        .0;
    Env {
        conn,
        _dir: dir,
        adm,
        pe,
        si,
        off,
        conv,
    }
}

fn texts(conn: &Connection, conv: i64) -> Vec<String> {
    let mut st = conn
        .prepare("SELECT body_text FROM im_messages WHERE conversation_id = ?1 ORDER BY seq")
        .unwrap();
    st.query_map([conv], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn role(conn: &Connection, conv: i64, u: i64) -> Option<String> {
    conn.query_row(
        "SELECT role FROM im_members WHERE conversation_id = ?1 AND user_id = ?2 \
         AND left_at_utc IS NULL",
        [conv, u],
        |r| r.get(0),
    )
    .ok()
}

fn authors(conn: &Connection, conv: i64) -> i64 {
    conn.query_row(
        "SELECT COUNT(*) FROM im_members WHERE conversation_id = ?1 AND role='creator' \
         AND left_at_utc IS NULL",
        [conv],
        |r| r.get(0),
    )
    .unwrap()
}

fn archived(conn: &Connection, conv: i64) -> bool {
    conn.query_row(
        "SELECT archived_at_utc IS NOT NULL FROM im_conversations WHERE id = ?1",
        [conv],
        |r| r.get(0),
    )
    .unwrap()
}

#[test]
fn non_member_becomes_author_two_system_rows() {
    let e = env();
    let n0 = texts(&e.conn, e.conv).len();
    assign_author_on(&e.conn, e.adm, e.conv, e.si, NOW + 1).unwrap();
    let t = texts(&e.conn, e.conv);
    assert_eq!(t[n0], "В комнату добавлен участник: Сидорова А.В.");
    assert_eq!(t[n0 + 1], "Администратор назначил Автора: Сидорова А.В.");
    assert_eq!(t.len(), n0 + 2);
    assert_eq!(role(&e.conn, e.conv, e.pe).as_deref(), Some("member"));
    assert_eq!(role(&e.conn, e.conv, e.si).as_deref(), Some("creator"));
    assert_eq!(authors(&e.conn, e.conv), 1);
}

#[test]
fn member_becomes_author_one_row() {
    let e = env();
    let (conv, _) = create_room_on(&e.conn, e.pe, "Склад", &[e.si], NOW).unwrap();
    let n0 = texts(&e.conn, conv).len();
    assign_author_on(&e.conn, e.adm, conv, e.si, NOW + 1).unwrap();
    assert_eq!(texts(&e.conn, conv).len(), n0 + 1);
    assert_eq!(role(&e.conn, conv, e.si).as_deref(), Some("creator"));
    assert_eq!(role(&e.conn, conv, e.pe).as_deref(), Some("member"));
    // повтор того же Автора - ошибка состояния
    let err = assign_author_on(&e.conn, e.adm, conv, e.si, NOW + 2).unwrap_err();
    assert!(matches!(err, AppError::Conflict { .. }));
}

#[test]
fn ineligible_users_rejected() {
    let e = env();
    let sys = seed(&e.conn, "system", "Системный", 1, 1);
    let del = seed(&e.conn, "deleted", "Удалённый У.У.", 1, 0);
    e.conn
        .execute(
            "UPDATE users SET deleted_at_utc = ?1 WHERE id = ?2",
            rusqlite::params![NOW, del],
        )
        .unwrap();
    for u in [sys, e.off, del] {
        let err = assign_author_on(&e.conn, e.adm, e.conv, u, NOW + 1).unwrap_err();
        assert!(matches!(err, AppError::Validation { .. }), "{u}");
    }
    assert_eq!(role(&e.conn, e.conv, e.pe).as_deref(), Some("creator"));
}

#[test]
fn archive_and_repeat() {
    let e = env();
    archive_room_on(&e.conn, e.adm, e.conv, NOW + 1).unwrap();
    assert!(archived(&e.conn, e.conv));
    assert_eq!(
        texts(&e.conn, e.conv).last().unwrap(),
        "Комната перенесена в архив"
    );
    let err = archive_room_on(&e.conn, e.adm, e.conv, NOW + 2).unwrap_err();
    assert!(matches!(err, AppError::Conflict { .. }));
    // назначение в архиве - тоже ошибка состояния
    let err = assign_author_on(&e.conn, e.adm, e.conv, e.si, NOW + 2).unwrap_err();
    assert!(matches!(err, AppError::Conflict { .. }));
}

#[test]
fn unarchive_with_author_needs_no_choice_and_not_archived_errors() {
    let e = env();
    let err = unarchive_room_on(&e.conn, e.adm, e.conv, None, NOW + 1).unwrap_err();
    assert!(matches!(err, AppError::Conflict { .. }));
    archive_room_on(&e.conn, e.adm, e.conv, NOW + 2).unwrap();
    unarchive_room_on(&e.conn, e.adm, e.conv, None, NOW + 3).unwrap();
    assert!(!archived(&e.conn, e.conv));
    assert_eq!(role(&e.conn, e.conv, e.pe).as_deref(), Some("creator"));
    assert_eq!(
        texts(&e.conn, e.conv).last().unwrap(),
        "Комната возвращена из архива"
    );
}

#[test]
fn unarchive_ownerless_requires_author_atomic() {
    let e = env();
    // единственный Автор выходит -> комната без участников уходит в архив
    leave_on(&e.conn, e.pe, e.conv, NOW + 1).unwrap();
    assert!(archived(&e.conn, e.conv));
    assert_eq!(authors(&e.conn, e.conv), 0);
    let err = unarchive_room_on(&e.conn, e.adm, e.conv, None, NOW + 2).unwrap_err();
    match err {
        AppError::Validation { field, message } => {
            assert_eq!(field, "authorUserId");
            assert_eq!(message, "AUTHOR_REQUIRED");
        }
        other => panic!("{other:?}"),
    }
    assert!(archived(&e.conn, e.conv));
    // с Автором: архив снят, Автор назначен атомарно
    let fx = unarchive_room_on(&e.conn, e.adm, e.conv, Some(e.si), NOW + 3).unwrap();
    assert!(!archived(&e.conn, e.conv));
    assert_eq!(role(&e.conn, e.conv, e.si).as_deref(), Some("creator"));
    assert_eq!(authors(&e.conn, e.conv), 1);
    // получатели: новый Автор есть, администратор-неучастник - нет
    assert!(fx.recipients.contains(&e.si));
    assert!(!fx.recipients.contains(&e.adm));
}

#[test]
fn former_member_returns_unhidden_as_author() {
    let e = env();
    let (conv, _) = create_room_on(&e.conn, e.pe, "Закупки", &[e.si], NOW).unwrap();
    leave_on(&e.conn, e.si, conv, NOW + 1).unwrap();
    e.conn
        .execute(
            "UPDATE im_members SET hidden_at_utc = ?1 WHERE conversation_id = ?2 AND user_id = ?3",
            rusqlite::params![NOW + 1, conv, e.si],
        )
        .unwrap();
    archive_room_on(&e.conn, e.adm, conv, NOW + 2).unwrap();
    unarchive_room_on(&e.conn, e.adm, conv, Some(e.si), NOW + 3).unwrap();
    let hidden: Option<i64> = e
        .conn
        .query_row(
            "SELECT hidden_at_utc FROM im_members WHERE conversation_id = ?1 AND user_id = ?2",
            [conv, e.si],
            |r| r.get(0),
        )
        .unwrap();
    assert!(hidden.is_none());
    assert_eq!(role(&e.conn, conv, e.si).as_deref(), Some("creator"));
    assert_eq!(role(&e.conn, conv, e.pe).as_deref(), Some("member"));
    assert_eq!(authors(&e.conn, conv), 1);
}
