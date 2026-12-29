//! Integration test: сверка переноса переписки заявок «до и после»
//! (Phase 56 Plan 04, RCH-03, D-26, D-32). Только вымышленные данные.
//!
//! Каждый `inv_N_*` портит одну строку после переноса и ждёт именно код `INV-N`.

mod legacy_chat_support;

use std::collections::BTreeMap;
use std::time::Instant;

use rusqlite::{params, Connection};
use tempfile::TempDir;

use trackly_infra::repos::request_chat::{
    legacy_unread_summary_on, migrated_flag_on, request_unread_count_on, unread_summary_on,
};
use trackly_infra::repos::request_chat_backfill::{run_on, transfer_unverified_on, BackfillReport};
use trackly_infra::repos::request_chat_verify::{snapshot_before, verify_after};

use legacy_chat_support::*;

const RUN_AT: i64 = NOW + 1_000;

// ---------------------------------------------------------------------- порча

/// Перенос без сверки, порча ровно одной строки, сверка. Возвращает текст ошибки.
fn corrupted(sql: &str) -> String {
    let dir = TempDir::new().unwrap();
    let mut c = legacy_db(&dir);
    let tx = c.transaction().unwrap();
    let before = snapshot_before(&tx).unwrap();
    transfer_unverified_on(&tx).unwrap();
    verify_after(&tx, &before).expect("до порчи сверка проходит");
    assert_eq!(
        tx.execute(sql, []).expect(sql),
        1,
        "порча одной строки: {sql}"
    );
    let err = verify_after(&tx, &before).expect_err(sql);
    format!("{err:?}")
}

fn assert_code(code: &str, cases: &[String]) {
    for sql in cases {
        let err = corrupted(sql);
        assert!(err.contains(&format!(" {code}: ")), "{sql}\n{err}");
        for private in ["Иванов", "Петров", "Сидоров", "много файлов", "принято"]
        {
            assert!(!err.contains(private), "в ошибке имя или текст: {err}");
        }
    }
}

fn conv(req: i64) -> String {
    format!("(SELECT id FROM im_conversations WHERE request_id = {req})")
}

#[test]
fn inv_1_message_or_part_is_lost() {
    assert_code(
        "INV-1",
        &[
            "DELETE FROM im_messages WHERE legacy_chat_id = 1".into(),
            format!(
                "DELETE FROM im_messages WHERE id =
                   (SELECT MAX(id) FROM im_messages WHERE legacy_chat_id = {MSG_11_FILES})"
            ),
        ],
    );
}

#[test]
fn inv_2_content_differs() {
    let set =
        |what: &str, id: i64| format!("UPDATE im_messages SET {what} WHERE legacy_chat_id = {id}");
    assert_code(
        "INV-2",
        &[
            set("author_user_id = 4", 1),
            set("author_user_id = 1", MSG_NULL_AUTHOR),
            set("created_at_utc = created_at_utc + 1", 1),
            set("moved_from_request_id = NULL", 3),
            set("body_text = 'другое'", 9),
            // В ленте виден документ, а не body_text.
            set("body_json = replace(body_json, 'принято', 'другое')", 9),
            set("kind = 'system'", 9),
        ],
    );
}

#[test]
fn inv_3_order_differs() {
    assert_code(
        "INV-3",
        &["UPDATE im_messages SET seq = 1000 WHERE legacy_chat_id = 3".into()],
    );
}

#[test]
fn inv_4_file_is_lost_or_misplaced() {
    let file = |cond: &str| {
        format!("(SELECT MIN(id) FROM attachments WHERE parent_kind = 'im_message' AND {cond})")
    };
    let of_11 = file(&format!("message_id = {MSG_11_FILES}"));
    let deleted = file("message_id IS NOT NULL AND deleted_at_utc IS NOT NULL");
    assert_code(
        "INV-4",
        &[
            // Остался у того же старого сообщения, но не у той части.
            format!("UPDATE attachments SET parent_id = parent_id + 1 WHERE id = {of_11}"),
            format!("UPDATE attachments SET deleted_at_utc = NULL WHERE id = {deleted}"),
            format!("DELETE FROM attachments WHERE id = {deleted}"),
            // Документ называет чужой файл.
            format!(
                "UPDATE im_messages SET body_json =
                   replace(body_json, '\"attachmentId\":' || {0}, '\"attachmentId\":99999')
                  WHERE legacy_chat_id = {MSG_FILE_ONLY}",
                file(&format!("message_id = {MSG_FILE_ONLY}"))
            ),
        ],
    );
}

