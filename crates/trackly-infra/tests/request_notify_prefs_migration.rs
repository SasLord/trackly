//! Integration test: V081 — поводы уведомлений по группам (Phase 57 Plan 01, D-18, D-19, D-21).
//! Только вымышленные данные.

use rusqlite::Connection;
use tempfile::TempDir;

use trackly_infra::db::migrations;
use trackly_infra::db::pragmas::apply_writer_pragmas;
use trackly_infra::repos::im_ops::{prefs_get_on, prefs_set_on, LinkPrefsRow, PrefsPatch};

const NOW: i64 = 1_700_000_000;
const FILE: &str = "V081__request_notify_prefs.sql";

const COLUMNS: [&str; 9] = [
    "notif_chat_messages",
    "notif_chat_mentions",
    "notif_chat_reactions",
    "notif_req_messages",
    "notif_req_mentions",
    "notif_req_reactions",
    "notif_req_new",
    "notif_req_status",
    "notif_req_other",
];

fn open_at(dir: &TempDir, v: u32) -> Connection {
    let mut conn = Connection::open(dir.path().join("req-notify-mig.db")).expect("open");
    apply_writer_pragmas(&conn).expect("pragmas");
    migrations::run_up_to(&mut conn, v).expect("migrate");
    conn
}

/// Девять поводов строки пользователя в порядке `COLUMNS`.
fn reasons(conn: &Connection, user: i64) -> Vec<i64> {
    conn.query_row(
        &format!(
            "SELECT {} FROM link_user_prefs WHERE user_id = ?1",
            COLUMNS.join(", ")
        ),
        [user],
        |r| (0..COLUMNS.len()).map(|i| r.get(i)).collect(),
    )
    .expect("reasons")
}

/// Реакции: прежний столбец, группа «Чат», группа «Заявки».
fn reactions(conn: &Connection, user: i64) -> (i64, i64, i64) {
    conn.query_row(
        "SELECT notif_reactions, notif_chat_reactions, notif_req_reactions
           FROM link_user_prefs WHERE user_id = ?1",
        [user],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )
    .expect("reactions")
}

/// Подъём с 80: всё включено, прежний выбор реакций стоит в обеих группах, остальное цело.
#[test]
fn v081_enables_all_and_moves_reactions_to_both_groups() {
    let dir = TempDir::new().unwrap();
    let mut conn = open_at(&dir, 80);
    conn.execute(
        "INSERT INTO link_user_prefs (user_id, theme, notif_reactions, updated_at_utc)
           VALUES (1, 'dark', 0, ?1), (2, 'light', 1, ?1)",
        [NOW],
    )
    .unwrap();
    migrations::run_up_to(&mut conn, 81).unwrap();
    let v: i64 = conn
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(v, 81);
    assert_eq!(reasons(&conn, 1), [1, 1, 0, 1, 1, 0, 1, 1, 1]);
    assert_eq!(reasons(&conn, 2), [1; 9]);
    assert_eq!(reactions(&conn, 1), (0, 0, 0));
    assert_eq!(reactions(&conn, 2), (1, 1, 1));
    let kept: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM link_user_prefs
               WHERE (user_id = 1 AND theme = 'dark') OR (user_id = 2 AND theme = 'light')",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(kept, 2);
}

#[test]
fn v081_check_rejects_values_outside_0_and_1() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 81);
    conn.execute(
        "INSERT INTO link_user_prefs (user_id, updated_at_utc) VALUES (1, ?1)",
        [NOW],
    )
    .unwrap();
    assert_eq!(reasons(&conn, 1), [1; 9]);
    for c in COLUMNS {
        let set = |v: i64| conn.execute(&format!("UPDATE link_user_prefs SET {c} = ?1"), [v]);
        assert!(set(2).is_err(), "CHECK не сработал: {c}");
        assert!(set(0).is_ok(), "{c}");
    }
}

/// Прежнее поле (старый Link) действует на обе группы; своё значение группы важнее;
/// группа «Чат» видна старому Link, группа «Заявки» на него не влияет.
#[test]
fn old_reactions_field_drives_both_groups_unless_group_is_given() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 81);
    let set = |old: Option<bool>, chat: Option<bool>, req: Option<bool>| {
        let patch = PrefsPatch {
            notif_reactions: old,
            notif_chat_reactions: chat,
            notif_req_reactions: req,
            ..Default::default()
        };
        prefs_set_on(&conn, 1, &patch, NOW).unwrap();
        reactions(&conn, 1)
    };
    assert_eq!(set(Some(false), None, None), (0, 0, 0));
    assert_eq!(set(Some(true), None, None), (1, 1, 1));
    assert_eq!(set(None, Some(false), None), (0, 0, 1));
    assert_eq!(set(None, None, Some(false)), (0, 0, 0));
    assert_eq!(set(None, Some(true), None), (1, 1, 0));
    assert_eq!(set(Some(false), Some(true), None), (1, 1, 0));
    assert_eq!(set(Some(false), None, Some(true)), (0, 0, 1));
    // остальные поводы не тронуты
    assert_eq!(
        prefs_get_on(&conn, 1).unwrap(),
        LinkPrefsRow {
            notif_reactions: false,
            notif_chat_reactions: false,
            ..Default::default()
        }
    );
}

#[test]
fn v081_file_is_additive_and_ends_with_user_version() {
    let sql = std::fs::read_to_string(format!(
        "{}/../../migrations/{FILE}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert_eq!(
        sql.trim_end().lines().last().unwrap().trim(),
        "PRAGMA user_version = 81;"
    );
    let code: String = sql
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n")
        .to_uppercase();
    for word in ["DROP", "REPLACE", "CREATE TABLE", "PRAGMA FOREIGN_KEYS"] {
        assert!(!code.contains(word), "в V081 есть {word}");
    }
}
