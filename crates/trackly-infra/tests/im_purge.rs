//! Стирание сообщения навсегда (Фаза 52, D-10, D-11, D-13): надгробие, фильтры
//! страничных чтений, доставка дельтой, независимость пересланных копий.
//! Данные вымышленные.

use rusqlite::{params, Connection};
use trackly_core::domain::im::member_window;
use trackly_infra::repos::im_ops::{fts_delete_on, purge_message_on};
use trackly_infra::repos::im_sqlite::HistoryPointer;
use trackly_infra::repos::{SqliteAttachmentRepository, SqliteImRepository};
use trackly_infra::test_support::test_db;

const NOW: i64 = 1_700_000_000;

/// Комната 1, сообщения seq 1..=6 (rev = seq), автор 1, читатель 2; у каждого версия
/// ревизии и запись FTS.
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
    conn.execute(
        "INSERT INTO im_conversations (id, kind, title, created_by_user_id, created_at_utc, last_seq) \
         VALUES (1, 'room', 'Тест', 1, ?1, 6)",
        [NOW],
    )
    .unwrap();
    for (u, role) in [(1, "creator"), (2, "member")] {
        conn.execute(
            "INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc) \
             VALUES (1, ?1, ?2, ?3)",
            params![u, role, NOW],
        )
        .unwrap();
    }
    for seq in 1..=6 {
        conn.execute(
            "INSERT INTO im_messages (id, conversation_id, seq, rev, kind, author_user_id, \
             client_msg_id, body_json, body_text, created_at_utc) \
             VALUES (?1, 1, ?1, ?1, 'text', 1, ?4, '{\"v\":1}', ?2, ?3)",
            params![seq, format!("текст {seq}"), NOW, format!("c-{seq}")],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO im_messages_fts(rowid, body_norm) VALUES (?1, ?2)",
            params![seq, format!("текст {seq}")],
        )
        .unwrap();
    }
    (conn, dir)
}

/// Удалить сообщение как это делает `delete_message_on` (тело стёрто, версия снята).
fn soft_delete(conn: &Connection, id: i64, rev: i64) {
    SqliteImRepository
        .snapshot_message_revision_on(conn, id, NOW + 1)
        .unwrap();
    conn.execute(
        "UPDATE im_messages SET deleted_at_utc = ?2, deleted_by_user_id = 1, rev = ?3, \
         body_json = '{\"v\":1,\"doc\":{\"type\":\"doc\",\"content\":[]}}', body_text = '' \
         WHERE id = ?1",
        params![id, NOW + 2, rev],
    )
    .unwrap();
    fts_delete_on(conn, id).unwrap();
}

/// Надгробие прямым UPDATE (для тестов фильтров чтения).
fn tombstone(conn: &Connection, id: i64, rev: i64) {
    soft_delete(conn, id, rev);
    conn.execute(
        "UPDATE im_messages SET purged_at_utc = ?2, author_user_id = NULL, \
         client_msg_id = NULL, rev = ?3 WHERE id = ?1",
        params![id, NOW + 3, rev],
    )
    .unwrap();
    conn.execute(
        "DELETE FROM im_message_revisions WHERE message_id = ?1",
        [id],
    )
    .unwrap();
}

fn seqs(rows: &[trackly_infra::repos::im_sqlite::ImMessageRow]) -> Vec<i64> {
    rows.iter().map(|r| r.seq).collect()
}

#[test]
fn purge_pages_exclude_tombstone() {
    let (c, _d) = world();
    tombstone(&c, 3, 7);
    let repo = SqliteImRepository;
    let w = member_window(1, None);
    let last = repo.messages_last_page_on(&c, 1, &w, 50).unwrap();
    assert_eq!(seqs(&last), vec![1, 2, 4, 5, 6]);
    let win = repo.messages_window_on(&c, 1, &w, 50).unwrap();
    assert_eq!(seqs(&win), vec![1, 2, 4, 5, 6]);
    let (page, _, _) = repo
        .history_page_on(&c, 1, &w, HistoryPointer::Last, 50)
        .unwrap();
    assert_eq!(seqs(&page), vec![1, 2, 4, 5, 6]);
}

