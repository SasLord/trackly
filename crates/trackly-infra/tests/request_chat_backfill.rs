//! Integration test: перенос переписки заявок `chat_*` -> `im_*`
//! (Phase 56 Plan 03, RCH-03, RCH-04). Только вымышленные данные.

mod legacy_chat_support;

use std::collections::BTreeMap;

use rusqlite::Connection;
use tempfile::TempDir;

use trackly_core::domain::im::EMPTY_DOC_JSON;
use trackly_infra::repos::im_ops::doc_attachment_ids;
use trackly_infra::repos::request_chat::{
    events_cursor_on, legacy_unread_summary_on, migrated_flag_on, unread_summary_on,
};
use trackly_infra::repos::request_chat_backfill::{
    normalize_legacy_text, run_on, BackfillReport, BackfillStats,
};

use legacy_chat_support::*;

const RUN_AT: i64 = NOW + 1_000;

fn run(c: &mut Connection) -> BackfillReport {
    let tx = c.transaction().expect("tx");
    let report = run_on(&tx, RUN_AT).expect("перенос");
    tx.commit().expect("commit");
    report
}

/// Полная старая база после переноса.
fn migrated() -> (Connection, BackfillStats, TempDir) {
    let dir = TempDir::new().unwrap();
    let mut c = legacy_db(&dir);
    match run(&mut c) {
        BackfillReport::Done(stats) => (c, stats, dir),
        BackfillReport::AlreadyDone => panic!("первый запуск"),
    }
}