#[test]
fn inv_5_unread_differs() {
    assert_code(
        "INV-5",
        &[
            format!(
                "UPDATE im_reader_state SET last_read_seq = 1
                  WHERE user_id = {ADMIN} AND conversation_id = {}",
                conv(REQ_MERGED)
            ),
            format!(
                "UPDATE im_reader_state SET last_audit_id = 0
                  WHERE user_id = {SIDOROV} AND conversation_id = {}",
                conv(REQ_MERGED)
            ),
            format!(
                "DELETE FROM im_message_reads WHERE user_id = {SIDOROV} AND message_id =
                   (SELECT id FROM im_messages WHERE legacy_chat_id = 2)"
            ),
            "UPDATE im_messages SET deleted_at_utc = 1 WHERE legacy_chat_id = 11".into(),
        ],
    );
    // Человек без единой отметки тоже сверяется.
    let err = corrupted(&format!(
        "UPDATE im_reader_state SET last_read_seq = 99 WHERE user_id = {NO_MARKS}"
    ));
    assert!(
        err.contains(" INV-5: ") && err.contains(&format!(" {NO_MARKS}:{REQ_TEXTS})")),
        "{err}"
    );
}

#[test]
fn inv_6_mute_is_lost_or_invented() {
    assert_code(
        "INV-6",
        &[
            format!("UPDATE im_reader_state SET muted = 0 WHERE user_id = {NO_MARKS}"),
            format!(
                "UPDATE im_reader_state SET muted = 1
                  WHERE user_id = {ADMIN} AND conversation_id = {}",
                conv(REQ_MERGED)
            ),
        ],
    );
}

#[test]
fn inv_7_search_last_seq_or_conversations_differ() {
    assert_code(
        "INV-7",
        &[
            "DELETE FROM im_messages_fts WHERE rowid =
               (SELECT id FROM im_messages WHERE legacy_chat_id = 1)"
                .into(),
            format!(
                "UPDATE im_conversations SET last_seq = last_seq + 1
                  WHERE request_id = {REQ_MERGED}"
            ),
            format!("DELETE FROM im_conversations WHERE request_id = {REQ_EMPTY}"),
            format!(
                "INSERT INTO im_conversations (kind, request_id, created_by_user_id,
                                               created_at_utc)
                 VALUES ('request', {REQ_AD}, {PETROV}, {NOW})"
            ),
        ],
    );
}

/// Порча здесь в `chat_*`: других строк этот инвариант не касается.
#[test]
fn inv_8_old_tables_changed() {
    assert_code(
        "INV-8",
        &[
            format!("DELETE FROM chat_messages WHERE id = {MSG_ORPHAN}"),
            format!("DELETE FROM chat_reads WHERE user_id = {ADMIN} AND request_id = {REQ_FILES}"),
            format!("DELETE FROM chat_mutes WHERE user_id = {NO_MARKS}"),
        ],
    );
}

// ----------------------------------------------------------- откат и повтор

/// `run_on` падает, база после отката прежняя до последней строки, а без помехи
/// следующий запуск проходит. Возвращает текст ошибки.
fn fails_and_recovers(trigger: &str) -> String {
    let dir = TempDir::new().unwrap();
    let mut c = legacy_db(&dir);
    c.execute_batch(trigger).unwrap();
    let before = dump_all(&c);
    let err = {
        let tx = c.transaction().unwrap();
        run_on(&tx, RUN_AT).expect_err("перенос обязан упасть")
        // Транзакция брошена без commit.
    };
    assert_eq!(dump_all(&c), before);
    assert!(!migrated_flag_on(&c).unwrap());

    c.execute_batch("DROP TRIGGER spoil").unwrap();
    let tx = c.transaction().unwrap();
    assert!(matches!(
        run_on(&tx, RUN_AT).expect("второй запуск"),
        BackfillReport::Done(_)
    ));
    tx.commit().unwrap();
    assert!(migrated_flag_on(&c).unwrap());
    format!("{err:?}")
}

