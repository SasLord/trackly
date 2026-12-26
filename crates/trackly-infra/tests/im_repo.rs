//! Интеграционные тесты `SqliteImRepository` (Phase 43 Plan 01, DLV-02/DLV-03).
//! Только вымышленные данные.

use rusqlite::Connection;
use trackly_core::domain::im::{member_window, ConversationKind};
use trackly_infra::repos::im_sqlite::ImMessageNew;
use trackly_infra::repos::SqliteImRepository;
use trackly_infra::test_support::test_db;

const NOW: i64 = 1_700_000_000;

fn setup() -> (Connection, tempfile::TempDir, i64) {
    let (conn, dir) = test_db();
    conn.execute_batch(&format!(
        "INSERT INTO users (id, login, full_name, role, created_at_utc, updated_at_utc) VALUES
           (1, 'ivanov', 'Иванов И.И.', 'admin', {NOW}, {NOW}),
           (2, 'petrov', 'Петров П.П.', 'admin', {NOW}, {NOW});"
    ))
    .unwrap();
    let repo = SqliteImRepository;
    let conv = repo
        .create_conversation_on(&conn, ConversationKind::Room, Some("Комната"), None, 1, NOW)
        .unwrap();
    repo.insert_member_on(&conn, conv, 1, "creator", NOW, 0)
        .unwrap();
    repo.insert_member_on(&conn, conv, 2, "member", NOW, 0)
        .unwrap();
    (conn, dir, conv)
}

fn post(conn: &Connection, conv: i64, author: i64, client: Option<&str>) -> i64 {
    let repo = SqliteImRepository;
    let seq = repo.bump_last_seq_on(conn, conv).unwrap();
    repo.insert_message_on(
        conn,
        &ImMessageNew {
            conversation_id: conv,
            seq,
            rev: seq,
            kind: "user",
            author_user_id: Some(author),
            client_msg_id: client,
            body_json: "{}",
            body_text: "привет",
            created_at_utc: NOW,
            fwd_author_user_id: None,
            fwd_author_name: None,
        },
    )
    .unwrap()
}

