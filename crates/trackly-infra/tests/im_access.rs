//! Вычислитель доступа к беседе (Phase 55 Plan 04, RCH-02). Только вымышленные данные.

use rusqlite::{params, Connection};
use trackly_core::domain::im::{member_window, ConversationKind};
use trackly_core::error::AppError;
use trackly_infra::repos::im_access::{
    access_on, eligible_user_count_on, eligible_user_ids_on, moderated_conversation_on,
    recipients_on,
};
use trackly_infra::repos::im_ops::{
    advance_read_on, create_everyone_room_on, deleted_list_on, fts_update_on,
    mention_unread_record_on, mute_set_on, react_on, reactions_unread_list_on,
};
use trackly_infra::repos::im_sqlite::ImMessageNew;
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
fn moderated_conversation_excludes_announcement() {
    let (conn, _d) = seed();
    let room = room(&conn, &[AUTHOR]);
    let (_, req) = open_request_conv(&conn);
    let ann = announcement(&conn);
    for c in [room, req] {
        assert_eq!(moderated_conversation_on(&conn, c).unwrap().unwrap().id, c);
    }
    for c in [ann, 999] {
        assert!(
            moderated_conversation_on(&conn, c).unwrap().is_none(),
            "{c}"
        );
    }
}

// ---------------------------------------------------------------- SQL-пути по виду

fn conv_of_kind(conn: &Connection, kind: ConversationKind) -> i64 {
    let create = |title, key| {
        SqliteImRepository
            .create_conversation_on(conn, kind, title, key, AUTHOR, NOW)
            .unwrap()
    };
    match kind {
        ConversationKind::Dialog => create(None, Some("103:104")),
        ConversationKind::Room => create(Some("Комната"), None),
        ConversationKind::Request => open_request_conv(conn).1,
        ConversationKind::Announcement => create(Some("Объявление"), None),
        ConversationKind::Everyone => create(Some("Общая"), None),
    }
}

fn post(conn: &Connection, conv: i64, body: &str) -> i64 {
    let repo = SqliteImRepository;
    let seq = repo.bump_last_seq_on(conn, conv).unwrap();
    let id = repo
        .insert_message_on(
            conn,
            &ImMessageNew {
                conversation_id: conv,
                seq,
                rev: seq,
                kind: "text",
                author_user_id: Some(PARTICIPANT),
                client_msg_id: None,
                body_json: "{}",
                body_text: body,
                created_at_utc: NOW,
                fwd_author_user_id: None,
                fwd_author_name: None,
            },
        )
        .unwrap();
    fts_update_on(conn, id, body).unwrap();
    id
}

/// Беседа вида `kind` с подброшенной (для заявки и объявления) строкой членства,
/// живым сообщением с непрочитанной реакцией и удалённым сообщением.
fn filled(kind: ConversationKind) -> (Connection, tempfile::TempDir, i64, i64) {
    let (conn, dir) = seed();
    let conv = conv_of_kind(&conn, kind);
    for u in [AUTHOR, PARTICIPANT] {
        SqliteImRepository
            .insert_member_on(&conn, conv, u, "member", NOW, 0)
            .unwrap();
    }
    let live = post(&conn, conv, "квартальный отчёт");
    let gone = post(&conn, conv, "удаляемое");
    exec(
        &conn,
        "UPDATE im_messages SET deleted_at_utc = 1700000001 WHERE id = ?1",
        gone,
    );
    conn.execute(
        "INSERT INTO im_reaction_unread (message_id, owner_user_id, conversation_id, seq, \
         reactor_user_id, emoji, created_at_utc) VALUES (?1, ?2, ?3, 1, ?4, 'x', ?5)",
        params![live, AUTHOR, conv, PARTICIPANT, NOW],
    )
    .unwrap();
    (conn, dir, conv, live)
}

fn found(conn: &Connection, query: &str) -> bool {
    !SqliteImRepository
        .search_messages_on(conn, AUTHOR, query, None, 10)
        .unwrap()
        .is_empty()
}