#[test]
fn failed_insert_rolls_everything_back() {
    // Поимённые прочтения пишутся ближе к концу: беседы и сообщения уже вставлены.
    fails_and_recovers(
        "CREATE TRIGGER spoil BEFORE INSERT ON im_message_reads
         BEGIN SELECT RAISE(ABORT, 'помеха'); END",
    );
}

#[test]
fn mismatch_rolls_everything_back() {
    // Ошибки SQL нет: расхождение находит только сверка внутри `run_on`.
    let err = fails_and_recovers(
        "CREATE TRIGGER spoil AFTER INSERT ON im_read_advances
         BEGIN UPDATE im_reader_state SET last_read_seq = 0
                WHERE conversation_id = NEW.conversation_id AND user_id = NEW.user_id; END",
    );
    assert!(err.contains(" INV-5: "), "{err}");
}

// --------------------------------------------------------- непрочитанное (D-32)

const MSG_SECOND_11: i64 = 24;

/// Сообщение с 11 файлами.
fn add_eleven_files(c: &Connection, id: i64, req: i64, author: i64) {
    c.execute(
        "INSERT INTO chat_messages (id, request_id, author_user_id, body, created_at_utc)
         VALUES (?1, ?2, ?3, 'ещё файлы', ?4)",
        params![id, req, author, NOW + 60],
    )
    .unwrap();
    for _ in 0..11 {
        file(c, "request", req, Some(id), "application/pdf", false);
    }
}

#[test]
fn split_message_counts_once() {
    let dir = TempDir::new().unwrap();
    let mut c = legacy_db(&dir);
    add_eleven_files(&c, MSG_SECOND_11, REQ_EMPTY, SIDOROV);
    let of_request = |v: Vec<(i64, i64)>| v.into_iter().find(|x| x.0 == REQ_EMPTY).map(|x| x.1);
    assert_eq!(
        of_request(legacy_unread_summary_on(&c, ADMIN, true).unwrap()),
        Some(1)
    );
    // Без сверки: иначе ошибку в счётчике первой заметила бы она, а не этот тест.
    let tx = c.transaction().unwrap();
    transfer_unverified_on(&tx).unwrap();
    let id = count(&tx, &format!("SELECT {}", conv(REQ_EMPTY)));
    assert_eq!(
        count(
            &tx,
            &format!("SELECT COUNT(*) FROM im_messages WHERE conversation_id = {id}")
        ),
        2
    );
    assert_eq!(
        of_request(unread_summary_on(&tx, ADMIN, true).unwrap()),
        Some(1)
    );
    assert_eq!(request_unread_count_on(&tx, id, ADMIN).unwrap(), 1);
}

