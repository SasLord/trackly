//! Integration test: V080 только добавляет (Phase 56 Plan 02, RCH-03, T-56-02-01).
//! Только вымышленные данные.

use std::collections::BTreeMap;

use rusqlite::Connection;
use tempfile::TempDir;

use trackly_infra::db::migrations;
use trackly_infra::db::pragmas::apply_writer_pragmas;

const NOW: i64 = 1_700_000_000;

/// Таблицы, которые обязаны быть непустыми в посеве: иначе сравнение ничего не доказывает.
const SEEDED: &[&str] = &[
    "attachments",
    "audit_log",
    "chat_messages",
    "chat_mutes",
    "chat_reads",
    "im_conversations",
    "im_drafts",
    "im_members",
    "im_message_revisions",
    "im_messages",
    "im_messages_fts",
    "im_reactions",
    "im_read_advances",
    "im_reader_state",
    "requests",
    "users",
];

fn strings(conn: &Connection, sql: &str) -> Vec<String> {
    conn.prepare(sql)
        .expect("prepare")
        .query_map([], |r| r.get::<_, String>(0))
        .expect("query")
        .collect::<Result<Vec<_>, _>>()
        .expect("rows")
}

fn count(conn: &Connection, sql: &str) -> i64 {
    conn.query_row(sql, [], |r| r.get(0)).expect("count")
}

fn columns(conn: &Connection, table: &str) -> Vec<String> {
    strings(
        conn,
        &format!("SELECT name FROM pragma_table_info('{table}') ORDER BY cid"),
    )
}

/// Таблица -> колонки. Журнал refinery растёт сам, он не в счёт.
fn schema(conn: &Connection) -> BTreeMap<String, Vec<String>> {
    strings(
        conn,
        "SELECT name FROM sqlite_master WHERE type = 'table'
            AND name <> 'refinery_schema_history' ORDER BY name",
    )
    .into_iter()
    .map(|t| {
        let cols = columns(conn, &t);
        (t, cols)
    })
    .collect()
}

/// Строки всех таблиц в колонках из `schema`.
fn dump(
    conn: &Connection,
    schema: &BTreeMap<String, Vec<String>>,
) -> BTreeMap<String, Vec<String>> {
    schema
        .iter()
        .map(|(t, cols)| {
            let expr = cols
                .iter()
                .map(|c| format!("quote(\"{c}\")"))
                .collect::<Vec<_>>()
                .join(" || '|' || ");
            (
                t.clone(),
                strings(conn, &format!("SELECT {expr} FROM \"{t}\" ORDER BY 1")),
            )
        })
        .collect()
}

/// Прогон миграций каждый раз переписывает `migration_fk_baseline` с текущим временем в секундах.
/// Сравнивать это время нельзя: на границе секунды дамп отличался бы сам по себе. Значение
/// настройки остаётся в сравнении.
fn fix_baseline_time(conn: &Connection) {
    let n = conn
        .execute(
            "UPDATE app_settings SET updated_at_utc = 0 WHERE key = 'migration_fk_baseline'",
            [],
        )
        .expect("baseline time");
    assert_eq!(n, 1, "нет настройки migration_fk_baseline");
}

/// Непустая база на версии 79: старая переписка заявок и чат v1.5.
fn seeded_79(dir: &TempDir) -> Connection {
    let mut conn = Connection::open(dir.path().join("request-chat-mig.db")).expect("open");
    apply_writer_pragmas(&conn).expect("pragmas");
    migrations::run_up_to(&mut conn, 79).expect("migrate to 79");
    conn.execute_batch(&format!(
        "INSERT INTO users (id, login, full_name, role, created_at_utc, updated_at_utc) VALUES
           (1, 'ivanov', 'Иванов И.И.', 'admin', {NOW}, {NOW}),
           (2, 'petrov', 'Петров П.П.', 'employee', {NOW}, {NOW});
         INSERT INTO requests (id, request_type, status, requested_by_user_id, description,
                               created_at_utc, updated_at_utc)
           VALUES (41, 'free_form', 'open', 2, 'вопрос', {NOW}, {NOW});
         INSERT INTO audit_log (entity_type, entity_id, action, user_id, created_at_utc)
           VALUES ('request', 41, 'create', 2, {NOW});

         INSERT INTO chat_messages (id, request_id, author_user_id, body, created_at_utc,
                                    moved_from_request_id, client_msg_id) VALUES
           (5, 41, 2, 'первое', {NOW}, NULL, 'c-1'),
           (6, 41, NULL, 'без автора', {NOW} + 1, 40, NULL);
         INSERT INTO chat_reads VALUES (1, 41, 5, 1, {NOW});
         INSERT INTO chat_mutes VALUES (2, 41, {NOW});
         INSERT INTO attachments (id, parent_kind, parent_id, original_name, mime, size_bytes,
                                  content_hash, uploaded_by_user_id, created_at_utc, message_id)
           VALUES (7, 'request', 41, 'a.png', 'image/png', 3, 'abc', 2, {NOW}, 5);

         INSERT INTO im_conversations (id, kind, title, dialog_key, created_by_user_id,
                                       created_at_utc, last_seq, request_id) VALUES
           (2, 'dialog', NULL, '1:2', 1, {NOW}, 1, NULL),
           (6, 'request', NULL, NULL, 2, {NOW}, 0, 41);
         INSERT INTO im_members (conversation_id, user_id, role, joined_at_utc)
           VALUES (2, 1, 'member', {NOW}), (2, 2, 'member', {NOW});
         INSERT INTO im_reader_state (conversation_id, user_id, last_read_seq, muted)
           VALUES (6, 2, 0, 1);
         INSERT INTO im_messages (id, conversation_id, seq, rev, kind, author_user_id, body_json,
                                  body_text, created_at_utc)
           VALUES (10, 2, 1, 1, 'text', 1, '{{}}', 'привет', {NOW});
         INSERT INTO im_messages_fts (rowid, body_norm) VALUES (10, 'привет');
         INSERT INTO im_reactions (message_id, user_id, emoji, rev, created_at_utc)
           VALUES (10, 2, '👍', 2, {NOW});
         INSERT INTO im_read_advances (conversation_id, user_id, up_to_seq, at_utc)
           VALUES (2, 1, 1, {NOW});
         INSERT INTO im_message_revisions (message_id, rev, body_json, body_text)
           VALUES (10, 1, '{{}}', 'привет');
         INSERT INTO im_drafts (user_id, conversation_id, body, updated_at_utc)
           VALUES (1, 2, 'черновик', {NOW});"
    ))
    .expect("seed");
    conn
}

