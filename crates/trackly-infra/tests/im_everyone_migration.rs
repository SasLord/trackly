//! Integration test: V076 добавляет вид беседы `everyone` и триггеры на `users`,
//! заводящие личное состояние новым и заново активированным пользователям
//! (Phase 55.1 Plan 01, ROOM-02, D-02, D-08, D-10).
//! Только вымышленные данные.

use std::collections::BTreeMap;

use rusqlite::Connection;
use tempfile::TempDir;

use trackly_infra::db::migrations;
use trackly_infra::db::pragmas::apply_writer_pragmas;

const NOW: i64 = 1_700_000_000;
/// Время записи пользователя, отличное от времени создания бесед.
const LATER: i64 = NOW + 500;
/// Беседа с максимальным id, удалённая до обновления.
const DELETED_MAX_ID: i64 = 9;

/// Комната «для всех» с сообщениями.
const EVERYONE: i64 = 20;
/// Вторая комната «для всех», пока пустая (`last_seq = 0`).
const EVERYONE_EMPTY: i64 = 21;
const ROOM: i64 = 22;
const DIALOG: i64 = 23;

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).expect("count")
}

fn strings(conn: &Connection, sql: &str) -> Vec<String> {
    conn.prepare(sql)
        .expect("prepare")
        .query_map([], |r| r.get::<_, String>(0))
        .expect("query")
        .collect::<Result<Vec<_>, _>>()
        .expect("rows")
}

fn open(dir: &TempDir) -> Connection {
    let conn = Connection::open(dir.path().join("everyone-mig.db")).expect("open");
    apply_writer_pragmas(&conn).expect("pragmas");
    conn
}

fn open_at(dir: &TempDir, v: u32) -> Connection {
    let mut conn = open(dir);
    migrations::run_up_to(&mut conn, v).expect("migrate");
    conn
}

fn columns(conn: &Connection, table: &str) -> Vec<String> {
    strings(
        conn,
        &format!("SELECT name FROM pragma_table_info('{table}') ORDER BY cid"),
    )
}

fn dump_table(conn: &Connection, table: &str, cols: &[String]) -> Vec<String> {
    let expr = cols
        .iter()
        .map(|c| format!("quote(\"{c}\")"))
        .collect::<Vec<_>>()
        .join(" || '|' || ");
    strings(conn, &format!("SELECT {expr} FROM \"{table}\" ORDER BY 1"))
}

/// Таблица -> (колонки, строки).
type Dump = BTreeMap<String, (Vec<String>, Vec<String>)>;

/// Все таблицы `im_*`.
fn dump(conn: &Connection) -> Dump {
    strings(
        conn,
        "SELECT name FROM sqlite_master
          WHERE type = 'table' AND name LIKE 'im\\_%' ESCAPE '\\'
          ORDER BY name",
    )
    .into_iter()
    .map(|t| {
        let cols = columns(conn, &t);
        let rows = dump_table(conn, &t, &cols);
        (t, (cols, rows))
    })
    .collect()
}