#[test]
fn stray_member_row_is_listed_only_by_kind_policy() {
    for kind in ConversationKind::ALL {
        let (conn, _d, conv, _) = filled(kind);
        let repo = SqliteImRepository;
        let listed = kind.is_listed();
        // Список расследования, открытие по id, «Удалённые» - три разных правила.
        let (in_list, by_id, in_deleted) = match kind {
            ConversationKind::Dialog | ConversationKind::Room | ConversationKind::Everyone => {
                (true, true, true)
            }
            // «Удалённые» получат заявки в плане 56-17 (D-25).
            ConversationKind::Request => (false, true, false),
            ConversationKind::Announcement => (false, false, false),
        };
        assert_eq!(by_id, kind.is_moderated(), "{}", kind.as_str());
        let k = kind.as_str();

        let mine = repo.conversations_of_user_on(&conn, AUTHOR).unwrap();
        assert_eq!(
            mine.iter().any(|(c, _)| c.id == conv),
            listed,
            "{k}: список"
        );
        assert_eq!(found(&conn, "квартал"), listed, "{k}: поиск по индексу");
        assert_eq!(found(&conn, "кв"), listed, "{k}: короткий поиск");
        let reactions = reactions_unread_list_on(&conn, AUTHOR, None).unwrap();
        assert_eq!(!reactions.is_empty(), listed, "{k}: реакции");

        let deleted = deleted_list_on(&conn, None, None, 10).unwrap();
        assert_eq!(!deleted.rows.is_empty(), in_deleted, "{k}: удалённые");
        let (rows, total) = repo
            .conversations_all_on(&conn, ADMIN, None, 0, 10)
            .unwrap();
        assert_eq!(
            rows.iter().any(|r| r.id == conv),
            in_list,
            "{k}: расследование"
        );
        assert_eq!(total > 0, in_list, "{k}: счётчик расследования");
        let one = repo.conversation_mod_row_on(&conn, ADMIN, conv).unwrap();
        assert_eq!(one.is_some(), by_id, "{k}: сводка расследования");
    }
}

#[test]
fn left_snapshot_search_is_limited_by_kind_policy() {
    for kind in ConversationKind::ALL {
        let (conn, _d, conv, live) = filled(kind);
        let repo = SqliteImRepository;
        repo.mark_left_on(&conn, conv, AUTHOR, NOW, 2).unwrap();
        repo.snapshot_message_revision_on(&conn, live, NOW).unwrap();
        exec(
            &conn,
            "UPDATE im_messages SET rev = 3, body_text = 'исправлено' WHERE id = ?1",
            live,
        );
        assert_eq!(
            found(&conn, "квартал"),
            kind.is_listed(),
            "{}",
            kind.as_str()
        );
    }
}

