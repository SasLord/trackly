//! Перенос переписки заявок при запуске (Фаза 56-30, RCH-03, D-26): старая база, сорванный
//! перенос и повтор, пустая база, повторный запуск. Каждая база - временный файл, данные
//! вымышленные.
//!
//! Что перенос никого не извещает, здесь не наблюдается: каналы рождаются внутри
//! `AppCtx::build`. Это видно по коду - `migrate_request_chat` получает только писателя и
//! время. Проверены следы в базе: упоминаний нет, счётчики прежние.

use std::collections::BTreeSet;
use std::path::PathBuf;

use axum::http::StatusCode;
use rusqlite::Connection;
use serde_json::{json, Value};
use tempfile::TempDir;

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::{request_chat, request_chat_backfill};
use trackly_infra::{AppConfig, Paths};

mod im_support;
#[path = "../../trackly-infra/tests/legacy_chat_support/mod.rs"]
mod legacy_chat_support;
use im_support::cookie;
use im_support::http::post;
use legacy_chat_support::*;

const PEOPLE: [(i64, Role); 5] = [
    (ADMIN, Role::Admin),
    (PETROV, Role::Employee),
    (SIDOROV, Role::Employee),
    (MANAGER, Role::Manager),
    (NO_MARKS, Role::Manager),
];

const OLD_TABLES: [&str; 3] = ["chat_messages", "chat_reads", "chat_mutes"];
const NEW_TABLES: [&str; 7] = [
    "im_conversations",
    "im_messages",
    "im_messages_fts_content",
    "im_reader_state",
    "im_read_advances",
    "im_message_reads",
    "im_mention_unread",
];

fn paths(dir: &TempDir) -> Paths {
    Paths::resolve_for_exe_dir(dir.path().to_path_buf()).expect("paths")
}

/// Старая непустая база там, где её ищет программа; `spoil` портит её до запуска.
fn old_base(dir: &TempDir, spoil: &str) {
    let conn = legacy_db(dir);
    conn.execute_batch(spoil).expect("порча");
    // Закрытие последнего соединения сливает журнал в файл.
    conn.close().expect("закрытие");
    let from: PathBuf = dir.path().join("legacy-chat.db");
    std::fs::rename(from, paths(dir).db_path()).expect("база на место");
}

/// Запуск программы (без окна и без сервера) на базе из `dir`.
async fn start(dir: &TempDir) -> AppCtx {
    let (_nb, guard) = tracing_appender::non_blocking(std::io::sink());
    AppCtx::build(paths(dir), AppConfig::default(), guard)
        .await
        .expect("запуск обязан пройти")
}

/// База в обход программы, только чтение.
fn raw(dir: &TempDir) -> Connection {
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY;
    Connection::open_with_flags(paths(dir).db_path(), flags).expect("чтение базы")
}

fn dumps(c: &Connection, tables: &[&str]) -> Vec<Vec<String>> {
    tables.iter().map(|t| dump(c, t)).collect()
}

/// Файлы без черновиков прежнего чата: их вместе с переносом чистит и фоновая уборка.
fn files(c: &Connection) -> Vec<String> {
    strings(
        c,
        "SELECT id || '|' || parent_kind || '|' || parent_id || '|' || \
                COALESCE(message_id, '-') || '|' || COALESCE(deleted_at_utc, '-') \
           FROM attachments WHERE parent_kind <> 'message_draft' ORDER BY id",
    )
}

/// Непрочитанное каждого человека по правилам прежнего чата.
fn legacy_unread(c: &Connection) -> Vec<BTreeSet<(i64, i64)>> {
    PEOPLE
        .iter()
        .map(|(id, role)| {
            request_chat::legacy_unread_summary_on(c, *id, *role != Role::Employee)
                .expect("прежний счётчик")
                .into_iter()
                .collect()
        })
        .collect()
}

async fn ok(ctx: &AppCtx, cmd: &str, ck: &str, body: Value) -> Value {
    let (st, r) = post(ctx, cmd, ck, body).await;
    assert_eq!(st, StatusCode::OK, "{cmd}: {r}");
    r
}

