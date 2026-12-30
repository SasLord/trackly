//! Integration test: `V058__im_core.sql` и `V059__idempotency_keys.sql`
//! (Phase 43 Plan 01, DLV-02/DLV-03). Только вымышленные данные.

use rusqlite::Connection;
use trackly_infra::test_support::test_db;

const NOW: i64 = 1_700_000_000;

fn cols(conn: &Connection, table: &str) -> Vec<String> {
    conn.prepare(&format!(
        "SELECT name FROM pragma_table_info('{table}') ORDER BY cid"
    ))
    .unwrap()
    .query_map([], |r| r.get(0))
    .unwrap()
    .map(|r| r.unwrap())
    .collect()
}

fn last_line(file: &str) -> String {
    let sql = std::fs::read_to_string(format!(
        "{}/../../migrations/{file}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    sql.trim_end().lines().last().unwrap().trim().to_string()
}

fn seed_user(conn: &Connection) {
    conn.execute_batch(&format!(
        "INSERT INTO users (id, login, full_name, role, created_at_utc, updated_at_utc)
           VALUES (1, 'petrov', 'Петров П.П.', 'admin', {NOW}, {NOW});"
    ))
    .unwrap();
}

fn insert_request(conn: &Connection, client_id: Option<&str>) -> rusqlite::Result<usize> {
    conn.execute(
        "INSERT INTO requests (request_type, status, requested_by_user_id, description,
                               created_at_utc, updated_at_utc, client_request_id)
         VALUES ('free_form', 'open', 1, 'тест', ?1, ?1, ?2)",
        rusqlite::params![NOW, client_id],
    )
}

fn insert_chat(
    conn: &Connection,
    request_id: i64,
    client_id: Option<&str>,
) -> rusqlite::Result<usize> {
    conn.execute(
        "INSERT INTO chat_messages (request_id, author_user_id, body, created_at_utc, client_msg_id)
         VALUES (?1, 1, 'привет', ?2, ?3)",
        rusqlite::params![request_id, NOW, client_id],
    )
}

fn insert_im(conn: &Connection, seq: i64, client_id: Option<&str>) -> rusqlite::Result<usize> {
    conn.execute(
        "INSERT INTO im_messages (conversation_id, seq, rev, author_user_id, client_msg_id,
                                  body_json, body_text, created_at_utc)
         VALUES (1, ?1, ?1, 1, ?2, '{}', 'x', ?3)",
        rusqlite::params![seq, client_id, NOW],
    )
}

#[test]
fn v058_creates_im_tables_with_columns() {
    let (conn, _d) = test_db();
    let v: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert!(v >= 63, "user_version {v}");
    assert_eq!(
        cols(&conn, "im_conversations"),
        [
            "id",
            "kind",
            "title",
            "dialog_key",
            "created_by_user_id",
            "created_at_utc",
            "last_seq",
            "archived_at_utc",
            "pinned_message_id",
            "pinned_by_user_id",
            "pinned_at_utc",
            "request_id"
        ]
    );
    assert_eq!(
        cols(&conn, "im_members"),
        [
            "conversation_id",
            "user_id",
            "role",
            "joined_at_utc",
            "left_at_utc",
            "left_seq",
            "visible_from_seq",
            "last_read_seq",
            "muted",
            "last_read_at_utc",
            "hidden_at_utc"
        ]
    );
    let m = cols(&conn, "im_messages");
    for c in [
        "seq",
        "rev",
        "client_msg_id",
        "body_json",
        "body_text",
        "reply_to_id",
        "purged_at_utc",
    ] {
        assert!(m.iter().any(|x| x == c), "нет колонки {c}");
    }
}

