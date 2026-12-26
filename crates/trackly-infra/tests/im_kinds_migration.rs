//! Integration test: V075 перестраивает `im_conversations` под четыре вида бесед
//! и создаёт `im_reader_state` (Phase 55 Plan 02, RCH-02, D-06, D-08).
//! Только вымышленные данные.

use std::collections::BTreeMap;

use rusqlite::Connection;
use tempfile::TempDir;

use trackly_infra::db::migrations;
use trackly_infra::db::pragmas::apply_writer_pragmas;

const NOW: i64 = 1_700_000_000;
/// Беседа с максимальным id, удалённая до обновления.
const DELETED_MAX_ID: i64 = 9;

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

fn open_at(dir: &TempDir, v: u32) -> Connection {
    let mut conn = Connection::open(dir.path().join("kinds-mig.db")).expect("open");
    apply_writer_pragmas(&conn).expect("pragmas");
    migrations::run_up_to(&mut conn, v).expect("migrate");
    conn
}

/// Таблицы, строки которых обновление обязано сохранить без изменений.
fn kept_tables(conn: &Connection) -> Vec<String> {
    strings(
        conn,
        "SELECT name FROM sqlite_master
          WHERE type = 'table'
            AND (name LIKE 'im\\_%' ESCAPE '\\'
                 OR name LIKE 'chat\\_%' ESCAPE '\\'
                 OR name = 'attachments')
          ORDER BY name",
    )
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

fn dump(conn: &Connection) -> Dump {
    kept_tables(conn)
        .into_iter()
        .map(|t| {
            let cols = columns(conn, &t);
            let rows = dump_table(conn, &t, &cols);
            (t, (cols, rows))
        })
        .collect()
}

/// Строки базы v1.5 на версии 74: диалог, комнаты (обычная, архивная, с
/// закрепом), вышедший участник и всё, что ссылается на беседы по id.
fn seed_74(conn: &Connection) {
    conn.execute_batch(&format!(
        "INSERT INTO users (id, login, full_name, role, created_at_utc, updated_at_utc) VALUES
           (1, 'ivanov', 'Иванов И.И.', 'admin', {NOW}, {NOW}),
           (2, 'petrov', 'Петров П.П.', 'employee', {NOW}, {NOW});
         INSERT INTO requests (id, request_type, status, requested_by_user_id, description,
                               created_at_utc, updated_at_utc)
           VALUES (1, 'free_form', 'open', 2, 'тест', {NOW}, {NOW});
         INSERT INTO chat_messages (request_id, author_user_id, body, created_at_utc)
           VALUES (1, 2, 'здравствуйте', {NOW});

         INSERT INTO im_conversations
           (id, kind, title, dialog_key, created_by_user_id, created_at_utc, last_seq,
            archived_at_utc, pinned_message_id, pinned_by_user_id, pinned_at_utc) VALUES
           (2, 'dialog', NULL, '1:2', 1, {NOW}, 2, NULL, NULL, NULL, NULL),
           (3, 'room', 'Общая комната', NULL, 1, {NOW}, 1, NULL, NULL, NULL, NULL),
           (5, 'room', 'Старая комната', NULL, 2, {NOW}, 0, {NOW}, NULL, NULL, NULL),
           (7, 'room', 'Комната с закрепом', NULL, 1, {NOW}, 1, NULL, 12, 1, {NOW}),
           ({DELETED_MAX_ID}, 'room', 'Удалённая', NULL, 1, {NOW}, 0, NULL, NULL, NULL, NULL);

         INSERT INTO im_members
           (conversation_id, user_id, role, joined_at_utc, left_at_utc, left_seq,
            visible_from_seq, last_read_seq, muted, last_read_at_utc, hidden_at_utc) VALUES
           (2, 1, 'member', {NOW}, NULL, NULL, 0, 2, 0, {NOW}, NULL),
           (2, 2, 'member', {NOW}, NULL, NULL, 0, 1, 1, NULL, NULL),
           (3, 1, 'creator', {NOW}, NULL, NULL, 0, 1, 0, NULL, NULL),
           (3, 2, 'member', {NOW}, {NOW}, 1, 0, 0, 0, NULL, {NOW}),
           (5, 2, 'creator', {NOW}, NULL, NULL, 0, 0, 0, NULL, NULL),
           (7, 1, 'creator', {NOW}, NULL, NULL, 0, 1, 0, NULL, NULL);

         INSERT INTO im_messages
           (id, conversation_id, seq, rev, author_user_id, client_msg_id,
            body_json, body_text, created_at_utc) VALUES
           (10, 2, 1, 1, 1, 'c-1', '{{}}', 'привет', {NOW}),
           (11, 2, 2, 2, 2, NULL, '{{}}', 'ответ', {NOW}),
           (12, 7, 1, 1, 1, NULL, '{{}}', 'закреп', {NOW}),
           (13, 3, 1, 1, 1, NULL, '{{}}', 'в комнате', {NOW});
         INSERT INTO im_messages_fts (rowid, body_norm) VALUES (10, 'привет');
         INSERT INTO im_reactions (message_id, user_id, emoji, rev, created_at_utc)
           VALUES (10, 2, '👍', 3, {NOW});
         INSERT INTO im_read_advances (conversation_id, user_id, up_to_seq, at_utc)
           VALUES (2, 1, 2, {NOW});
         INSERT INTO im_message_revisions (message_id, rev, body_json, body_text)
           VALUES (10, 1, '{{}}', 'привет');
         INSERT INTO im_pins (user_id, conversation_id, pinned_at_utc) VALUES (1, 7, {NOW});
         INSERT INTO im_drafts (user_id, conversation_id, body, updated_at_utc)
           VALUES (1, 3, 'черновик', {NOW});
         INSERT INTO im_mention_unread (conversation_id, user_id, message_id, rev)
           VALUES (2, 2, 10, 1);
         INSERT INTO im_moderation_log (at_utc, actor_user_id, via, action, conversation_id)
           VALUES ({NOW}, 1, 'link', 'conv_open', 3);
         INSERT INTO attachments (parent_kind, parent_id, original_name, mime, size_bytes,
                                  content_hash, created_at_utc)
           VALUES ('im_message', 10, 'файл.txt', 'text/plain', 1, 'h', {NOW});

         DELETE FROM im_conversations WHERE id = {DELETED_MAX_ID};"
    ))
    .expect("seed");
}

fn upgraded(dir: &TempDir) -> Connection {
    let conn = open_at(dir, 74);
    seed_74(&conn);
    drop(conn);
    // Переоткрытие, как при обновлении приложения.
    open_at(dir, 75)
}

fn insert_conv(
    conn: &Connection,
    kind: &str,
    dialog_key: Option<&str>,
    request_id: Option<i64>,
) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO im_conversations (kind, dialog_key, created_by_user_id, created_at_utc,
                                       request_id)
         VALUES (?1, ?2, 1, ?3, ?4)",
        rusqlite::params![kind, dialog_key, NOW, request_id],
    )?;
    Ok(conn.last_insert_rowid())
}

