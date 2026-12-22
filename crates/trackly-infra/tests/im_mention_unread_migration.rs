//! Integration test: V073 im_mention_unread + im_read_advances.synthetic
//! (Phase 52 Plan 25, R-WR-04 / S-WR-02). Только вымышленные данные.

use rusqlite::Connection;
use tempfile::TempDir;

use trackly_infra::db::migrations;
use trackly_infra::db::pragmas::apply_writer_pragmas;

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).expect("count")
}

fn open_at(dir: &TempDir, v: u32) -> Connection {
    let mut conn = Connection::open(dir.path().join("mention-unread-mig.db")).expect("open");
    apply_writer_pragmas(&conn).expect("pragmas");
    migrations::run_up_to(&mut conn, v).expect("migrate");
    conn
}

#[test]
fn v073_user_version_table_and_column() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 73);
    assert_eq!(count(&conn, "PRAGMA user_version"), 73);
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='im_mention_unread'"
        ),
        1
    );
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM pragma_table_info('im_read_advances') WHERE name='synthetic'"
        ),
        1
    );
}

#[test]
fn v073_existing_advances_get_synthetic_zero() {
    let dir = TempDir::new().unwrap();
    let mut conn = Connection::open(dir.path().join("mention-unread-mig2.db")).unwrap();
    apply_writer_pragmas(&conn).unwrap();
    migrations::run_up_to(&mut conn, 72).unwrap();
    conn.execute(
        "INSERT INTO im_read_advances (conversation_id, user_id, up_to_seq, at_utc)
         VALUES (1, 2, 5, NULL)",
        [],
    )
    .unwrap();
    migrations::run_up_to(&mut conn, 73).unwrap();
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM im_read_advances WHERE synthetic = 0"
        ),
        1
    );
    assert_eq!(count(&conn, "PRAGMA user_version"), 73);
}

#[test]
fn v073_primary_key_is_user_message() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 73);
    let ins = "INSERT INTO im_mention_unread (conversation_id, user_id, message_id, rev)
               VALUES (1, 2, 3, 2)";
    conn.execute(ins, []).unwrap();
    assert!(conn.execute(ins, []).is_err());
}

#[test]
fn v073_file_is_additive_and_ends_with_user_version() {
    let sql = std::fs::read_to_string(format!(
        "{}/../../migrations/V073__im_mention_unread.sql",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert_eq!(
        sql.trim_end().lines().last().unwrap().trim(),
        "PRAGMA user_version = 73;"
    );
    let code: String = sql
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n")
        .to_uppercase();
    for bad in ["DROP", "REPLACE", "FOREIGN_KEYS", "REFERENCES"] {
        assert!(!code.contains(bad), "V073 contains {bad}");
    }
}