#[test]
fn v058_unique_constraints_on_im_messages() {
    let (conn, _d) = test_db();
    seed_user(&conn);
    conn.execute(
        "INSERT INTO im_conversations (id, kind, created_by_user_id, created_at_utc)
         VALUES (1, 'room', 1, ?1)",
        [NOW],
    )
    .unwrap();
    insert_im(&conn, 1, Some("c-1")).unwrap();
    // тот же seq — отказ
    assert!(insert_im(&conn, 1, Some("c-2")).is_err(), "дубль seq");
    // тот же client id у того же автора — отказ
    assert!(insert_im(&conn, 2, Some("c-1")).is_err(), "дубль client id");
    // две строки с NULL проходят
    insert_im(&conn, 3, None).unwrap();
    insert_im(&conn, 4, None).unwrap();
}

#[test]
fn v059_partial_unique_indexes() {
    let (conn, _d) = test_db();
    seed_user(&conn);
    insert_request(&conn, None).unwrap();
    insert_request(&conn, None).unwrap();
    insert_request(&conn, Some("req-a")).unwrap();
    assert!(
        insert_request(&conn, Some("req-a")).is_err(),
        "дубль заявки"
    );
    insert_request(&conn, Some("req-b")).unwrap();

    // чат: NULL-ы проходят
    insert_chat(&conn, 1, None).unwrap();
    insert_chat(&conn, 1, None).unwrap();
    insert_chat(&conn, 1, Some("m-1")).unwrap();
    assert!(
        insert_chat(&conn, 1, Some("m-1")).is_err(),
        "дубль сообщения"
    );
    // тот же id в другой заявке проходит
    insert_chat(&conn, 2, Some("m-1")).unwrap();
}

#[test]
fn migration_files_end_with_user_version() {
    assert_eq!(last_line("V058__im_core.sql"), "PRAGMA user_version = 58;");
    assert_eq!(
        last_line("V059__idempotency_keys.sql"),
        "PRAGMA user_version = 59;"
    );
    assert_eq!(last_line("V063__im_rooms.sql"), "PRAGMA user_version = 63;");
    assert_eq!(
        last_line("V064__session_epoch.sql"),
        "PRAGMA user_version = 64;"
    );
    assert_eq!(
        last_line("V065__im_client_state.sql"),
        "PRAGMA user_version = 65;"
    );
    assert_eq!(
        last_line("V066__im_emoji_recent.sql"),
        "PRAGMA user_version = 66;"
    );
    assert_eq!(
        last_line("V067__im_message_ops.sql"),
        "PRAGMA user_version = 67;"
    );
}

#[test]
fn v066_emoji_recent_schema() {
    let (conn, _d) = test_db();
    let v: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert!(v >= 66, "user_version {v}");
    assert_eq!(
        cols(&conn, "im_emoji_recent"),
        ["user_id", "emoji", "uses", "last_used_at_utc"]
    );
    conn.execute(
        "INSERT INTO im_emoji_recent (user_id, emoji, last_used_at_utc) VALUES (1, 'a', 0)",
        [],
    )
    .unwrap();
    let dup = conn.execute(
        "INSERT INTO im_emoji_recent (user_id, emoji, last_used_at_utc) VALUES (1, 'a', 1)",
        [],
    );
    assert!(dup.is_err(), "PK (user_id, emoji)");
}

