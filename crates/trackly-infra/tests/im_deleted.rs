//! Список удалённых и тело «Показать» (Фаза 52, ADM-03, D-04, D-09): только чтение,
//! последний живой снимок, стёртое навсегда не видно. Данные вымышленные.

use rusqlite::{params, Connection};
use trackly_core::error::AppError;
use trackly_infra::repos::im_ops::{deleted_body_on, deleted_list_on, purge_message_on};
use trackly_infra::repos::SqliteImRepository;
use trackly_infra::test_support::test_db;

const NOW: i64 = 1_700_000_000;

/// Пользователи 1 (Иванов, админ) и 2 (Петров); комната 1 «Тест», комната 2 «Другая»;
/// сообщения 1..=4 в комнате 1 (автор 2), сообщение 5 в комнате 2.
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
    for (id, title) in [(1, "Тест"), (2, "Другая")] {
        conn.execute(
            "INSERT INTO im_conversations (id, kind, title, created_by_user_id, created_at_utc, last_seq) \
             VALUES (?1, 'room', ?2, 1, ?3, 5)",
            params![id, title, NOW],
        )
        .unwrap();
        for u in [1, 2] {
            conn.execute(
                "INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc) \
                 VALUES (?1, ?2, 'member', ?3)",
                params![id, u, NOW],
            )
            .unwrap();
        }
    }
    for (id, conv) in [(1, 1), (2, 1), (3, 1), (4, 1), (5, 2)] {
        conn.execute(
            "INSERT INTO im_messages (id, conversation_id, seq, rev, kind, author_user_id, \
             client_msg_id, body_json, body_text, created_at_utc) \
             VALUES (?1, ?2, ?1, ?1, 'text', 2, ?4, ?5, ?3, ?6)",
            params![
                id,
                conv,
                format!("текст {id}"),
                format!("c-{id}"),
                doc(&format!("текст {id}")),
                NOW + id
            ],
        )
        .unwrap();
    }
    (conn, dir)
}

fn doc(text: &str) -> String {
    format!(
        r#"{{"v":1,"doc":{{"type":"doc","content":[{{"type":"paragraph","content":[{{"type":"text","text":"{text}"}}]}}]}}}}"#
    )
}

/// Как `delete_message_core_on`: снимок живого состояния, затем надгробие.
fn soft_delete(conn: &Connection, id: i64, by: i64, at: i64) {
    SqliteImRepository
        .snapshot_message_revision_on(conn, id, at)
        .unwrap();
    conn.execute(
        "UPDATE im_messages SET deleted_at_utc = ?2, deleted_by_user_id = ?3, rev = rev + 100, \
         body_json = '{\"v\":1,\"doc\":{\"type\":\"doc\",\"content\":[]}}', body_text = '' \
         WHERE id = ?1",
        params![id, at, by],
    )
    .unwrap();
}

#[test]
fn list_is_newest_first_marks_admin_and_counts_attachments() {
    let (conn, _d) = world();
    soft_delete(&conn, 1, 2, NOW + 10);
    soft_delete(&conn, 2, 1, NOW + 20);
    conn.execute(
        "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, size_bytes, \
         content_hash, created_at_utc, deleted_at_utc) \
         VALUES ('im_message', 2, 'a.txt', 'text/plain', 3, ?1, ?2, NULL), \
                ('im_message', 2, 'b.txt', 'text/plain', 3, ?1, ?2, ?2)",
        params!["a".repeat(64), NOW],
    )
    .unwrap();
    let page = deleted_list_on(&conn, None, None, 50).unwrap();
    let ids: Vec<i64> = page.rows.iter().map(|r| r.message_id).collect();
    assert_eq!(ids, vec![2, 1]);
    assert!(page.rows[0].deleted_by_admin);
    assert!(!page.rows[1].deleted_by_admin);
    assert_eq!(page.rows[0].attachment_count, 2);
    assert_eq!(page.rows[1].attachment_count, 0);
    assert_eq!(page.rows[0].author_name, "Петров П.П.");
    assert!(page.next_before_id.is_none());
}

#[test]
fn list_paginates_by_cursor_and_filters() {
    let (conn, _d) = world();
    for (id, at) in [(1, 10), (2, 20), (3, 30), (5, 40)] {
        soft_delete(&conn, id, 2, NOW + at);
    }
    let p1 = deleted_list_on(&conn, None, None, 2).unwrap();
    assert_eq!(
        p1.rows.iter().map(|r| r.message_id).collect::<Vec<_>>(),
        vec![5, 3]
    );
    assert_eq!(p1.next_before_id, Some(3));
    let p2 = deleted_list_on(&conn, None, p1.next_before_id, 2).unwrap();
    assert_eq!(
        p2.rows.iter().map(|r| r.message_id).collect::<Vec<_>>(),
        vec![2, 1]
    );
    let by_conv = deleted_list_on(&conn, Some("друг"), None, 50).unwrap();
    assert_eq!(by_conv.rows.len(), 1);
    assert_eq!(by_conv.rows[0].message_id, 5);
    let by_author = deleted_list_on(&conn, Some("ПЕТРОВ"), None, 50).unwrap();
    assert_eq!(by_author.rows.len(), 4);
    let none = deleted_list_on(&conn, Some("нет такого"), None, 50).unwrap();
    assert!(none.rows.is_empty());
}