/// Непустая база на версии 75: все виды бесед, включая беседу заявки, и то,
/// что ссылается на беседы по id.
fn seed_75(conn: &Connection) {
    conn.execute_batch(&format!(
        "INSERT INTO users (id, login, full_name, role, created_at_utc, updated_at_utc) VALUES
           (1, 'ivanov', 'Иванов И.И.', 'admin', {NOW}, {NOW}),
           (2, 'petrov', 'Петров П.П.', 'employee', {NOW}, {NOW});

         INSERT INTO im_conversations
           (id, kind, title, dialog_key, created_by_user_id, created_at_utc, last_seq,
            archived_at_utc, pinned_message_id, pinned_by_user_id, pinned_at_utc,
            request_id) VALUES
           (2, 'dialog', NULL, '1:2', 1, {NOW}, 1, NULL, NULL, NULL, NULL, NULL),
           (3, 'room', 'Старая комната', NULL, 1, {NOW}, 0, {NOW}, NULL, NULL, NULL, NULL),
           (5, 'room', 'Комната с закрепом', NULL, 1, {NOW}, 1, NULL, 11, 1, {NOW}, NULL),
           (6, 'request', NULL, NULL, 2, {NOW}, 0, NULL, NULL, NULL, NULL, 41),
           (7, 'announcement', 'Объявления', NULL, 1, {NOW}, 0, NULL, NULL, NULL, NULL, NULL),
           ({DELETED_MAX_ID}, 'room', 'Удалённая', NULL, 1, {NOW}, 0, NULL, NULL, NULL,
            NULL, NULL);

         INSERT INTO im_members
           (conversation_id, user_id, role, joined_at_utc, visible_from_seq,
            last_read_seq, muted) VALUES
           (2, 1, 'member', {NOW}, 0, 1, 0),
           (2, 2, 'member', {NOW}, 0, 0, 1),
           (5, 1, 'creator', {NOW}, 0, 1, 0);
         INSERT INTO im_reader_state (conversation_id, user_id, last_read_seq)
           VALUES (6, 2, 0);

         INSERT INTO im_messages
           (id, conversation_id, seq, rev, author_user_id, body_json, body_text,
            created_at_utc) VALUES
           (10, 2, 1, 1, 1, '{{}}', 'привет', {NOW}),
           (11, 5, 1, 1, 1, '{{}}', 'закреп', {NOW});
         INSERT INTO im_messages_fts (rowid, body_norm) VALUES (10, 'привет');
         INSERT INTO im_reactions (message_id, user_id, emoji, rev, created_at_utc)
           VALUES (10, 2, '👍', 2, {NOW});
         INSERT INTO im_read_advances (conversation_id, user_id, up_to_seq, at_utc)
           VALUES (2, 1, 1, {NOW});
         INSERT INTO im_message_revisions (message_id, rev, body_json, body_text)
           VALUES (10, 1, '{{}}', 'привет');
         INSERT INTO im_pins (user_id, conversation_id, pinned_at_utc) VALUES (1, 5, {NOW});
         INSERT INTO im_drafts (user_id, conversation_id, body, updated_at_utc)
           VALUES (1, 5, 'черновик', {NOW});
         INSERT INTO im_mention_unread (conversation_id, user_id, message_id, rev)
           VALUES (2, 2, 10, 1);
         INSERT INTO im_moderation_log (at_utc, actor_user_id, via, action, conversation_id)
           VALUES ({NOW}, 1, 'link', 'conv_open', 5);

         DELETE FROM im_conversations WHERE id = {DELETED_MAX_ID};"
    ))
    .expect("seed");
}

fn insert_conv(conn: &Connection, kind: &str) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO im_conversations (kind, created_by_user_id, created_at_utc)
         VALUES (?1, 1, ?2)",
        rusqlite::params![kind, NOW],
    )?;
    Ok(conn.last_insert_rowid())
}

#[test]
fn v076_existing_im_rows_survive_column_for_column() {
    let dir = TempDir::new().unwrap();
    let mut conn = open_at(&dir, 75);
    seed_75(&conn);
    let before = dump(&conn);
    for t in [
        "im_conversations",
        "im_members",
        "im_messages",
        "im_reader_state",
        "im_reactions",
        "im_read_advances",
        "im_pins",
        "im_drafts",
        "im_message_revisions",
        "im_mention_unread",
        "im_moderation_log",
    ] {
        assert!(!before[t].1.is_empty(), "посев пуст: {t}");
    }

    migrations::run_up_to(&mut conn, 76).expect("migrate to 76");

    assert_eq!(dump(&conn), before);
    assert_eq!(count(&conn, "PRAGMA user_version"), 76);
    assert_eq!(
        count(&conn, "SELECT COUNT(*) FROM pragma_foreign_key_check"),
        0
    );
    let err = insert_conv(&conn, "x").unwrap_err().to_string();
    assert!(err.contains("CHECK"), "{err}");
    let err = insert_conv(&conn, "request").unwrap_err().to_string();
    assert!(err.contains("CHECK"), "{err}");
    let err = conn
        .execute(
            "INSERT INTO im_conversations (kind, created_by_user_id, created_at_utc, request_id)
             VALUES ('request', 1, 0, 41)",
            [],
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("UNIQUE"), "{err}");
    // D-02: комнат «для всех» может быть сколько угодно.
    insert_conv(&conn, "everyone").expect("first everyone");
    insert_conv(&conn, "everyone").expect("second everyone");
}

