//! Вычислитель доступа к беседе (Phase 55 Plan 04, RCH-02). Только вымышленные данные.

use rusqlite::{params, Connection};
use trackly_core::domain::im::ConversationKind;
use trackly_infra::repos::im_access::{access_on, moderated_conversation_on, recipients_on};
use trackly_infra::repos::SqliteImRepository;
use trackly_infra::test_support::test_db;

const NOW: i64 = 1_700_000_000;

const ADMIN: i64 = 101;
const MANAGER: i64 = 102;
const AUTHOR: i64 = 103;
const PARTICIPANT: i64 = 104;
const OUTSIDER: i64 = 105;

fn seed() -> (Connection, tempfile::TempDir) {
    let (conn, dir) = test_db();
    for (id, login, name, role) in [
        (ADMIN, "ivanov", "Иванов И.И.", "admin"),
        (MANAGER, "petrov", "Петров П.П.", "manager"),
        (AUTHOR, "sidorov", "Сидоров С.С.", "employee"),
        (PARTICIPANT, "orlov", "Орлов О.О.", "employee"),
        (OUTSIDER, "belov", "Белов Б.Б.", "employee"),
    ] {
        conn.execute(
            "INSERT INTO users (id, login, full_name, role, created_at_utc, updated_at_utc) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
            params![id, login, name, role, NOW],
        )
        .unwrap();
    }
    (conn, dir)
}

