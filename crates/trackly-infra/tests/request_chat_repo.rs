//! Integration test: `repos::request_chat` - прочтение, события, непрочитанное
//! (Phase 56 Plan 02, RCH-03, RCH-05). Только вымышленные данные.

use rusqlite::Connection;
use tempfile::TempDir;

use trackly_infra::db::migrations;
use trackly_infra::db::pragmas::apply_writer_pragmas;
use trackly_infra::repos::request_chat::{
    advance_events_read_on, events_cursor_on, legacy_unread_summary_on, list_attachment_audit_on,
    list_events_on, max_audit_id_on, migrated_flag_on, request_unread_count_on,
    set_migrated_flag_on, split_read, unread_summary_on,
};

const NOW: i64 = 1_700_000_000;

const ADMIN: i64 = 1;
/// Автор заявок 1, 3, 4.
const PETROV: i64 = 2;
/// Автор заявки 2.
const SIDOROV: i64 = 3;

/// Беседа заявки `r` имеет id `100 + r`: числа заявок и бесед не совпадают.
const CONV: i64 = 100;

/// Заявки: 1 (Петров), 2 (Сидоров), 3 `ad_register`, 4 удалена. Беседы есть у
/// всех четырёх, чтобы исключение проверялось условием, а не отсутствием беседы.
fn fresh_db() -> (Connection, TempDir) {
    let dir = TempDir::new().expect("tempdir");
    let mut conn = Connection::open(dir.path().join("request-chat.db")).expect("open");
    apply_writer_pragmas(&conn).expect("pragmas");
    migrations::run(&mut conn).expect("migrate");
    conn.execute_batch(&format!(
        "INSERT INTO users (id, login, full_name, role, created_at_utc, updated_at_utc) VALUES
           ({ADMIN}, 'ivanov', 'Иванов И.И.', 'admin', {NOW}, {NOW}),
           ({PETROV}, 'petrov', 'Петров П.П.', 'employee', {NOW}, {NOW}),
           ({SIDOROV}, 'sidorov', 'Сидоров С.С.', 'employee', {NOW}, {NOW});
         INSERT INTO requests (id, request_type, status, requested_by_user_id, description,
                               created_at_utc, updated_at_utc, deleted_at_utc) VALUES
           (1, 'free_form', 'open', {PETROV}, 'вопрос', {NOW}, {NOW}, NULL),
           (2, 'free_form', 'open', {SIDOROV}, 'вопрос', {NOW}, {NOW}, NULL),
           (3, 'ad_register', 'open', {PETROV}, 'учётка', {NOW}, {NOW}, NULL),
           (4, 'free_form', 'open', {PETROV}, 'удалена', {NOW}, {NOW}, {NOW});
         INSERT INTO im_conversations (id, kind, request_id, created_by_user_id, created_at_utc)
           SELECT {CONV} + id, 'request', id, requested_by_user_id, {NOW} FROM requests;"
    ))
    .expect("seed");
    set_baseline(&conn, 0);
    (conn, dir)
}

fn set_baseline(c: &Connection, v: i64) {
    let n = c
        .execute(
            "UPDATE app_settings SET value = ?1 WHERE key = 'chat_unread_baseline_audit_id'",
            [v.to_string()],
        )
        .unwrap();
    assert_eq!(n, 1);
}

/// Сообщение в конец беседы заявки; возвращает `(id, seq)`.
fn msg(c: &Connection, req: i64, author: Option<i64>, legacy: Option<i64>) -> (i64, i64) {
    msg_kind(c, req, author, legacy, "text")
}

fn msg_kind(
    c: &Connection,
    req: i64,
    author: Option<i64>,
    legacy: Option<i64>,
    kind: &str,
) -> (i64, i64) {
    let seq: i64 = c
        .query_row(
            "UPDATE im_conversations SET last_seq = last_seq + 1 WHERE id = ?1 RETURNING last_seq",
            [CONV + req],
            |r| r.get(0),
        )
        .unwrap();
    c.execute(
        "INSERT INTO im_messages (conversation_id, seq, rev, kind, author_user_id, body_json,
                                  body_text, created_at_utc, legacy_chat_id)
         VALUES (?1, ?2, ?2, ?3, ?4, '{}', 'текст', ?5, ?6)",
        rusqlite::params![CONV + req, seq, kind, author, NOW, legacy],
    )
    .unwrap();
    (c.last_insert_rowid(), seq)
}