#[test]
fn v080_keeps_every_existing_row_and_column() {
    let dir = TempDir::new().unwrap();
    let mut conn = seeded_79(&dir);
    let schema_before = schema(&conn);
    fix_baseline_time(&conn);
    let before = dump(&conn, &schema_before);
    for t in SEEDED {
        assert!(!before[*t].is_empty(), "посев пуст: {t}");
    }

    migrations::run_up_to(&mut conn, 80).expect("migrate to 80");

    assert_eq!(count(&conn, "PRAGMA user_version"), 80);
    fix_baseline_time(&conn);
    // Прежние колонки и строки всех таблиц, а не только chat_* и im_*.
    assert_eq!(dump(&conn, &schema_before), before);

    // Добавлено ровно задуманное, прежние колонки стоят на своих местах.
    let mut expected = schema_before;
    expected
        .get_mut("im_messages")
        .unwrap()
        .extend(["moved_from_request_id".into(), "legacy_chat_id".into()]);
    expected
        .get_mut("im_reader_state")
        .unwrap()
        .push("last_audit_id".into());
    expected.insert(
        "im_message_reads".into(),
        vec!["message_id".into(), "user_id".into(), "at_utc".into()],
    );
    assert_eq!(schema(&conn), expected);
}

#[test]
fn v080_new_columns_are_empty_for_old_rows() {
    let dir = TempDir::new().unwrap();
    let mut conn = seeded_79(&dir);
    migrations::run_up_to(&mut conn, 80).expect("migrate to 80");
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM im_messages
              WHERE moved_from_request_id IS NULL AND legacy_chat_id IS NULL"
        ),
        1
    );
    assert_eq!(
        count(
            &conn,
            "SELECT COUNT(*) FROM im_reader_state WHERE last_audit_id IS NULL"
        ),
        1
    );
    assert_eq!(count(&conn, "SELECT COUNT(*) FROM im_message_reads"), 0);
}

#[test]
fn v080_legacy_id_repeats_and_message_read_is_unique() {
    let dir = TempDir::new().unwrap();
    let mut conn = seeded_79(&dir);
    migrations::run_up_to(&mut conn, 80).expect("migrate to 80");
    conn.execute_batch(&format!(
        "INSERT INTO im_messages (conversation_id, seq, rev, kind, author_user_id, body_json,
                                  body_text, created_at_utc, legacy_chat_id) VALUES
           (6, 1, 1, 'text', 2, '{{}}', 'часть 1', {NOW}, 5),
           (6, 2, 2, 'text', 2, '{{}}', 'часть 2', {NOW}, 5);
         INSERT INTO im_message_reads (message_id, user_id) VALUES (10, 1), (10, 2);"
    ))
    .expect("части одного старого сообщения");
    let err = conn
        .execute(
            "INSERT INTO im_message_reads (message_id, user_id) VALUES (10, 1)",
            [],
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("UNIQUE"), "{err}");
}

#[test]
fn v080_file_only_adds_and_ends_with_user_version() {
    let sql = std::fs::read_to_string(format!(
        "{}/../../migrations/V080__request_chat_im.sql",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    for word in ["DROP", "DELETE", "UPDATE"] {
        assert!(!sql.to_uppercase().contains(word), "в V080 есть {word}");
    }
    assert_eq!(
        sql.trim_end().lines().last().unwrap().trim(),
        "PRAGMA user_version = 80;"
    );
}
