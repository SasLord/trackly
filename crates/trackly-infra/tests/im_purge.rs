//! Стирание сообщения навсегда (Фаза 52, D-10, D-11, D-13): надгробие, фильтры
//! страничных чтений, доставка дельтой, независимость пересланных копий.
//! Данные вымышленные.

use rusqlite::{params, Connection};
use trackly_core::domain::im::member_window;
use trackly_infra::repos::im_ops::fts_delete_on;
use trackly_infra::repos::im_sqlite::HistoryPointer;
use trackly_infra::repos::SqliteImRepository;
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