/// `(id, body_json, body_text)` частей старого сообщения по порядку.
fn parts(c: &Connection, legacy: i64) -> Vec<(i64, String, String)> {
    c.prepare(
        "SELECT id, body_json, body_text FROM im_messages WHERE legacy_chat_id = ?1 ORDER BY seq",
    )
    .expect("prepare")
    .query_map([legacy], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
    .expect("query")
    .collect::<Result<_, _>>()
    .expect("rows")
}

fn strings(c: &Connection, sql: &str) -> Vec<String> {
    c.prepare(sql)
        .expect("prepare")
        .query_map([], |r| r.get(0))
        .expect("query")
        .collect::<Result<_, _>>()
        .expect("rows")
}

fn dump(c: &Connection, table: &str) -> Vec<String> {
    let cols = strings(
        c,
        &format!("SELECT 'quote(\"' || name || '\")' FROM pragma_table_info('{table}')"),
    )
    .join(" || '|' || ");
    strings(c, &format!("SELECT {cols} FROM \"{table}\" ORDER BY 1"))
}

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

// --------------------------------------------------- беседы, сообщения, файлы

#[test]
fn every_chat_request_gets_one_conversation() {
    let (c, stats, _d) = migrated();
    assert_eq!(
        ints(
            &c,
            "SELECT request_id FROM im_conversations WHERE kind = 'request' ORDER BY request_id"
        ),
        [
            REQ_MERGED,
            REQ_SOURCE,
            REQ_FILES,
            REQ_TEXTS,
            REQ_DELETED,
            REQ_CLOSED,
            REQ_EMPTY
        ]
    );
    assert_eq!(stats.conversations, 7);
    // Автор и время беседы - от заявки; last_seq равен числу сообщений.
    assert_eq!(
        count(
            &c,
            "SELECT COUNT(*) FROM im_conversations c JOIN requests r ON r.id = c.request_id
              WHERE c.created_by_user_id = r.requested_by_user_id
                AND c.created_at_utc = r.created_at_utc
                AND c.last_seq = (SELECT COUNT(*) FROM im_messages m
                                   WHERE m.conversation_id = c.id)"
        ),
        7
    );
}

#[test]
fn existing_conversation_is_reused() {
    let dir = TempDir::new().unwrap();
    let mut c = legacy_db(&dir);
    c.execute(
        "INSERT INTO im_conversations (id, kind, request_id, created_by_user_id, created_at_utc)
         VALUES (50, 'request', ?1, 1, 1)",
        [REQ_MERGED],
    )
    .unwrap();
    run(&mut c);
    assert_eq!(
        ints(
            &c,
            "SELECT DISTINCT conversation_id FROM im_messages WHERE legacy_chat_id = 1"
        ),
        [50]
    );
}

#[test]
fn messages_keep_author_time_source_and_order() {
    let (c, stats, _d) = migrated();
    for req in [REQ_MERGED, REQ_FILES, REQ_TEXTS, REQ_DELETED, REQ_CLOSED] {
        let mut new = ints(
            &c,
            &format!(
                "SELECT m.legacy_chat_id FROM im_messages m
                   JOIN im_conversations c ON c.id = m.conversation_id
                  WHERE c.request_id = {req} ORDER BY m.seq"
            ),
        );
        new.dedup();
        let old = ints(
            &c,
            &format!(
                "SELECT id FROM chat_messages WHERE request_id = {req}
                  ORDER BY created_at_utc, id"
            ),
        );
        assert!(!old.is_empty());
        assert_eq!(new, old, "порядок заявки {req}");
        assert_eq!(
            ints(
                &c,
                &format!(
                    "SELECT m.seq FROM im_messages m
                       JOIN im_conversations c ON c.id = m.conversation_id
                      WHERE c.request_id = {req} ORDER BY m.seq"
                )
            ),
            (1..=count(
                &c,
                &format!("SELECT last_seq FROM im_conversations WHERE request_id = {req}")
            ))
                .collect::<Vec<_>>()
        );
    }
    // Автор, время и заявка-источник; несуществующий автор стал NULL.
    assert_eq!(
        count(
            &c,
            &format!(
                "SELECT COUNT(*) FROM im_messages m JOIN chat_messages o ON o.id = m.legacy_chat_id
                  WHERE m.created_at_utc IS NOT o.created_at_utc
                     OR m.moved_from_request_id IS NOT o.moved_from_request_id
                     OR m.author_user_id IS NOT NULLIF(o.author_user_id, {GHOST})
                     OR m.rev <> m.seq OR m.kind <> 'text'"
            )
        ),
        0
    );
    assert_eq!(
        stats,
        BackfillStats {
            conversations: 7,
            messages: 21,
            parts: 22,
            attachments: 15,
            drafts_deleted: 1,
            missing_authors: 1,
            dropped_client_ids: 1,
            orphan_messages: 1,
            ad_register_messages: 1,
            reads: 7,
            mutes: 2,
        }
    );
}

#[test]
fn eleven_files_make_two_messages() {
    let (c, _s, _d) = migrated();
    let p = parts(&c, MSG_11_FILES);
    assert_eq!(p.len(), 2);
    let ids: Vec<Vec<i64>> = p.iter().map(|x| doc_attachment_ids(&x.1)).collect();
    assert_eq!((ids[0].len(), ids[1].len()), (10, 1));
    assert_eq!(p[0].2.trim_end(), "много файлов");
    assert_eq!(p[1].2.trim(), "");
    // Каждый файл подчинён той части, где он указан.
    for (part, files) in p.iter().zip(&ids) {
        assert_eq!(
            &ints(
                &c,
                &format!(
                    "SELECT id FROM attachments WHERE parent_kind = 'im_message'
                        AND parent_id = {} AND message_id = {MSG_11_FILES} ORDER BY id",
                    part.0
                )
            ),
            files
        );
    }
    // Ключ повтора отправки остался у первой части.
    assert_eq!(
        strings(
            &c,
            &format!(
                "SELECT COALESCE(client_msg_id, '-') FROM im_messages
                  WHERE legacy_chat_id = {MSG_11_FILES} ORDER BY seq"
            )
        ),
        ["c-7", "-"]
    );
    // Картинка - блок image, остальное - attachment.
    let types: Vec<String> = serde_json::from_str::<serde_json::Value>(&p[0].1).unwrap()["doc"]
        ["content"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["type"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(types[..3], ["paragraph", "image", "attachment"]);
}

#[test]
fn files_follow_their_message_only() {
    let dir = TempDir::new().unwrap();
    let mut c = legacy_db(&dir);
    let intact = "SELECT id || '|' || original_name || '|' || mime || '|' || content_hash || '|' ||
                         COALESCE(message_id, '-') || '|' || COALESCE(deleted_at_utc, '-')
                    FROM attachments WHERE parent_kind <> 'message_draft' ORDER BY id";
    let untouched = "SELECT id || '|' || parent_kind || '|' || parent_id FROM attachments
                      WHERE parent_kind <> 'message_draft'
                        AND (message_id IS NULL OR message_id = 23) ORDER BY id";
    let before = (strings(&c, intact), strings(&c, untouched));
    assert_eq!(before.1.len(), 3, "файл диалога, файл заявки, файл сироты");
    run(&mut c);
    assert_eq!((strings(&c, intact), strings(&c, untouched)), before);

    // Для каждого файла чата: родитель - часть именно его старого сообщения,
    // и документ этой части его называет.
    let rows: Vec<(i64, i64, Option<i64>, String)> = c
        .prepare(
            "SELECT a.id, a.message_id, m.legacy_chat_id, m.body_json FROM attachments a
               JOIN im_messages m ON m.id = a.parent_id
              WHERE a.parent_kind = 'im_message' AND a.message_id IS NOT NULL",
        )
        .unwrap()
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap();
    assert_eq!(rows.len(), 15);
    for (file, old, legacy, body) in rows {
        assert_eq!(legacy, Some(old), "файл {file}");
        assert!(doc_attachment_ids(&body).contains(&file), "файл {file}");
    }
    assert_eq!(
        count(
            &c,
            "SELECT COUNT(*) FROM attachments WHERE parent_kind = 'message_draft'"
        ),
        0
    );
}

#[test]
fn soft_deleted_and_erased_files() {
    let (c, _s, _d) = migrated();
    assert_eq!(
        doc_attachment_ids(&parts(&c, MSG_SOFT_DELETED)[0].1).len(),
        2,
        "удалённый файл остаётся в документе"
    );
    // Файл удалили до объединения, он числился за поглощённой заявкой.
    assert_eq!(doc_attachment_ids(&parts(&c, 4)[0].1).len(), 1);
    let only = parts(&c, MSG_FILE_ONLY);
    assert_eq!(doc_attachment_ids(&only[0].1).len(), 1);
    for id in [MSG_ERASED, MSG_BLANK] {
        let p = parts(&c, id);
        assert_eq!(p.len(), 1);
        assert_eq!((p[0].1.as_str(), p[0].2.as_str()), (EMPTY_DOC_JSON, ""));
    }
}

#[test]
fn dirty_text_is_normalized() {
    assert_eq!(normalize_legacy_text(DIRTY_BODY), DIRTY_CLEAN);
    let (c, _s, _d) = migrated();
    let p = parts(&c, MSG_DIRTY);
    assert_eq!(p[0].2, DIRTY_CLEAN);
    // Старый текст не тронут, разметка из него не возникает.
    assert_eq!(
        strings(
            &c,
            &format!("SELECT body FROM chat_messages WHERE id = {MSG_DIRTY}")
        ),
        [DIRTY_BODY]
    );
}

#[test]
fn old_markup_stays_plain_text() {
    let dir = TempDir::new().unwrap();
    let mut c = legacy_db(&dir);
    let evil = r#"<img src=x onerror=alert(1)> "}]}},{"type":"mention""#;
    c.execute("UPDATE chat_messages SET body = ?1 WHERE id = 1", [evil])
        .unwrap();
    run(&mut c);
    let p = parts(&c, 1);
    assert_eq!(p[0].2, evil);
    assert_eq!(p[0].1, trackly_core::domain::im::body_doc_json(evil));
}

#[test]
fn authors_and_client_ids() {
    let (c, _s, _d) = migrated();
    assert_eq!(
        count(
            &c,
            &format!(
                "SELECT COUNT(*) FROM im_messages WHERE author_user_id IS NULL
                    AND legacy_chat_id IN ({MSG_NULL_AUTHOR}, {MSG_GHOST_AUTHOR})"
            )
        ),
        2
    );
    // Из двух одинаковых ключей остался более ранний по времени.
    assert_eq!(
        ints(
            &c,
            "SELECT legacy_chat_id FROM im_messages WHERE client_msg_id = 'dup'"
        ),
        [4]
    );
}

#[test]
fn search_finds_yo_by_ye() {
    let (c, _s, _d) = migrated();
    assert_eq!(
        ints(
            &c,
            "SELECT m.legacy_chat_id FROM im_messages_fts f JOIN im_messages m ON m.id = f.rowid
              WHERE im_messages_fts MATCH '\"зеленый\"'"
        ),
        [MSG_YO]
    );
    assert_eq!(
        count(
            &c,
            "SELECT COUNT(*) FROM im_messages m JOIN im_messages_fts f ON f.rowid = m.id
              WHERE m.legacy_chat_id IS NOT NULL"
        ),
        22
    );
}

#[test]
fn old_tables_dialog_and_mentions_are_untouched() {
    let dir = TempDir::new().unwrap();
    let mut c = legacy_db(&dir);
    let state = |c: &Connection| -> BTreeMap<String, Vec<String>> {
        let mut out: BTreeMap<_, _> = ["chat_messages", "chat_reads", "chat_mutes", "audit_log"]
            .into_iter()
            .map(|t| (t.to_string(), dump(c, t)))
            .collect();
        out.insert(
            "dialog".into(),
            strings(
                c,
                &format!(
                    "SELECT id || '|' || seq || '|' || body_text || '|' ||
                            COALESCE(legacy_chat_id, '-')
                       FROM im_messages WHERE conversation_id = {DIALOG} ORDER BY id"
                ),
            ),
        );
        out
    };
    let before = state(&c);
    assert!(before.values().all(|v| !v.is_empty()));
    run(&mut c);
    assert_eq!(state(&c), before);
    for t in ["im_mentions", "im_mention_unread", "im_message_revisions"] {
        assert_eq!(count(&c, &format!("SELECT COUNT(*) FROM {t}")), 0, "{t}");
    }
}

#[test]
fn too_long_text_fails_without_leaking_it() {
    let dir = TempDir::new().unwrap();
    let mut c = legacy_db(&dir);
    c.execute(
        "UPDATE chat_messages SET body = ?1 WHERE id = 9",
        ["секрет".repeat(5_000)],
    )
    .unwrap();
    let tx = c.transaction().unwrap();
    let err = format!("{:?}", run_on(&tx, RUN_AT).unwrap_err());
    assert!(
        err.contains("сообщение 9") && err.contains("too_long"),
        "{err}"
    );
    assert!(!err.contains("секрет"), "текст в ошибке");
}

#[test]
fn empty_db_is_fine() {
    let dir = TempDir::new().unwrap();
    let mut c = legacy_empty_db(&dir);
    assert_eq!(run(&mut c), BackfillReport::Done(BackfillStats::default()));
}

// ------------------------------------------------- прочтения, события, заглушения

const USERS: [i64; 5] = [ADMIN, PETROV, SIDOROV, MANAGER, NO_MARKS];

fn conv_of(c: &Connection, req: i64) -> i64 {
    count(
        c,
        &format!("SELECT id FROM im_conversations WHERE request_id = {req}"),
    )
}

/// `(last_read_seq, старые id из im_message_reads)` пользователя в заявке.
fn read_state(c: &Connection, user: i64, req: i64) -> (i64, Vec<i64>) {
    let conv = conv_of(c, req);
    (
        count(
            c,
            &format!(
                "SELECT COALESCE((SELECT last_read_seq FROM im_reader_state
                   WHERE conversation_id = {conv} AND user_id = {user}), 0)"
            ),
        ),
        ints(
            c,
            &format!(
                "SELECT m.legacy_chat_id FROM im_message_reads r
                   JOIN im_messages m ON m.id = r.message_id
                  WHERE r.user_id = {user} AND m.conversation_id = {conv} ORDER BY m.seq"
            ),
        ),
    )
}

/// Непрочитанность каждого чужого сообщения у каждого человека: та же, что была.
#[test]
fn every_message_keeps_its_read_state() {
    let (c, _s, _d) = migrated();
    let mut seen = (0, 0);
    for user in USERS {
        let rows: Vec<(i64, bool, bool)> = c
            .prepare(
                "SELECT o.id,
                        o.id <= COALESCE((SELECT last_message_id FROM chat_reads r
                                WHERE r.user_id = ?1 AND r.request_id = o.request_id), 0),
                        m.seq <= COALESCE((SELECT last_read_seq FROM im_reader_state s
                                WHERE s.user_id = ?1
                                  AND s.conversation_id = m.conversation_id), 0)
                        OR EXISTS (SELECT 1 FROM im_message_reads x
                                    WHERE x.message_id = m.id AND x.user_id = ?1)
                   FROM im_messages m JOIN chat_messages o ON o.id = m.legacy_chat_id
                  WHERE m.author_user_id IS NOT ?1",
            )
            .unwrap()
            .query_map([user], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        for (id, old, new) in rows {
            assert_eq!(new, old, "пользователь {user}, сообщение {id}");
            if old {
                seen.0 += 1;
            } else {
                seen.1 += 1;
            }
        }
    }
    assert!(seen.0 > 5 && seen.1 > 5, "проверка вакуумна: {seen:?}");
}

#[test]
fn partial_read_of_merged_request() {
    let (c, _s, _d) = migrated();
    // Лента: 3 1 4 2 6 5 8 10 11. Сидоров (свои 3 и 6) прочитал id <= 3.
    assert_eq!(read_state(&c, SIDOROV, REQ_MERGED), (2, vec![2]));
    // Смирнов прочитал id <= 2: до них есть непрочитанное 3.
    assert_eq!(read_state(&c, MANAGER, REQ_MERGED), (0, vec![1, 2]));
    // Администратор (свои 2 и 4) прочитал всё до 8 включительно.
    assert_eq!(read_state(&c, ADMIN, REQ_MERGED), (7, vec![]));
    // Обе части сообщения с 11 файлами прочитаны вместе.
    assert_eq!(read_state(&c, ADMIN, REQ_FILES), (3, vec![]));
}

#[test]
fn read_times_stay_unknown() {
    let (c, _s, _d) = migrated();
    // По одной строке на ненулевой курсор, без времени.
    assert_eq!(
        strings(
            &c,
            "SELECT conversation_id || ':' || user_id || ':' || up_to_seq || ':' || synthetic
               FROM im_read_advances ORDER BY 1"
        ),
        strings(
            &c,
            "SELECT conversation_id || ':' || user_id || ':' || last_read_seq || ':0'
               FROM im_reader_state WHERE last_read_seq > 0 ORDER BY 1"
        )
    );
    // Семь отметок; три дали нулевой курсор: чужого до первого непрочитанного нет.
    assert_eq!(count(&c, "SELECT COUNT(*) FROM im_read_advances"), 4);
    for sql in [
        "SELECT COUNT(*) FROM im_read_advances WHERE at_utc IS NOT NULL",
        "SELECT COUNT(*) FROM im_message_reads WHERE at_utc IS NOT NULL",
        "SELECT COUNT(*) FROM im_reader_state WHERE last_read_at_utc IS NOT NULL",
    ] {
        assert_eq!(count(&c, sql), 0, "{sql}");
    }
}

#[test]
fn people_without_marks_do_not_look_like_readers() {
    let (c, _s, _d) = migrated();
    for t in ["im_read_advances", "im_message_reads"] {
        assert_eq!(
            count(
                &c,
                &format!("SELECT COUNT(*) FROM {t} WHERE user_id = {NO_MARKS}")
            ),
            0,
            "{t}"
        );
    }
}

#[test]
fn event_cursor_moves_with_the_mark() {
    let dir = TempDir::new().unwrap();
    let mut c = legacy_db(&dir);
    c.execute(
        "UPDATE app_settings SET value = '3' WHERE key = 'chat_unread_baseline_audit_id'",
        [],
    )
    .unwrap();
    run(&mut c);
    let cursor = |user, req| events_cursor_on(&c, conv_of(&c, req), user).unwrap();
    assert_eq!(cursor(ADMIN, REQ_MERGED), 1);
    assert_eq!(cursor(SIDOROV, REQ_MERGED), 4);
    // Отметка с нулём - это ноль, а не водяной знак.
    assert_eq!(cursor(MANAGER, REQ_MERGED), 0);
    // Отметки нет, есть только заглушение: действует водяной знак.
    assert_eq!(cursor(NO_MARKS, REQ_TEXTS), 3);
}

#[test]
fn unread_counters_match_the_old_ones() {
    let dir = TempDir::new().unwrap();
    let mut c = legacy_db(&dir);
    let people = USERS.map(|u| (u, ![PETROV, SIDOROV].contains(&u)));
    let before = people.map(|(u, staff)| legacy_unread_summary_on(&c, u, staff).unwrap());
    assert!(before.iter().all(|v| !v.is_empty()));
    run(&mut c);
    assert_eq!(
        people.map(|(u, staff)| unread_summary_on(&c, u, staff).unwrap()),
        before
    );
}

#[test]
fn mutes_move_to_the_same_people() {
    let (c, _s, _d) = migrated();
    assert_eq!(
        strings(
            &c,
            "SELECT s.user_id || ':' || c.request_id FROM im_reader_state s
               JOIN im_conversations c ON c.id = s.conversation_id WHERE s.muted = 1 ORDER BY 1"
        ),
        [
            format!("{SIDOROV}:{REQ_MERGED}"),
            format!("{NO_MARKS}:{REQ_TEXTS}")
        ]
    );
    // Заглушение не стёрло перенесённое прочтение.
    assert_eq!(read_state(&c, SIDOROV, REQ_MERGED).0, 2);
}

#[test]
fn second_run_changes_nothing() {
    let (mut c, _s, _d) = migrated();
    assert!(migrated_flag_on(&c).unwrap());
    let tables = strings(
        &c,
        "SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY name",
    );
    let all = |c: &Connection| tables.iter().map(|t| dump(c, t)).collect::<Vec<_>>();
    let before = all(&c);
    assert_eq!(run(&mut c), BackfillReport::AlreadyDone);
    assert_eq!(all(&c), before);
}

#[test]
fn failure_leaves_no_flag() {
    let dir = TempDir::new().unwrap();
    let mut c = legacy_db(&dir);
    c.execute(
        "UPDATE chat_messages SET body = ?1 WHERE id = 9",
        ["я".repeat(20_001)],
    )
    .unwrap();
    {
        let tx = c.transaction().unwrap();
        run_on(&tx, RUN_AT).unwrap_err();
    }
    assert!(!migrated_flag_on(&c).unwrap());
    assert_eq!(
        count(
            &c,
            "SELECT COUNT(*) FROM im_conversations WHERE kind = 'request'"
        ),
        0
    );
}