#[test]
fn v076_deleted_max_id_is_not_reused() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 75);
    seed_75(&conn);
    drop(conn);
    // Переоткрытие, как при обновлении приложения.
    let conn = open_at(&dir, 76);
    let id = insert_conv(&conn, "everyone").expect("insert");
    assert!(id > DELETED_MAX_ID, "id {id}");
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM main.sqlite_sequence WHERE name LIKE 'im_conversations%'"
        ),
        1
    );
}

/// База на текущей схеме: обе разновидности `everyone`, обычная комната и
/// диалог, так что «вид как room» и «вид как everyone» различаются.
fn world(dir: &TempDir) -> Connection {
    let mut conn = open(dir);
    migrations::run(&mut conn).expect("migrate");
    conn.execute_batch(&format!(
        "INSERT INTO im_conversations
           (id, kind, title, dialog_key, created_by_user_id, created_at_utc, last_seq) VALUES
           ({EVERYONE}, 'everyone', 'Все', NULL, 1, {NOW}, 7),
           ({EVERYONE_EMPTY}, 'everyone', 'Новости', NULL, 1, {NOW}, 0),
           ({ROOM}, 'room', 'Общая комната', NULL, 1, {NOW}, 4),
           ({DIALOG}, 'dialog', NULL, '1:2', 1, {NOW}, 3);"
    ))
    .expect("conversations");
    conn
}

fn add_user(conn: &Connection, id: i64, active: i64, deleted: Option<i64>, system: i64) {
    conn.execute(
        "INSERT INTO users (id, login, full_name, role, created_at_utc, updated_at_utc,
                            is_active, deleted_at_utc, is_system)
         VALUES (?1, 'user' || ?1, 'Петров П.П.', 'employee', ?2, ?3, ?4, ?5, ?6)",
        rusqlite::params![id, NOW, LATER, active, deleted, system],
    )
    .expect("user");
}

/// Строки состояния пользователя: (беседа, роль, вход, visible_from, курсор).
fn members(conn: &Connection, user: i64) -> Vec<String> {
    strings(
        conn,
        &format!(
            "SELECT conversation_id || '|' || role || '|' || joined_at_utc || '|'
                    || visible_from_seq || '|' || last_read_seq
               FROM im_members WHERE user_id = {user} ORDER BY conversation_id"
        ),
    )
}

/// Продвижения курсора пользователя: (беседа, курсор, synthetic, время).
fn advances(conn: &Connection, user: i64) -> Vec<String> {
    strings(
        conn,
        &format!(
            "SELECT conversation_id || '|' || up_to_seq || '|' || synthetic || '|'
                    || quote(at_utc)
               FROM im_read_advances WHERE user_id = {user} ORDER BY conversation_id"
        ),
    )
}

fn fresh_members() -> Vec<String> {
    vec![
        format!("{EVERYONE}|member|{LATER}|0|7"),
        format!("{EVERYONE_EMPTY}|member|{LATER}|0|0"),
    ]
}

fn fresh_advances() -> Vec<String> {
    vec![format!("{EVERYONE}|7|1|NULL")]
}

#[test]
fn new_active_user_gets_cursor_at_end_of_everyone_rooms_only() {
    let dir = TempDir::new().unwrap();
    let conn = world(&dir);
    add_user(&conn, 5, 1, None, 0);
    // Ни room, ни dialog; пустая беседа - без продвижения.
    assert_eq!(members(&conn, 5), fresh_members());
    assert_eq!(advances(&conn, 5), fresh_advances());
}

#[test]
fn trigger_does_not_change_last_insert_rowid_of_the_insert() {
    let dir = TempDir::new().unwrap();
    let conn = world(&dir);
    add_user(&conn, 5, 1, None, 0);
    assert_eq!(conn.last_insert_rowid(), 5);
}

fn assert_nothing(conn: &Connection, user: i64) {
    assert!(members(conn, user).is_empty(), "{:?}", members(conn, user));
    assert!(advances(conn, user).is_empty());
}

#[test]
fn system_user_gets_no_state() {
    let dir = TempDir::new().unwrap();
    let conn = world(&dir);
    add_user(&conn, 5, 1, None, 1);
    assert_nothing(&conn, 5);
    conn.execute("UPDATE users SET is_active = 1 WHERE id = 5", [])
        .expect("update");
    assert_nothing(&conn, 5);
}