fn reader_row(conn: &Connection, conv: i64, user: i64) -> Option<(i64, Option<i64>, i64)> {
    use rusqlite::OptionalExtension;
    conn.query_row(
        "SELECT last_read_seq, last_read_at_utc, muted FROM im_reader_state \
         WHERE conversation_id = ?1 AND user_id = ?2",
        params![conv, user],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .optional()
    .unwrap()
}

fn advances(conn: &Connection, conv: i64) -> i64 {
    conn.query_row(
        "SELECT COUNT(*) FROM im_read_advances WHERE conversation_id = ?1",
        [conv],
        |r| r.get(0),
    )
    .unwrap()
}

fn assert_no_conversation(res: Result<(), AppError>, conv: i64) {
    match res {
        Err(AppError::NotFound { entity, id }) => {
            assert_eq!((entity, id), ("im_conversation", conv));
        }
        other => panic!("ожидался NotFound, получено {other:?}"),
    }
}

#[test]
fn request_personal_state_lives_outside_membership() {
    let (conn, _d, conv, _) = filled(ConversationKind::Request);
    let members = || {
        SqliteImRepository
            .member_row_on(&conn, conv, AUTHOR)
            .unwrap()
    };
    let before = members();

    assert!(advance_read_on(&conn, conv, AUTHOR, 1, NOW + 1).unwrap());
    assert_eq!(reader_row(&conn, conv, AUTHOR), Some((1, Some(NOW + 1), 0)));
    assert!(
        !advance_read_on(&conn, conv, AUTHOR, 0, NOW + 2).unwrap(),
        "назад курсор не идёт"
    );
    assert!(!advance_read_on(&conn, conv, AUTHOR, 1, NOW + 3).unwrap());
    assert_eq!(reader_row(&conn, conv, AUTHOR), Some((1, Some(NOW + 1), 0)));
    assert!(advance_read_on(&conn, conv, AUTHOR, 99, NOW + 4).unwrap());
    assert_eq!(reader_row(&conn, conv, AUTHOR), Some((2, Some(NOW + 4), 0)));
    assert_eq!(advances(&conn, conv), 2);

    mute_set_on(&conn, AUTHOR, conv, true).unwrap();
    assert_eq!(reader_row(&conn, conv, AUTHOR), Some((2, Some(NOW + 4), 1)));
    assert!(
        access_on(&conn, conv, AUTHOR)
            .unwrap()
            .unwrap()
            .member
            .muted
    );
    // Заглушение без прежней строки состояния.
    mute_set_on(&conn, MANAGER, conv, true).unwrap();
    assert_eq!(reader_row(&conn, conv, MANAGER), Some((0, None, 1)));

    assert_eq!(members(), before, "im_members не меняется");
}

#[test]
fn personal_state_is_refused_without_access() {
    for kind in [ConversationKind::Request, ConversationKind::Announcement] {
        let (conn, _d, conv, _) = filled(kind);
        // Строка членства есть у постороннего: она не даёт права писать состояние.
        SqliteImRepository
            .insert_member_on(&conn, conv, OUTSIDER, "member", NOW, 0)
            .unwrap();
        assert!(!advance_read_on(&conn, conv, OUTSIDER, 2, NOW).unwrap());
        assert_no_conversation(mute_set_on(&conn, OUTSIDER, conv, true), conv);
        assert_eq!(reader_row(&conn, conv, OUTSIDER), None);
        assert_eq!(advances(&conn, conv), 0);
        let row = SqliteImRepository
            .member_row_on(&conn, conv, OUTSIDER)
            .unwrap()
            .unwrap();
        assert_eq!((row.last_read_seq, row.muted), (0, false));
    }
    let (conn, _d) = seed();
    assert!(!advance_read_on(&conn, 999, ADMIN, 1, NOW).unwrap());
    assert_no_conversation(mute_set_on(&conn, ADMIN, 999, true), 999);
}

// ---------------------------------------------------------------- Комната «для всех»

fn everyone(conn: &Connection) -> i64 {
    create_everyone_room_on(conn, AUTHOR, "Общая", NOW)
        .unwrap()
        .0
}

/// Учётная запись без триггеров V076 не обходится: вставка сама заводит состояние,
/// поэтому «без строки» получаем удалением.
fn drop_state(conn: &Connection, conv: i64, user: i64) {
    conn.execute(
        "DELETE FROM im_members WHERE conversation_id = ?1 AND user_id = ?2",
        params![conv, user],
    )
    .unwrap();
}

#[test]
fn everyone_access_is_computed_from_users_and_room_is_not() {
    let (conn, _d) = seed();
    let conv = everyone(&conn);
    let plain = room(&conn, &[AUTHOR]);
    assert!(
        !has(&conn, plain, OUTSIDER),
        "room: не приглашённый не видит"
    );
    drop_state(&conn, conv, OUTSIDER);
    let a = access_on(&conn, conv, OUTSIDER).unwrap().expect("everyone");
    assert!(a.can_write);
    assert_eq!(a.member.role, "member");
    assert_eq!(a.member.visible_from_seq, 0);
    assert_eq!(a.member.last_read_seq, a.conv.last_seq);
    assert!(a.conv.last_seq > 0);
    assert!(!a.member.muted);
    assert!(recipients_on(&conn, conv).unwrap().contains(&OUTSIDER));
}

#[test]
fn everyone_is_closed_for_blocked_deleted_and_system_even_with_a_state_row() {
    let (conn, _d) = seed();
    let conv = everyone(&conn);
    for (sql, user) in [
        ("UPDATE users SET is_active = 0 WHERE id = ?1", MANAGER),
        (
            "UPDATE users SET deleted_at_utc = 1700000001 WHERE id = ?1",
            PARTICIPANT,
        ),
        ("UPDATE users SET is_system = 1 WHERE id = ?1", OUTSIDER),
    ] {
        assert!(has(&conn, conv, user), "{user}: до отключения");
        exec(&conn, sql, user);
        let rows: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM im_members WHERE conversation_id = ?1 AND user_id = ?2",
                params![conv, user],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(rows, 1, "{user}: строка состояния есть");
        assert!(!has(&conn, conv, user), "{user}: доступ");
        assert!(
            !recipients_on(&conn, conv).unwrap().contains(&user),
            "{user}"
        );
        assert!(!eligible_user_ids_on(&conn).unwrap().contains(&user));
    }
    let ids = eligible_user_ids_on(&conn).unwrap();
    assert_eq!(recipients_on(&conn, conv).unwrap(), ids);
    assert_eq!(eligible_user_count_on(&conn).unwrap(), ids.len() as i64);
}

#[test]
fn everyone_exited_user_reads_but_does_not_write_or_receive() {
    let (conn, _d) = seed();
    let conv = everyone(&conn);
    exec(
        &conn,
        "UPDATE im_members SET hidden_at_utc = 1700000001 WHERE user_id = ?1",
        OUTSIDER,
    );
    let a = access_on(&conn, conv, OUTSIDER).unwrap().expect("чтение");
    assert!(!a.can_write);
    assert_eq!(a.member.left_at_utc, None);
    assert!(!recipients_on(&conn, conv).unwrap().contains(&OUTSIDER));
    let n =
        mention_unread_record_on(&conn, conv, 1, 1, 2, Some(AUTHOR), &[OUTSIDER, MANAGER]).unwrap();
    assert_eq!(n, 1, "только не вышедшему");
}

#[test]
fn everyone_archive_is_read_only() {
    let (conn, _d) = seed();
    let conv = everyone(&conn);
    SqliteImRepository
        .set_archived_on(&conn, conv, NOW)
        .unwrap();
    for u in [AUTHOR, OUTSIDER] {
        assert!(
            !access_on(&conn, conv, u).unwrap().unwrap().can_write,
            "{u}"
        );
    }
}

#[test]
fn everyone_personal_state_survives_block_and_unblock() {
    let (conn, _d) = seed();
    let conv = everyone(&conn);
    conn.execute(
        "UPDATE im_members SET muted = 1, last_read_seq = 0 \
         WHERE conversation_id = ?1 AND user_id = ?2",
        params![conv, OUTSIDER],
    )
    .unwrap();
    exec(
        &conn,
        "UPDATE users SET is_active = 0 WHERE id = ?1",
        OUTSIDER,
    );
    assert!(!has(&conn, conv, OUTSIDER));
    exec(
        &conn,
        "UPDATE users SET is_active = 1 WHERE id = ?1",
        OUTSIDER,
    );
    let m = access_on(&conn, conv, OUTSIDER).unwrap().unwrap().member;
    assert!(m.muted);
    assert_eq!(m.last_read_seq, 0);
    assert_eq!(m.visible_from_seq, 0);
}

#[test]
fn create_everyone_room_gives_state_to_every_eligible_user() {
    let (conn, _d) = seed();
    exec(
        &conn,
        "UPDATE users SET is_active = 0 WHERE id = ?1",
        MANAGER,
    );
    let (conv, effect) = create_everyone_room_on(&conn, AUTHOR, "  Общая  ", NOW).unwrap();
    let eligible = eligible_user_ids_on(&conn).unwrap();
    assert_eq!(effect.recipients, eligible);
    let repo = SqliteImRepository;
    let row = repo.conversation_row_on(&conn, conv).unwrap().unwrap();
    assert_eq!(row.title.as_deref(), Some("Общая"));
    assert_eq!(row.kind.as_str(), "everyone");
    for u in &eligible {
        let m = repo
            .member_row_on(&conn, conv, *u)
            .unwrap()
            .expect("строка");
        assert_eq!(m.role, if *u == AUTHOR { "creator" } else { "member" });
        assert_eq!(m.last_read_seq, row.last_seq);
        assert_eq!(
            repo.unread_count_on(&conn, conv, *u, m.last_read_seq, m.visible_from_seq)
                .unwrap(),
            0
        );
    }
    assert!(repo.member_row_on(&conn, conv, MANAGER).unwrap().is_none());
    let (kind, json): (String, String) = conn
        .query_row(
            "SELECT kind, body_json FROM im_messages WHERE conversation_id = ?1",
            [conv],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(kind, "system");
    assert!(json.contains("room_created_everyone"), "{json}");
    assert!(matches!(
        create_everyone_room_on(&conn, MANAGER, "Общая", NOW),
        Err(AppError::Validation { .. })
    ));
}

// ------------------------------------------- 55.1-04: годность и выход в SQL-выборках

fn hide(conn: &Connection, conv: i64, user: i64) {
    conn.execute(
        "UPDATE im_members SET hidden_at_utc = ?3 WHERE conversation_id = ?1 AND user_id = ?2",
        params![conv, user, NOW],
    )
    .unwrap();
}

fn ids<T>(rows: &[T], id: impl Fn(&T) -> i64) -> Vec<i64> {
    let mut v: Vec<i64> = rows.iter().map(id).collect();
    v.sort_unstable();
    v
}

/// Комната «для всех»: MANAGER вышел, OUTSIDER заблокирован.
fn everyone_with_exited_and_blocked(conn: &Connection) -> i64 {
    let conv = everyone(conn);
    hide(conn, conv, MANAGER);
    exec(
        conn,
        "UPDATE users SET is_active = 0 WHERE id = ?1",
        OUTSIDER,
    );
    conv
}

#[test]
fn everyone_readers_and_unread_skip_exited_and_blocked() {
    let (conn, _d) = seed();
    let conv = everyone_with_exited_and_blocked(&conn);
    post(&conn, conv, "сводка");
    let seq = SqliteImRepository.last_seq_on(&conn, conv).unwrap();
    let repo = SqliteImRepository;

    let unread = repo
        .message_unread_on(&conn, conv, seq, Some(AUTHOR), 50)
        .unwrap();
    assert_eq!(ids(&unread, |r| r.0), vec![ADMIN, PARTICIPANT]);

    conn.execute(
        "UPDATE im_members SET last_read_seq = ?2 WHERE conversation_id = ?1",
        params![conv, seq],
    )
    .unwrap();
    let readers = repo
        .message_readers_on(&conn, conv, seq, Some(AUTHOR))
        .unwrap();
    assert_eq!(ids(&readers, |r| r.0), vec![ADMIN, PARTICIPANT]);
}

#[test]
fn everyone_member_lists_drop_blocked_but_keep_exited() {
    let (conn, _d) = seed();
    let conv = everyone_with_exited_and_blocked(&conn);
    let repo = SqliteImRepository;
    let want = vec![ADMIN, MANAGER, AUTHOR, PARTICIPANT];

    let list = repo.member_list_on(&conn, conv).unwrap();
    assert_eq!(ids(&list, |r| r.user_id), want);

    let mods = repo.mod_participants_on(&conn, conv).unwrap();
    assert_eq!(ids(&mods, |r| r.user_id), want);
    for p in &mods {
        assert_eq!(p.active, p.user_id != MANAGER, "{}", p.user_id);
    }
}

#[test]
fn room_member_lists_and_readers_keep_blocked_members() {
    let (conn, _d) = seed();
    let conv = room(&conn, &[AUTHOR, PARTICIPANT, OUTSIDER]);
    post(&conn, conv, "сводка");
    exec(
        &conn,
        "UPDATE users SET is_active = 0 WHERE id = ?1",
        OUTSIDER,
    );
    let repo = SqliteImRepository;
    let want = vec![AUTHOR, PARTICIPANT, OUTSIDER];
    let list = repo.member_list_on(&conn, conv).unwrap();
    assert_eq!(ids(&list, |r| r.user_id), want);
    let unread = repo.message_unread_on(&conn, conv, 1, None, 50).unwrap();
    assert_eq!(ids(&unread, |r| r.0), want);
}

#[test]
fn everyone_reaction_to_exited_owner_is_not_stored_or_listed() {
    let (conn, _d) = seed();
    let conv = everyone(&conn);
    let msg = post(&conn, conv, "сводка"); // автор - PARTICIPANT
    let window = member_window(0, None);
    react_on(&conn, conv, msg, AUTHOR, "👍", true, &window, NOW).unwrap();
    assert_eq!(
        reactions_unread_list_on(&conn, PARTICIPANT, None)
            .unwrap()
            .len(),
        1
    );
    hide(&conn, conv, PARTICIPANT);
    assert!(reactions_unread_list_on(&conn, PARTICIPANT, None)
        .unwrap()
        .is_empty());
    react_on(&conn, conv, msg, ADMIN, "👍", true, &window, NOW).unwrap();
    let rows: i64 = conn
        .query_row("SELECT COUNT(*) FROM im_reaction_unread", [], |r| r.get(0))
        .unwrap();
    assert_eq!(rows, 1, "вышедшему новая реакция не пишется");
}

#[test]
fn blocking_sweep_does_not_see_everyone_rooms() {
    let (conn, _d) = seed();
    let conv = everyone(&conn);
    let plain = room(&conn, &[AUTHOR, PARTICIPANT]);
    let rooms = SqliteImRepository
        .active_rooms_of_user_on(&conn, AUTHOR)
        .unwrap();
    assert!(
        rooms.contains(&plain) && !rooms.contains(&conv),
        "{rooms:?}"
    );
}