fn assert_rejected(res: rusqlite::Result<i64>, needle: &str) {
    let err = res.expect_err("insert must be rejected").to_string();
    assert!(err.contains(needle), "{err}");
}

#[test]
fn v075_existing_rows_survive_column_for_column() {
    let dir = TempDir::new().unwrap();
    let mut conn = open_at(&dir, 74);
    seed_74(&conn);
    let before = dump(&conn);
    for t in [
        "im_conversations",
        "im_members",
        "im_messages",
        "im_reactions",
        "im_read_advances",
        "im_pins",
        "im_drafts",
        "im_message_revisions",
        "chat_messages",
        "attachments",
    ] {
        assert!(!before[t].1.is_empty(), "посев пуст: {t}");
    }
    migrations::run_up_to(&mut conn, 75).expect("migrate to 75");
    for (table, (cols, rows)) in &before {
        assert_eq!(&dump_table(&conn, table, cols), rows, "{table}");
    }
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM im_conversations WHERE request_id IS NOT NULL"
        ),
        0
    );
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM im_reader_state"), 0);
}

fn assert_id_not_reused(conn: &Connection) {
    let id = insert_conv(conn, "room", None, None).expect("insert");
    assert!(id > DELETED_MAX_ID, "id {id}");
    assert_eq!(
        count(
            conn,
            "SELECT COUNT(*) FROM main.sqlite_sequence WHERE name LIKE 'im_conversations%'"
        ),
        1
    );
}

