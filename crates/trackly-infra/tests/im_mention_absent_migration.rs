//! Integration test: V077 im_mention_absent и хранение упомянутых отсутствующих
//! (Phase 55.1 Plan 15, G2). Только вымышленные данные.

use rusqlite::Connection;
use tempfile::TempDir;

use trackly_infra::db::migrations;
use trackly_infra::db::pragmas::apply_writer_pragmas;
use trackly_infra::repos::im_ops::{mention_absent_replace_on, mentions_clear_on};

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).expect("count")
}

fn open_at(dir: &TempDir, v: u32) -> Connection {
    let mut conn = Connection::open(dir.path().join("mention-absent-mig.db")).expect("open");
    apply_writer_pragmas(&conn).expect("pragmas");
    migrations::run_up_to(&mut conn, v).expect("migrate");
    conn
}

/// Строки сообщения: (user_id, hidden_at_utc) по возрастанию user_id.
fn rows(conn: &Connection, message_id: i64) -> Vec<(i64, Option<i64>)> {
    let mut st = conn
        .prepare(
            "SELECT user_id, hidden_at_utc FROM im_mention_absent \
             WHERE message_id = ?1 ORDER BY user_id",
        )
        .expect("prepare");
    st.query_map([message_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("rows")
}

#[test]
fn v077_adds_table_and_keeps_existing_rows() {
    let dir = TempDir::new().unwrap();
    let mut conn = open_at(&dir, 76);
    conn.execute_batch(
        "INSERT INTO im_mentions (message_id, conversation_id, seq, user_id, rev, created_at_utc)
           VALUES (10, 1, 1, 2, 1, 1700000000);
         INSERT INTO im_mention_unread (conversation_id, user_id, message_id, rev)
           VALUES (1, 2, 10, 1);",
    )
    .unwrap();
    migrations::run_up_to(&mut conn, 77).unwrap();
    assert_eq!(count(&conn, "PRAGMA user_version"), 77);
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='im_mention_absent'"
        ),
        1
    );
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM sqlite_master WHERE type='index' AND tbl_name='im_mention_absent'
                AND name='idx_im_mention_absent_conv'"
        ),
        1
    );
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM im_mentions"), 1);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM im_mention_unread"), 1);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM im_mention_absent"), 0);
}

#[test]
fn v077_replace_keeps_hidden_mark_removes_and_adds() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 77);
    mention_absent_replace_on(&conn, 10, 1, &[2, 3, 3]).unwrap();
    mention_absent_replace_on(&conn, 11, 1, &[2]).unwrap();
    assert_eq!(rows(&conn, 10), vec![(2, None), (3, None)]);
    conn.execute(
        "UPDATE im_mention_absent SET hidden_at_utc = 1700000100
          WHERE message_id = 10 AND user_id = 2",
        [],
    )
    .unwrap();

    mention_absent_replace_on(&conn, 10, 1, &[2, 4]).unwrap();
    assert_eq!(rows(&conn, 10), vec![(2, Some(1_700_000_100)), (4, None)]);
    // Соседнее сообщение не задето.
    assert_eq!(rows(&conn, 11), vec![(2, None)]);

    mention_absent_replace_on(&conn, 10, 1, &[]).unwrap();
    assert!(rows(&conn, 10).is_empty());
}

#[test]
fn v077_mentions_clear_removes_absent_rows() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 77);
    mention_absent_replace_on(&conn, 10, 1, &[2]).unwrap();
    mention_absent_replace_on(&conn, 11, 1, &[2]).unwrap();
    mentions_clear_on(&conn, 10).unwrap();
    assert!(rows(&conn, 10).is_empty());
    assert_eq!(rows(&conn, 11), vec![(2, None)]);
}

#[test]
fn v077_file_is_additive_and_ends_with_user_version() {
    let sql = std::fs::read_to_string(format!(
        "{}/../../migrations/V077__im_mention_absent.sql",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert_eq!(
        sql.trim_end().lines().last().unwrap().trim(),
        "PRAGMA user_version = 77;"
    );
    let code: String = sql
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n")
        .to_uppercase();
    for bad in ["DROP", "REPLACE", "FOREIGN_KEYS", "REFERENCES", "ALTER"] {
        assert!(!code.contains(bad), "V077 contains {bad}");
    }
}
