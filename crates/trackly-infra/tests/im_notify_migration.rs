//! Integration test: V068/V069 (Phase 51 Plan 01, D-19/D-20/D-30/D-31).
//! Только вымышленные данные.

use rusqlite::Connection;
use tempfile::TempDir;

use trackly_infra::db::migrations;
use trackly_infra::db::pragmas::apply_writer_pragmas;

const NOW: i64 = 1_700_000_000;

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

fn last_line(file: &str) -> String {
    sql_of(file)
        .trim_end()
        .lines()
        .last()
        .unwrap()
        .trim()
        .to_string()
}

fn open_at(dir: &TempDir, v: u32) -> Connection {
    let mut conn = Connection::open(dir.path().join("notify-mig.db")).expect("open");
    apply_writer_pragmas(&conn).expect("pragmas");
    migrations::run_up_to(&mut conn, v).expect("migrate");
    conn
}

fn has_table(conn: &Connection, t: &str) -> bool {
    count(
        conn,
        &format!("SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name='{t}'"),
    ) == 1
}

#[test]
fn v068_adds_prefs_columns_with_defaults_and_checks() {
    let dir = TempDir::new().unwrap();
    let mut conn = open_at(&dir, 67);
    conn.execute(
        "INSERT INTO link_user_prefs (user_id, updated_at_utc) VALUES (1, ?1)",
        [NOW],
    )
    .unwrap();
    migrations::run_up_to(&mut conn, 68).unwrap();
    assert_eq!(count(&conn, "PRAGMA user_version"), 68);
    let row: (String, i64, String, String, i64, i64) = conn
        .query_row(
            "SELECT theme, notif_enabled, notif_kind, notif_mode, notif_sound, notif_reactions
               FROM link_user_prefs WHERE user_id = 1",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                ))
            },
        )
        .unwrap();
    assert_eq!(
        row,
        ("system".into(), 1, "own".into(), "timed".into(), 1, 1)
    );
    // новая строка только с user_id/updated_at_utc тоже читается с умолчаниями
    conn.execute(
        "INSERT INTO link_user_prefs (user_id, updated_at_utc) VALUES (2, ?1)",
        [NOW],
    )
    .unwrap();
    assert_eq!(
        count(
            &conn,
            "SELECT notif_enabled FROM link_user_prefs WHERE user_id = 2"
        ),
        1
    );
    for bad in [
        "theme = 'x'",
        "notif_enabled = 2",
        "notif_kind = 'x'",
        "notif_mode = 'x'",
        "notif_sound = 2",
        "notif_reactions = 2",
    ] {
        let r = conn.execute(
            &format!("UPDATE link_user_prefs SET {bad} WHERE user_id = 1"),
            [],
        );
        assert!(r.is_err(), "CHECK не сработал: {bad}");
    }
}

#[test]
fn v069_creates_empty_tables_and_does_not_backfill() {
    let dir = TempDir::new().unwrap();
    let mut conn = open_at(&dir, 67);
    conn.execute(
        "INSERT INTO im_reactions (message_id, user_id, emoji, rev, created_at_utc)
           VALUES (10, 1, '👍', 1, ?1)",
        [NOW],
    )
    .unwrap();
    migrations::run_up_to(&mut conn, 69).unwrap();
    assert_eq!(count(&conn, "PRAGMA user_version"), 69);
    for t in ["im_mentions", "im_reaction_unread", "im_added_notice"] {
        assert!(has_table(&conn, t), "{t}");
        assert_eq!(count(&conn, &format!("SELECT COUNT(*) FROM {t}")), 0, "{t}");
    }
    // старые строки не тронуты (D-30)
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM im_reactions"), 1);
}

#[test]
fn v070_moves_existing_rows_to_sticky_and_keeps_other_prefs() {
    let dir = TempDir::new().unwrap();
    let mut conn = open_at(&dir, 69);
    conn.execute(
        "INSERT INTO link_user_prefs (user_id, theme, notif_mode, notif_sound, updated_at_utc)
           VALUES (1, 'dark', 'timed', 0, ?1), (2, 'system', 'sticky', 1, ?1)",
        [NOW],
    )
    .unwrap();
    migrations::run_up_to(&mut conn, 70).unwrap();
    assert_eq!(count(&conn, "PRAGMA user_version"), 70);
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM link_user_prefs WHERE notif_mode = 'sticky'"
        ),
        2
    );
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM link_user_prefs
               WHERE user_id = 1 AND theme = 'dark' AND notif_sound = 0"
        ),
        1
    );
}

#[test]
fn v071_adds_sound_set_with_default_and_check() {
    let dir = TempDir::new().unwrap();
    let mut conn = open_at(&dir, 70);
    conn.execute(
        "INSERT INTO link_user_prefs (user_id, updated_at_utc) VALUES (1, ?1)",
        [NOW],
    )
    .unwrap();
    migrations::run_up_to(&mut conn, 71).unwrap();
    assert_eq!(count(&conn, "PRAGMA user_version"), 71);
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM link_user_prefs WHERE notif_sound_set = 'bright'"
        ),
        1
    );
    for (v, ok) in [("soft", true), ("bell", true), ("loud", false)] {
        let r = conn.execute("UPDATE link_user_prefs SET notif_sound_set = ?1", [v]);
        assert_eq!(r.is_ok(), ok, "{v}");
    }
}

#[test]
fn migration_files_are_additive_and_end_with_user_version() {
    for (file, v) in [
        ("V068__link_notify_prefs.sql", 68),
        ("V069__im_mentions_reaction_unread.sql", 69),
        ("V070__link_notify_sticky_default.sql", 70),
        ("V071__link_notify_sound_set.sql", 71),
    ] {
        assert_eq!(last_line(file), format!("PRAGMA user_version = {v};"));
        let code: String = sql_of(file)
            .lines()
            .filter(|l| !l.trim_start().starts_with("--"))
            .collect::<Vec<_>>()
            .join("\n")
            .to_uppercase();
        assert!(!code.contains("DROP"), "{file}");
        assert!(!code.contains("REPLACE"), "{file}");
        assert!(!code.contains("PRAGMA FOREIGN_KEYS"), "{file}");
    }
}