#[test]
fn v065_client_state_schema() {
    let (conn, _d) = test_db();
    let v: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert!(v >= 65, "user_version {v}");
    let m = cols(&conn, "im_members");
    assert!(m.contains(&"last_read_at_utc".to_string()));
    assert!(m.contains(&"hidden_at_utc".to_string()));
    assert_eq!(
        cols(&conn, "im_drafts"),
        [
            "user_id",
            "conversation_id",
            "body",
            "format",
            "updated_at_utc"
        ]
    );
    assert_eq!(
        cols(&conn, "link_user_prefs"),
        [
            "user_id",
            "direction",
            "icon",
            "updated_at_utc",
            // V068 (Phase 51): тема и настройки уведомлений
            "theme",
            "notif_enabled",
            "notif_kind",
            "notif_mode",
            "notif_sound",
            "notif_reactions",
            // V071: набор звуков
            "notif_sound_set",
            // V081 (Phase 57): поводы по группам
            "notif_chat_messages",
            "notif_chat_mentions",
            "notif_chat_reactions",
            "notif_req_messages",
            "notif_req_mentions",
            "notif_req_reactions",
            "notif_req_new",
            "notif_req_status",
            "notif_req_other"
        ]
    );
    let bad_dir = conn.execute(
        "INSERT INTO link_user_prefs (user_id, direction, icon, updated_at_utc) VALUES (1, 'X', 3, 0)",
        [],
    );
    assert!(bad_dir.is_err());
    let bad_icon = conn.execute(
        "INSERT INTO link_user_prefs (user_id, direction, icon, updated_at_utc) VALUES (1, 'A', 4, 0)",
        [],
    );
    assert!(bad_icon.is_err());
    conn.execute(
        "INSERT INTO im_drafts (user_id, conversation_id, body, updated_at_utc) VALUES (1, 1, 'a', 0)",
        [],
    )
    .unwrap();
    let dup = conn.execute(
        "INSERT INTO im_drafts (user_id, conversation_id, body, updated_at_utc) VALUES (1, 1, 'b', 0)",
        [],
    );
    assert!(dup.is_err());
}

fn seed_room(conn: &Connection) {
    seed_user(conn);
    conn.execute(
        "INSERT INTO im_conversations (id, kind, created_by_user_id, created_at_utc)
         VALUES (1, 'room', 1, ?1)",
        [NOW],
    )
    .unwrap();
}

fn add_member(
    conn: &Connection,
    user: i64,
    role: &str,
    left: Option<i64>,
) -> rusqlite::Result<usize> {
    conn.execute(
        "INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc, left_at_utc)
         VALUES (1, ?1, ?2, ?3, ?4)",
        rusqlite::params![user, role, NOW, left],
    )
}

#[test]
fn v063_one_active_creator_per_room() {
    let (conn, _d) = test_db();
    seed_room(&conn);
    add_member(&conn, 1, "creator", None).unwrap();
    assert!(
        add_member(&conn, 2, "creator", None).is_err(),
        "второй Автор"
    );
    // вышедший Автор не мешает новому
    conn.execute("DELETE FROM im_members", []).unwrap();
    add_member(&conn, 1, "creator", Some(NOW)).unwrap();
    add_member(&conn, 2, "creator", None).unwrap();
}