#[test]
fn purge_delta_returns_tombstone_with_flags_and_empty_body() {
    let (c, _d) = world();
    tombstone(&c, 3, 7);
    let repo = SqliteImRepository;
    let w = member_window(1, None);
    // курсор клиента стоял на rev 6 до стирания
    let delta = repo.messages_after_rev_on(&c, 1, 6, &w, 50).unwrap();
    assert_eq!(delta.len(), 1);
    let t = &delta[0];
    assert_eq!(t.id, 3);
    assert_eq!(t.seq, 3, "seq прежний");
    assert_eq!(t.rev, 7);
    assert!(t.deleted && t.purged);
    assert!(t.body_text.is_empty());
    assert_eq!(t.author_user_id, None);
    assert_eq!(t.client_msg_id, None);
    assert_eq!(repo.count_after_rev_on(&c, 1, 6, &w).unwrap(), 1);
    assert_eq!(repo.last_rev_on(&c, 1, 1).unwrap(), 7);
}

#[test]
fn purge_has_older_ignores_tombstone() {
    let (c, _d) = world();
    tombstone(&c, 1, 7);
    let repo = SqliteImRepository;
    let w = member_window(1, None);
    // перед seq 2 осталось только надгробие: старше ничего нет
    let (rows, has_older, has_newer) = repo
        .history_page_on(&c, 1, &w, HistoryPointer::Before(2), 50)
        .unwrap();
    assert!(rows.is_empty());
    assert!(!has_older, "надгробие не считается старшей страницей");
    assert!(has_newer, "дальше сообщения 3..6");
    let (rows, has_older, _) = repo
        .history_page_on(&c, 1, &w, HistoryPointer::Last, 2)
        .unwrap();
    assert_eq!(seqs(&rows), vec![5, 6]);
    assert!(has_older);
}

#[test]
fn purge_preview_takes_previous_surviving_message() {
    let (c, _d) = world();
    tombstone(&c, 6, 7);
    let repo = SqliteImRepository;
    let w = member_window(1, None);
    let last = repo.messages_last_page_on(&c, 1, &w, 1).unwrap();
    assert_eq!(seqs(&last), vec![5]);
}

#[test]
fn purge_left_view_does_not_return_tombstone() {
    let (c, _d) = world();
    tombstone(&c, 3, 7);
    let repo = SqliteImRepository;
    // вышедший с left_seq = 5: дельта и последняя страница без надгробия
    let w = member_window(1, Some(5));
    let last = repo.left_view_last_page_on(&c, 1, &w, 50).unwrap();
    assert_eq!(seqs(&last), vec![1, 2, 4, 5]);
    let delta = repo.left_view_after_rev_on(&c, 1, 0, &w, 50).unwrap();
    assert!(delta.iter().all(|r| r.seq != 3 && !r.purged));
    let (page, _, _) = repo
        .left_view_page_on(&c, 1, &w, HistoryPointer::Last, 50)
        .unwrap();
    assert_eq!(seqs(&page), vec![1, 2, 4, 5]);
}

#[test]
fn purge_row_without_tombstone_has_purged_false() {
    let (c, _d) = world();
    let w = member_window(1, None);
    let rows = SqliteImRepository
        .messages_window_on(&c, 1, &w, 50)
        .unwrap();
    assert!(rows.iter().all(|r| !r.purged));
}

// --- импорты Task 2 используются ниже ---

fn attach(conn: &Connection, msg: i64, hash: &str, deleted: bool) -> i64 {
    conn.execute(
        "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, size_bytes, \
         content_hash, uploaded_by_user_id, created_at_utc, deleted_at_utc) \
         VALUES ('im_message', ?1, 'схема.png', 'image/png', 10, ?2, 1, ?3, ?4)",
        params![msg, hash, NOW, deleted.then_some(NOW + 1)],
    )
    .unwrap();
    conn.last_insert_rowid()
}

