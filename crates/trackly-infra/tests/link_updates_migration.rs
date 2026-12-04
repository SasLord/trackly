//! Integration test: `V062__link_device_update_state.sql` (Phase 45.1 Plan 01).
//! Только вымышленные данные.

use rusqlite::Connection;
use tempfile::TempDir;

use trackly_infra::db::migrations;
use trackly_infra::db::pragmas::apply_writer_pragmas;

const NOW: i64 = 1_700_000_000;

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).expect("count")
}

fn open_v61(dir: &TempDir) -> Connection {
    let mut conn = Connection::open(dir.path().join("link-upd.db")).expect("open");
    apply_writer_pragmas(&conn).expect("pragmas");
    migrations::run_up_to(&mut conn, 61).expect("up to V061");
    conn.execute(
        "INSERT INTO link_devices (device_id, secret_hash, hostname, first_seen_utc)
         VALUES ('dev-1', x'00', 'PC-EXAMPLE-01', ?1)",
        [NOW],
    )
    .expect("seed device");
    conn
}

#[test]
fn v062_keeps_old_rows_with_null_columns() {
    let dir = TempDir::new().unwrap();
    let mut conn = open_v61(&dir);
    migrations::run_up_to(&mut conn, 62).expect("up to V062");
    let host: String = conn
        .query_row(
            "SELECT hostname FROM link_devices WHERE device_id='dev-1'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(host, "PC-EXAMPLE-01");
    for col in [
        "hidden_at_utc",
        "update_state",
        "update_reason",
        "update_build",
        "update_state_at_utc",
        "last_check_utc",
        "update_now_at_utc",
    ] {
        assert_eq!(
            count(
                &conn,
                &format!("SELECT COUNT(*) FROM link_devices WHERE {col} IS NULL")
            ),
            1,
            "{col}"
        );
    }
}

#[test]
fn v062_sets_user_version() {
    let dir = TempDir::new().unwrap();
    let mut conn = open_v61(&dir);
    migrations::run_up_to(&mut conn, 62).expect("up to V062");
    assert_eq!(count(&conn, "PRAGMA user_version"), 62);
}

#[test]
fn v062_file_is_additive_and_ends_with_user_version() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../migrations/V062__link_device_update_state.sql");
    let sql = std::fs::read_to_string(path).expect("read");
    let last = sql
        .lines()
        .map(str::trim)
        .rfind(|l| !l.is_empty() && !l.starts_with("--"))
        .unwrap();
    assert_eq!(last, "PRAGMA user_version = 62;");
    let body: String = sql
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n")
        .to_uppercase();
    assert!(!body.contains("DROP") && !body.contains("CREATE TABLE"));
}

#[test]
fn v062_new_columns_are_writable() {
    let dir = TempDir::new().unwrap();
    let mut conn = open_v61(&dir);
    migrations::run_up_to(&mut conn, 62).expect("up to V062");
    conn.execute(
        "UPDATE link_devices SET hidden_at_utc=?1, update_now_at_utc=?1 WHERE device_id='dev-1'",
        [NOW],
    )
    .unwrap();
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM link_devices WHERE hidden_at_utc IS NOT NULL AND update_now_at_utc IS NOT NULL"
        ),
        1
    );
}
