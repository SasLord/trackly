//! Тесты композитных операций состава/ролей/архива (Phase 47 Plan 05).
//! Только вымышленные данные.

use rusqlite::Connection;
use trackly_core::error::AppError;
use trackly_infra::repos::im_ops::{
    add_members_on, archive_if_empty_on, create_room_on, detach_user_on, dialog_effects_of_user_on,
    leave_on, open_dialog_on, remove_member_on, require_active_caller_on, transfer_author_on,
};
use trackly_infra::repos::SqliteImRepository;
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
    iv: i64,
    pe: i64,
    si: i64,
    ku: i64,
    or: i64,
}

fn env() -> Env {
    let (conn, dir) = test_db();
    let iv = seed(&conn, "ivanov", "Иванов И.И.", 1, 0);
    let pe = seed(&conn, "petrov", "Петров П.П.", 1, 0);
    let si = seed(&conn, "sidorova", "Сидорова А.В.", 1, 0);
    let ku = seed(&conn, "kuznetsov", "Кузнецов К.К.", 1, 0);
    let or = seed(&conn, "orlova", "Орлова О.О.", 1, 0);
    Env {
        conn,
        _dir: dir,
        iv,
        pe,
        si,
        ku,
        or,
    }
}

fn msgs(conn: &Connection, conv: i64) -> Vec<(String, String)> {
    let mut st = conn
        .prepare("SELECT kind, body_text FROM im_messages WHERE conversation_id = ?1 ORDER BY seq")
        .unwrap();
    st.query_map([conv], |r| Ok((r.get(0)?, r.get(1)?)))
        .unwrap()
        .map(Result::unwrap)
        .collect()
}

fn texts(conn: &Connection, conv: i64) -> Vec<String> {
    msgs(conn, conv).into_iter().map(|m| m.1).collect()
}

fn assert_one_author(conn: &Connection, conv: i64) {
    let n: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM im_members WHERE conversation_id = ?1 \
             AND role = 'creator' AND left_at_utc IS NULL",
            [conv],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(n, 1, "ровно один действующий Автор");
}

fn role(conn: &Connection, conv: i64, u: i64) -> String {
    conn.query_row(
        "SELECT role FROM im_members WHERE conversation_id = ?1 AND user_id = ?2",
        [conv, u],
        |r| r.get(0),
    )
    .unwrap()
}

fn is_validation(e: &AppError) -> bool {
    matches!(e, AppError::Validation { .. })
}

fn room(e: &Env, members: &[i64]) -> i64 {
    create_room_on(&e.conn, e.iv, "Отдел", members, NOW)
        .unwrap()
        .0
}

