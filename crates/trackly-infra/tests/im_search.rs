//! Репозиторный поиск по сообщениям (Phase 50 Plan 16, D-27, D-29). Данные вымышленные.

use rusqlite::{params, Connection};
use trackly_core::domain::im::SEARCH_PAGE;
use trackly_infra::repos::SqliteImRepository;
use trackly_infra::test_support::test_db;

const NOW: i64 = 1_700_000_000;

/// Комната 1 (участники 1 и 2) и комната 2 (только 1); пользователи 1..=3.
fn world() -> (Connection, tempfile::TempDir) {
    let (conn, dir) = test_db();
    for (login, name) in [
        ("ivanov", "Иванов И.И."),
        ("petrov", "Петров П.П."),
        ("sidorov", "Сидоров С.С."),
    ] {
        conn.execute(
            "INSERT INTO users (login, full_name, role, created_at_utc, updated_at_utc) \
             VALUES (?1, ?2, 'admin', ?3, ?3)",
            params![login, name, NOW],
        )
        .unwrap();
    }
    for conv in [1, 2] {
        conn.execute(
            "INSERT INTO im_conversations (id, kind, title, created_by_user_id, created_at_utc, last_seq) \
             VALUES (?1, 'room', 'Тест', 1, ?2, 0)",
            params![conv, NOW],
        )
        .unwrap();
    }
    for (c, u) in [(1, 1), (1, 2), (2, 1)] {
        conn.execute(
            "INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc) \
             VALUES (?1, ?2, 'member', ?3)",
            params![c, u, NOW],
        )
        .unwrap();
    }
    (conn, dir)
}

/// Добавляет текстовое сообщение (seq = rev = следующий в беседе) и строку FTS.
fn add(conn: &Connection, conv: i64, text: &str) -> i64 {
    let seq: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(seq), 0) + 1 FROM im_messages WHERE conversation_id = ?1",
            [conv],
            |r| r.get(0),
        )
        .unwrap();
    conn.execute(
        "INSERT INTO im_messages (conversation_id, seq, rev, kind, author_user_id, \
         body_json, body_text, created_at_utc) VALUES (?1, ?2, ?2, 'text', 1, '{\"v\":1}', ?3, ?4)",
        params![conv, seq, text, NOW],
    )
    .unwrap();
    let id = conn.last_insert_rowid();
    conn.execute(
        "INSERT INTO im_messages_fts(rowid, body_norm) VALUES (?1, ?2)",
        params![id, trackly_core::domain::im::norm_fts(text)],
    )
    .unwrap();
    id
}

fn search(conn: &Connection, user: i64, q: &str) -> Vec<i64> {
    SqliteImRepository
        .search_messages_on(conn, user, q, None, SEARCH_PAGE + 1)
        .unwrap()
        .into_iter()
        .map(|h| h.message_id)
        .collect()
}

#[test]
fn im_search_repo_finds_case_insensitively() {
    let (c, _d) = world();
    let id = add(&c, 1, "Заменить ТОНЕР в кабинете");
    assert_eq!(search(&c, 2, "тонер"), vec![id]);
    assert_eq!(search(&c, 2, "ТОНЕР"), vec![id]);
}

#[test]
fn im_search_repo_yo_equals_ye() {
    let (c, _d) = world();
    let id = add(&c, 1, "серый ёж пришёл");
    assert_eq!(search(&c, 2, "ЕЖ п"), vec![id]);
    assert_eq!(search(&c, 2, "пришел"), vec![id]);
}

#[test]
fn im_search_repo_special_chars_do_not_break_or_widen() {
    let (c, _d) = world();
    let id = add(&c, 1, "тонер и бумага");
    add(&c, 1, "совсем другое");
    for q in [
        "тонер\"",
        "тон*",
        "тонер AND бумага",
        "NEAR(тонер бумага)",
        "\"\"\"",
        "-тонер",
    ] {
        let r = SqliteImRepository.search_messages_on(&c, 2, q, None, 21);
        assert!(r.is_ok(), "запрос {q:?} не должен падать");
    }
    assert!(search(&c, 2, "тон*").is_empty());
    assert!(search(&c, 2, "тонер AND бумага").is_empty());
    assert_eq!(search(&c, 2, "тонер и"), vec![id]);
}