/// `(пользователь, заявка)` -> `(сообщения, события)` перебором строк старых таблиц:
/// без SQL счётчиков и без `legacy_chat_id`.
fn unread_by_hand(c: &Connection) -> BTreeMap<(i64, i64), (i64, i64)> {
    fn rows<T>(
        c: &Connection,
        sql: &str,
        read: fn(&rusqlite::Row<'_>) -> rusqlite::Result<T>,
    ) -> Vec<T> {
        c.prepare(sql)
            .unwrap()
            .query_map([], read)
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    }
    let users: Vec<(i64, String)> = rows(c, "SELECT id, role FROM users", |r| {
        Ok((r.get(0)?, r.get(1)?))
    });
    let requests: Vec<(i64, String, i64, bool)> = rows(
        c,
        "SELECT id, request_type, requested_by_user_id, deleted_at_utc IS NOT NULL FROM requests",
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    );
    let participants: Vec<(i64, i64)> = rows(
        c,
        "SELECT request_id, user_id FROM request_participants",
        |r| Ok((r.get(0)?, r.get(1)?)),
    );
    let messages: Vec<(i64, i64, Option<i64>)> = rows(
        c,
        "SELECT id, request_id, author_user_id FROM chat_messages",
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    );
    let marks: Vec<(i64, i64, i64, i64)> = rows(
        c,
        "SELECT user_id, request_id, last_message_id, last_audit_id FROM chat_reads",
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    );
    type Event = (i64, String, i64, String, Option<i64>, Option<String>);
    let events: Vec<Event> = rows(
        c,
        "SELECT id, entity_type, entity_id, action, user_id, payload_json FROM audit_log",
        |r| {
            Ok((
                r.get(0)?,
                r.get(1)?,
                r.get(2)?,
                r.get(3)?,
                r.get(4)?,
                r.get(5)?,
            ))
        },
    );
    let baseline: i64 = strings(
        c,
        "SELECT value FROM app_settings WHERE key = 'chat_unread_baseline_audit_id'",
    )[0]
    .parse()
    .unwrap();

    let mut out = BTreeMap::new();
    for (user, role) in &users {
        for (req, kind, author, deleted) in &requests {
            let sees =
                role != "employee" || author == user || participants.contains(&(*req, *user));
            if *deleted || kind == "ad_register" || !sees {
                continue;
            }
            let (read_message, read_event) = marks
                .iter()
                .find(|m| (m.0, m.1) == (*user, *req))
                .map_or((0, baseline), |m| (m.2, m.3));
            let mut unread = (0, 0);
            for (id, request, from) in &messages {
                if request == req && *from != Some(*user) && *id > read_message {
                    unread.0 += 1;
                }
            }
            for (id, entity, entity_id, action, by, payload) in &events {
                let file_of_message = payload
                    .as_deref()
                    .is_some_and(|p| p.contains("\"message_id\""));
                if entity == "request"
                    && entity_id == req
                    && action != "list"
                    && action != "get"
                    && *by != Some(*user)
                    && *id > read_event
                    && !file_of_message
                {
                    unread.1 += 1;
                }
            }
            if unread != (0, 0) {
                out.insert((*user, *req), unread);
            }
        }
    }
    out
}

#[test]
fn unread_equals_a_plain_count_before_and_after() {
    let dir = TempDir::new().unwrap();
    let mut c = legacy_db(&dir);
    // MSG_11_FILES прочитал администратор и не прочитал менеджер; второе такое же
    // сообщение не прочитал никто.
    add_eleven_files(&c, MSG_SECOND_11, REQ_FILES, PETROV);
    c.execute(
        "UPDATE app_settings SET value = '1' WHERE key = 'chat_unread_baseline_audit_id'",
        [],
    )
    .unwrap();

    let expected = unread_by_hand(&c);
    let totals: BTreeMap<_, _> = expected.iter().map(|(k, v)| (*k, v.0 + v.1)).collect();
    // Сообщения 9, 12, 13, 14 и 24: своё 9 и 13 администратор не считает.
    assert_eq!(expected[&(ADMIN, REQ_FILES)].0, 3);
    assert_eq!(expected[&(MANAGER, REQ_FILES)].0, 6);
    assert!(
        expected.values().any(|v| v.1 > 0),
        "нет непрочитанных событий"
    );

    type Summary =
        fn(&Connection, i64, bool) -> Result<Vec<(i64, i64)>, trackly_core::error::AppError>;
    let ask = |c: &Connection, summary: Summary| -> BTreeMap<(i64, i64), i64> {
        [ADMIN, PETROV, SIDOROV, MANAGER, NO_MARKS]
            .into_iter()
            .flat_map(|u| {
                let staff = ![PETROV, SIDOROV].contains(&u);
                summary(c, u, staff)
                    .unwrap()
                    .into_iter()
                    .map(move |(req, n)| ((u, req), n))
            })
            .collect()
    };
    assert_eq!(ask(&c, legacy_unread_summary_on), totals);

    let tx = c.transaction().unwrap();
    run_on(&tx, RUN_AT).unwrap();
    tx.commit().unwrap();
    assert_eq!(ask(&c, unread_summary_on), totals);
    for ((user, req), (messages, _)) in &expected {
        let id = count(&c, &format!("SELECT {}", conv(*req)));
        assert_eq!(
            request_unread_count_on(&c, id, *user).unwrap(),
            *messages,
            "пользователь {user}, заявка {req}"
        );
    }
}

// ----------------------------------------------------------------------- объём

/// Только вручную и только в `--release`:
/// `cargo test -p trackly-infra --test infra_tests --release -- --ignored --nocapture request_chat_backfill_verify::load_20k`
#[test]
#[ignore = "замер объёма, запускать вручную в --release"]
fn load_20k() {
    const USERS: i64 = 20;
    const REQUESTS: i64 = 2_000;
    const MESSAGES: i64 = 20_000;
    const LIMIT_S: f64 = 30.0;

    let dir = TempDir::new().unwrap();
    let mut c = legacy_empty_db(&dir);
    let tx = c.transaction().unwrap();
    for u in 1..=USERS {
        let role = if u <= 5 { "manager" } else { "employee" };
        tx.execute(
            "INSERT INTO users (login, full_name, role, created_at_utc, updated_at_utc)
             VALUES (?1, ?1, ?2, ?3, ?3)",
            params![format!("load{u:03}"), role, NOW],
        )
        .unwrap();
    }
    let users = ints(
        &tx,
        "SELECT id FROM users WHERE login LIKE 'load%' ORDER BY id",
    );
    let user = |n: i64| users[usize::try_from(n % USERS).unwrap()];
    for r in 1..=REQUESTS {
        tx.execute(
            "INSERT INTO requests (id, request_type, status, requested_by_user_id, description,
                                   created_at_utc, updated_at_utc)
             VALUES (?1, 'free_form', 'open', ?2, 'вопрос', ?3, ?3)",
            params![r, user(r), NOW + r],
        )
        .unwrap();
        for action in ["create", "update"] {
            tx.execute(
                "INSERT INTO audit_log (entity_type, entity_id, action, user_id, created_at_utc)
                 VALUES ('request', ?1, ?2, ?3, ?4)",
                params![r, action, user(r), NOW + r],
            )
            .unwrap();
        }
    }
    let body = "Принтер снова печатает с полосами, замените, пожалуйста, картридж. ".repeat(4);
    for m in 1..=MESSAGES {
        // Соседние id меняются временем: порядок id и ленты расходится.
        let at = NOW + if m % 3 == 0 { m - REQUESTS - 1 } else { m };
        tx.execute(
            "INSERT INTO chat_messages (id, request_id, author_user_id, body, created_at_utc)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![m, m % REQUESTS + 1, user(m / 7), body, at],
        )
        .unwrap();
        if m % 10 == 0 {
            file(
                &tx,
                "request",
                m % REQUESTS + 1,
                Some(m),
                "image/png",
                false,
            );
        }
    }
    for u in 0..USERS {
        for r in (1..=REQUESTS).filter(|r| (r + u) % 2 == 0) {
            tx.execute(
                "INSERT INTO chat_reads (user_id, request_id, last_message_id, last_audit_id,
                                         updated_at_utc) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![user(u), r, (r * 37 + u * 991) % MESSAGES, r, NOW],
            )
            .unwrap();
        }
    }
    tx.commit().unwrap();

    let started = Instant::now();
    let tx = c.transaction().unwrap();
    let report = run_on(&tx, RUN_AT).unwrap();
    tx.commit().unwrap();
    let total = started.elapsed().as_secs_f64();
    println!("load_20k: перенос со сверкой {total:.2} с, {report:?}");

    let BackfillReport::Done(stats) = report else {
        panic!("первый запуск");
    };
    assert_eq!(
        (stats.messages, stats.conversations),
        (20_000, 2_000),
        "объём не тот"
    );
    assert!(
        count(&c, "SELECT COUNT(*) FROM im_message_reads") > 0,
        "нет прочитанного выше курсора"
    );
    if !cfg!(debug_assertions) {
        assert!(total <= LIMIT_S, "{total:.2} с больше {LIMIT_S} с");
    }
}