fn audit(c: &Connection, req: i64, action: &str, user: Option<i64>, payload: Option<&str>) -> i64 {
    audit_at(c, "request", req, action, user, payload, NOW)
}

fn audit_at(
    c: &Connection,
    entity: &str,
    id: i64,
    action: &str,
    user: Option<i64>,
    payload: Option<&str>,
    at: i64,
) -> i64 {
    c.execute(
        "INSERT INTO audit_log (entity_type, entity_id, action, user_id, payload_json,
                                created_at_utc) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![entity, id, action, user, payload, at],
    )
    .unwrap();
    c.last_insert_rowid()
}

fn set_cursor(c: &Connection, req: i64, user: i64, seq: i64) {
    c.execute(
        "INSERT INTO im_reader_state (conversation_id, user_id, last_read_seq) VALUES (?1, ?2, ?3)
         ON CONFLICT DO UPDATE SET last_read_seq = excluded.last_read_seq",
        [CONV + req, user, seq],
    )
    .unwrap();
}

fn mark_message(c: &Connection, message: i64, user: i64) {
    c.execute(
        "INSERT INTO im_message_reads (message_id, user_id) VALUES (?1, ?2)",
        [message, user],
    )
    .unwrap();
}

/// Оба счётчика заявки 1 без событий обязаны совпасть.
fn unread_1(c: &Connection, user: i64) -> i64 {
    let one = request_unread_count_on(c, CONV + 1, user).unwrap();
    let summary = unread_summary_on(c, user, true)
        .unwrap()
        .into_iter()
        .find(|(id, _)| *id == 1)
        .map_or(0, |(_, n)| n);
    assert_eq!(one, summary, "счётчики разошлись");
    one
}

// ------------------------------------------------------------------ split_read

#[test]
fn split_read_empty() {
    assert_eq!(split_read(&[]), (0, vec![]));
}

#[test]
fn split_read_everything_read_covers_trailing_own() {
    let rows = [
        (1, 11, true, true),
        (2, 12, true, true),
        (3, 13, false, false),
    ];
    assert_eq!(split_read(&rows), (3, vec![]));
}

#[test]
fn split_read_hole_in_the_middle() {
    let rows = [
        (1, 11, true, true),
        (2, 12, true, false),
        (3, 13, true, true),
        (4, 14, true, false),
        (5, 15, true, true),
    ];
    assert_eq!(split_read(&rows), (1, vec![13, 15]));
}

#[test]
fn split_read_own_between_foreign() {
    let rows = [
        (1, 11, false, false),
        (2, 12, true, true),
        (3, 13, false, false),
        (4, 14, true, false),
        (5, 15, false, true),
        (6, 16, true, true),
    ];
    // Своё перед непрочитанным входит в префикс, своё выше курсора не перечисляется.
    assert_eq!(split_read(&rows), (3, vec![16]));
}

#[test]
fn split_read_first_foreign_unread_second_read() {
    let rows = [(1, 11, true, false), (2, 12, true, true)];
    assert_eq!(split_read(&rows), (0, vec![12]));
}

#[test]
fn split_read_without_read_foreign_gives_no_cursor() {
    let own = [(1, 11, false, false), (2, 12, false, false)];
    assert_eq!(split_read(&own), (0, vec![]));
    let own_then_unread = [(1, 11, false, false), (2, 12, true, false)];
    assert_eq!(split_read(&own_then_unread), (0, vec![]));
}

// ------------------------------------------------------------ признак переноса

#[test]
fn migrated_flag_roundtrip() {
    let (c, _g) = fresh_db();
    assert!(!migrated_flag_on(&c).unwrap());
    set_migrated_flag_on(&c, NOW).unwrap();
    assert!(migrated_flag_on(&c).unwrap());
    set_migrated_flag_on(&c, NOW + 1).unwrap();
    assert!(migrated_flag_on(&c).unwrap());
    c.execute(
        "UPDATE app_settings SET value = '0' WHERE key = 'request_chat_im_migrated'",
        [],
    )
    .unwrap();
    assert!(!migrated_flag_on(&c).unwrap());
}

// ---------------------------------------------------- непрочитанные сообщения