#[test]
fn bump_last_seq_increments_and_rolls_back() {
    let (mut conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    assert_eq!(repo.bump_last_seq_on(&conn, conv).unwrap(), 1);
    assert_eq!(repo.bump_last_seq_on(&conn, conv).unwrap(), 2);
    let tx = conn.transaction().unwrap();
    assert_eq!(repo.bump_last_seq_on(&tx, conv).unwrap(), 3);
    tx.rollback().unwrap();
    assert_eq!(repo.last_seq_on(&conn, conv).unwrap(), 2, "нет дыр в seq");
    assert_eq!(repo.bump_last_seq_on(&conn, conv).unwrap(), 3);
}

#[test]
fn find_by_client_id_matches_only_full_triple() {
    let (conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    post(&conn, conv, 1, Some("c-1"));
    let hit = repo.find_by_client_id_on(&conn, conv, 1, "c-1").unwrap();
    assert_eq!(hit.unwrap().seq, 1);
    assert!(repo
        .find_by_client_id_on(&conn, conv, 2, "c-1")
        .unwrap()
        .is_none());
    assert!(repo
        .find_by_client_id_on(&conn, conv, 1, "c-2")
        .unwrap()
        .is_none());
}

#[test]
fn duplicate_client_id_is_distinguishable_conflict() {
    let (conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    post(&conn, conv, 1, Some("c-1"));
    let seq = repo.bump_last_seq_on(&conn, conv).unwrap();
    let err = repo
        .insert_message_on(
            &conn,
            &ImMessageNew {
                conversation_id: conv,
                seq,
                rev: seq,
                kind: "user",
                author_user_id: Some(1),
                client_msg_id: Some("c-1"),
                body_json: "{}",
                body_text: "дубль",
                created_at_utc: NOW,
                fwd_author_user_id: None,
                fwd_author_name: None,
            },
        )
        .unwrap_err();
    assert!(SqliteImRepository::is_constraint_conflict(&err), "{err:?}");
}

#[test]
fn left_member_is_excluded_from_active_and_keeps_boundary() {
    let (conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    assert_eq!(repo.active_member_ids_on(&conn, conv).unwrap(), vec![1, 2]);
    repo.mark_left_on(&conn, conv, 2, NOW + 5, 4).unwrap();
    assert_eq!(repo.active_member_ids_on(&conn, conv).unwrap(), vec![1]);
    let row = repo.member_row_on(&conn, conv, 2).unwrap().unwrap();
    assert_eq!(row.left_at_utc, Some(NOW + 5));
    assert_eq!(row.left_seq, Some(4));
    // вышедшая беседа остаётся в списке пользователя
    assert_eq!(repo.conversations_of_user_on(&conn, 2).unwrap().len(), 1);
    for _ in 0..4 {
        repo.bump_last_seq_on(&conn, conv).unwrap();
    }
    repo.rejoin_member_on(&conn, conv, 2, NOW + 9).unwrap();
    let row = repo.member_row_on(&conn, conv, 2).unwrap().unwrap();
    // D-11: вернувшийся видит всю историю; прочитанным считается всё до входа
    assert_eq!(
        (
            row.left_at_utc,
            row.left_seq,
            row.visible_from_seq,
            row.last_read_seq,
            row.role.as_str()
        ),
        (None, None, 0, 4, "member")
    );
}

#[test]
fn window_hides_edits_after_leaving() {
    let (conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    let m1 = post(&conn, conv, 1, None);
    post(&conn, conv, 1, None);
    let w = member_window(0, Some(2));

    // без правки сообщение возвращается
    let before = repo.messages_window_on(&conn, conv, &w, 50).unwrap();
    assert!(before.iter().any(|m| m.id == m1));

    // после выхода сообщение «правят»: rev поднимается выше left_seq
    conn.execute("UPDATE im_messages SET rev = 9 WHERE id = ?1", [m1])
        .unwrap();
    let after = repo.messages_window_on(&conn, conv, &w, 50).unwrap();
    assert!(!after.iter().any(|m| m.id == m1), "копия заморожена");
    // активный участник правку видит
    let active = member_window(0, None);
    let all = repo.messages_window_on(&conn, conv, &active, 50).unwrap();
    assert!(all.iter().any(|m| m.id == m1));
}

#[test]
fn window_bounds_seq() {
    let (conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    for _ in 0..5 {
        post(&conn, conv, 1, None);
    }
    let w = member_window(2, Some(4));
    let seqs: Vec<i64> = repo
        .messages_window_on(&conn, conv, &w, 50)
        .unwrap()
        .iter()
        .map(|m| m.seq)
        .collect();
    assert_eq!(seqs, vec![2, 3, 4]);
}

#[test]
fn after_rev_and_last_page_and_count() {
    let (conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    for _ in 0..5 {
        post(&conn, conv, 1, None);
    }
    let w = member_window(0, None);
    let revs: Vec<i64> = repo
        .messages_after_rev_on(&conn, conv, 2, &w, 50)
        .unwrap()
        .iter()
        .map(|m| m.rev)
        .collect();
    assert_eq!(revs, vec![3, 4, 5]);
    assert_eq!(repo.count_after_rev_on(&conn, conv, 2, &w).unwrap(), 3);
    let last: Vec<i64> = repo
        .messages_last_page_on(&conn, conv, &w, 2)
        .unwrap()
        .iter()
        .map(|m| m.seq)
        .collect();
    assert_eq!(last, vec![4, 5]);
}

fn add_users(conn: &Connection) {
    conn.execute_batch(&format!(
        "INSERT INTO users (id, login, full_name, role, created_at_utc, updated_at_utc, is_active, is_system, deleted_at_utc) VALUES
           (3, 'sidorova', 'Сидорова А.В.', 'employee', {NOW}, {NOW}, 1, 0, NULL),
           (4, 'kuznetsov', 'Кузнецов К.К.', 'employee', {NOW}, {NOW}, 0, 0, NULL),
           (5, 'sys', 'Администратор', 'admin', {NOW}, {NOW}, 1, 1, NULL),
           (6, 'gone', 'Удалённый У.У.', 'employee', {NOW}, {NOW}, 1, 0, {NOW});"
    ))
    .unwrap();
}

#[test]
fn join_gives_full_history_and_marks_prior_read() {
    let (conn, _d, conv) = setup();
    add_users(&conn);
    let repo = SqliteImRepository;
    post(&conn, conv, 1, None);
    post(&conn, conv, 1, None);
    repo.insert_member_joined_on(&conn, conv, 3, "member", NOW + 1)
        .unwrap();
    let row = repo.member_row_on(&conn, conv, 3).unwrap().unwrap();
    assert_eq!((row.visible_from_seq, row.last_read_seq), (0, 2));
}

#[test]
fn successors_and_people_filter_inactive_system_deleted() {
    let (conn, _d, conv) = setup();
    add_users(&conn);
    let repo = SqliteImRepository;
    for (u, t) in [(3, NOW + 5), (4, NOW + 1), (5, NOW + 2), (6, NOW + 3)] {
        repo.insert_member_joined_on(&conn, conv, u, "member", t)
            .unwrap();
    }
    let c = repo.successor_candidates_on(&conn, conv, 1).unwrap();
    let ids: Vec<i64> = c.iter().map(|x| x.0).collect();
    assert_eq!(ids, vec![2, 3]);
    assert_eq!(trackly_core::domain::im::pick_successor(&c), Some(2));
    let people = repo.active_users_on(&conn, 1).unwrap();
    let pids: Vec<i64> = people.iter().map(|x| x.0).collect();
    assert_eq!(pids, vec![2, 3]);
}

#[test]
fn pins_are_personal_idempotent_and_counted() {
    let (conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    repo.pin_on(&conn, 1, conv, NOW).unwrap();
    repo.pin_on(&conn, 1, conv, NOW + 1).unwrap();
    assert_eq!(repo.pin_count_on(&conn, 1).unwrap(), 1);
    assert_eq!(repo.pin_count_on(&conn, 2).unwrap(), 0);
    assert!(repo.is_pinned_on(&conn, 1, conv).unwrap());
    assert!(!repo.is_pinned_on(&conn, 2, conv).unwrap());
    assert_eq!(
        repo.pins_of_user_on(&conn, 1).unwrap().get(&conv),
        Some(&NOW)
    );
    repo.unpin_on(&conn, 1, conv).unwrap();
    assert_eq!(repo.pin_count_on(&conn, 1).unwrap(), 0);
}

#[test]
fn revisions_snapshot_and_as_of() {
    let (conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    let m = post(&conn, conv, 1, None);
    repo.snapshot_message_revision_on(&conn, m, NOW).unwrap();
    conn.execute(
        "UPDATE im_messages SET rev = 5, body_text = 'правка' WHERE id = ?1",
        [m],
    )
    .unwrap();
    repo.snapshot_message_revision_on(&conn, m, NOW).unwrap();
    let old = repo.revision_as_of_on(&conn, m, 4).unwrap().unwrap();
    assert_eq!((old.rev, old.body_text.as_str()), (1, "привет"));
    let new = repo.revision_as_of_on(&conn, m, 9).unwrap().unwrap();
    assert_eq!((new.rev, new.body_text.as_str()), (5, "правка"));
    assert!(repo.revision_as_of_on(&conn, m, 0).unwrap().is_none());
}

#[test]
fn fts_only_for_text_kind_and_norm_yo() {
    let (conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    let mut ids = vec![];
    for (kind, body) in [
        ("text", "Ёлка в офисе"),
        ("system", "Иванов добавил Петрова"),
    ] {
        let seq = repo.bump_last_seq_on(&conn, conv).unwrap();
        ids.push(
            repo.insert_message_on(
                &conn,
                &ImMessageNew {
                    conversation_id: conv,
                    seq,
                    rev: seq,
                    kind,
                    author_user_id: Some(1),
                    client_msg_id: None,
                    body_json: "{}",
                    body_text: body,
                    created_at_utc: NOW,
                    fwd_author_user_id: None,
                    fwd_author_name: None,
                },
            )
            .unwrap(),
        );
    }
    let hits = |q: &str| -> Vec<i64> {
        conn.prepare("SELECT rowid FROM im_messages_fts WHERE im_messages_fts MATCH ?1")
            .unwrap()
            .query_map([q], |r| r.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect()
    };
    assert_eq!(hits("\"елка\""), vec![ids[0]]);
    assert!(hits("\"добавил\"").is_empty());
}

#[test]
fn roles_archive_members_and_dialog_peer() {
    let (conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    repo.set_member_role_on(&conn, conv, 1, "member").unwrap();
    repo.set_member_role_on(&conn, conv, 2, "creator").unwrap();
    let list = repo.member_list_on(&conn, conv).unwrap();
    assert_eq!(list.len(), 2);
    assert_eq!(
        list.iter().find(|m| m.user_id == 2).unwrap().role,
        "creator"
    );
    assert!(repo
        .conversation_row_on(&conn, conv)
        .unwrap()
        .unwrap()
        .archived_at_utc
        .is_none());
    repo.set_archived_on(&conn, conv, NOW + 3).unwrap();
    assert_eq!(
        repo.conversation_row_on(&conn, conv)
            .unwrap()
            .unwrap()
            .archived_at_utc,
        Some(NOW + 3)
    );
    assert_eq!(repo.active_rooms_of_user_on(&conn, 2).unwrap(), vec![conv]);
    let d = repo
        .create_conversation_on(&conn, ConversationKind::Dialog, None, Some("1:2"), 1, NOW)
        .unwrap();
    repo.insert_member_on(&conn, d, 1, "member", NOW, 0)
        .unwrap();
    repo.insert_member_on(&conn, d, 2, "member", NOW, 0)
        .unwrap();
    assert_eq!(repo.find_dialog_by_key_on(&conn, "1:2").unwrap(), Some(d));
    let peer = repo.dialog_peer_on(&conn, d, 1).unwrap().unwrap();
    assert_eq!(peer, (2, "Петров П.П.".to_string(), true));
    assert_eq!(
        repo.user_name_on(&conn, 1).unwrap().as_deref(),
        Some("Иванов И.И.")
    );
}

// --- D-13: окно исключённого со снимками ревизий ---

fn edit_after_exit(conn: &Connection, id: i64, rev: i64, text: &str, snapshot: bool) {
    if snapshot {
        SqliteImRepository
            .snapshot_message_revision_on(conn, id, NOW)
            .unwrap();
    }
    conn.execute(
        "UPDATE im_messages SET rev = ?2, body_text = ?3, body_json = ?4 WHERE id = ?1",
        rusqlite::params![id, rev, text, format!("{{\"v\":1,\"edited\":\"{text}\"}}")],
    )
    .unwrap();
}

fn left_window(hi: i64) -> trackly_core::domain::im::VisibleWindow {
    member_window(0, Some(hi))
}

#[test]
fn left_view_returns_snapshot_for_message_edited_after_exit() {
    let (conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    let m = post(&conn, conv, 1, None); // seq 1, body_text «привет»
    let left = 1;
    let seq = repo.bump_last_seq_on(&conn, conv).unwrap();
    edit_after_exit(&conn, m, seq, "секрет-1", true);
    let seq = repo.bump_last_seq_on(&conn, conv).unwrap();
    edit_after_exit(&conn, m, seq, "секрет-2", true);
    let v = repo
        .left_view_last_page_on(&conn, conv, &left_window(left), 50)
        .unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].body_text, "привет");
    assert!(v[0].rev <= left);
    assert!(!v[0].body_json.contains("секрет"));
}

#[test]
fn left_view_tombstone_when_no_snapshot() {
    let (conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    let m = post(&conn, conv, 1, None);
    let seq = repo.bump_last_seq_on(&conn, conv).unwrap();
    edit_after_exit(&conn, m, seq, "секрет", false);
    let v = repo
        .left_view_last_page_on(&conn, conv, &left_window(1), 50)
        .unwrap();
    assert_eq!(
        v[0].body_json,
        r#"{"v":1,"doc":{"type":"doc","content":[]}}"#
    );
    assert_eq!(v[0].body_text, "");
    assert_eq!(v[0].rev, v[0].seq);
}

#[test]
fn left_view_hides_messages_after_exit() {
    let (conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    post(&conn, conv, 1, None);
    post(&conn, conv, 2, None);
    post(&conn, conv, 1, None);
    let v = repo
        .left_view_last_page_on(&conn, conv, &left_window(1), 50)
        .unwrap();
    assert_eq!(v.iter().map(|r| r.seq).collect::<Vec<_>>(), vec![1]);
    let d = repo
        .left_view_after_rev_on(&conn, conv, 0, &left_window(1), 50)
        .unwrap();
    assert_eq!(d.iter().map(|r| r.seq).collect::<Vec<_>>(), vec![1]);
}

#[test]
fn left_view_after_rev_uses_effective_rev() {
    let (conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    let a = post(&conn, conv, 1, None); // seq 1
    post(&conn, conv, 1, None); // seq 2
    post(&conn, conv, 1, None); // seq 3
    let seq = repo.bump_last_seq_on(&conn, conv).unwrap();
    edit_after_exit(&conn, a, seq, "новое", true);
    let w = left_window(3);
    let d = repo.left_view_after_rev_on(&conn, conv, 1, &w, 50).unwrap();
    // сообщение 1 имеет эффективный rev 1 (не > 1): в дельту не входит
    assert_eq!(d.iter().map(|r| r.seq).collect::<Vec<_>>(), vec![2, 3]);
    let all = repo.left_view_after_rev_on(&conn, conv, 0, &w, 50).unwrap();
    assert_eq!(all.len(), 3);
    assert_eq!(all[0].body_text, "привет");
    let lim = repo.left_view_after_rev_on(&conn, conv, 0, &w, 2).unwrap();
    assert_eq!(lim.len(), 2);
}

#[test]
fn left_view_unchanged_message_returned_as_is() {
    let (conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    post(&conn, conv, 1, None);
    post(&conn, conv, 2, None);
    let v = repo
        .left_view_last_page_on(&conn, conv, &left_window(2), 1)
        .unwrap();
    assert_eq!(
        (v.len(), v[0].seq, v[0].body_text.as_str()),
        (1, 2, "привет")
    );
}

#[test]
fn left_view_ignores_other_conversation() {
    let (conn, _d, conv) = setup();
    let repo = SqliteImRepository;
    let other = repo
        .create_conversation_on(&conn, ConversationKind::Room, Some("Другая"), None, 1, NOW)
        .unwrap();
    repo.insert_member_on(&conn, other, 1, "creator", NOW, 0)
        .unwrap();
    post(&conn, other, 1, None);
    let v = repo
        .left_view_last_page_on(&conn, conv, &left_window(5), 50)
        .unwrap();
    assert!(v.is_empty());
}

#[test]
fn unknown_conversation_kind_is_read_error() {
    let (conn, _d, conv) = setup();
    conn.execute_batch("PRAGMA ignore_check_constraints = ON;")
        .unwrap();
    conn.execute(
        "UPDATE im_conversations SET kind = 'group' WHERE id = ?1",
        [conv],
    )
    .unwrap();
    assert!(SqliteImRepository.conversation_row_on(&conn, conv).is_err());
}
