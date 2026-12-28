//! Integration test: V078 user_avatars, V079 erased_avatar_keys и репозиторий аватарок (Phase 55.3 Plan 04).
//! Только вымышленные данные.

use std::collections::HashSet;

use rusqlite::Connection;
use tempfile::TempDir;

use trackly_infra::db::migrations;
use trackly_infra::db::pragmas::apply_writer_pragmas;
use trackly_infra::repos::avatars_sqlite::{AvatarCrop, SqliteAvatarRepository};

const K1: &str = "0123456789abcdef0123456789abcdef";
const K2: &str = "fedcba9876543210fedcba9876543210";
const CROP: AvatarCrop = AvatarCrop {
    cx: 0.25,
    cy: 0.75,
    size: 0.5,
    rotation: 90,
};
const REPO: SqliteAvatarRepository = SqliteAvatarRepository;

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).expect("count")
}

fn open_at(dir: &TempDir, v: u32) -> Connection {
    let mut conn = Connection::open(dir.path().join("avatars-mig.db")).expect("open");
    apply_writer_pragmas(&conn).expect("pragmas");
    migrations::run_up_to(&mut conn, v).expect("migrate");
    conn
}

#[test]
fn v078_adds_table_and_keeps_existing_rows() {
    let dir = TempDir::new().unwrap();
    let mut conn = open_at(&dir, 77);
    conn.execute_batch(
        "INSERT INTO im_mention_absent (message_id, conversation_id, user_id)
           VALUES (10, 1, 2);
         INSERT INTO im_mention_unread (conversation_id, user_id, message_id, rev)
           VALUES (1, 2, 10, 1);",
    )
    .unwrap();
    let users = count(&conn, "SELECT COUNT(*) FROM users");
    migrations::run_up_to(&mut conn, 78).unwrap();
    assert_eq!(count(&conn, "PRAGMA user_version"), 78);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM user_avatars"), 0);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM im_mention_absent"), 1);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM im_mention_unread"), 1);
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM users"), users);
}

#[test]
fn v078_checks_reject_bad_rotation_and_notice() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 78);
    let insert = |id: i64, rotation: i64, notice: Option<&str>| {
        conn.execute(
            "INSERT INTO user_avatars (user_id, rev, rotation, pending_notice, updated_at_utc)
               VALUES (?1, 1, ?2, ?3, 1700000000)",
            rusqlite::params![id, rotation, notice],
        )
    };
    for (i, rotation) in [0, 90, 180, 270].into_iter().enumerate() {
        insert(i as i64 + 1, rotation, None).expect("valid rotation");
    }
    insert(5, 0, Some("changed")).expect("changed");
    insert(6, 0, Some("deleted")).expect("deleted");
    for (rotation, notice) in [(45, None), (0, Some("moved"))] {
        let err = insert(7, rotation, notice).unwrap_err().to_string();
        assert!(err.contains("CHECK"), "{err}");
    }
}

#[test]
fn v078_file_is_additive_and_ends_with_user_version() {
    let sql = std::fs::read_to_string(format!(
        "{}/../../migrations/V078__user_avatars.sql",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    assert_eq!(
        sql.trim_end().lines().last().unwrap().trim(),
        "PRAGMA user_version = 78;"
    );
    let code: String = sql
        .lines()
        .filter(|l| !l.trim_start().starts_with("--"))
        .collect::<Vec<_>>()
        .join("\n")
        .to_uppercase();
    for bad in ["DROP", "REPLACE", "FOREIGN_KEYS", "REFERENCES", "ALTER"] {
        assert!(!code.contains(bad), "V078 contains {bad}");
    }
}

#[test]
fn repo_rev_grows_through_set_clear_and_set() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 79);
    assert_eq!(REPO.get_on(&conn, 2).unwrap(), None);

    assert_eq!(
        REPO.set_photo_on(&conn, 2, K1, &CROP, None, 100).unwrap(),
        1
    );
    let row = REPO.get_on(&conn, 2).unwrap().unwrap();
    assert_eq!(row.file_key.as_deref(), Some(K1));
    assert_eq!(
        (row.crop_cx, row.crop_cy, row.crop_size, row.rotation),
        (Some(0.25), Some(0.75), Some(0.5), 90)
    );
    assert_eq!((row.rev, row.updated_at_utc), (1, 100));

    assert_eq!(REPO.clear_photo_on(&conn, 2, None, 200).unwrap(), 2);
    let row = REPO.get_on(&conn, 2).unwrap().expect("row stays");
    assert_eq!(row.file_key, None);
    assert_eq!(
        (row.crop_cx, row.crop_cy, row.crop_size, row.rotation),
        (None, None, None, 0)
    );
    assert_eq!((row.rev, row.updated_at_utc), (2, 200));

    let other = AvatarCrop {
        rotation: 270,
        ..CROP
    };
    assert_eq!(
        REPO.set_photo_on(&conn, 2, K2, &other, None, 300).unwrap(),
        3
    );
    let row = REPO.get_on(&conn, 2).unwrap().unwrap();
    assert_eq!((row.file_key.as_deref(), row.rotation), (Some(K2), 270));
}

