//! Integration test: V072 журнал модерации (Phase 52 Plan 01, D-08/D-02).
//! Только вымышленные данные.

use rusqlite::Connection;
use tempfile::TempDir;

use trackly_infra::db::migrations;
use trackly_infra::db::pragmas::apply_writer_pragmas;

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).expect("count")
}

fn sql_of(file: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../../migrations/{file}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn open_at(dir: &TempDir, v: u32) -> Connection {
    let mut conn = Connection::open(dir.path().join("moderation-mig.db")).expect("open");
    apply_writer_pragmas(&conn).expect("pragmas");
    migrations::run_up_to(&mut conn, v).expect("migrate");
    conn
}

fn insert(conn: &Connection, via: &str) -> rusqlite::Result<usize> {
    conn.execute(
        "INSERT INTO im_moderation_log (at_utc, actor_user_id, via, action, conversation_id)
         VALUES (1700000000, 1, ?1, 'conv_open', 5)",
        [via],
    )
}

#[test]
fn v072_user_version_and_table() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 72);
    assert_eq!(count(&conn, "PRAGMA user_version"), 72);
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='im_moderation_log'"
        ),
        1
    );
}

#[test]
fn v072_log_is_append_only() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 72);
    insert(&conn, "browser").expect("insert");
    let upd = conn
        .execute("UPDATE im_moderation_log SET action = 'mode_off'", [])
        .unwrap_err();
    assert!(upd.to_string().contains("append-only"), "{upd}");
    let del = conn
        .execute("DELETE FROM im_moderation_log", [])
        .unwrap_err();
    assert!(del.to_string().contains("append-only"), "{del}");
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM im_moderation_log"), 1);
}

#[test]
fn v072_via_check_rejects_unknown_channel() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 72);
    insert(&conn, "desktop").expect("desktop ok");
    assert!(insert(&conn, "telnet").is_err());
}

#[test]
fn v072_file_is_additive_and_ends_with_user_version() {
    let sql = sql_of("V072__im_moderation.sql");
    assert_eq!(
        sql.trim_end().lines().last().unwrap().trim(),
        "PRAGMA user_version = 72;"
    );
    let code: String = sql
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n")
        .to_uppercase();
    for bad in ["DROP", "REPLACE", "FOREIGN_KEYS", "REFERENCES"] {
        assert!(!code.contains(bad), "V072 contains {bad}");
    }
}
