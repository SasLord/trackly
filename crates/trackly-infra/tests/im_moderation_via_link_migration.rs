//! Integration test: V074 канал `link` в журнале модерации (Phase 52 Plan 41, D-25).
//! Только вымышленные данные.

use rusqlite::Connection;
use tempfile::TempDir;

use trackly_infra::db::migrations;
use trackly_infra::db::pragmas::apply_writer_pragmas;

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).expect("count")
}

fn open_at(dir: &TempDir, v: u32) -> Connection {
    let mut conn = Connection::open(dir.path().join("via-link-mig.db")).expect("open");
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

/// Все строки журнала со всеми колонками, в порядке id.
fn dump(conn: &Connection) -> Vec<String> {
    let mut st = conn
        .prepare(
            "SELECT quote(id) || '|' || quote(at_utc) || '|' || quote(actor_user_id) || '|'
                    || quote(via) || '|' || quote(action) || '|' || quote(conversation_id) || '|'
                    || quote(mode_id) || '|' || quote(detail_json)
               FROM im_moderation_log ORDER BY id",
        )
        .expect("prepare");
    st.query_map([], |r| r.get::<_, String>(0))
        .expect("query")
        .collect::<Result<Vec<_>, _>>()
        .expect("rows")
}

/// Строки на версии 73: все колонки, NULL-значения и разрыв в id.
fn seed_73(conn: &Connection) {
    conn.execute_batch(
        "INSERT INTO im_moderation_log
           (id, at_utc, actor_user_id, via, action, conversation_id, mode_id, detail_json)
         VALUES
           (3, 1700000100, 1, 'browser', 'mode_on', NULL, 'm-1', NULL),
           (7, 1700000200, NULL, 'desktop', 'message_purge', 5, NULL,
            '{\"msg_created_at\":1700000000}'),
           (20, 1700000050, 2, 'browser', 'mode_off', NULL, 'm-1', '{\"reason\":\"button\"}');",
    )
    .expect("seed");
}

#[test]
fn v074_user_version_and_via_values() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 74);
    assert_eq!(count(&conn, "PRAGMA user_version"), 74);
    for via in ["browser", "desktop", "link"] {
        insert(&conn, via).unwrap_or_else(|e| panic!("{via}: {e}"));
    }
    let err = insert(&conn, "foo").unwrap_err();
    assert!(err.to_string().contains("CHECK"), "{err}");
}

#[test]
fn v074_existing_rows_survive_and_ids_are_not_reused() {
    let dir = TempDir::new().unwrap();
    let mut conn = open_at(&dir, 73);
    seed_73(&conn);
    let before = dump(&conn);
    assert_eq!(before.len(), 3);
    migrations::run_up_to(&mut conn, 74).expect("migrate to 74");
    assert_eq!(dump(&conn), before);
    insert(&conn, "link").expect("insert after migration");
    assert!(conn.last_insert_rowid() > 20);
}

#[test]
fn v074_log_stays_append_only_with_indexes() {
    let dir = TempDir::new().unwrap();
    let mut conn = open_at(&dir, 73);
    seed_73(&conn);
    migrations::run_up_to(&mut conn, 74).expect("migrate to 74");
    for sql in [
        "UPDATE im_moderation_log SET action = 'mode_off'",
        "DELETE FROM im_moderation_log",
    ] {
        let err = conn.execute(sql, []).unwrap_err();
        assert!(err.to_string().contains("append-only"), "{err}");
    }
    for (kind, name) in [
        ("index", "idx_im_moderation_log_at"),
        ("index", "idx_im_moderation_log_conv"),
        ("index", "idx_im_moderation_log_mode"),
        ("trigger", "im_moderation_log_no_update"),
        ("trigger", "im_moderation_log_no_delete"),
    ] {
        assert_eq!(
            count(
                &conn,
                &format!(
                    "SELECT COUNT(*) FROM sqlite_master
                      WHERE type='{kind}' AND name='{name}' AND tbl_name='im_moderation_log'"
                )
            ),
            1,
            "{name}"
        );
    }
}

#[test]
fn v074_file_ends_with_user_version() {
    let sql = std::fs::read_to_string(format!(
        "{}/../../migrations/V074__im_moderation_via_link.sql",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert_eq!(
        sql.trim_end().lines().last().unwrap().trim(),
        "PRAGMA user_version = 74;"
    );
}