#[test]
fn v075_deleted_max_id_is_not_reused() {
    let dir = TempDir::new().unwrap();
    assert_id_not_reused(&upgraded(&dir));
}

/// Соединение, прошедшее V015, держит `temp.sqlite_sequence`, которая
/// перекрывает основную: миграция обязана называть схему `main`.
#[test]
fn v075_deleted_max_id_is_not_reused_on_the_same_connection() {
    let dir = TempDir::new().unwrap();
    let mut conn = open_at(&dir, 74);
    seed_74(&conn);
    migrations::run_up_to(&mut conn, 75).expect("migrate to 75");
    assert_id_not_reused(&conn);
}

#[test]
fn v075_kind_and_request_id_constraints() {
    let dir = TempDir::new().unwrap();
    let conn = upgraded(&dir);
    assert_rejected(insert_conv(&conn, "request", None, None), "CHECK");
    assert_rejected(insert_conv(&conn, "room", None, Some(1)), "CHECK");
    assert_rejected(insert_conv(&conn, "x", None, None), "CHECK");
    insert_conv(&conn, "request", None, Some(1)).expect("request");
    assert_rejected(insert_conv(&conn, "request", None, Some(1)), "UNIQUE");
    insert_conv(&conn, "request", None, Some(2)).expect("second request");
    insert_conv(&conn, "announcement", None, None).expect("announcement");
    assert_rejected(insert_conv(&conn, "dialog", Some("1:2"), None), "UNIQUE");
}

#[test]
fn v075_reader_state_defaults_and_primary_key() {
    let dir = TempDir::new().unwrap();
    let conn = upgraded(&dir);
    let sql = "INSERT INTO im_reader_state (conversation_id, user_id) VALUES (3, 1)";
    conn.execute(sql, []).expect("insert");
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM im_reader_state
              WHERE last_read_seq = 0 AND muted = 0 AND last_read_at_utc IS NULL"
        ),
        1
    );
    let err = conn.execute(sql, []).unwrap_err();
    assert!(err.to_string().contains("UNIQUE"), "{err}");
}

#[test]
fn v075_no_table_references_im_conversations() {
    let dir = TempDir::new().unwrap();
    let conn = upgraded(&dir);
    assert_eq!(count(&conn, "PRAGMA user_version"), 75);
    assert_eq!(
        count(&conn, "SELECT COUNT(*) FROM pragma_foreign_key_check"),
        0
    );
    let referencing = strings(
        &conn,
        "SELECT name FROM sqlite_master
          WHERE sql LIKE '%REFERENCES im_conversations%'
             OR sql LIKE '%REFERENCES \"im_conversations%'",
    );
    assert!(referencing.is_empty(), "{referencing:?}");
}

#[test]
fn v075_empty_database_starts_ids_from_one() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 75);
    assert_eq!(count(&conn, "PRAGMA user_version"), 75);
    assert_eq!(
        insert_conv(&conn, "room", None, None).expect("first insert"),
        1
    );
}

#[test]
fn v075_file_ends_with_user_version() {
    let sql = std::fs::read_to_string(format!(
        "{}/../../migrations/V075__im_conversation_kinds.sql",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert_eq!(
        sql.trim_end().lines().last().unwrap().trim(),
        "PRAGMA user_version = 75;"
    );
}