fn count(conn: &Connection, sql: &str, id: i64) -> i64 {
    conn.query_row(sql, [id], |r| r.get(0)).unwrap()
}

/// Поля надгробия: автор, клиентский id, автор пересылки, ответ, метка, rev, тело.
type TombstoneRow = (
    Option<i64>,
    Option<String>,
    Option<String>,
    Option<i64>,
    Option<i64>,
    i64,
    String,
);

#[test]
fn purge_message_wipes_text_versions_fts_and_attachments() {
    let (c, _d) = world();
    soft_delete(&c, 3, 7);
    c.execute("UPDATE im_conversations SET last_seq = 7 WHERE id = 1", [])
        .unwrap();
    // версия вышедшего участника (D-11) хранится в ревизиях
    assert_eq!(
        count(
            &c,
            "SELECT COUNT(*) FROM im_message_revisions WHERE message_id = ?1",
            3
        ),
        1
    );
    attach(&c, 3, "hash-a", false);
    attach(&c, 3, "hash-a-old", true);
    let out = purge_message_on(&c, 1, 3, NOW + 10).unwrap();
    assert_eq!(out.effect.conversation_id, 1);
    let mut hashes = out.hashes_to_remove.clone();
    hashes.sort();
    assert_eq!(hashes, vec!["hash-a".to_string(), "hash-a-old".to_string()]);
    let (author, client, fwd, reply, purged, rev, body): TombstoneRow = c
        .query_row(
            "SELECT author_user_id, client_msg_id, fwd_author_name, reply_to_id, \
             purged_at_utc, rev, body_text FROM im_messages WHERE id = 3",
            [],
            |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ))
            },
        )
        .unwrap();
    assert_eq!((author, client, fwd, reply), (None, None, None, None));
    assert_eq!(purged, Some(NOW + 10));
    assert_eq!(rev, 8, "новый rev из счётчика беседы");
    assert!(body.is_empty());
    assert_eq!(
        count(
            &c,
            "SELECT COUNT(*) FROM im_message_revisions WHERE message_id = ?1",
            3
        ),
        0
    );
    assert_eq!(
        count(
            &c,
            "SELECT COUNT(*) FROM attachments WHERE parent_kind = 'im_message' AND parent_id = ?1",
            3
        ),
        0
    );
    assert_eq!(
        count(
            &c,
            "SELECT COUNT(*) FROM im_messages_fts WHERE rowid = ?1",
            3
        ),
        0
    );
    // строка осталась ради дельты
    assert_eq!(
        count(&c, "SELECT COUNT(*) FROM im_messages WHERE id = ?1", 3),
        1
    );
}

#[test]
fn purge_keeps_blob_referenced_by_forwarded_copy() {
    let (c, _d) = world();
    soft_delete(&c, 3, 7);
    attach(&c, 3, "shared", false);
    attach(&c, 5, "shared", false); // копия пересылки в другом сообщении
    let out = purge_message_on(&c, 1, 3, NOW + 10).unwrap();
    assert!(
        out.hashes_to_remove.is_empty(),
        "на хеш осталась ссылка копии"
    );
    let n = SqliteAttachmentRepository
        .count_by_hash_on(&c, "shared", None)
        .unwrap();
    assert_eq!(n, 1);
    assert_eq!(
        count(
            &c,
            "SELECT COUNT(*) FROM attachments WHERE parent_id = ?1",
            5
        ),
        1,
        "строка копии не тронута"
    );
}