async fn open(ctx: &AppCtx, ck: &str, request: i64) -> Value {
    ok(
        ctx,
        "request_chat_open",
        ck,
        json!({ "requestId": request }),
    )
    .await
}

async fn unread(ctx: &AppCtx, ck: &str) -> BTreeSet<(i64, i64)> {
    let r = ok(ctx, "request_chat_unread", ck, json!({})).await;
    assert_eq!(r["migrated"], true, "{r}");
    let pair = |i: &Value| {
        (
            i["requestId"].as_i64().unwrap(),
            i["count"].as_i64().unwrap(),
        )
    };
    r["items"].as_array().unwrap().iter().map(pair).collect()
}

/// Тексты открытой переписки по порядку ленты (файл в сообщении даёт лишний перевод строки).
async fn texts(ctx: &AppCtx, ck: &str, request: i64) -> Vec<String> {
    let o = open(ctx, ck, request).await;
    assert_eq!(o["state"], "ok", "{o}");
    let conv = o["conversation"]["id"].as_i64().expect("беседа");
    let h = ok(ctx, "im_history", ck, json!({ "conversationId": conv })).await;
    let list = h["messages"].as_array().expect("messages");
    list.iter()
        .map(|m| m["bodyText"].as_str().unwrap().trim().to_string())
        .collect()
}

/// Новая заявка через программу.
async fn create_request(ctx: &AppCtx, ck: &str) -> i64 {
    let dto = json!({ "dto": { "requestType": "free_form", "description": "Скрипит стул" } });
    let r = ok(ctx, "requests_create", ck, dto).await;
    r["id"].as_i64().expect("id заявки")
}

async fn send(ctx: &AppCtx, ck: &str, request: i64, cid: &str, text: &str) {
    let conv = open(ctx, ck, request).await["conversation"]["id"].clone();
    let body = json!({ "conversationId": conv, "clientMsgId": cid, "text": text });
    ok(ctx, "im_send", ck, body).await;
}