#[test]
fn unread_parts_of_one_legacy_message_count_once() {
    let (c, _g) = fresh_db();
    let (_, first) = msg(&c, 1, Some(ADMIN), Some(77));
    msg(&c, 1, Some(ADMIN), Some(77));
    assert_eq!(unread_1(&c, PETROV), 1, "обе части не прочитаны");
    set_cursor(&c, 1, PETROV, first);
    assert_eq!(unread_1(&c, PETROV), 1, "прочитана первая часть");
    msg(&c, 1, Some(ADMIN), None);
    msg(&c, 1, Some(ADMIN), None);
    assert_eq!(
        unread_1(&c, PETROV),
        3,
        "новые сообщения считаются по одному"
    );
}

#[test]
fn unread_new_message_id_does_not_collide_with_legacy_id() {
    let (c, _g) = fresh_db();
    let (id, _) = msg(&c, 1, Some(ADMIN), None);
    // Старое сообщение, чей id равен id нового.
    msg(&c, 1, Some(ADMIN), Some(id));
    assert_eq!(unread_1(&c, PETROV), 2);
}

#[test]
fn unread_null_author_counts_and_own_does_not() {
    let (c, _g) = fresh_db();
    msg(&c, 1, Some(PETROV), None);
    assert_eq!(unread_1(&c, PETROV), 0);
    msg(&c, 1, None, None);
    assert_eq!(unread_1(&c, PETROV), 1);
    assert_eq!(unread_1(&c, ADMIN), 2);
}

#[test]
fn unread_respects_cursor_and_message_reads_of_this_user_only() {
    let (c, _g) = fresh_db();
    let (_, first) = msg(&c, 1, Some(ADMIN), None);
    let (_, _) = msg(&c, 1, Some(ADMIN), None);
    let (third, _) = msg(&c, 1, Some(ADMIN), None);
    set_cursor(&c, 1, PETROV, first);
    mark_message(&c, third, SIDOROV);
    assert_eq!(unread_1(&c, PETROV), 2);
    mark_message(&c, third, PETROV);
    assert_eq!(unread_1(&c, PETROV), 1);
    assert_eq!(unread_1(&c, SIDOROV), 2);
}

#[test]
fn unread_skips_deleted_purged_and_system_rows() {
    let (c, _g) = fresh_db();
    let (deleted, _) = msg(&c, 1, Some(ADMIN), None);
    let (purged, _) = msg(&c, 1, Some(ADMIN), None);
    msg_kind(&c, 1, None, None, "system");
    msg(&c, 1, Some(ADMIN), None);
    assert_eq!(unread_1(&c, PETROV), 3);
    c.execute(
        "UPDATE im_messages SET deleted_at_utc = ?1 WHERE id = ?2",
        [NOW, deleted],
    )
    .unwrap();
    assert_eq!(unread_1(&c, PETROV), 2);
    c.execute(
        "UPDATE im_messages SET purged_at_utc = ?1 WHERE id = ?2",
        [NOW, purged],
    )
    .unwrap();
    assert_eq!(unread_1(&c, PETROV), 1);
}

#[test]
fn unread_count_of_missing_conversation_is_zero() {
    let (c, _g) = fresh_db();
    assert_eq!(request_unread_count_on(&c, 999, PETROV).unwrap(), 0);
}

#[test]
fn unread_visibility_staff_employee_participant() {
    let (c, _g) = fresh_db();
    for req in 1..=4 {
        msg(&c, req, Some(ADMIN), None);
        audit(&c, req, "update", Some(ADMIN), None);
    }
    // Персонал: все живые заявки с перепиской; ad_register и удалённая - нет.
    assert_eq!(
        unread_summary_on(&c, SIDOROV, true).unwrap(),
        [(1, 2), (2, 2)]
    );
    assert_eq!(unread_summary_on(&c, SIDOROV, false).unwrap(), [(2, 2)]);
    assert_eq!(unread_summary_on(&c, PETROV, false).unwrap(), [(1, 2)]);
    c.execute(
        "INSERT INTO request_participants (request_id, user_id, joined_at_utc) VALUES (1, ?1, ?2)",
        [SIDOROV, NOW],
    )
    .unwrap();
    assert_eq!(
        unread_summary_on(&c, SIDOROV, false).unwrap(),
        [(1, 2), (2, 2)]
    );
}

// --------------------------------------------------------------------- события