#[test]
fn v063_archived_column_defaults_null() {
    let (conn, _d) = test_db();
    seed_room(&conn);
    let a: Option<i64> = conn
        .query_row(
            "SELECT archived_at_utc FROM im_conversations WHERE id=1",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(a, None);
}

#[test]
fn v063_fts_trigram_cyrillic() {
    let (conn, _d) = test_db();
    conn.execute(
        "INSERT INTO im_messages_fts(rowid, body_norm) VALUES (1, 'принтер в бухгалтерии')",
        [],
    )
    .unwrap();
    let n = |q: &str| -> i64 {
        conn.query_row(
            "SELECT COUNT(*) FROM im_messages_fts WHERE im_messages_fts MATCH ?1",
            [q],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(n("\"бухгалт\""), 1);
    assert_eq!(n("\"БУХГАЛТ\""), 1, "регистр не важен");
    assert_eq!(n("\"бу\""), 0, "2 знака не находятся");
    let lower: String = conn
        .query_row("SELECT lower('Иванов')", [], |r| r.get(0))
        .unwrap();
    assert_ne!(lower, "иванов", "lower() SQLite не знает кириллицы");
}

#[test]
fn v063_pins_pk_and_revisions_pk() {
    let (conn, _d) = test_db();
    conn.execute("INSERT INTO im_pins VALUES (1, 1, ?1)", [NOW])
        .unwrap();
    assert!(conn
        .execute("INSERT INTO im_pins VALUES (1, 1, ?1)", [NOW])
        .is_err());
    conn.execute("INSERT INTO im_pins VALUES (2, 1, ?1)", [NOW])
        .unwrap();
    conn.execute(
        "INSERT INTO im_message_revisions (message_id, rev, body_json, body_text) VALUES (1, 1, '{}', 'x')",
        [],
    )
    .unwrap();
    assert!(conn
        .execute(
            "INSERT INTO im_message_revisions (message_id, rev, body_json, body_text) VALUES (1, 1, '{}', 'y')",
            [],
        )
        .is_err());
}

#[test]
fn v063_file_is_additive_and_backfills_fts() {
    let sql = std::fs::read_to_string(format!(
        "{}/../../migrations/V063__im_rooms.sql",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let code: Vec<&str> = sql
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect();
    assert!(!code.join("\n").to_lowercase().contains("drop "));
    assert!(sql.contains("INSERT INTO im_messages_fts"));
}

#[test]
fn v067_message_ops_schema() {
    let (conn, _d) = test_db();
    let v: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert!(v >= 67, "user_version {v}");
    assert_eq!(
        cols(&conn, "im_reactions"),
        [
            "id",
            "message_id",
            "user_id",
            "emoji",
            "rev",
            "created_at_utc"
        ]
    );
    assert_eq!(
        cols(&conn, "im_read_advances"),
        [
            "conversation_id",
            "user_id",
            "up_to_seq",
            "at_utc",
            "synthetic"
        ]
    );
    let c = cols(&conn, "im_conversations");
    for name in ["pinned_message_id", "pinned_by_user_id", "pinned_at_utc"] {
        assert!(c.contains(&name.to_string()), "{name}");
    }
    let m = cols(&conn, "im_messages");
    assert!(m.contains(&"fwd_author_user_id".to_string()));
    assert!(m.contains(&"fwd_author_name".to_string()));
    assert!(cols(&conn, "im_message_revisions").contains(&"edited_at_utc".to_string()));
    conn.execute(
        "INSERT INTO im_reactions (message_id, user_id, emoji, rev, created_at_utc)
         VALUES (1, 1, 'a', 1, 0)",
        [],
    )
    .unwrap();
    let dup = conn.execute(
        "INSERT INTO im_reactions (message_id, user_id, emoji, rev, created_at_utc)
         VALUES (1, 1, 'a', 2, 0)",
        [],
    );
    assert!(dup.is_err(), "UNIQUE (message_id, user_id, emoji)");
}

#[test]
fn v067_file_is_additive_and_backfill_keeps_time_unknown() {
    let sql = std::fs::read_to_string(format!(
        "{}/../../migrations/V067__im_message_ops.sql",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let code: Vec<&str> = sql
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect();
    let code = code.join("\n");
    assert!(!code.to_lowercase().contains("drop "));
    assert!(
        !code.contains("last_read_at_utc"),
        "D-31: время не копируется"
    );

    // Бэкфилл на прежних данных: перезапускаем его INSERT на засеянной БД.
    let (conn, _d) = test_db();
    seed_room(&conn);
    conn.execute(
        "INSERT INTO users (id, login, full_name, role, created_at_utc, updated_at_utc)
         VALUES (2, 'ivanov', 'Иванов И.И.', 'admin', ?1, ?1)",
        [NOW],
    )
    .unwrap();
    add_member(&conn, 1, "creator", None).unwrap();
    add_member(&conn, 2, "member", None).unwrap();
    conn.execute(
        "UPDATE im_members SET last_read_seq = 5 WHERE user_id = 1",
        [],
    )
    .unwrap();
    conn.execute_batch(
        "DELETE FROM im_read_advances;
         INSERT INTO im_read_advances (conversation_id, user_id, up_to_seq, at_utc)
           SELECT conversation_id, user_id, last_read_seq, NULL
             FROM im_members WHERE last_read_seq > 0;",
    )
    .unwrap();
    let rows: Vec<(i64, i64, Option<i64>)> = conn
        .prepare("SELECT user_id, up_to_seq, at_utc FROM im_read_advances")
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .unwrap()
        .map(|r| r.unwrap())
        .collect();
    assert_eq!(rows, vec![(1, 5, None)]);
    assert!(sql.contains("WHERE last_read_seq > 0"));
}