/// Счётчики и тексты перенесённой старой базы.
async fn assert_moved(ctx: &AppCtx, dir: &TempDir, before: &[BTreeSet<(i64, i64)>]) {
    for ((id, role), want) in PEOPLE.iter().zip(before) {
        let ck = cookie(ctx, *id, role.clone()).await;
        assert_eq!(&unread(ctx, &ck).await, want, "непрочитанное у {id}");
    }
    let manager = cookie(ctx, MANAGER, Role::Manager).await;
    let merged = ["м3", "м1", "м4", "м2", "м6", "м5", "м8", "м10", "м11"];
    assert_eq!(texts(ctx, &manager, REQ_MERGED).await, merged);
    let author = cookie(ctx, SIDOROV, Role::Employee).await;
    let old = texts(ctx, &author, REQ_TEXTS).await;
    assert!(old.iter().any(|t| t == DIRTY_CLEAN), "{old:?}");
    assert!(texts(ctx, &manager, REQ_EMPTY).await.is_empty());
    let c = raw(dir);
    assert_eq!(count(&c, "SELECT COUNT(*) FROM im_mentions"), 0);
    assert_eq!(count(&c, "SELECT COUNT(*) FROM im_mention_unread"), 0);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn old_base_is_moved_at_startup() {
    let dir = TempDir::new().unwrap();
    old_base(&dir, "");
    let (unread_before, old_before) = {
        let c = raw(&dir);
        assert_eq!(count(&c, "SELECT COUNT(*) FROM chat_messages"), 23);
        assert!(!request_chat::migrated_flag_on(&c).unwrap());
        (legacy_unread(&c), dumps(&c, &OLD_TABLES))
    };
    assert!(
        unread_before.iter().filter(|u| !u.is_empty()).count() >= 3,
        "сравнивать нечего: {unread_before:?}"
    );

    let ctx = start(&dir).await;
    assert_moved(&ctx, &dir, &unread_before).await;
    assert_eq!(
        dumps(&raw(&dir), &OLD_TABLES),
        old_before,
        "chat_* изменились"
    );
    ctx.shutdown.cancel();
}

/// Сорванный перенос: программа работает, чат закрыт, база прежняя; после устранения
/// причины следующий запуск переносит всё, включая заявку, созданную между запусками.
async fn failed_then_repaired(spoil: &str, repair: &'static str, code: &str) {
    let dir = TempDir::new().unwrap();
    old_base(&dir, spoil);
    let (unread_before, old_before, new_before, files_before) = {
        let mut c = Connection::open(paths(&dir).db_path()).unwrap();
        // Причина именно та, а в тексте ошибки, который уйдёт в журнал, переписки нет.
        let e = request_chat_backfill::run_on(&c.transaction().unwrap(), NOW).unwrap_err();
        let e = e.to_string();
        assert!(e.contains(code), "{e}");
        for private in ["тонер", "Первая", "ЪЪ", "файлов", "Сидоров", "Петров"]
        {
            assert!(!e.contains(private), "{e}");
        }
        // Счётчики базы без порчи: с ними сравнивается повторный запуск.
        let unread = {
            let tx = c.transaction().unwrap();
            tx.execute_batch(repair).unwrap();
            legacy_unread(&tx)
        };
        (
            unread,
            dumps(&c, &OLD_TABLES),
            dumps(&c, &NEW_TABLES),
            files(&c),
        )
    };

    let ctx = start(&dir).await;
    let author = cookie(&ctx, SIDOROV, Role::Employee).await;
    let admin = cookie(&ctx, ADMIN, Role::Admin).await;
    let between = create_request(&ctx, &author).await;
    let list = json!({ "filter": { "status": null, "requestType": null,
                                   "assignedToUserId": null, "requestedByUserId": null },
                       "pagination": { "offset": 0, "limit": 50 } });
    let list = ok(&ctx, "requests_list", &admin, list).await.to_string();
    assert!(list.contains("Скрипит стул"), "{list}");
    for request in [REQ_TEXTS, between] {
        let o = open(&ctx, &author, request).await;
        assert_eq!(o["state"], "not_migrated", "{o}");
        assert_eq!(o["conversation"], Value::Null, "{o}");
    }
    // Недоделанных бесед не осталось: по их возможным номерам отвечает 404.
    for conv in DIALOG + 1..=DIALOG + 8 {
        for (cmd, body) in [
            ("im_history", json!({ "conversationId": conv })),
            (
                "im_send",
                json!({ "conversationId": conv, "clientMsgId": "nm-0001", "text": "текст" }),
            ),
            (
                "im_mark_read",
                json!({ "conversationId": conv, "upToSeq": 1 }),
            ),
        ] {
            let (st, r) = post(&ctx, cmd, &admin, body).await;
            assert_eq!(st, StatusCode::NOT_FOUND, "{cmd} {conv}: {r}");
        }
    }
    let r = ok(&ctx, "request_chat_unread", &admin, json!({})).await;
    assert_eq!((&r["migrated"], &r["items"]), (&json!(false), &json!([])));
    let r = ok(
        &ctx,
        "request_chat_search",
        &admin,
        json!({ "query": "тонер" }),
    )
    .await;
    assert_eq!(r["items"], json!([]), "{r}");
    ok(&ctx, "chatmod_mode_set", &admin, json!({ "enabled": true })).await;
    let r = ok(&ctx, "chatmod_requests_list", &admin, json!({})).await;
    assert_eq!(r, json!({ "migrated": false, "rows": [], "total": 0 }));
    ok(
        &ctx,
        "chatmod_mode_set",
        &admin,
        json!({ "enabled": false }),
    )
    .await;
    {
        let c = raw(&dir);
        assert_eq!(dumps(&c, &OLD_TABLES), old_before, "chat_* изменились");
        assert_eq!(dumps(&c, &NEW_TABLES), new_before, "перенос не откатился");
        assert_eq!(files(&c), files_before, "файлы переехали");
    }

    ctx.writer
        .execute(move |c| c.execute_batch(repair).map_err(map_rusqlite))
        .await
        .expect("причина устранена");
    ctx.shutdown.cancel();
    drop(ctx);

    let ctx = start(&dir).await;
    assert_moved(&ctx, &dir, &unread_before_with(&unread_before, &dir)).await;
    assert!(texts(&ctx, &author, between).await.is_empty());
    send(&ctx, &author, between, "ms-0001", "уже можно писать").await;
    assert_eq!(texts(&ctx, &author, between).await, ["уже можно писать"]);
    ctx.shutdown.cancel();
}

/// Прежние счётчики с учётом заявки, созданной между запусками: её события посчитаны по
/// старым правилам, а остальные заявки не изменились.
fn unread_before_with(before: &[BTreeSet<(i64, i64)>], dir: &TempDir) -> Vec<BTreeSet<(i64, i64)>> {
    let now = legacy_unread(&raw(dir));
    for (old, new) in before.iter().zip(&now) {
        assert!(old.is_subset(new), "{old:?} / {new:?}");
        assert!(new.len() <= old.len() + 1, "{old:?} / {new:?}");
    }
    now
}

/// Документ сообщения не проходит проверку: старый текст длиннее, чем принимает новая модель.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn rejected_message_keeps_the_app_working() {
    let spoil = format!(
        "INSERT INTO chat_messages (id, request_id, author_user_id, body, created_at_utc) \
         VALUES (900, {REQ_CLOSED}, {PETROV}, '{}', {NOW} + 500);",
        "Ъ".repeat(20_001)
    );
    failed_then_repaired(
        &spoil,
        "DELETE FROM chat_messages WHERE id = 900;",
        "сообщение 900",
    )
    .await;
}