#[test]
fn events_lists_filter_order_and_split_attachments() {
    let (c, _g) = fresh_db();
    // Записана первой, но случилась позже.
    let late = audit_at(
        &c,
        "request",
        1,
        "custom:complete",
        Some(ADMIN),
        None,
        NOW + 9,
    );
    let early = audit(&c, 1, "update", Some(ADMIN), Some("{\"to\":\"x\"}"));
    audit(&c, 1, "list", Some(ADMIN), None);
    audit(&c, 1, "get", Some(ADMIN), None);
    audit(
        &c,
        1,
        "custom:something",
        Some(ADMIN),
        Some("{\"message_id\": 5}"),
    );
    audit(&c, 2, "update", Some(ADMIN), None);
    audit_at(&c, "device", 1, "update", Some(ADMIN), None, NOW);
    let file = audit(
        &c,
        1,
        "custom:attachment_added",
        None,
        Some("{\"attachment_id\":7}"),
    );
    audit(
        &c,
        1,
        "custom:attachment_added",
        Some(ADMIN),
        Some("{\"attachment_id\":8,\"message_id\":5}"),
    );

    let events = list_events_on(&c, 1).unwrap();
    assert_eq!(
        events.iter().map(|e| e.audit_id).collect::<Vec<_>>(),
        [early, late]
    );
    assert_eq!(events[0].action, "update");
    assert_eq!(events[0].user_name.as_deref(), Some("Иванов И.И."));
    assert_eq!(events[0].payload_json.as_deref(), Some("{\"to\":\"x\"}"));
    assert_eq!(events[1].created_at_utc, NOW + 9);

    let files = list_attachment_audit_on(&c, 1).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].audit_id, Some(file));
    assert_eq!(files[0].action, "custom:attachment_added");
    assert_eq!(files[0].user_id, None);

    // Счётчик и предел курсора смотрят на то же множество: два события и файл.
    assert_eq!(unread_summary_on(&c, PETROV, false).unwrap(), [(1, 3)]);
    assert_eq!(max_audit_id_on(&c, 1).unwrap(), file);
}

#[test]
fn events_own_and_message_marker_do_not_count() {
    let (c, _g) = fresh_db();
    audit(&c, 1, "update", Some(PETROV), None);
    audit(
        &c,
        1,
        "custom:attachment_added",
        Some(ADMIN),
        Some("{\"message_id\": 5}"),
    );
    assert!(unread_summary_on(&c, PETROV, false).unwrap().is_empty());
    // Событие без пользователя - чужое.
    audit(&c, 1, "update", None, None);
    assert_eq!(unread_summary_on(&c, PETROV, false).unwrap(), [(1, 1)]);
}

#[test]
fn events_do_not_enter_message_count() {
    let (c, _g) = fresh_db();
    audit(&c, 1, "update", Some(ADMIN), None);
    msg(&c, 1, Some(ADMIN), None);
    assert_eq!(unread_summary_on(&c, PETROV, false).unwrap(), [(1, 2)]);
    assert_eq!(request_unread_count_on(&c, CONV + 1, PETROV).unwrap(), 1);
}

#[test]
fn events_cursor_null_means_baseline() {
    let (c, _g) = fresh_db();
    let a = audit(&c, 1, "update", Some(ADMIN), None);
    audit(&c, 1, "update", Some(ADMIN), None);
    set_baseline(&c, a);
    assert_eq!(events_cursor_on(&c, CONV + 1, PETROV).unwrap(), a);
    assert_eq!(unread_summary_on(&c, PETROV, false).unwrap(), [(1, 1)]);
    // Строка состояния есть, курсора событий в ней нет.
    set_cursor(&c, 1, PETROV, 0);
    assert_eq!(events_cursor_on(&c, CONV + 1, PETROV).unwrap(), a);
    assert_eq!(unread_summary_on(&c, PETROV, false).unwrap(), [(1, 1)]);
}

