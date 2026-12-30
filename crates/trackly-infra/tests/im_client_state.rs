//! Тесты клиентского состояния мессенджера (Phase 48 Plan 02): курсор прочтения,
//! черновики, оформление, скрытие. Только вымышленные данные.

use rusqlite::Connection;
use trackly_core::error::AppError;
use trackly_infra::repos::im_ops::{
    add_members_on, advance_read_on, delete_draft_on, hide_on, list_drafts_on, mute_set_on,
    prefs_get_on, prefs_set_on, upsert_draft_on, LinkPrefsRow, PrefsPatch,
};
use trackly_infra::repos::SqliteImRepository;
use trackly_infra::test_support::test_db;

const NOW: i64 = 1_700_000_000;

fn seed_user(conn: &Connection, login: &str, full: &str) -> i64 {
    conn.execute(
        "INSERT INTO users (login, full_name, role, created_at_utc, updated_at_utc) \
         VALUES (?1, ?2, 'admin', ?3, ?3)",
        rusqlite::params![login, full, NOW],
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// Комната (id 1) с last_seq = 10; автор и участник.
fn room() -> (Connection, tempfile::TempDir, i64, i64) {
    let (conn, dir) = test_db();
    let a = seed_user(&conn, "ivanov", "Иванов И.И.");
    let b = seed_user(&conn, "petrov", "Петров П.П.");
    conn.execute(
        "INSERT INTO im_conversations (id, kind, title, created_by_user_id, created_at_utc, last_seq) \
         VALUES (1, 'room', 'Тест', ?1, ?2, 10)",
        rusqlite::params![a, NOW],
    )
    .unwrap();
    for (u, role) in [(a, "creator"), (b, "member")] {
        conn.execute(
            "INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc) \
             VALUES (1, ?1, ?2, ?3)",
            rusqlite::params![u, role, NOW],
        )
        .unwrap();
    }
    (conn, dir, a, b)
}

fn read_state(conn: &Connection, u: i64) -> (i64, Option<i64>) {
    conn.query_row(
        "SELECT last_read_seq, last_read_at_utc FROM im_members WHERE conversation_id = 1 AND user_id = ?1",
        [u],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )
    .unwrap()
}

fn leave(conn: &Connection, u: i64) {
    conn.execute(
        "UPDATE im_members SET left_at_utc = ?2, left_seq = 10 WHERE conversation_id = 1 AND user_id = ?1",
        rusqlite::params![u, NOW],
    )
    .unwrap();
}

#[test]
fn advance_read_is_monotonic_and_clamped() {
    let (conn, _d, _a, b) = room();
    assert!(advance_read_on(&conn, 1, b, 4, NOW + 1).unwrap());
    assert_eq!(read_state(&conn, b), (4, Some(NOW + 1)));
    // откат назад не меняет курсор
    assert!(!advance_read_on(&conn, 1, b, 2, NOW + 2).unwrap());
    assert_eq!(read_state(&conn, b), (4, Some(NOW + 1)));
    // up_to больше last_seq усекается
    assert!(advance_read_on(&conn, 1, b, 99, NOW + 3).unwrap());
    assert_eq!(read_state(&conn, b), (10, Some(NOW + 3)));
}

#[test]
fn advance_read_repeat_keeps_timestamp() {
    let (conn, _d, _a, b) = room();
    advance_read_on(&conn, 1, b, 5, NOW + 1).unwrap();
    assert!(!advance_read_on(&conn, 1, b, 5, NOW + 9).unwrap());
    assert_eq!(read_state(&conn, b), (5, Some(NOW + 1)));
}

#[test]
fn advance_read_ignores_departed_member() {
    let (conn, _d, _a, b) = room();
    leave(&conn, b);
    assert!(!advance_read_on(&conn, 1, b, 7, NOW + 1).unwrap());
    assert_eq!(read_state(&conn, b), (0, None));
    // и не-участник
    assert!(!advance_read_on(&conn, 1, 9999, 7, NOW + 1).unwrap());
}

#[test]
fn drafts_upsert_list_delete_and_isolation() {
    let (conn, _d, a, b) = room();
    upsert_draft_on(&conn, a, 1, "первое", "text", NOW).unwrap();
    upsert_draft_on(&conn, a, 1, "второе", "doc", NOW).unwrap();
    upsert_draft_on(&conn, b, 1, "чужое", "text", NOW).unwrap();
    let mine = list_drafts_on(&conn, a).unwrap();
    assert_eq!(mine.len(), 1);
    assert_eq!(mine[0].body, "второе");
    assert_eq!(mine[0].format, "doc");
    // тот же now: метка строго выросла
    assert_eq!(mine[0].updated_at_utc, NOW + 1);
    assert_eq!(delete_draft_on(&conn, a, 1).unwrap(), 1);
    assert_eq!(delete_draft_on(&conn, a, 1).unwrap(), 0);
    assert_eq!(list_drafts_on(&conn, b).unwrap().len(), 1);
    assert!(matches!(
        upsert_draft_on(&conn, a, 1, "x", "html", NOW),
        Err(AppError::Validation { .. })
    ));
}

#[test]
fn prefs_defaults_partial_update_and_whitelist() {
    let (conn, _d, a, _b) = room();
    let dir_icon = |c: &Connection| {
        let p = prefs_get_on(c, a).unwrap();
        (p.direction, p.icon)
    };
    assert_eq!(dir_icon(&conn), ("A".to_string(), 3));
    let patch = |f: &dyn Fn(&mut PrefsPatch)| {
        let mut p = PrefsPatch::default();
        f(&mut p);
        p
    };
    prefs_set_on(&conn, a, &patch(&|p| p.direction = Some("B".into())), NOW).unwrap();
    assert_eq!(dir_icon(&conn), ("B".to_string(), 3));
    prefs_set_on(&conn, a, &patch(&|p| p.icon = Some(1)), NOW).unwrap();
    assert_eq!(dir_icon(&conn), ("B".to_string(), 1));
    assert!(prefs_set_on(&conn, a, &patch(&|p| p.direction = Some("X".into())), NOW).is_err());
    assert!(prefs_set_on(&conn, a, &patch(&|p| p.icon = Some(4)), NOW).is_err());
    assert!(prefs_set_on(&conn, a, &patch(&|p| p.theme = Some("red".into())), NOW).is_err());
    assert!(prefs_set_on(&conn, a, &patch(&|p| p.notif_kind = Some("x".into())), NOW).is_err());
    assert!(prefs_set_on(&conn, a, &patch(&|p| p.notif_mode = Some("x".into())), NOW).is_err());
    assert_eq!(dir_icon(&conn), ("B".to_string(), 1));
    // расширенные поля: умолчания и частичная запись
    let d = prefs_get_on(&conn, a).unwrap();
    assert_eq!((d.theme.as_str(), d.notif_kind.as_str()), ("system", "own"));
    prefs_set_on(
        &conn,
        a,
        &patch(&|p| {
            p.theme = Some("dark".into());
            p.notif_sound = Some(false);
            p.notif_sound_set = Some("bell".into());
        }),
        NOW,
    )
    .unwrap();
    let d = prefs_get_on(&conn, a).unwrap();
    assert_eq!(d.theme, "dark");
    assert_eq!(d.notif_sound_set, "bell");
    assert!(!d.notif_sound && d.notif_enabled && d.notif_reactions);
    assert_eq!(d.direction, "B");
    // поводы V081: по умолчанию включены, запись одного не трогает остальные
    assert_eq!(
        LinkPrefsRow {
            direction: "A".into(),
            icon: 3,
            theme: "system".into(),
            notif_sound: true,
            notif_sound_set: "bright".into(),
            ..d.clone()
        },
        LinkPrefsRow::default()
    );
    let mut want = d;
    for (set, expect) in [
        (
            (|p| p.notif_chat_messages = Some(false)) as fn(&mut PrefsPatch),
            (|r| r.notif_chat_messages = false) as fn(&mut LinkPrefsRow),
        ),
        (
            (|p| p.notif_chat_mentions = Some(false)) as fn(&mut PrefsPatch),
            (|r| r.notif_chat_mentions = false) as fn(&mut LinkPrefsRow),
        ),
        (
            (|p| p.notif_req_messages = Some(false)) as fn(&mut PrefsPatch),
            (|r| r.notif_req_messages = false) as fn(&mut LinkPrefsRow),
        ),
        (
            (|p| p.notif_req_mentions = Some(false)) as fn(&mut PrefsPatch),
            (|r| r.notif_req_mentions = false) as fn(&mut LinkPrefsRow),
        ),
        (
            (|p| p.notif_req_new = Some(false)) as fn(&mut PrefsPatch),
            (|r| r.notif_req_new = false) as fn(&mut LinkPrefsRow),
        ),
        (
            (|p| p.notif_req_status = Some(false)) as fn(&mut PrefsPatch),
            (|r| r.notif_req_status = false) as fn(&mut LinkPrefsRow),
        ),
        (
            (|p| p.notif_req_other = Some(false)) as fn(&mut PrefsPatch),
            (|r| r.notif_req_other = false) as fn(&mut LinkPrefsRow),
        ),
    ] {
        prefs_set_on(&conn, a, &patch(&set), NOW).unwrap();
        expect(&mut want);
        assert_eq!(prefs_get_on(&conn, a).unwrap(), want);
    }
}

#[test]
fn mute_sets_own_row_only_and_is_idempotent() {
    let (conn, _d, a, b) = room();
    let muted = |u: i64| -> i64 {
        conn.query_row(
            "SELECT muted FROM im_members WHERE conversation_id = 1 AND user_id = ?1",
            [u],
            |r| r.get(0),
        )
        .unwrap()
    };
    assert_eq!(muted(a), 0);
    mute_set_on(&conn, a, 1, true).unwrap();
    mute_set_on(&conn, a, 1, true).unwrap();
    assert_eq!((muted(a), muted(b)), (1, 0));
    mute_set_on(&conn, a, 1, false).unwrap();
    assert_eq!(muted(a), 0);
    assert!(matches!(
        mute_set_on(&conn, a, 999, true),
        Err(AppError::NotFound { .. })
    ));
}

fn hidden(conn: &Connection, u: i64) -> Option<i64> {
    conn.query_row(
        "SELECT hidden_at_utc FROM im_members WHERE conversation_id = 1 AND user_id = ?1",
        [u],
        |r| r.get(0),
    )
    .unwrap()
}

#[test]
fn hide_only_for_departed_and_idempotent() {
    let (conn, _d, _a, b) = room();
    assert!(!hide_on(&conn, 1, b, NOW + 1).unwrap());
    assert_eq!(hidden(&conn, b), None);
    leave(&conn, b);
    assert!(hide_on(&conn, 1, b, NOW + 2).unwrap());
    assert!(!hide_on(&conn, 1, b, NOW + 3).unwrap());
    assert_eq!(hidden(&conn, b), Some(NOW + 2));
}

#[test]
fn rejoin_and_add_members_reset_hidden() {
    let (conn, _d, a, b) = room();
    leave(&conn, b);
    hide_on(&conn, 1, b, NOW + 1).unwrap();
    // возврат через add_members_on (путь rejoin_member_on)
    add_members_on(&conn, a, 1, &[b], NOW + 5).unwrap();
    assert_eq!(hidden(&conn, b), None);
    // прямой rejoin
    leave(&conn, b);
    hide_on(&conn, 1, b, NOW + 6).unwrap();
    SqliteImRepository
        .rejoin_member_on(&conn, 1, b, NOW + 7)
        .unwrap();
    assert_eq!(hidden(&conn, b), None);
    // новый участник входит с NULL
    let c = seed_user(&conn, "sidorov", "Сидоров С.С.");
    SqliteImRepository
        .insert_member_joined_on(&conn, 1, c, "member", NOW + 8)
        .unwrap();
    assert_eq!(hidden(&conn, c), None);
}