#[test]
fn inactive_user_gets_no_state() {
    let dir = TempDir::new().unwrap();
    let conn = world(&dir);
    add_user(&conn, 5, 0, None, 0);
    assert_nothing(&conn, 5);
    // Восстановление без активации годным не делает.
    conn.execute("UPDATE users SET deleted_at_utc = NULL WHERE id = 5", [])
        .expect("update");
    assert_nothing(&conn, 5);
}

#[test]
fn deleted_user_gets_no_state() {
    let dir = TempDir::new().unwrap();
    let conn = world(&dir);
    add_user(&conn, 5, 1, Some(NOW), 0);
    assert_nothing(&conn, 5);
    // Активация удалённого годным не делает.
    conn.execute("UPDATE users SET is_active = 1 WHERE id = 5", [])
        .expect("update");
    assert_nothing(&conn, 5);
}

#[test]
fn activating_inactive_user_creates_state() {
    let dir = TempDir::new().unwrap();
    let conn = world(&dir);
    add_user(&conn, 5, 0, None, 0);
    conn.execute("UPDATE users SET is_active = 1 WHERE id = 5", [])
        .expect("activate");
    assert_eq!(members(&conn, 5), fresh_members());
    assert_eq!(advances(&conn, 5), fresh_advances());
}

#[test]
fn restoring_deleted_user_creates_state() {
    let dir = TempDir::new().unwrap();
    let conn = world(&dir);
    add_user(&conn, 5, 1, Some(NOW), 0);
    conn.execute("UPDATE users SET deleted_at_utc = NULL WHERE id = 5", [])
        .expect("restore");
    assert_eq!(members(&conn, 5), fresh_members());
    assert_eq!(advances(&conn, 5), fresh_advances());
}

#[test]
fn reactivation_keeps_existing_personal_state() {
    let dir = TempDir::new().unwrap();
    let conn = world(&dir);
    add_user(&conn, 5, 1, None, 0);
    conn.execute_batch(&format!(
        "UPDATE im_members SET muted = 1, hidden_at_utc = {NOW}, last_read_seq = 2,
                               joined_at_utc = {NOW}
          WHERE conversation_id = {EVERYONE} AND user_id = 5;
         UPDATE users SET is_active = 0 WHERE id = 5;
         UPDATE im_conversations SET last_seq = 30 WHERE id = {EVERYONE};"
    ))
    .expect("arrange");
    let row = format!(
        "SELECT quote(joined_at_utc) || '|' || quote(last_read_seq) || '|' || quote(muted)
                || '|' || quote(hidden_at_utc) || '|' || quote(left_at_utc)
           FROM im_members WHERE conversation_id = {EVERYONE} AND user_id = 5"
    );
    let before = strings(&conn, &row);
    assert_eq!(before, vec![format!("{NOW}|2|1|{NOW}|NULL")]);

    conn.execute("UPDATE users SET is_active = 1 WHERE id = 5", [])
        .expect("reactivate");

    assert_eq!(strings(&conn, &row), before);
    // Системного продвижения для уже имеющейся строки нет.
    assert_eq!(advances(&conn, 5), fresh_advances());
}

#[test]
fn everyone_triggers_exist_after_all_migrations() {
    let dir = TempDir::new().unwrap();
    let mut conn = open(&dir);
    migrations::run(&mut conn).expect("migrate");
    assert_eq!(
        strings(
            &conn,
            "SELECT name FROM sqlite_master
              WHERE type = 'trigger' AND tbl_name = 'users'
                AND name LIKE 'im\\_everyone\\_%' ESCAPE '\\'
              ORDER BY name",
        ),
        vec![
            "im_everyone_state_on_user_insert",
            "im_everyone_state_on_user_update",
        ]
    );
}

#[test]
fn v076_file_ends_with_user_version() {
    let sql = std::fs::read_to_string(format!(
        "{}/../../migrations/V076__im_everyone.sql",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert_eq!(
        sql.trim_end().lines().last().unwrap().trim(),
        "PRAGMA user_version = 76;"
    );
}