#[test]
fn im_search_repo_short_query_via_fold() {
    let (c, _d) = world();
    let id = add(&c, 1, "Мир во всём мире");
    assert!(search(&c, 2, "МИ").contains(&id));
    // метасимволы LIKE не расширяют поиск
    assert!(search(&c, 2, "%%").is_empty());
    assert!(search(&c, 2, "__").is_empty());
}

#[test]
fn im_search_repo_one_char_is_empty() {
    let (c, _d) = world();
    add(&c, 1, "мир");
    assert!(search(&c, 2, "м").is_empty());
    assert!(search(&c, 2, "   ").is_empty());
}

#[test]
fn im_search_repo_non_member_finds_nothing() {
    let (c, _d) = world();
    add(&c, 1, "секретный тонер");
    add(&c, 2, "секретный тонер");
    assert!(search(&c, 3, "тонер").is_empty());
    // участник только комнаты 1 не видит комнату 2
    assert_eq!(search(&c, 2, "тонер").len(), 1);
    assert_eq!(search(&c, 1, "тонер").len(), 2);
}

#[test]
fn im_search_repo_hidden_conversation_not_searched() {
    let (c, _d) = world();
    add(&c, 1, "про тонер");
    c.execute(
        "UPDATE im_members SET hidden_at_utc = ?1 WHERE conversation_id = 1 AND user_id = 2",
        [NOW],
    )
    .unwrap();
    assert!(search(&c, 2, "тонер").is_empty());
}

#[test]
fn im_search_repo_left_member_only_up_to_left_window() {
    let (c, _d) = world();
    let before = add(&c, 1, "тонер до выхода");
    let edited = add(&c, 1, "тонер правка позже");
    c.execute(
        "UPDATE im_members SET left_at_utc = ?1, left_seq = 2 \
         WHERE conversation_id = 1 AND user_id = 2",
        [NOW],
    )
    .unwrap();
    add(&c, 1, "тонер после выхода");
    // правка после выхода: rev выше left_seq
    c.execute("UPDATE im_messages SET rev = 9 WHERE id = ?1", [edited])
        .unwrap();
    assert_eq!(search(&c, 2, "тонер"), vec![before]);
    assert_eq!(search(&c, 1, "тонер").len(), 3);
}

#[test]
fn im_search_repo_deleted_never_found() {
    let (c, _d) = world();
    let id = add(&c, 1, "удалим тонер");
    c.execute(
        "UPDATE im_messages SET deleted_at_utc = ?2 WHERE id = ?1",
        params![id, NOW],
    )
    .unwrap();
    assert!(search(&c, 2, "тонер").is_empty());
    let id2 = add(&c, 1, "удалим мир");
    c.execute(
        "UPDATE im_messages SET deleted_at_utc = ?2 WHERE id = ?1",
        params![id2, NOW],
    )
    .unwrap();
    assert!(search(&c, 2, "ми").is_empty());
}

#[test]
fn im_search_repo_visible_from_seq_window() {
    let (c, _d) = world();
    add(&c, 1, "тонер раньше");
    let late = add(&c, 1, "тонер позже");
    c.execute(
        "UPDATE im_members SET visible_from_seq = 2 WHERE conversation_id = 1 AND user_id = 2",
        [],
    )
    .unwrap();
    assert_eq!(search(&c, 2, "тонер"), vec![late]);
}

#[test]
fn im_search_repo_pagination_keyset() {
    let (c, _d) = world();
    for i in 0..25 {
        add(&c, 1, &format!("тонер номер {i}"));
    }
    let first = SqliteImRepository
        .search_messages_on(&c, 2, "тонер", None, SEARCH_PAGE + 1)
        .unwrap();
    assert_eq!(
        first.len() as i64,
        SEARCH_PAGE + 1,
        "лишняя строка = has_more"
    );
    assert!(first.windows(2).all(|w| w[0].message_id > w[1].message_id));
    let last = first[(SEARCH_PAGE - 1) as usize].message_id;
    let second = SqliteImRepository
        .search_messages_on(&c, 2, "тонер", Some(last), SEARCH_PAGE + 1)
        .unwrap();
    assert_eq!(second.len(), 5);
}
