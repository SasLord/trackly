//! История правок (Фаза 52-13, ADM-05): дедупликация снимков по `edited_at_utc`,
//! вложения версий, пометка «убрано правкой». Только чтение. Данные вымышленные.

use rusqlite::{params, Connection};
use trackly_core::error::AppError;
use trackly_infra::repos::SqliteImRepository;
use trackly_infra::test_support::test_db;

const NOW: i64 = 1_700_000_000;

fn world() -> (Connection, tempfile::TempDir) {
    let (conn, dir) = test_db();
    for (login, name) in [("ivanov", "Иванов И.И."), ("petrov", "Петров П.П.")] {
        conn.execute(
            "INSERT INTO users (login, full_name, role, created_at_utc, updated_at_utc) \
             VALUES (?1, ?2, 'admin', ?3, ?3)",
            params![login, name, NOW],
        )
        .unwrap();
    }
    for id in [1, 2] {
        conn.execute(
            "INSERT INTO im_conversations (id, kind, title, created_by_user_id, created_at_utc, last_seq) \
             VALUES (?1, 'room', 'Тест', 2, ?2, 50)",
            params![id, NOW],
        )
        .unwrap();
    }
    (conn, dir)
}

fn doc(text: &str, files: &[i64]) -> String {
    let media: String = files
        .iter()
        .map(|i| format!(r#",{{"type":"attachment","attrs":{{"attachmentId":{i}}}}}"#))
        .collect();
    format!(
        r#"{{"v":1,"doc":{{"type":"doc","content":[{{"type":"paragraph","content":[{{"type":"text","text":"{text}"}}]}}{media}]}}}}"#
    )
}

fn insert_msg(conn: &Connection, id: i64, conv: i64, text: &str) {
    conn.execute(
        "INSERT INTO im_messages (id, conversation_id, seq, rev, kind, author_user_id, \
         client_msg_id, body_json, body_text, created_at_utc) \
         VALUES (?1, ?2, ?1, ?1, 'text', 2, ?3, ?4, ?5, ?6)",
        params![id, conv, format!("c-{id}"), doc(text, &[]), text, NOW + 10],
    )
    .unwrap();
}

fn add_file(conn: &Connection, msg: i64, name: &str) -> i64 {
    conn.execute(
        "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, size_bytes, \
         content_hash, created_at_utc) VALUES ('im_message', ?1, ?2, 'text/plain', 3, ?3, ?4)",
        params![msg, name, "c".repeat(64), NOW],
    )
    .unwrap();
    conn.last_insert_rowid()
}

/// Как правка/реакция: снимок текущего состояния, затем новое состояние.
fn bump(conn: &Connection, id: i64, body: Option<(&str, &[i64])>, edited_at: Option<i64>) {
    SqliteImRepository
        .snapshot_message_revision_on(conn, id, NOW + 1000)
        .unwrap();
    match (body, edited_at) {
        (Some((t, files)), Some(at)) => conn
            .execute(
                "UPDATE im_messages SET body_json = ?2, body_text = ?3, rev = rev + 1, \
                 edited_at_utc = ?4 WHERE id = ?1",
                params![id, doc(t, files), t, at],
            )
            .unwrap(),
        _ => conn
            .execute("UPDATE im_messages SET rev = rev + 1 WHERE id = ?1", [id])
            .unwrap(),
    };
}

#[test]
fn three_snapshots_with_one_edited_at_make_one_version() {
    let (conn, _d) = world();
    insert_msg(&conn, 1, 1, "исходный");
    bump(&conn, 1, Some(("правка", &[])), Some(NOW + 100));
    // три бампа rev без правки текста (реакции, закреп): три снимка с одним edited_at
    for _ in 0..3 {
        bump(&conn, 1, None, None);
    }
    let r = SqliteImRepository.revisions_for_on(&conn, 1, 1).unwrap();
    assert_eq!(r.versions.len(), 2, "{:?}", r.versions);
    assert_eq!(r.versions[0].body_text, "правка");
    assert_eq!(r.versions[0].at_utc, NOW + 100);
    assert!(!r.versions[0].original);
    assert_eq!(r.versions[1].body_text, "исходный");
    assert!(r.versions[1].original);
    assert_eq!(
        r.versions[1].at_utc,
        NOW + 10,
        "время исходного = created_at"
    );
}

#[test]
fn unedited_message_is_one_original_version() {
    let (conn, _d) = world();
    insert_msg(&conn, 1, 1, "без правок");
    let r = SqliteImRepository.revisions_for_on(&conn, 1, 1).unwrap();
    assert_eq!(r.versions.len(), 1);
    assert!(r.versions[0].original);
}

#[test]
fn removed_by_edit_marks_file_in_older_version_only() {
    let (conn, _d) = world();
    insert_msg(&conn, 1, 1, "с файлами");
    let keep = add_file(&conn, 1, "keep.txt");
    let drop = add_file(&conn, 1, "drop.txt");
    conn.execute(
        "UPDATE im_messages SET body_json = ?2 WHERE id = ?1",
        params![1, doc("с файлами", &[keep, drop])],
    )
    .unwrap();
    bump(&conn, 1, Some(("без одного", &[keep])), Some(NOW + 100));
    conn.execute(
        "UPDATE attachments SET deleted_at_utc = ?2 WHERE id = ?1",
        params![drop, NOW + 100],
    )
    .unwrap();
    let r = SqliteImRepository.revisions_for_on(&conn, 1, 1).unwrap();
    assert_eq!(r.versions.len(), 2);
    let newest = &r.versions[0];
    assert_eq!(newest.attachments.len(), 1);
    assert!(!newest.attachments[0].removed_by_edit);
    let older = &r.versions[1];
    assert_eq!(
        older.attachments.len(),
        2,
        "убранный файл остаётся в старой версии"
    );
    let flag = |id: i64| {
        older
            .attachments
            .iter()
            .find(|a| a.row.id == id)
            .unwrap()
            .removed_by_edit
    };
    assert!(flag(drop));
    assert!(!flag(keep));
}

#[test]
fn deleted_message_uses_live_snapshots_only() {
    let (conn, _d) = world();
    insert_msg(&conn, 1, 1, "исходный");
    bump(&conn, 1, Some(("правка", &[])), Some(NOW + 100));
    SqliteImRepository
        .snapshot_message_revision_on(&conn, 1, NOW + 500)
        .unwrap();
    conn.execute(
        "UPDATE im_messages SET deleted_at_utc = ?1, deleted_by_user_id = 1, rev = rev + 1, \
         body_json = '{\"v\":1,\"doc\":{\"type\":\"doc\",\"content\":[]}}', body_text = '' \
         WHERE id = 1",
        [NOW + 500],
    )
    .unwrap();
    let r = SqliteImRepository.revisions_for_on(&conn, 1, 1).unwrap();
    let texts: Vec<&str> = r.versions.iter().map(|v| v.body_text.as_str()).collect();
    assert_eq!(texts, vec!["правка", "исходный"]);
}

#[test]
fn foreign_conversation_and_purged_are_not_found() {
    let (conn, _d) = world();
    insert_msg(&conn, 1, 1, "текст");
    let wrong_conv = SqliteImRepository.revisions_for_on(&conn, 2, 1);
    assert!(matches!(wrong_conv, Err(AppError::NotFound { .. })));
    conn.execute(
        "UPDATE im_messages SET purged_at_utc = ?1 WHERE id = 1",
        [NOW + 5],
    )
    .unwrap();
    let purged = SqliteImRepository.revisions_for_on(&conn, 1, 1);
    assert!(matches!(purged, Err(AppError::NotFound { .. })));
    let missing = SqliteImRepository.revisions_for_on(&conn, 1, 999);
    assert!(matches!(missing, Err(AppError::NotFound { .. })));
}