#[test]
fn create_room_texts_order_dedupe_and_read_marks() {
    let e = env();
    let (conv, fx) = create_room_on(
        &e.conn,
        e.iv,
        "  Отдел снабжения ",
        &[e.pe, e.si, e.iv, e.pe],
        NOW,
    )
    .unwrap();
    assert_eq!(
        texts(&e.conn, conv),
        vec![
            "Комната «Отдел снабжения» создана · Автор: Иванов И.И.",
            "В комнату добавлен участник: Петров П.П.",
            "В комнату добавлен участник: Сидорова А.В.",
        ]
    );
    assert_eq!(fx.rev, 3);
    assert_eq!(fx.recipients.len(), 3);
    let (kind, author, client): (String, Option<i64>, Option<String>) = e
        .conn
        .query_row(
            "SELECT kind, author_user_id, client_msg_id FROM im_messages WHERE seq = 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .unwrap();
    assert_eq!((kind.as_str(), author, client), ("system", None, None));
    let unread: i64 = e
        .conn
        .query_row(
            "SELECT COUNT(*) FROM im_members WHERE conversation_id = ?1 AND last_read_seq <> 3",
            [conv],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(unread, 0);
    assert_eq!(role(&e.conn, conv, e.iv), "creator");
    assert_one_author(&e.conn, conv);
}

#[test]
fn create_room_validation() {
    let e = env();
    let off = seed(&e.conn, "off", "Отключённый О.О.", 0, 0);
    let sys = seed(&e.conn, "sys", "Система", 1, 1);
    assert!(is_validation(
        &create_room_on(&e.conn, e.iv, "   ", &[], NOW).unwrap_err()
    ));
    assert!(is_validation(
        &create_room_on(&e.conn, e.iv, "Х", &[off], NOW).unwrap_err()
    ));
    assert!(is_validation(
        &create_room_on(&e.conn, e.iv, "Х", &[sys], NOW).unwrap_err()
    ));
    assert!(is_validation(
        &create_room_on(&e.conn, e.iv, "Х", &[9999], NOW).unwrap_err()
    ));
    let many: Vec<i64> = (0..201).map(|i| 10_000 + i).collect();
    assert!(is_validation(
        &create_room_on(&e.conn, e.iv, "Х", &many, NOW).unwrap_err()
    ));
}

#[test]
fn dialog_is_idempotent_and_rejects_self() {
    let e = env();
    let (a, created) = open_dialog_on(&e.conn, e.iv, e.pe, NOW).unwrap();
    assert!(created);
    let (b, created2) = open_dialog_on(&e.conn, e.pe, e.iv, NOW).unwrap();
    assert_eq!((a, false), (b, created2));
    assert!(msgs(&e.conn, a).is_empty());
    assert_eq!(SqliteImRepository.last_seq_on(&e.conn, a).unwrap(), 0);
    assert!(is_validation(
        &open_dialog_on(&e.conn, e.iv, e.iv, NOW).unwrap_err()
    ));
    let off = seed(&e.conn, "off", "Отключённый О.О.", 0, 0);
    assert!(matches!(
        open_dialog_on(&e.conn, e.iv, off, NOW).unwrap_err(),
        AppError::NotFound { .. }
    ));
}

#[test]
fn add_members_rules() {
    let e = env();
    let conv = room(&e, &[e.pe]);
    // не Автор
    assert!(matches!(
        add_members_on(&e.conn, e.pe, conv, &[e.si], NOW).unwrap_err(),
        AppError::Forbidden
    ));
    // не участник
    assert!(matches!(
        add_members_on(&e.conn, e.ku, conv, &[e.si], NOW).unwrap_err(),
        AppError::NotFound { .. }
    ));
    // диалог
    let (d, _) = open_dialog_on(&e.conn, e.iv, e.pe, NOW).unwrap();
    assert!(is_validation(
        &add_members_on(&e.conn, e.iv, d, &[e.si], NOW).unwrap_err()
    ));
    // уже активный пропускается, никого не добавлено → None
    let before = msgs(&e.conn, conv).len();
    assert!(add_members_on(&e.conn, e.iv, conv, &[e.pe], NOW)
        .unwrap()
        .is_none());
    assert_eq!(msgs(&e.conn, conv).len(), before);
    // новый
    let fx = add_members_on(&e.conn, e.iv, conv, &[e.si], NOW)
        .unwrap()
        .unwrap();
    assert!(fx.recipients.contains(&e.si));
    assert_eq!(
        texts(&e.conn, conv).last().unwrap(),
        "В комнату добавлен участник: Сидорова А.В."
    );
    assert_one_author(&e.conn, conv);
}

#[test]
fn remove_member_rules_and_order() {
    let e = env();
    let conv = room(&e, &[e.pe, e.si]);
    assert!(matches!(
        remove_member_on(&e.conn, e.pe, conv, e.si, NOW).unwrap_err(),
        AppError::Forbidden
    ));
    assert!(is_validation(
        &remove_member_on(&e.conn, e.iv, conv, e.iv, NOW).unwrap_err()
    ));
    assert!(matches!(
        remove_member_on(&e.conn, e.iv, conv, e.ku, NOW).unwrap_err(),
        AppError::NotFound { .. }
    ));
    let fx = remove_member_on(&e.conn, e.iv, conv, e.si, NOW).unwrap();
    assert!(!fx.recipients.contains(&e.si));
    let last = texts(&e.conn, conv).last().cloned().unwrap();
    assert_eq!(last, "Из комнаты исключён участник: Сидорова А.В.");
    let row = SqliteImRepository
        .member_row_on(&e.conn, conv, e.si)
        .unwrap()
        .unwrap();
    // left_seq = seq собственной строки выхода (уходящий её видит)
    assert_eq!(row.left_seq, Some(fx.rev));
    assert_eq!(row.left_seq, Some(4));
    assert_one_author(&e.conn, conv);
}

#[test]
fn removed_cannot_return_by_themselves_and_author_returns_with_history() {
    let e = env();
    let conv = room(&e, &[e.pe, e.si]);
    remove_member_on(&e.conn, e.iv, conv, e.si, NOW).unwrap();
    // исключённый не Автор и не участник → вернуться нельзя
    assert!(add_members_on(&e.conn, e.si, conv, &[e.si], NOW).is_err());
    let later = NOW + 500;
    let fx = add_members_on(&e.conn, e.iv, conv, &[e.si], later)
        .unwrap()
        .unwrap();
    let row = SqliteImRepository
        .member_row_on(&e.conn, conv, e.si)
        .unwrap()
        .unwrap();
    assert_eq!(row.visible_from_seq, 0, "вся история");
    assert_eq!(row.left_at_utc, None);
    assert_eq!(row.last_read_seq, fx.rev);
    let joined: i64 = e
        .conn
        .query_row(
            "SELECT joined_at_utc FROM im_members WHERE conversation_id = ?1 AND user_id = ?2",
            [conv, e.si],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(joined, later);
    assert_one_author(&e.conn, conv);
}

#[test]
fn leave_regular_member_keeps_author() {
    let e = env();
    let conv = room(&e, &[e.pe, e.si]);
    let fx = leave_on(&e.conn, e.pe, conv, NOW + 1).unwrap();
    assert_eq!(
        texts(&e.conn, conv).last().unwrap(),
        "Комнату покинул участник: Петров П.П."
    );
    let row = SqliteImRepository
        .member_row_on(&e.conn, conv, e.pe)
        .unwrap()
        .unwrap();
    assert_eq!(
        row.left_seq,
        Some(fx.rev),
        "left_seq включает строку выхода"
    );
    assert_eq!(role(&e.conn, conv, e.iv), "creator");
    assert_one_author(&e.conn, conv);
}

#[test]
fn leave_author_passes_role_to_oldest_after_leave_line() {
    let e = env();
    let conv = room(&e, &[e.pe, e.si]);
    // Сидорова вошла раньше Петрова
    e.conn
        .execute(
            "UPDATE im_members SET joined_at_utc = ?3 WHERE conversation_id = ?1 AND user_id = ?2",
            rusqlite::params![conv, e.si, NOW - 100],
        )
        .unwrap();
    let fx = leave_on(&e.conn, e.iv, conv, NOW + 1).unwrap();
    let t = texts(&e.conn, conv);
    assert_eq!(t[t.len() - 2], "Комнату покинул участник: Иванов И.И.");
    assert_eq!(t[t.len() - 1], "Новый Автор: Сидорова А.В.");
    assert_eq!(role(&e.conn, conv, e.si), "creator");
    assert_eq!(role(&e.conn, conv, e.iv), "member");
    assert_eq!(fx.rev, 5);
    let row = SqliteImRepository
        .member_row_on(&e.conn, conv, e.iv)
        .unwrap()
        .unwrap();
    assert_eq!(
        row.left_seq,
        Some(4),
        "уходящий видит строку выхода, но не «Новый Автор»"
    );
    assert_one_author(&e.conn, conv);
}

#[test]
fn successor_tie_breaks_by_min_user_id() {
    let e = env();
    let conv = room(&e, &[e.si, e.pe]); // одна секунда у всех
    leave_on(&e.conn, e.iv, conv, NOW + 1).unwrap();
    let min = e.pe.min(e.si);
    assert_eq!(role(&e.conn, conv, min), "creator");
    assert_one_author(&e.conn, conv);
}

#[test]
fn leave_last_member_archives_room() {
    let e = env();
    let conv = room(&e, &[]);
    leave_on(&e.conn, e.iv, conv, NOW + 1).unwrap();
    let t = texts(&e.conn, conv);
    assert_eq!(t[t.len() - 2], "Комнату покинул участник: Иванов И.И.");
    assert_eq!(t[t.len() - 1], "Комната перенесена в архив");
    let arch = SqliteImRepository
        .conversation_row_on(&e.conn, conv)
        .unwrap()
        .unwrap()
        .archived_at_utc;
    assert!(arch.is_some());
    // повторно не архивируется
    assert!(archive_if_empty_on(&e.conn, conv, NOW + 2)
        .unwrap()
        .is_none());
}

#[test]
fn leave_rejects_dialog_stranger_and_already_left() {
    let e = env();
    let (d, _) = open_dialog_on(&e.conn, e.iv, e.pe, NOW).unwrap();
    assert!(is_validation(&leave_on(&e.conn, e.iv, d, NOW).unwrap_err()));
    let conv = room(&e, &[e.pe]);
    assert!(matches!(
        leave_on(&e.conn, e.ku, conv, NOW).unwrap_err(),
        AppError::NotFound { .. }
    ));
    leave_on(&e.conn, e.pe, conv, NOW).unwrap();
    assert!(matches!(
        leave_on(&e.conn, e.pe, conv, NOW).unwrap_err(),
        AppError::NotFound { .. }
    ));
}

#[test]
fn transfer_author_demotes_before_promoting() {
    let e = env();
    let conv = room(&e, &[e.pe, e.si]);
    let fx = transfer_author_on(&e.conn, e.iv, conv, e.pe, NOW + 1).unwrap();
    assert_eq!(
        texts(&e.conn, conv).last().unwrap(),
        "Роль Автора передана: Петров П.П."
    );
    assert_eq!(role(&e.conn, conv, e.pe), "creator");
    assert_eq!(role(&e.conn, conv, e.iv), "member");
    assert!(
        fx.recipients.contains(&e.iv),
        "бывший Автор остаётся участником"
    );
    assert_one_author(&e.conn, conv);
    // старый Автор больше не Автор
    assert!(matches!(
        transfer_author_on(&e.conn, e.iv, conv, e.si, NOW + 2).unwrap_err(),
        AppError::Forbidden
    ));
    assert!(is_validation(
        &transfer_author_on(&e.conn, e.pe, conv, e.pe, NOW + 2).unwrap_err()
    ));
    assert!(matches!(
        transfer_author_on(&e.conn, e.pe, conv, e.ku, NOW + 2).unwrap_err(),
        AppError::NotFound { .. }
    ));
}

#[test]
fn detach_author_orders_disabled_then_new_author_and_skips_dialogs() {
    let e = env();
    let conv = room(&e, &[e.pe]);
    let (d, _) = open_dialog_on(&e.conn, e.iv, e.ku, NOW).unwrap();
    e.conn
        .execute("UPDATE users SET is_active = 0 WHERE id = ?1", [e.iv])
        .unwrap();
    let fx = detach_user_on(&e.conn, e.iv, NOW + 1).unwrap();
    assert_eq!(fx.len(), 1);
    assert_eq!(fx[0].conversation_id, conv);
    let t = texts(&e.conn, conv);
    assert_eq!(t[t.len() - 2], "Участник отключён: Иванов И.И.");
    assert_eq!(t[t.len() - 1], "Новый Автор: Петров П.П.");
    assert_eq!(role(&e.conn, conv, e.pe), "creator");
    assert_one_author(&e.conn, conv);
    let dialog_left: Option<i64> = e
        .conn
        .query_row(
            "SELECT left_at_utc FROM im_members WHERE conversation_id = ?1 AND user_id = ?2",
            [d, e.iv],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(dialog_left, None, "диалог не затронут");
    assert!(detach_user_on(&e.conn, e.or, NOW).unwrap().is_empty());
}

#[test]
fn detach_last_member_archives() {
    let e = env();
    let conv = room(&e, &[]);
    e.conn
        .execute("UPDATE users SET is_active = 0 WHERE id = ?1", [e.iv])
        .unwrap();
    detach_user_on(&e.conn, e.iv, NOW + 1).unwrap();
    let t = texts(&e.conn, conv);
    assert_eq!(t[t.len() - 2], "Участник отключён: Иванов И.И.");
    assert_eq!(t[t.len() - 1], "Комната перенесена в архив");
    let arch = SqliteImRepository
        .conversation_row_on(&e.conn, conv)
        .unwrap()
        .unwrap()
        .archived_at_utc;
    assert!(arch.is_some());
}

#[test]
fn detach_skips_disabled_successor_candidates() {
    let e = env();
    let conv = room(&e, &[e.pe, e.si]);
    e.conn
        .execute(
            "UPDATE users SET is_active = 0 WHERE id IN (?1, ?2)",
            [e.iv, e.pe],
        )
        .unwrap();
    detach_user_on(&e.conn, e.iv, NOW + 1).unwrap();
    assert_eq!(
        role(&e.conn, conv, e.si),
        "creator",
        "отключённый Петров не преемник"
    );
}

#[test]
fn archived_room_rejects_author_ops() {
    let e = env();
    let conv = room(&e, &[e.pe]);
    SqliteImRepository
        .set_archived_on(&e.conn, conv, NOW)
        .unwrap();
    assert!(matches!(
        add_members_on(&e.conn, e.iv, conv, &[e.si], NOW).unwrap_err(),
        AppError::Forbidden
    ));
}

#[test]
fn require_active_caller_rules() {
    let e = env();
    assert!(require_active_caller_on(&e.conn, e.iv).is_ok());
    let off = seed(&e.conn, "off2", "Отключённый Д.Д.", 0, 0);
    assert!(matches!(
        require_active_caller_on(&e.conn, off).unwrap_err(),
        AppError::Unauthorized
    ));
    let del = seed(&e.conn, "del2", "Удалённый У.У.", 1, 0);
    e.conn
        .execute(
            "UPDATE users SET deleted_at_utc = ?1 WHERE id = ?2",
            [NOW, del],
        )
        .unwrap();
    assert!(matches!(
        require_active_caller_on(&e.conn, del).unwrap_err(),
        AppError::Unauthorized
    ));
    assert!(matches!(
        require_active_caller_on(&e.conn, 999_999).unwrap_err(),
        AppError::Unauthorized
    ));
}

#[test]
fn open_dialog_existing_with_disabled_peer_is_returned() {
    let e = env();
    let (d, _) = open_dialog_on(&e.conn, e.iv, e.pe, NOW).unwrap();
    e.conn
        .execute("UPDATE users SET is_active = 0 WHERE id = ?1", [e.pe])
        .unwrap();
    let (again, created) = open_dialog_on(&e.conn, e.iv, e.pe, NOW).unwrap();
    assert_eq!((d, false), (again, created));
    // нового диалога с отключённым нет
    let off = seed(&e.conn, "off3", "Отключённый Т.Т.", 0, 0);
    assert!(matches!(
        open_dialog_on(&e.conn, e.iv, off, NOW).unwrap_err(),
        AppError::NotFound { .. }
    ));
    // отключённый вызывающий
    assert!(matches!(
        open_dialog_on(&e.conn, e.pe, e.iv, NOW).unwrap_err(),
        AppError::Unauthorized
    ));
}

#[test]
fn dialog_effects_go_only_to_eligible_peer_and_do_not_grow_seq() {
    let e = env();
    let (d1, _) = open_dialog_on(&e.conn, e.iv, e.pe, NOW).unwrap();
    let (d2, _) = open_dialog_on(&e.conn, e.iv, e.si, NOW).unwrap();
    let _room = room(&e, &[e.pe]); // комнаты эффектов не дают
    let seq = |c: i64| -> i64 {
        e.conn
            .query_row(
                "SELECT last_seq FROM im_conversations WHERE id = ?1",
                [c],
                |r| r.get(0),
            )
            .unwrap()
    };
    let (s1, s2) = (seq(d1), seq(d2));
    let msgs_before: i64 = e
        .conn
        .query_row("SELECT COUNT(*) FROM im_messages", [], |r| r.get(0))
        .unwrap();
    // Отключаемый iv; собеседник si сам отключён — диалог d2 эффекта не даёт.
    e.conn
        .execute("UPDATE users SET is_active = 0 WHERE id = ?1", [e.iv])
        .unwrap();
    e.conn
        .execute("UPDATE users SET is_active = 0 WHERE id = ?1", [e.si])
        .unwrap();
    let fx = dialog_effects_of_user_on(&e.conn, e.iv).unwrap();
    assert_eq!(fx.len(), 1);
    assert_eq!(fx[0].conversation_id, d1);
    assert_eq!(
        fx[0].recipients,
        vec![e.pe],
        "только собеседник, не отключённый"
    );
    assert_eq!(fx[0].rev, s1);
    assert_eq!((seq(d1), seq(d2)), (s1, s2), "seq не растёт");
    let msgs_after: i64 = e
        .conn
        .query_row("SELECT COUNT(*) FROM im_messages", [], |r| r.get(0))
        .unwrap();
    assert_eq!(msgs_before, msgs_after, "строк не пишется");
    assert!(dialog_effects_of_user_on(&e.conn, e.or).unwrap().is_empty());
}