#[test]
fn events_cursor_is_monotonic_and_capped() {
    let (c, _g) = fresh_db();
    let first = audit(&c, 1, "update", Some(ADMIN), None);
    let last = audit(&c, 1, "update", Some(ADMIN), None);
    // Всё, что новее, в чате этой заявки не показывается.
    audit(&c, 1, "get", Some(ADMIN), None);
    audit(
        &c,
        1,
        "custom:something",
        Some(ADMIN),
        Some("{\"message_id\": 5}"),
    );
    audit(&c, 2, "update", Some(ADMIN), None);
    set_cursor(&c, 1, PETROV, 4);
    let conv = CONV + 1;

    assert!(advance_events_read_on(&c, conv, PETROV, first).unwrap());
    assert_eq!(unread_summary_on(&c, PETROV, false).unwrap(), [(1, 1)]);
    assert!(advance_events_read_on(&c, conv, PETROV, i64::MAX).unwrap());
    assert_eq!(events_cursor_on(&c, conv, PETROV).unwrap(), last);
    assert!(!advance_events_read_on(&c, conv, PETROV, i64::MAX).unwrap());
    assert!(!advance_events_read_on(&c, conv, PETROV, first).unwrap());
    assert_eq!(events_cursor_on(&c, conv, PETROV).unwrap(), last);

    // Следующее событие после «завышенной» отметки остаётся непрочитанным.
    audit(&c, 1, "update", Some(ADMIN), None);
    assert_eq!(unread_summary_on(&c, PETROV, false).unwrap(), [(1, 1)]);

    // Курсор сообщений и чужие отметки не затронуты.
    let seq: i64 = c
        .query_row(
            "SELECT last_read_seq FROM im_reader_state WHERE conversation_id = ?1 AND user_id = ?2",
            [conv, PETROV],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(seq, 4);
    assert_eq!(events_cursor_on(&c, conv, ADMIN).unwrap(), 0);
}

#[test]
fn events_cursor_does_not_fall_below_baseline_or_move_without_access() {
    let (c, _g) = fresh_db();
    let a = audit(&c, 1, "update", Some(ADMIN), None);
    let b = audit(&c, 1, "update", Some(ADMIN), None);
    set_baseline(&c, b);
    assert!(!advance_events_read_on(&c, CONV + 1, PETROV, a).unwrap());
    set_baseline(&c, 0);
    // Посторонний, удалённая заявка, ad_register, нет беседы.
    assert!(!advance_events_read_on(&c, CONV + 1, SIDOROV, b).unwrap());
    audit(&c, 3, "update", Some(ADMIN), None);
    audit(&c, 4, "update", Some(ADMIN), None);
    for conv in [CONV + 3, CONV + 4, 999] {
        assert!(!advance_events_read_on(&c, conv, PETROV, i64::MAX).unwrap());
    }
    let n: i64 = c
        .query_row("SELECT COUNT(*) FROM im_reader_state", [], |r| r.get(0))
        .unwrap();
    assert_eq!(n, 0);
}

#[test]
fn max_audit_id_without_events_is_zero() {
    let (c, _g) = fresh_db();
    assert_eq!(max_audit_id_on(&c, 1).unwrap(), 0);
}

// ------------------------------------------------------------- старые счётчики

#[test]
fn legacy_summary_counts_old_tables_only() {
    let (c, _g) = fresh_db();
    c.execute_batch(&format!(
        "INSERT INTO chat_messages (id, request_id, author_user_id, body, created_at_utc) VALUES
           (5, 1, {ADMIN}, 'а', {NOW}), (6, 1, NULL, 'б', {NOW}), (7, 1, {PETROV}, 'в', {NOW}),
           (8, 2, {ADMIN}, 'г', {NOW}), (9, 3, {ADMIN}, 'д', {NOW}), (10, 4, {ADMIN}, 'е', {NOW});"
    ))
    .unwrap();
    let a = audit(&c, 1, "update", Some(ADMIN), None);
    audit(&c, 1, "update", Some(ADMIN), None);
    // Новая модель на старый счётчик не влияет.
    msg(&c, 2, Some(ADMIN), None);
    assert_eq!(
        legacy_unread_summary_on(&c, PETROV, false).unwrap(),
        [(1, 4)]
    );
    assert_eq!(
        legacy_unread_summary_on(&c, PETROV, true).unwrap(),
        [(1, 4), (2, 1)]
    );
    c.execute(
        "INSERT INTO chat_reads VALUES (?1, 1, 5, ?2, ?3)",
        [PETROV, a, NOW],
    )
    .unwrap();
    assert_eq!(
        legacy_unread_summary_on(&c, PETROV, false).unwrap(),
        [(1, 2)]
    );
}