#[test]
fn purged_message_is_absent_from_list_and_body() {
    let (conn, _d) = world();
    soft_delete(&conn, 1, 2, NOW + 10);
    soft_delete(&conn, 2, 2, NOW + 20);
    purge_message_on(&conn, 1, 1, NOW + 30).unwrap();
    let page = deleted_list_on(&conn, None, None, 50).unwrap();
    assert_eq!(
        page.rows.iter().map(|r| r.message_id).collect::<Vec<_>>(),
        vec![2]
    );
    assert!(matches!(
        deleted_body_on(&conn, 1, 1),
        Err(AppError::NotFound { .. })
    ));
}

#[test]
fn body_comes_from_last_live_snapshot_not_the_empty_tombstone() {
    let (conn, _d) = world();
    // Правка: снимок первой версии, затем новая версия, затем удаление (снимок правки).
    SqliteImRepository
        .snapshot_message_revision_on(&conn, 1, NOW + 5)
        .unwrap();
    conn.execute(
        "UPDATE im_messages SET rev = 50, body_json = ?1, body_text = 'вторая версия' WHERE id = 1",
        [doc("вторая версия")],
    )
    .unwrap();
    soft_delete(&conn, 1, 2, NOW + 10);
    let body = deleted_body_on(&conn, 1, 1).unwrap();
    assert_eq!(body.body_text, "вторая версия");
    assert!(body.body_json.contains("вторая версия"));
    assert_eq!(body.author_user_id, Some(2));
}

#[test]
fn body_without_live_snapshot_is_empty() {
    let (conn, _d) = world();
    conn.execute(
        "UPDATE im_messages SET deleted_at_utc = ?1, deleted_by_user_id = 2 WHERE id = 1",
        [NOW + 10],
    )
    .unwrap();
    let body = deleted_body_on(&conn, 1, 1).unwrap();
    assert_eq!(body.body_text, "");
    assert!(body.attachments.is_empty());
}

#[test]
fn body_attachments_include_removed_and_missing_rows() {
    let (conn, _d) = world();
    let hash = "b".repeat(64);
    for (name, removed) in [("a.txt", false), ("b.txt", true)] {
        conn.execute(
            "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, size_bytes, \
             content_hash, created_at_utc, deleted_at_utc) \
             VALUES ('im_message', 1, ?1, 'text/plain', 3, ?2, ?3, ?4)",
            params![name, hash, NOW, if removed { Some(NOW + 1) } else { None }],
        )
        .unwrap();
    }
    let ids: Vec<i64> = conn
        .prepare("SELECT id FROM attachments ORDER BY id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .map(Result::unwrap)
        .collect();
    let with_files = format!(
        r#"{{"v":1,"doc":{{"type":"doc","content":[{{"type":"paragraph","content":[{{"type":"text","text":"с файлами"}}]}},{}]}}}}"#,
        ids.iter()
            .chain(std::iter::once(&9999))
            .map(|i| format!(r#"{{"type":"attachment","attrs":{{"attachmentId":{i}}}}}"#))
            .collect::<Vec<_>>()
            .join(",")
    );
    conn.execute(
        "UPDATE im_messages SET body_json = ?1, body_text = 'с файлами' WHERE id = 1",
        [with_files],
    )
    .unwrap();
    soft_delete(&conn, 1, 2, NOW + 10);
    let body = deleted_body_on(&conn, 1, 1).unwrap();
    assert_eq!(body.attachments.len(), 3, "{:?}", body.attachments);
    let a = body.attachments.iter().find(|x| x.name == "a.txt").unwrap();
    assert!(!a.removed_by_edit);
    assert_eq!(a.content_hash.as_deref(), Some(hash.as_str()));
    let b = body.attachments.iter().find(|x| x.name == "b.txt").unwrap();
    assert!(b.removed_by_edit);
    let missing = body.attachments.iter().find(|x| x.id == 9999).unwrap();
    assert!(missing.content_hash.is_none());
}

#[test]
fn body_rejects_foreign_conversation_and_live_message() {
    let (conn, _d) = world();
    soft_delete(&conn, 1, 2, NOW + 10);
    assert!(matches!(
        deleted_body_on(&conn, 2, 1),
        Err(AppError::NotFound { .. })
    ));
    assert!(matches!(
        deleted_body_on(&conn, 1, 2),
        Err(AppError::NotFound { .. })
    ));
}