#[test]
fn purge_rejects_foreign_conversation_not_deleted_and_repeat() {
    let (c, _d) = world();
    c.execute(
        "INSERT INTO im_conversations (id, kind, title, created_by_user_id, created_at_utc, last_seq) \
         VALUES (2, 'room', 'Другая', 1, ?1, 0)",
        [NOW],
    )
    .unwrap();
    soft_delete(&c, 3, 7);
    // чужая беседа неотличима от несуществующего
    assert!(matches!(
        purge_message_on(&c, 2, 3, NOW + 10),
        Err(trackly_core::error::AppError::NotFound { .. })
    ));
    // не удалено
    assert!(matches!(
        purge_message_on(&c, 1, 4, NOW + 10),
        Err(trackly_core::error::AppError::Validation { .. })
    ));
    purge_message_on(&c, 1, 3, NOW + 10).unwrap();
    // повтор
    assert!(matches!(
        purge_message_on(&c, 1, 3, NOW + 11),
        Err(trackly_core::error::AppError::Validation { .. })
    ));
}

#[test]
fn purge_does_not_touch_replies_to_it() {
    let (c, _d) = world();
    c.execute("UPDATE im_messages SET reply_to_id = 3 WHERE id = 5", [])
        .unwrap();
    soft_delete(&c, 3, 7);
    purge_message_on(&c, 1, 3, NOW + 10).unwrap();
    let r: Option<i64> = c
        .query_row(
            "SELECT reply_to_id FROM im_messages WHERE id = 5",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(r, Some(3), "цитата деградирует на чтении, а не в данных");
}

// --- доставка надгробия (Task 3) ---

#[test]
fn purge_delivery_offline_client_gets_tombstone_by_delta() {
    let (c, _d) = world();
    soft_delete(&c, 3, 7);
    c.execute("UPDATE im_conversations SET last_seq = 7 WHERE id = 1", [])
        .unwrap();
    // клиент синхронизировался на rev 7 (сообщение уже было «удалено»)
    purge_message_on(&c, 1, 3, NOW + 10).unwrap();
    let repo = SqliteImRepository;
    let w = member_window(1, None);
    let delta = repo.messages_after_rev_on(&c, 1, 7, &w, 50).unwrap();
    assert_eq!(delta.len(), 1);
    assert_eq!((delta[0].id, delta[0].rev), (3, 8));
    assert!(delta[0].purged && delta[0].deleted);
    assert!(delta[0].body_text.is_empty());
    assert_eq!(delta[0].author_user_id, None);
    assert_eq!(repo.last_rev_on(&c, 1, 1).unwrap(), 8);
}

#[test]
fn purge_delivery_full_reload_page_has_no_tombstone() {
    let (c, _d) = world();
    soft_delete(&c, 3, 7);
    c.execute("UPDATE im_conversations SET last_seq = 7 WHERE id = 1", [])
        .unwrap();
    purge_message_on(&c, 1, 3, NOW + 10).unwrap();
    let w = member_window(1, None);
    let (rows, _, _) = SqliteImRepository
        .history_page_on(&c, 1, &w, HistoryPointer::Last, 50)
        .unwrap();
    assert_eq!(seqs(&rows), vec![1, 2, 4, 5, 6]);
    assert!(rows.iter().all(|r| !r.purged));
}

#[test]
fn purge_delivery_left_member_loses_frozen_snapshot() {
    let (c, _d) = world();
    // участник вышел на seq 5; сообщение 3 удалили уже после выхода: у него остаётся снимок
    soft_delete(&c, 3, 7);
    c.execute("UPDATE im_conversations SET last_seq = 7 WHERE id = 1", [])
        .unwrap();
    let repo = SqliteImRepository;
    let w = member_window(1, Some(5));
    let (before, _, _) = repo
        .left_view_page_on(&c, 1, &w, HistoryPointer::Last, 50)
        .unwrap();
    let frozen = before.iter().find(|r| r.seq == 3).expect("снимок виден");
    assert!(!frozen.deleted);
    assert_eq!(frozen.body_text, "текст 3");
    purge_message_on(&c, 1, 3, NOW + 10).unwrap();
    // версия вышедшего исчезла вместе со стиранием (D-11): ни страница, ни дельта её не отдают
    let (after, _, _) = repo
        .left_view_page_on(&c, 1, &w, HistoryPointer::Last, 50)
        .unwrap();
    assert!(after.iter().all(|r| r.seq != 3));
    let delta = repo.left_view_after_rev_on(&c, 1, 0, &w, 50).unwrap();
    assert!(delta.iter().all(|r| r.seq != 3));
    let revs: i64 = c
        .query_row(
            "SELECT COUNT(*) FROM im_message_revisions WHERE message_id = 3",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(revs, 0);
}

#[test]
fn admin_delete_marks_admin_as_deleter_in_archived_room() {
    use trackly_infra::repos::im_ops::delete_message_as_admin_on;
    let (c, _d) = world();
    // архивная комната: право писать у участников нет, администратору оно не нужно
    c.execute(
        "UPDATE im_conversations SET archived_at_utc = ?1 WHERE id = 1",
        [NOW],
    )
    .unwrap();
    // сообщение 2 написал пользователь 1, удаляет пользователь 2 (не автор)
    let out = delete_message_as_admin_on(&c, 1, 2, 2, NOW + 5).unwrap();
    assert!(out.changed);
    assert!(out.row.deleted);
    let by: i64 = c
        .query_row(
            "SELECT deleted_by_user_id FROM im_messages WHERE id = 2",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(by, 2);
    // повтор: сообщение уже удалено
    assert!(delete_message_as_admin_on(&c, 1, 2, 2, NOW + 6).is_err());
    // чужая беседа неотличима от несуществующего
    let e = delete_message_as_admin_on(&c, 99, 3, 2, NOW + 7).unwrap_err();
    assert!(matches!(e, trackly_core::error::AppError::NotFound { .. }));
}

/// Фаза 56, D-31: стирание доходит до исходной строки `chat_messages` и только до неё.
/// Старые номера нарочно сдвинуты: строка с номером самого сообщения чужая.
#[test]
fn purge_wipes_the_legacy_source_row_only() {
    let (c, _d) = world();
    for id in 1..=6 {
        c.execute(
            "INSERT INTO chat_messages (id, request_id, author_user_id, body, created_at_utc) \
             VALUES (?1, 1, 1, ?2, ?3)",
            params![id, format!("старый {id}"), NOW],
        )
        .unwrap();
    }
    // Сообщения 3 и 4 - части старого 5; у сообщения 2 источника нет.
    c.execute(
        "UPDATE im_messages SET legacy_chat_id = 5 WHERE id IN (3, 4)",
        [],
    )
    .unwrap();
    for id in [2, 3, 4] {
        c.execute(
            "INSERT INTO im_message_reads (message_id, user_id, at_utc) VALUES (?1, 2, NULL)",
            [id],
        )
        .unwrap();
    }
    let bodies = |c: &Connection| -> Vec<String> {
        let mut st = c
            .prepare("SELECT body FROM chat_messages ORDER BY id")
            .unwrap();
        let rows = st.query_map([], |r| r.get(0)).unwrap();
        rows.collect::<Result<_, _>>().unwrap()
    };
    let mut expected: Vec<String> = (1..=6).map(|id| format!("старый {id}")).collect();

    soft_delete(&c, 2, 7);
    soft_delete(&c, 4, 8);
    c.execute("UPDATE im_conversations SET last_seq = 8 WHERE id = 1", [])
        .unwrap();
    purge_message_on(&c, 1, 2, NOW + 10).unwrap();
    assert_eq!(
        bodies(&c),
        expected,
        "без источника старые строки не меняются"
    );

    purge_message_on(&c, 1, 4, NOW + 11).unwrap();
    expected[4].clear();
    assert_eq!(bodies(&c), expected, "стёрт только источник");
    let left: Vec<i64> = c
        .prepare("SELECT message_id FROM im_message_reads ORDER BY message_id")
        .unwrap()
        .query_map([], |r| r.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(left, vec![3], "отметки стёртых сообщений ушли");
}