fn request(conn: &Connection, request_type: &str, status: &str) -> i64 {
    conn.execute(
        "INSERT INTO requests (request_type, status, requested_by_user_id, created_at_utc, \
         updated_at_utc) VALUES (?1, ?2, ?3, ?4, ?4)",
        params![request_type, status, AUTHOR, NOW],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    add_participant(conn, id, PARTICIPANT);
    id
}

fn add_participant(conn: &Connection, request_id: i64, user_id: i64) {
    conn.execute(
        "INSERT INTO request_participants (request_id, user_id, joined_at_utc) VALUES (?1, ?2, ?3)",
        params![request_id, user_id, NOW],
    )
    .unwrap();
}

fn request_conv(conn: &Connection, request_id: i64) -> i64 {
    SqliteImRepository
        .create_request_conversation_on(conn, request_id, AUTHOR, NOW)
        .unwrap()
}

fn open_request_conv(conn: &Connection) -> (i64, i64) {
    let request_id = request(conn, "repair", "open");
    (request_id, request_conv(conn, request_id))
}

fn announcement(conn: &Connection) -> i64 {
    SqliteImRepository
        .create_conversation_on(
            conn,
            ConversationKind::Announcement,
            Some("Объявление"),
            None,
            ADMIN,
            NOW,
        )
        .unwrap()
}

fn room(conn: &Connection, members: &[i64]) -> i64 {
    let repo = SqliteImRepository;
    let conv = repo
        .create_conversation_on(
            conn,
            ConversationKind::Room,
            Some("Комната"),
            None,
            members[0],
            NOW,
        )
        .unwrap();
    for u in members {
        repo.insert_member_on(conn, conv, *u, "member", NOW, 0)
            .unwrap();
    }
    conv
}

fn has(conn: &Connection, conv: i64, user: i64) -> bool {
    access_on(conn, conv, user).unwrap().is_some()
}

fn exec(conn: &Connection, sql: &str, id: i64) {
    assert_eq!(conn.execute(sql, [id]).unwrap(), 1, "{sql}");
}

#[test]
fn request_access_is_staff_author_and_participants() {
    let (conn, _d) = seed();
    let (request_id, conv) = open_request_conv(&conn);
    for user in [ADMIN, MANAGER, AUTHOR, PARTICIPANT] {
        let a = access_on(&conn, conv, user).unwrap().expect("доступ");
        assert!(a.can_write, "{user}");
        assert_eq!(a.conv.request_id, Some(request_id));
        assert_eq!(a.member.role, "member");
        assert_eq!(a.member.left_at_utc, None);
        assert_eq!(a.member.left_seq, None);
        assert_eq!(a.member.visible_from_seq, 0);
        assert_eq!(a.member.last_read_seq, 0);
        assert!(!a.member.muted);
    }
    assert!(!has(&conn, conv, OUTSIDER));
    assert!(!has(&conn, conv, 999), "несуществующий пользователь");
    assert!(!has(&conn, 999, ADMIN), "несуществующая беседа");
}

#[test]
fn request_member_state_comes_from_reader_state() {
    let (conn, _d) = seed();
    let (_, conv) = open_request_conv(&conn);
    conn.execute(
        "INSERT INTO im_reader_state (conversation_id, user_id, last_read_seq, muted) \
         VALUES (?1, ?2, 7, 1)",
        params![conv, AUTHOR],
    )
    .unwrap();
    let a = access_on(&conn, conv, AUTHOR).unwrap().unwrap();
    assert_eq!((a.member.last_read_seq, a.member.muted), (7, true));
}

#[test]
fn request_access_follows_current_role_and_account_state() {
    let (conn, _d) = seed();
    let (_, conv) = open_request_conv(&conn);
    assert!(has(&conn, conv, MANAGER));
    exec(
        &conn,
        "UPDATE users SET role = 'employee' WHERE id = ?1",
        MANAGER,
    );
    assert!(!has(&conn, conv, MANAGER), "понижение");

    assert!(has(&conn, conv, AUTHOR));
    exec(
        &conn,
        "UPDATE users SET is_active = 0 WHERE id = ?1",
        AUTHOR,
    );
    assert!(!has(&conn, conv, AUTHOR), "блокировка");

    assert!(has(&conn, conv, ADMIN));
    exec(
        &conn,
        "UPDATE users SET deleted_at_utc = 1700000001 WHERE id = ?1",
        ADMIN,
    );
    assert!(!has(&conn, conv, ADMIN), "удаление учётной записи");
}

#[test]
fn request_access_follows_participants() {
    let (conn, _d) = seed();
    let (request_id, conv) = open_request_conv(&conn);
    assert!(!has(&conn, conv, OUTSIDER));
    add_participant(&conn, request_id, OUTSIDER);
    assert!(has(&conn, conv, OUTSIDER), "добавлен");
    exec(
        &conn,
        "DELETE FROM request_participants WHERE user_id = ?1",
        OUTSIDER,
    );
    assert!(!has(&conn, conv, OUTSIDER), "снят");
}

#[test]
fn deleted_request_and_ad_register_are_closed_for_everyone() {
    let (conn, _d) = seed();
    let (request_id, conv) = open_request_conv(&conn);
    assert!(has(&conn, conv, ADMIN));
    exec(
        &conn,
        "UPDATE requests SET deleted_at_utc = 1700000001 WHERE id = ?1",
        request_id,
    );
    let ad = request(&conn, "ad_register", "open");
    let ad_conv = request_conv(&conn, ad);
    for c in [conv, ad_conv] {
        for user in [ADMIN, MANAGER, AUTHOR, PARTICIPANT, OUTSIDER] {
            assert!(!has(&conn, c, user), "{c}/{user}");
        }
        assert!(recipients_on(&conn, c).unwrap().is_empty());
    }
}

#[test]
fn closed_request_is_readable_but_not_writable() {
    let (conn, _d) = seed();
    for status in ["completed", "rejected", "cancelled"] {
        let request_id = request(&conn, "free_form", status);
        let conv = request_conv(&conn, request_id);
        let a = access_on(&conn, conv, AUTHOR).unwrap().expect("чтение");
        assert!(!a.can_write, "{status}");
    }
}

#[test]
fn stray_member_row_grants_nothing_outside_dialog_and_room() {
    let (conn, _d) = seed();
    let (_, conv) = open_request_conv(&conn);
    let ann = announcement(&conn);
    for c in [conv, ann] {
        SqliteImRepository
            .insert_member_on(&conn, c, OUTSIDER, "creator", NOW, 0)
            .unwrap();
        assert!(!has(&conn, c, OUTSIDER), "{c}");
    }
    assert!(!has(&conn, ann, ADMIN), "D-07: объявление закрыто");
    assert!(!recipients_on(&conn, conv).unwrap().contains(&OUTSIDER));
    assert!(recipients_on(&conn, ann).unwrap().is_empty());
}

#[test]
fn room_access_is_the_member_row() {
    let (conn, _d) = seed();
    let conv = room(&conn, &[AUTHOR, PARTICIPANT]);
    assert!(access_on(&conn, conv, AUTHOR).unwrap().unwrap().can_write);
    assert!(!has(&conn, conv, ADMIN), "роль доступа не даёт");

    SqliteImRepository
        .mark_left_on(&conn, conv, PARTICIPANT, NOW, 0)
        .unwrap();
    let left = access_on(&conn, conv, PARTICIPANT)
        .unwrap()
        .expect("вышедший");
    assert!(!left.can_write);
    assert_eq!(left.member.left_at_utc, Some(NOW));
    assert_eq!(recipients_on(&conn, conv).unwrap(), vec![AUTHOR]);

    SqliteImRepository
        .set_archived_on(&conn, conv, NOW)
        .unwrap();
    assert!(!access_on(&conn, conv, AUTHOR).unwrap().unwrap().can_write);
}

#[test]
fn dialog_with_disabled_side_is_read_only() {
    let (conn, _d) = seed();
    let repo = SqliteImRepository;
    let conv = repo
        .create_conversation_on(
            &conn,
            ConversationKind::Dialog,
            None,
            Some("103:104"),
            AUTHOR,
            NOW,
        )
        .unwrap();
    for u in [AUTHOR, PARTICIPANT] {
        repo.insert_member_on(&conn, conv, u, "member", NOW, 0)
            .unwrap();
    }
    assert!(access_on(&conn, conv, AUTHOR).unwrap().unwrap().can_write);
    assert!(!has(&conn, conv, ADMIN));
    exec(
        &conn,
        "UPDATE users SET is_active = 0 WHERE id = ?1",
        PARTICIPANT,
    );
    for u in [AUTHOR, PARTICIPANT] {
        assert!(
            !access_on(&conn, conv, u).unwrap().unwrap().can_write,
            "{u}"
        );
    }
}

#[test]
fn request_recipients_are_active_staff_author_and_participants() {
    let (conn, _d) = seed();
    let (request_id, conv) = open_request_conv(&conn);
    // Менеджер ещё и участник: в списке он один раз.
    add_participant(&conn, request_id, MANAGER);
    let got = recipients_on(&conn, conv).unwrap();
    for u in [ADMIN, MANAGER, AUTHOR, PARTICIPANT] {
        assert_eq!(got.iter().filter(|x| **x == u).count(), 1, "{u}: {got:?}");
    }
    assert!(!got.contains(&OUTSIDER));
    for u in &got {
        assert!(has(&conn, conv, *u), "получатель без доступа: {u}");
    }
    exec(
        &conn,
        "UPDATE users SET is_active = 0 WHERE id = ?1",
        AUTHOR,
    );
    assert!(!recipients_on(&conn, conv).unwrap().contains(&AUTHOR));
}

#[test]
fn moderated_conversation_is_dialog_and_room_only() {
    let (conn, _d) = seed();
    let room = room(&conn, &[AUTHOR]);
    let (_, req) = open_request_conv(&conn);
    let ann = announcement(&conn);
    assert_eq!(
        moderated_conversation_on(&conn, room).unwrap().unwrap().id,
        room
    );
    for c in [req, ann, 999] {
        assert!(
            moderated_conversation_on(&conn, c).unwrap().is_none(),
            "{c}"
        );
    }
}
