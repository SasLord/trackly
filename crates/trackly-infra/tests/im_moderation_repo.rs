//! Репозиторий журнала модерации (Phase 52 Plan 03). Только вымышленные данные.

use rusqlite::Connection;
use serde_json::json;
use tempfile::TempDir;

use trackly_infra::db::migrations;
use trackly_infra::db::pragmas::apply_writer_pragmas;
use trackly_infra::repos::im_moderation_sqlite::{
    actions_of_group, ModLogFilter, NewModLogEntry, SqliteImModerationRepository,
};

fn open(dir: &TempDir) -> Connection {
    let mut conn = Connection::open(dir.path().join("mod-repo.db")).expect("open");
    apply_writer_pragmas(&conn).expect("pragmas");
    migrations::run_up_to(&mut conn, 72).expect("migrate");
    conn
}

fn entry(at: i64, actor: i64, action: &str, mode: Option<&str>) -> NewModLogEntry {
    NewModLogEntry {
        at_utc: at,
        actor_user_id: Some(actor),
        via: "browser".into(),
        action: action.into(),
        conversation_id: Some(7),
        mode_id: mode.map(str::to_string),
        detail_json: Some(json!({"k": 1})),
    }
}

#[test]
fn im_moderation_repo_insert_roundtrip_keeps_all_fields() {
    let dir = TempDir::new().unwrap();
    let conn = open(&dir);
    let repo = SqliteImModerationRepository;
    let e = NewModLogEntry {
        at_utc: 1_700_000_000,
        actor_user_id: Some(3),
        via: "desktop".into(),
        action: "conv_open".into(),
        conversation_id: Some(11),
        mode_id: Some("m-1".into()),
        detail_json: Some(json!({"reason": "button"})),
    };
    let id = repo.insert_on(&conn, &e).unwrap();
    let rows = repo
        .list_on(&conn, &ModLogFilter::default(), None, 50)
        .unwrap();
    assert_eq!(rows.len(), 1);
    let r = &rows[0];
    assert_eq!(r.id, id);
    assert_eq!(r.at_utc, 1_700_000_000);
    assert_eq!(r.actor_user_id, Some(3));
    assert_eq!(r.via, "desktop");
    assert_eq!(r.action, "conv_open");
    assert_eq!(r.conversation_id, Some(11));
    assert_eq!(r.mode_id.as_deref(), Some("m-1"));
    // репозиторий не добавляет в detail ничего своего
    assert_eq!(r.detail_json.as_deref(), Some(r#"{"reason":"button"}"#));
}

#[test]
fn im_moderation_repo_rejects_non_object_detail() {
    let dir = TempDir::new().unwrap();
    let conn = open(&dir);
    let mut e = entry(1, 1, "conv_open", None);
    e.detail_json = Some(json!("текст"));
    assert!(SqliteImModerationRepository.insert_on(&conn, &e).is_err());
}

#[test]
fn im_moderation_repo_list_is_newest_first_with_cursor() {
    let dir = TempDir::new().unwrap();
    let conn = open(&dir);
    let repo = SqliteImModerationRepository;
    for (at, a) in [
        (100, "conv_open"),
        (200, "conv_open"),
        (200, "file_download"),
    ] {
        repo.insert_on(&conn, &entry(at, 1, a, None)).unwrap();
    }
    let f = ModLogFilter::default();
    let p1 = repo.list_on(&conn, &f, None, 2).unwrap();
    assert_eq!(p1.len(), 2);
    assert_eq!(
        (p1[0].at_utc, p1[0].action.as_str()),
        (200, "file_download")
    );
    assert_eq!(p1[1].at_utc, 200);
    let last = p1.last().unwrap();
    let p2 = repo
        .list_on(&conn, &f, Some((last.at_utc, last.id)), 2)
        .unwrap();
    assert_eq!(p2.len(), 1);
    assert_eq!(p2[0].at_utc, 100);
}

#[test]
fn im_moderation_repo_filters_by_group_and_actor() {
    let dir = TempDir::new().unwrap();
    let conn = open(&dir);
    let repo = SqliteImModerationRepository;
    repo.insert_on(&conn, &entry(1, 1, "mode_on", Some("a")))
        .unwrap();
    repo.insert_on(&conn, &entry(2, 2, "conv_open", None))
        .unwrap();
    repo.insert_on(&conn, &entry(3, 1, "message_delete", None))
        .unwrap();
    repo.insert_on(&conn, &entry(4, 1, "room_archive", None))
        .unwrap();

    let mode = ModLogFilter {
        actions: actions_of_group("mode")
            .unwrap()
            .iter()
            .map(|s| s.to_string())
            .collect(),
        ..Default::default()
    };
    let r = repo.list_on(&conn, &mode, None, 50).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].action, "mode_on");

    let del = ModLogFilter {
        actions: actions_of_group("deletions")
            .unwrap()
            .iter()
            .map(|s| s.to_string())
            .collect(),
        ..Default::default()
    };
    assert_eq!(repo.list_on(&conn, &del, None, 50).unwrap().len(), 1);

    let by_actor = ModLogFilter {
        actor_user_id: Some(2),
        ..Default::default()
    };
    let r = repo.list_on(&conn, &by_actor, None, 50).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].action, "conv_open");
    assert!(actions_of_group("nope").is_none());
}

#[test]
fn im_moderation_repo_unpaired_modes_are_found_with_last_record_time() {
    let dir = TempDir::new().unwrap();
    let conn = open(&dir);
    let repo = SqliteImModerationRepository;
    repo.insert_on(&conn, &entry(10, 1, "mode_on", Some("open")))
        .unwrap();
    repo.insert_on(&conn, &entry(40, 1, "conv_open", Some("open")))
        .unwrap();
    repo.insert_on(&conn, &entry(20, 2, "mode_on", Some("closed")))
        .unwrap();
    repo.insert_on(&conn, &entry(30, 2, "mode_off", Some("closed")))
        .unwrap();
    let u = repo.unpaired_modes_on(&conn).unwrap();
    assert_eq!(u.len(), 1);
    assert_eq!(u[0].mode_id, "open");
    assert_eq!(u[0].actor_user_id, Some(1));
    assert_eq!(u[0].via, "browser");
    assert_eq!(u[0].last_at_utc, 40);
}
