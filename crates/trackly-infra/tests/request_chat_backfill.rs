//! Integration test: перенос переписки заявок `chat_*` -> `im_*`
//! (Phase 56 Plan 03, RCH-03, RCH-04). Только вымышленные данные.

mod legacy_chat_support;

use rusqlite::Connection;
use tempfile::TempDir;

use legacy_chat_support::*;

fn count(c: &Connection, sql: &str) -> i64 {
    c.query_row(sql, [], |r| r.get(0)).expect("count")
}

fn ints(c: &Connection, sql: &str) -> Vec<i64> {
    c.prepare(sql)
        .expect("prepare")
        .query_map([], |r| r.get(0))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("rows")
}

// -------------------------------------------------------------------- фикстура

#[test]
fn fixture_diverges() {
    let dir = TempDir::new().unwrap();
    let c = legacy_db(&dir);
    assert_eq!(count(&c, "PRAGMA user_version"), 80);

    let by_id = format!("SELECT id FROM chat_messages WHERE request_id = {REQ_MERGED} ORDER BY ");
    assert_ne!(
        ints(&c, &format!("{by_id} id")),
        ints(&c, &format!("{by_id} created_at_utc, id")),
        "порядок id и времени обязан расходиться"
    );

    // Новые id начнутся внутри диапазона старых.
    let next_new = count(&c, "SELECT MAX(id) + 1 FROM im_messages");
    let max_old = count(&c, "SELECT MAX(id) FROM chat_messages");
    assert!(next_new < max_old, "{next_new} {max_old}");
    for other in ["im_messages", "attachments"] {
        assert!(
            count(
                &c,
                &format!("SELECT COUNT(*) FROM chat_messages m JOIN {other} o ON o.id = m.id")
            ) > 0,
            "id chat_messages и {other} не пересекаются"
        );
    }
}

#[test]
fn fixture_has_every_trap() {
    let dir = TempDir::new().unwrap();
    let c = legacy_db(&dir);
    let exists = |what: &str, sql: String| assert!(count(&c, &sql) > 0, "нет: {what}");
    for t in ["repair", "cartridge_replace", "free_form", "ad_register"] {
        exists(
            t,
            format!("SELECT COUNT(*) FROM requests WHERE request_type = '{t}'"),
        );
    }
    let msgs = |cond: &str| format!("SELECT COUNT(*) FROM chat_messages m WHERE {cond}");
    exists("автор NULL", msgs("author_user_id IS NULL"));
    exists(
        "несуществующий автор",
        msgs("author_user_id NOT IN (SELECT id FROM users)"),
    );
    exists(
        "сирота",
        msgs("request_id NOT IN (SELECT id FROM requests)"),
    );
    exists(
        "11 файлов",
        msgs("(SELECT COUNT(*) FROM attachments a WHERE a.message_id = m.id) = 11"),
    );
    exists(
        "файл без текста",
        msgs("body = '' AND EXISTS (SELECT 1 FROM attachments a WHERE a.message_id = m.id)"),
    );
    exists(
        "файлы стёрты",
        msgs("body = '' AND NOT EXISTS (SELECT 1 FROM attachments a WHERE a.message_id = m.id)"),
    );
    exists(
        "заглушение без прочтения",
        "SELECT COUNT(*) FROM chat_mutes m WHERE NOT EXISTS (SELECT 1 FROM chat_reads r
           WHERE r.user_id = m.user_id AND r.request_id = m.request_id)"
            .into(),
    );
    exists(
        "одинаковый client_msg_id",
        "SELECT COUNT(*) FROM (SELECT 1 FROM chat_messages WHERE client_msg_id IS NOT NULL
           GROUP BY request_id, author_user_id, client_msg_id HAVING COUNT(*) > 1)"
            .into(),
    );
    exists(
        "удалённый файл",
        "SELECT COUNT(*) FROM attachments WHERE message_id IS NOT NULL
           AND deleted_at_utc IS NOT NULL"
            .into(),
    );
    exists(
        "черновик",
        "SELECT COUNT(*) FROM attachments WHERE parent_kind = 'message_draft'".into(),
    );
    assert_eq!(
        count(
            &c,
            &format!("SELECT COUNT(*) FROM chat_messages WHERE request_id = {REQ_EMPTY}")
        ),
        0
    );
}

#[test]
fn fixture_empty_db_has_no_messages() {
    let dir = TempDir::new().unwrap();
    let c = legacy_empty_db(&dir);
    assert_eq!(count(&c, "PRAGMA user_version"), 80);
    assert_eq!(count(&c, "SELECT COUNT(*) FROM chat_messages"), 0);
    assert_eq!(count(&c, "SELECT COUNT(*) FROM im_messages"), 0);
}