#[test]
fn repo_notice_is_given_once_and_keeps_only_the_last() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 79);
    assert_eq!(REPO.take_notice_on(&conn, 2).unwrap(), None);

    REPO.set_photo_on(&conn, 2, K1, &CROP, Some("changed"), 100)
        .unwrap();
    REPO.clear_photo_on(&conn, 2, Some("deleted"), 200).unwrap();
    assert_eq!(
        REPO.take_notice_on(&conn, 2).unwrap().as_deref(),
        Some("deleted")
    );
    assert_eq!(REPO.take_notice_on(&conn, 2).unwrap(), None);
    assert_eq!(REPO.get_on(&conn, 2).unwrap().unwrap().rev, 2);

    // Владелец сам сменил фото: уведомление об Администраторе устарело.
    REPO.set_photo_on(&conn, 2, K1, &CROP, Some("changed"), 300)
        .unwrap();
    REPO.set_photo_on(&conn, 2, K2, &CROP, None, 400).unwrap();
    assert_eq!(REPO.take_notice_on(&conn, 2).unwrap(), None);
}

#[test]
fn repo_list_keeps_cleared_users_and_live_keys_skip_them() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 79);
    REPO.set_photo_on(&conn, 3, K2, &CROP, None, 100).unwrap();
    REPO.set_photo_on(&conn, 2, K1, &CROP, None, 100).unwrap();
    REPO.clear_photo_on(&conn, 2, None, 200).unwrap();

    assert_eq!(
        REPO.list_on(&conn).unwrap(),
        vec![(2, 2, None), (3, 1, Some(K2.to_string()))]
    );
    assert_eq!(
        REPO.live_keys_on(&conn).unwrap(),
        HashSet::from([K2.to_string()])
    );
}

#[test]
fn v079_adds_table_and_keeps_photos() {
    let dir = TempDir::new().unwrap();
    let mut conn = open_at(&dir, 78);
    conn.execute(
        "INSERT INTO user_avatars (user_id, rev, file_key, updated_at_utc)
           VALUES (2, 1, ?1, 1700000000)",
        [K1],
    )
    .unwrap();
    migrations::run_up_to(&mut conn, 79).unwrap();
    assert_eq!(count(&conn, "PRAGMA user_version"), 79);
    assert_eq!(REPO.erased_keys_on(&conn).unwrap(), HashSet::new());
    assert_eq!(
        REPO.live_keys_on(&conn).unwrap(),
        HashSet::from([K1.to_string()])
    );
}

#[test]
fn repo_remembers_replaced_and_cleared_keys() {
    let dir = TempDir::new().unwrap();
    let conn = open_at(&dir, 79);
    REPO.set_photo_on(&conn, 2, K1, &CROP, None, 100).unwrap();
    assert_eq!(REPO.erased_keys_on(&conn).unwrap(), HashSet::new());
    REPO.set_photo_on(&conn, 2, K2, &CROP, None, 200).unwrap();
    assert_eq!(
        REPO.erased_keys_on(&conn).unwrap(),
        HashSet::from([K1.to_string()])
    );
    for now in [300, 400] {
        REPO.clear_photo_on(&conn, 2, None, now).unwrap();
    }
    assert_eq!(
        REPO.erased_keys_on(&conn).unwrap(),
        HashSet::from([K1.to_string(), K2.to_string()])
    );
}