/// Перенос дописал всё, но сверка видит расхождение: одно заглушение потерялось.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn failed_check_keeps_the_app_working() {
    let spoil = format!(
        "CREATE TRIGGER spoil AFTER INSERT ON im_reader_state WHEN NEW.user_id = {NO_MARKS} \
         BEGIN UPDATE im_reader_state SET muted = 0 \
                WHERE conversation_id = NEW.conversation_id AND user_id = NEW.user_id; END;"
    );
    failed_then_repaired(&spoil, "DROP TRIGGER spoil;", "INV-6").await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn empty_base_is_ready_at_once() {
    let dir = TempDir::new().unwrap();
    let ctx = start(&dir).await;
    assert!(request_chat::migrated_flag_on(&raw(&dir)).unwrap());
    let author = im_support::seed_user(&ctx, "ivanov", "Иванов И.И.", "employee").await;
    let ck = cookie(&ctx, author, Role::Employee).await;
    let request = create_request(&ctx, &ck).await;
    assert!(texts(&ctx, &ck, request).await.is_empty());
    send(&ctx, &ck, request, "eb-0001", "первое").await;
    assert_eq!(texts(&ctx, &ck, request).await, ["первое"]);
    ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn second_start_changes_nothing() {
    let dir = TempDir::new().unwrap();
    old_base(&dir, "");
    let state = || {
        let c = raw(&dir);
        let flag = "SELECT value || '|' || updated_at_utc FROM app_settings \
                    WHERE key = 'request_chat_im_migrated'";
        (
            dumps(&c, &OLD_TABLES),
            dumps(&c, &NEW_TABLES),
            files(&c),
            strings(&c, flag),
        )
    };
    let ctx = start(&dir).await;
    let ck = cookie(&ctx, SIDOROV, Role::Employee).await;
    send(&ctx, &ck, REQ_TEXTS, "ss-0001", "после переноса").await;
    let first = state();
    assert_eq!(first.3.len(), 1);
    ctx.shutdown.cancel();
    drop(ctx);

    let ctx = start(&dir).await;
    assert_eq!(state(), first);
    let last = texts(&ctx, &ck, REQ_TEXTS).await.pop();
    assert_eq!(last.as_deref(), Some("после переноса"));
    ctx.shutdown.cancel();
}
