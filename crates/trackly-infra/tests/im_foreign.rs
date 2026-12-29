//! Чтение чужих бесед (Фаза 52-11, ADM-04, D-04): список без текстов, чужая история без
//! побочных эффектов. Данные вымышленные.

use rusqlite::{params, Connection};
use trackly_infra::repos::im_sqlite::HistoryPointer;
use trackly_infra::repos::SqliteImRepository;
use trackly_infra::test_support::test_db;

const NOW: i64 = 1_700_000_000;

/// Пользователи: 1 Иванов (админ), 2 Петров, 3 Сидорова, 4 системная запись.
/// Беседы: 1 комната «Снабжение» (админа нет), 2 комната «Свои» (админ состоит),
/// 3 комната «Покинутая» (админ вышел), 4 диалог Петров - Сидорова.
fn world() -> (Connection, tempfile::TempDir) {
    let (conn, dir) = test_db();
    for (login, name, sys) in [
        ("ivanov", "Иванов И.И.", 0),
        ("petrov", "Петров П.П.", 0),
        ("sidorova", "Сидорова А.В.", 0),
        ("system", "Система", 1),
    ] {
        conn.execute(
            "INSERT INTO users (login, full_name, role, is_system, created_at_utc, updated_at_utc) \
             VALUES (?1, ?2, 'admin', ?3, ?4, ?4)",
            params![login, name, sys, NOW],
        )
        .unwrap();
    }
    let convs = [
        (1, "room", Some("Снабжение")),
        (2, "room", Some("Свои")),
        (3, "room", Some("Покинутая")),
        (4, "dialog", None),
    ];
    for (id, kind, title) in convs {
        conn.execute(
            "INSERT INTO im_conversations (id, kind, title, dialog_key, created_by_user_id, \
             created_at_utc, last_seq) VALUES (?1, ?2, ?3, ?4, 2, ?5, 10)",
            params![
                id,
                kind,
                title,
                if kind == "dialog" { Some("2:3") } else { None },
                NOW
            ],
        )
        .unwrap();
    }
    let members: [(i64, i64, Option<i64>); 11] = [
        (1, 2, None),
        (1, 3, None),
        (1, 4, None),
        (2, 1, None),
        (2, 2, None),
        (3, 1, Some(NOW + 5)),
        (3, 2, None),
        (4, 2, None),
        (4, 3, None),
        (1, 1, Some(NOW + 1)),
        (2, 3, None),
    ];
    for (c, u, left) in members {
        conn.execute(
            "INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc, left_at_utc) \
             VALUES (?1, ?2, 'member', ?3, ?4)",
            params![c, u, NOW, left],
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

fn msg(conn: &Connection, id: i64, conv: i64, seq: i64, author: i64, text: &str) {
    conn.execute(
        "INSERT INTO im_messages (id, conversation_id, seq, rev, kind, author_user_id, \
         client_msg_id, body_json, body_text, created_at_utc) \
         VALUES (?1, ?2, ?3, ?3, 'text', ?4, ?5, ?6, ?7, ?8)",
        params![
            id,
            conv,
            seq,
            author,
            format!("c-{id}"),
            doc(text),
            text,
            NOW + 100 + id
        ],
    )
    .unwrap();
}

fn soft_delete(conn: &Connection, id: i64, by: i64) {
    SqliteImRepository
        .snapshot_message_revision_on(conn, id, NOW + 500)
        .unwrap();
    conn.execute(
        "UPDATE im_messages SET deleted_at_utc = ?2, deleted_by_user_id = ?3, rev = rev + 100, \
         body_json = '{\"v\":1,\"doc\":{\"type\":\"doc\",\"content\":[]}}', body_text = '' \
         WHERE id = ?1",
        params![id, NOW + 500, by],
    )
    .unwrap();
}

#[test]
fn foreign_flag_marks_only_conversations_without_active_admin() {
    let (conn, _d) = world();
    let (rows, total) = SqliteImRepository
        .conversations_all_on(&conn, 1, None, 0, 50)
        .unwrap();
    assert_eq!(total, 4);
    let flag = |id: i64| rows.iter().find(|r| r.id == id).unwrap().foreign;
    assert!(flag(1), "админа нет среди действующих");
    assert!(!flag(2), "своя беседа не чужая");
    assert!(flag(3), "вышел из беседы - она чужая");
    assert!(flag(4), "диалог двух других");
}

#[test]
fn list_has_time_but_no_text_orders_by_last_message_and_hides_system() {
    let (conn, _d) = world();
    msg(&conn, 1, 1, 1, 2, "секретная закупка");
    msg(&conn, 2, 2, 1, 2, "свежее");
    msg(&conn, 3, 1, 2, 3, "удалённое последнее");
    soft_delete(&conn, 3, 3);
    let (rows, _) = SqliteImRepository
        .conversations_all_on(&conn, 1, None, 0, 50)
        .unwrap();
    // Беседа 2 новее (сообщение 2 создано позже сообщения 1); удалённое не считается.
    assert_eq!(rows[0].id, 2);
    assert_eq!(rows[1].id, 1);
    assert_eq!(rows[1].last_message_at_utc, Some(NOW + 101));
    assert_eq!(rows[2].last_message_at_utc, None);
    let dbg = format!("{rows:?}");
    assert!(!dbg.contains("секретная"), "тексты в списке не отдаются");
    // Системная запись не показывается: в беседе 1 двое видимых участников.
    let r1 = rows.iter().find(|r| r.id == 1).unwrap();
    assert_eq!(r1.participants, vec!["Петров П.П.", "Сидорова А.В."]);
    assert_eq!(r1.rest_count, 0);
}

#[test]
fn search_matches_title_and_participant_names_not_texts_and_paginates() {
    let (conn, _d) = world();
    msg(&conn, 1, 1, 1, 2, "лазурный текст");
    let repo = SqliteImRepository;
    let (by_title, t) = repo
        .conversations_all_on(&conn, 1, Some("снабж"), 0, 50)
        .unwrap();
    assert_eq!((by_title.len(), t), (1, 1));
    let (by_person, _) = repo
        .conversations_all_on(&conn, 1, Some("СИДОРОВА"), 0, 50)
        .unwrap();
    assert_eq!(by_person.len(), 3);
    let (by_text, tt) = repo
        .conversations_all_on(&conn, 1, Some("лазурный"), 0, 50)
        .unwrap();
    assert!(by_text.is_empty());
    assert_eq!(tt, 0);
    let (p1, total) = repo.conversations_all_on(&conn, 1, None, 0, 3).unwrap();
    let (p2, _) = repo.conversations_all_on(&conn, 1, None, 3, 3).unwrap();
    assert_eq!((p1.len(), p2.len(), total), (3, 1, 4));
}

#[test]
fn foreign_history_excludes_purged_and_returns_snapshot_for_deleted() {
    let (conn, _d) = world();
    msg(&conn, 1, 1, 1, 2, "обычное");
    msg(&conn, 2, 1, 2, 2, "удалил автор");
    msg(&conn, 3, 1, 3, 2, "удалил админ");
    msg(&conn, 4, 1, 4, 2, "стёрто навсегда");
    soft_delete(&conn, 2, 2);
    soft_delete(&conn, 3, 1);
    conn.execute(
        "UPDATE im_messages SET purged_at_utc = ?1 WHERE id = 4",
        [NOW + 600],
    )
    .unwrap();
    let (rows, older, newer) = SqliteImRepository
        .foreign_history_page_on(&conn, 1, HistoryPointer::Last, 50)
        .unwrap();
    let ids: Vec<i64> = rows.iter().map(|r| r.row.id).collect();
    assert_eq!(ids, vec![1, 2, 3]);
    assert!(!older && !newer);
    assert!(rows[0].deleted_at_utc.is_none() && !rows[0].deleted_by_admin);
    assert!(rows[1].row.deleted && !rows[1].deleted_by_admin);
    assert_eq!(rows[1].row.body_text, "удалил автор");
    assert!(rows[1].row.body_json.contains("удалил автор"));
    assert_eq!(rows[1].deleted_at_utc, Some(NOW + 500));
    assert!(rows[2].deleted_by_admin);
    assert_eq!(rows[2].row.body_text, "удалил админ");
}

#[test]
fn foreign_history_paginates_by_pointer() {
    let (conn, _d) = world();
    for i in 1..=5 {
        msg(&conn, i, 1, i, 2, &format!("m{i}"));
    }
    let repo = SqliteImRepository;
    let (p1, older, _) = repo
        .foreign_history_page_on(&conn, 1, HistoryPointer::Last, 2)
        .unwrap();
    assert_eq!(p1.iter().map(|r| r.row.seq).collect::<Vec<_>>(), vec![4, 5]);
    assert!(older);
    let (p2, older2, _) = repo
        .foreign_history_page_on(&conn, 1, HistoryPointer::Before(4), 2)
        .unwrap();
    assert_eq!(p2.iter().map(|r| r.row.seq).collect::<Vec<_>>(), vec![2, 3]);
    assert!(older2);
}

#[test]
fn reads_change_nothing_in_the_database() {
    let (conn, _d) = world();
    msg(&conn, 1, 1, 1, 2, "текст");
    conn.execute(
        "UPDATE im_members SET last_read_seq = 0 WHERE conversation_id = 1",
        [],
    )
    .unwrap();
    let before = conn.total_changes();
    let repo = SqliteImRepository;
    repo.conversations_all_on(&conn, 1, Some("а"), 0, 50)
        .unwrap();
    repo.conversation_mod_row_on(&conn, 1, 1).unwrap();
    repo.mod_participants_on(&conn, 1).unwrap();
    repo.foreign_history_page_on(&conn, 1, HistoryPointer::Last, 50)
        .unwrap();
    assert_eq!(conn.total_changes(), before, "чтение не пишет в БД");
    let reads: i64 = conn
        .query_row("SELECT COUNT(*) FROM im_read_advances", [], |r| r.get(0))
        .unwrap();
    assert_eq!(reads, 0);
}

#[test]
fn participants_include_left_with_flag_and_skip_system() {
    let (conn, _d) = world();
    let p = SqliteImRepository.mod_participants_on(&conn, 1).unwrap();
    let names: Vec<(&str, bool)> = p.iter().map(|r| (r.name.as_str(), r.active)).collect();
    assert_eq!(
        names,
        vec![
            ("Петров П.П.", true),
            ("Сидорова А.В.", true),
            ("Иванов И.И.", false)
        ]
    );
}

#[test]
fn new_queries_contain_no_write_statements() {
    let src = include_str!("../src/repos/im_sqlite.rs");
    let start = src.find("pub struct ModConversationRow").unwrap();
    let body = &src[start..];
    for bad in [
        "UPDATE ",
        "INSERT ",
        "DELETE ",
        "advance_read_on",
        "advance_request_read_on",
        "mark_read",
    ] {
        assert!(!body.contains(bad), "в запросах чужого чтения есть {bad}");
    }
}
