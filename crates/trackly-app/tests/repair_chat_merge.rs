//! Объединение заявок переносит переписку: на модели `im_*` (Фаза 56-15, D-29) и, пока
//! переписка не перенесена, по-старому, в `chat_messages` (41.5 D-09, D-33).
//! Данные вымышленные: «Иванов И.И.», «Петров П.П.».

mod attachments_support;
mod chat_support;
mod entities_support;
mod im_support;
mod repair_support;
mod request_chat_support;

use axum::http::StatusCode;
use chat_support::{ident, message, upload};
use entities_support::fixture::{
    admin, collect_events, drain, make_test_ctx, seed_device, seed_place,
};
use im_support::http::post;
use repair_support::{manager, seed_user};
use request_chat_support::{edit, migrate_seeded, react, sent, unmigrate, world, Person, World};
use rusqlite::params;
use serde_json::{json, Value};
use trackly_app::context::AppCtx;
use trackly_app::dto::printer::WsEvent;
use trackly_app::dto::repair::{RepairCreateDto, RepairMergeDto, RepairMoveChoiceDto};
use trackly_app::services::attachment_service::ParentRef;
use trackly_core::auth::Role;
use trackly_core::domain::attachments::ParentKind;
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::attachments_sqlite::{AttachmentNew, SqliteAttachmentRepository};

struct Fx {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    ivanov: i64,
    petrov: i64,
    device: i64,
    target: i64,
    source: i64,
    source_version: i64,
}

async fn fixture() -> Fx {
    let (ctx, dir) = make_test_ctx().await;
    unmigrate(&ctx).await;
    let ivanov = seed_user(&ctx, "ivanov", "Иванов И.И.").await;
    let petrov = seed_user(&ctx, "petrov", "Петров П.П.").await;
    let room = seed_place(&ctx, "Кабинет 12").await;
    let device = seed_device(&ctx, 1, "ПК-1", "INV-1", Some(room), None).await;
    let b = ctx
        .repairs
        .create(
            RepairCreateDto {
                device_id: Some(device),
                description: "Не включается".into(),
            },
            &manager(petrov),
        )
        .await
        .expect("create B");
    ctx.repairs
        .accept(
            b.request.id,
            b.request.version,
            RepairMoveChoiceDto::Stay,
            &admin(),
        )
        .await
        .expect("accept B");
    let a = ctx
        .repairs
        .create(
            RepairCreateDto {
                device_id: None,
                description: "Шумит и греется".into(),
            },
            &manager(ivanov),
        )
        .await
        .expect("create A");
    let acc = ctx
        .repairs
        .accept(
            a.request.id,
            a.request.version,
            RepairMoveChoiceDto::Stay,
            &admin(),
        )
        .await
        .expect("accept A");
    Fx {
        ctx,
        _dir: dir,
        ivanov,
        petrov,
        device,
        target: b.request.id,
        source: a.request.id,
        source_version: acc.request.version,
    }
}

async fn add_message(fx: &Fx, request: i64, author: i64, body: &'static str, at: i64) -> i64 {
    message(&fx.ctx, request, Some(author), body, at, None).await
}

async fn merge(fx: &Fx) {
    fx.ctx
        .repairs
        .merge_into_open(
            RepairMergeDto {
                request_id: fx.source,
                version: fx.source_version,
                device_id: fx.device,
            },
            &manager(fx.petrov),
        )
        .await
        .expect("merge");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chat_merge_moves_messages() {
    let fx = fixture().await;
    let own = add_message(&fx, fx.target, fx.petrov, "Сообщение цели", 1_700_000_200).await;
    let m1 = add_message(&fx, fx.source, fx.ivanov, "Первое", 1_700_000_100).await;
    let m2 = add_message(&fx, fx.source, fx.ivanov, "Второе", 1_700_000_300).await;
    merge(&fx).await;

    let (src_left, rows) = {
        let (s, t) = (fx.source, fx.target);
        fx.ctx
            .writer
            .execute(move |conn| {
                let left: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM chat_messages WHERE request_id = ?1",
                        params![s],
                        |r| r.get(0),
                    )
                    .map_err(map_rusqlite)?;
                let mut stmt = conn
                    .prepare(
                        "SELECT id, created_at_utc, moved_from_request_id FROM chat_messages \
                         WHERE request_id = ?1 ORDER BY id",
                    )
                    .map_err(map_rusqlite)?;
                let rows = stmt
                    .query_map(params![t], |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, i64>(1)?,
                            r.get::<_, Option<i64>>(2)?,
                        ))
                    })
                    .map_err(map_rusqlite)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(map_rusqlite)?;
                Ok((left, rows))
            })
            .await
            .expect("rows")
    };
    assert_eq!(src_left, 0);
    assert_eq!(
        rows,
        vec![
            (own, 1_700_000_200, None),
            (m1, 1_700_000_100, Some(fx.source)),
            (m2, 1_700_000_300, Some(fx.source)),
        ]
    );

    // Менеджер видит слитую переписку по времени, когда она перенесена.
    migrate_seeded(&fx.ctx).await;
    let body = json!({ "conversationId": conv_in(&fx.ctx, fx.target) });
    let ck = im_support::cookie(&fx.ctx, fx.petrov, Role::Manager).await;
    let (st, r) = post(&fx.ctx, "im_history", &ck, body).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let times: Vec<i64> = r["messages"]
        .as_array()
        .expect("messages")
        .iter()
        .map(|m| m["createdAtUtc"].as_i64().expect("время"))
        .collect();
    assert_eq!(times, vec![1_700_000_100, 1_700_000_200, 1_700_000_300]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chat_merge_attachment_marks() {
    let fx = fixture().await;
    let m = add_message(&fx, fx.source, fx.ivanov, "Фото", 1_700_000_100).await;
    let (source, ivanov) = (fx.source, fx.ivanov);
    let att = fx
        .ctx
        .writer
        .execute(move |conn| {
            SqliteAttachmentRepository.insert_on(
                conn,
                &AttachmentNew {
                    parent_kind: "request",
                    parent_id: source,
                    original_name: "фото.png",
                    mime: "image/png",
                    size_bytes: 10,
                    content_hash: "abc123",
                    uploaded_by_user_id: Some(ivanov),
                    created_at_utc: 1_700_000_100,
                    message_id: Some(m),
                },
            )
        })
        .await
        .expect("attachment");
    merge(&fx).await;

    let target = fx.target;
    let (orig, copies) = fx
        .ctx
        .writer
        .execute(move |conn| {
            let orig: Option<i64> = conn
                .query_row(
                    "SELECT message_id FROM attachments WHERE id = ?1",
                    params![att],
                    |r| r.get(0),
                )
                .map_err(map_rusqlite)?;
            let mut stmt = conn
                .prepare(
                    "SELECT message_id FROM attachments WHERE parent_kind = 'request' \
                     AND parent_id = ?1",
                )
                .map_err(map_rusqlite)?;
            let copies = stmt
                .query_map(params![target], |r| r.get::<_, Option<i64>>(0))
                .map_err(map_rusqlite)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_rusqlite)?;
            Ok((orig, copies))
        })
        .await
        .expect("query");
    assert_eq!(orig, None);
    assert_eq!(copies, vec![Some(m)]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn chat_merge_without_messages() {
    let fx = fixture().await;
    merge(&fx).await;
}

// ------------------------------------------------- до переноса переписки (D-33)

/// Все строки таблицы текстом: сверка «ничего не изменилось».
fn dump(ctx: &AppCtx, table: &str) -> Vec<String> {
    let c = ctx.readers.acquire();
    let mut st = c.prepare(&format!("SELECT * FROM {table}")).expect("sql");
    let n = st.column_count();
    let rows = st
        .query_map([], |r| {
            (0..n)
                .map(|i| Ok(format!("{:?}", r.get::<_, rusqlite::types::Value>(i)?)))
                .collect::<rusqlite::Result<Vec<_>>>()
        })
        .expect("строки");
    let mut out: Vec<String> = rows.map(|r| r.expect("строка").join("|")).collect();
    out.sort();
    out
}

fn number(ctx: &AppCtx, sql: &str) -> i64 {
    ctx.readers
        .acquire()
        .query_row(sql, [], |r| r.get(0))
        .expect("число")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn merge_before_migration_then_backfill() {
    let fx = fixture().await;
    let own = add_message(&fx, fx.target, fx.petrov, "Сообщение цели", 1_700_000_200).await;
    let m1 = add_message(&fx, fx.source, fx.ivanov, "Первое", 1_700_000_100).await;
    let m2 = add_message(&fx, fx.source, fx.ivanov, "Второе", 1_700_000_300).await;
    let source = fx.source;
    fx.ctx
        .writer
        .execute(move |conn| {
            conn.execute(
                "INSERT INTO attachments (parent_kind, parent_id, original_name, mime, size_bytes, \
                 content_hash, created_at_utc, message_id) \
                 VALUES ('request', ?1, 'фото.png', 'image/png', 1, 'aa', 1700000100, ?2)",
                params![source, m1],
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("файл");

    let before = dump(&fx.ctx, "im_messages");
    merge(&fx).await;
    assert_eq!(dump(&fx.ctx, "im_messages"), before, "без флага");
    assert_eq!(number(&fx.ctx, "SELECT COUNT(*) FROM im_conversations"), 0);

    // Перенос сам сверяет «до и после»: расхождение вернуло бы ошибку.
    migrate_seeded(&fx.ctx).await;
    let c = fx.ctx.readers.acquire();
    let rows: Vec<(i64, i64, Option<i64>, i64)> = c
        .prepare(
            "SELECT m.legacy_chat_id, c.request_id, m.moved_from_request_id, \
                    (SELECT COUNT(*) FROM attachments a \
                      WHERE a.parent_kind = 'im_message' AND a.parent_id = m.id) \
               FROM im_messages m JOIN im_conversations c ON c.id = m.conversation_id \
              ORDER BY m.seq",
        )
        .expect("sql")
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
        .expect("строки")
        .collect::<Result<_, _>>()
        .expect("строка");
    assert_eq!(
        rows,
        [
            (m1, fx.target, Some(fx.source), 1),
            (own, fx.target, None, 0),
            (m2, fx.target, Some(fx.source), 0),
        ]
    );
    drop(c);
    fx.ctx.shutdown.cancel();
}

// ------------------------------------------------- после переноса (D-29)

/// Две заявки в работе: цель с устройством (автор - автор мира) и источник без него
/// (автор - участник мира).
struct Pair {
    w: World,
    device: i64,
    target: i64,
    target_conv: i64,
    source: Side,
}

struct Side {
    request: i64,
    version: i64,
    conv: i64,
}

fn conv_in(ctx: &AppCtx, request: i64) -> i64 {
    let sql = format!("SELECT id FROM im_conversations WHERE request_id = {request}");
    number(ctx, &sql)
}

fn conv_of(w: &World, request: i64) -> i64 {
    conv_in(&w.ctx, request)
}

async fn repair_in_work(w: &World, author: &Person, device_id: Option<i64>) -> Side {
    let dto = RepairCreateDto {
        device_id,
        description: "Не включается".into(),
    };
    let r = w.ctx.repairs.create(dto, &manager(author.id)).await;
    let r = r.expect("создание").request;
    let done = w
        .ctx
        .repairs
        .accept(r.id, r.version, RepairMoveChoiceDto::Stay, &admin())
        .await
        .expect("принятие");
    Side {
        request: r.id,
        version: done.request.version,
        conv: conv_of(w, r.id),
    }
}

async fn pair() -> Pair {
    let w = world().await;
    let room = seed_place(&w.ctx, "Кабинет 12").await;
    let device = seed_device(&w.ctx, 1, "ПК-1", "INV-1", Some(room), None).await;
    let target = repair_in_work(&w, &w.author, Some(device)).await;
    let source = repair_in_work(&w, &w.participant, None).await;
    Pair {
        w,
        device,
        target: target.request,
        target_conv: target.conv,
        source,
    }
}

async fn ok(w: &World, cmd: &str, p: &Person, body: Value) -> Value {
    let (st, r) = post(&w.ctx, cmd, &p.ck, body).await;
    assert_eq!(st, StatusCode::OK, "{cmd}: {r}");
    r
}

async fn merge_http(p: &Pair, source: &Side) {
    let body = json!({ "dto": { "requestId": source.request, "version": source.version,
                                "deviceId": p.device } });
    let r = ok(&p.w, "repairs_merge_into_open", &p.w.manager, body).await;
    assert_eq!(r["targetRequestId"], p.target, "{r}");
}

async fn history(w: &World, p: &Person, conv: i64) -> Vec<Value> {
    let r = ok(w, "im_history", p, json!({ "conversationId": conv })).await;
    r["messages"].as_array().expect("messages").clone()
}

/// Разводит время сообщений: тест быстрее секунды.
async fn set_time(w: &World, id: i64, at: i64) {
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE im_messages SET created_at_utc = ?2 WHERE id = ?1",
                params![id, at],
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("время");
}

async fn files(w: &World, request: i64) -> Vec<i64> {
    let body = json!({ "parentKind": "request", "parentId": request });
    let r = ok(w, "attachments_list", &w.manager, body).await;
    let items = r["items"].as_array().expect("items");
    let mut ids: Vec<i64> = items.iter().map(|a| a["id"].as_i64().unwrap()).collect();
    ids.sort_unstable();
    ids
}

async fn attach(w: &World, who: &Person, kind: ParentKind, id: i64, side: u32) -> i64 {
    let png = attachments_support::png_sized(side, 9);
    let who = ident(who.id, Role::Employee);
    let up = upload(&w.ctx, &who, ParentRef { kind, id }, "фото.png", &png).await;
    up.expect("загрузка").attachment.expect("принят").id
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn merge_after_migration_over_http() {
    let p = pair().await;
    let w = &p.w;
    let (ctx, src) = (&w.ctx, &p.source);
    let t1 = sent(ctx, &w.author.ck, p.target_conv, "m-t1", "Сообщение цели").await;
    let s1 = sent(ctx, &w.participant.ck, src.conv, "m-s1", "Первое").await;
    let reply = json!({ "conversationId": src.conv, "clientMsgId": "m-s2-0001",
                        "text": "Ответ", "replyToId": s1 });
    let s2 = ok(w, "im_send", &w.manager, reply).await["message"]["id"]
        .as_i64()
        .expect("id");
    let (st, r) = react(ctx, &w.manager.ck, src.conv, s1, "👍", true).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (st, r) = edit(ctx, &w.participant.ck, src.conv, s1, "Первое, исправлено").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    for (id, at) in [
        (s1, 1_700_000_100),
        (t1, 1_700_000_200),
        (s2, 1_700_000_300),
    ] {
        set_time(w, id, at).await;
    }
    let old_chat = dump(ctx, "chat_messages");
    let mut rx = ctx.ws_broadcast.subscribe();
    drain(&mut rx);

    merge_http(&p, src).await;

    assert_eq!(dump(ctx, "chat_messages"), old_chat, "старая таблица");
    let feed = history(w, &w.author, p.target_conv).await;
    let seen: Vec<(i64, i64, Value)> = feed
        .iter()
        .filter(|m| m["kind"] == "text")
        .map(|m| {
            (
                m["id"].as_i64().unwrap(),
                m["createdAtUtc"].as_i64().unwrap(),
                m["movedFromRequestId"].clone(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        [
            (s1, 1_700_000_100, json!(src.request)),
            (t1, 1_700_000_200, Value::Null),
            (s2, 1_700_000_300, json!(src.request)),
        ]
    );
    let by_id = |id: i64| feed.iter().find(|m| m["id"] == id).expect("сообщение");
    assert_eq!(by_id(s1)["bodyText"], "Первое, исправлено");
    assert_eq!(by_id(s1)["reactions"].as_array().map(Vec::len), Some(1));
    assert_eq!(by_id(s2)["replyTo"]["id"], s1, "{}", by_id(s2));
    assert_eq!(history(w, &w.manager, src.conv).await, Vec::<Value>::new());

    let opened = ok(
        w,
        "request_chat_open",
        &w.participant,
        json!({ "requestId": src.request }),
    )
    .await;
    assert_eq!(opened["mergedIntoRequestId"], p.target, "{opened}");

    // Автор перенесённого правит его уже в новой беседе.
    let (st, r) = edit(ctx, &w.participant.ck, p.target_conv, s1, "Ещё раз").await;
    assert_eq!(st, StatusCode::OK, "{r}");

    // Сигнал ленты - по обеим беседам, и его видит автор источника.
    let changed: Vec<(i64, i64, i64)> = collect_events(&mut rx)
        .into_iter()
        .filter(|e| e.is_visible_to(&ident(w.participant.id, Role::Employee)))
        .filter_map(|e| match e {
            WsEvent::RequestChatChanged {
                request_id,
                conversation_id,
                rev,
                ..
            } => Some((request_id, conversation_id, rev)),
            _ => None,
        })
        .collect();
    let rev_of = |conv: i64| {
        number(
            ctx,
            &format!("SELECT last_seq FROM im_conversations WHERE id = {conv}"),
        )
    };
    // Последнее - сама правка выше.
    assert_eq!(
        changed,
        [
            (src.request, src.conv, rev_of(src.conv)),
            (p.target, p.target_conv, rev_of(p.target_conv) - 1),
            (p.target, p.target_conv, rev_of(p.target_conv)),
        ]
    );
    ctx.shutdown.cancel();
}

/// Файл сообщения переезжает, обычный файл заявки копируется; ничего не задваивается.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn merge_after_migration_does_not_double_files() {
    let p = pair().await;
    let (w, src) = (&p.w, &p.source);
    let author = &w.participant;
    let in_message = attach(w, author, ParentKind::ImDraft, src.conv, 8).await;
    let doc = json!({ "v": 1, "doc": { "type": "doc", "content": [
        { "type": "image", "attrs": { "attachmentId": in_message } } ] } });
    let body = json!({ "conversationId": src.conv, "clientMsgId": "m-file-01",
                       "doc": doc.to_string() });
    let mid = ok(w, "im_send", author, body).await["message"]["id"].clone();
    let plain = attach(w, author, ParentKind::Request, src.request, 9).await;
    let own = attach(w, &w.author, ParentKind::Request, p.target, 10).await;
    assert_eq!(files(w, src.request).await, [in_message, plain]);
    let mut rx = w.ctx.ws_broadcast.subscribe();
    drain(&mut rx);

    merge_http(&p, src).await;

    let after = files(w, p.target).await;
    assert_eq!(after.len(), 3, "{after:?}");
    assert!(after.contains(&in_message) && after.contains(&own));
    assert!(!after.contains(&plain), "обычный файл - копией");
    assert_eq!(files(w, src.request).await, [plain]);
    let feed = history(w, &w.author, p.target_conv).await;
    let moved = feed.iter().find(|m| m["id"] == mid).expect("сообщение");
    assert_eq!(moved["attachments"][0]["id"], in_message, "{moved}");
    let mut lists: Vec<i64> = collect_events(&mut rx)
        .into_iter()
        .filter_map(|e| match e {
            WsEvent::AttachmentsChanged { parent_id, .. } => Some(parent_id),
            _ => None,
        })
        .collect();
    lists.sort_unstable();
    let mut want = [src.request, p.target];
    want.sort_unstable();
    assert_eq!(lists, want, "оба списка файлов");
    w.ctx.shutdown.cancel();
}

/// Прочитанное до объединения не всплывает, непрочитанное не гаснет.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn merge_after_migration_keeps_unread() {
    let p = pair().await;
    let (w, src) = (&p.w, &p.source);
    let t1 = sent(&w.ctx, &w.author.ck, p.target_conv, "u-t1", "Не прочитано").await;
    let s1 = sent(&w.ctx, &w.participant.ck, src.conv, "u-s1", "Прочитано").await;
    set_time(w, t1, 1_700_000_100).await;
    set_time(w, s1, 1_700_000_200).await;
    let body = json!({ "conversationId": src.conv, "upToSeq": 1 });
    ok(w, "im_mark_read", &w.manager, body).await;

    merge_http(&p, src).await;

    let unread = |user: i64| {
        let c = w.ctx.readers.acquire();
        trackly_infra::repos::request_chat::request_unread_count_on(&c, p.target_conv, user)
            .expect("счётчик")
    };
    assert_eq!(unread(w.manager.id), 1);
    assert_eq!(unread(w.manager2.id), 2);
    assert_eq!(unread(w.author.id), 1);
    w.ctx.shutdown.cancel();
}

// -------------------------------------------- события до появления участника

/// Курсор событий, как он записан; `None` - его не ставили.
fn events_cursor(w: &World, conv: i64, user: i64) -> Option<i64> {
    w.ctx
        .readers
        .acquire()
        .query_row(
            "SELECT MAX(last_audit_id) FROM im_reader_state \
              WHERE conversation_id = ?1 AND user_id = ?2",
            [conv, user],
            |r| r.get(0),
        )
        .expect("курсор")
}

fn last_event(w: &World, request: i64) -> i64 {
    trackly_infra::repos::request_chat::max_audit_id_on(&w.ctx.readers.acquire(), request)
        .expect("последнее событие")
}

/// Непрочитанное заявки в счётчике пользователя.
async fn unread_in(w: &World, p: &Person, request: i64) -> i64 {
    let r = ok(w, "request_chat_unread", p, json!({})).await;
    let items = r["items"].as_array().expect("items");
    let row = items.iter().find(|i| i["requestId"] == request);
    row.map_or(0, |i| i["count"].as_i64().expect("count"))
}

/// Прочитанное и действия новых событий, как их видит уведомитель Link.
async fn new_events(w: &World, p: &Person, request: i64) -> (i64, Vec<String>) {
    let body = json!({ "requestId": request });
    let r = ok(w, "request_chat_events", p, body).await;
    let read = r["readAuditId"].as_i64().expect("readAuditId");
    let events = r["events"].as_array().expect("events");
    let new = events.iter().filter(|e| e["auditId"].as_i64() > Some(read));
    let new = new.map(|e| e["action"].as_str().unwrap().to_string());
    (read, new.collect())
}

async fn join(w: &World, who: &trackly_core::auth::Identity, device: i64) -> i64 {
    let dto = RepairCreateDto {
        device_id: Some(device),
        description: "Тоже не включается".into(),
    };
    let r = w.ctx.repairs.create(dto, who).await.expect("присоединение");
    assert!(r.joined);
    r.request.id
}

/// WR-B1: присоединившийся не получает событий, бывших до него, а новые получает.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn joining_starts_events_from_that_moment() {
    let p = pair().await;
    let w = &p.w;
    repair_support::seed_user_group(&w.ctx, w.outsider.id, "Комплект", &[p.device]).await;
    let before = last_event(w, p.target);
    assert!(before > 0, "у цели нет событий");

    let who = ident(w.outsider.id, Role::Employee);
    assert_eq!(join(w, &who, p.device).await, p.target);
    assert_eq!(new_events(w, &w.outsider, p.target).await.0, before);
    assert_eq!(unread_in(w, &w.outsider, p.target).await, 0);

    chat_support::audit(&w.ctx, p.target, "custom:send", Some(w.manager.id), None, 1).await;
    assert_eq!(unread_in(w, &w.outsider, p.target).await, 1);
    // Второе присоединение: он уже участник, непрочитанное остаётся.
    join(w, &who, p.device).await;
    assert_eq!(events_cursor(w, p.target_conv, w.outsider.id), Some(before));
    assert_eq!(unread_in(w, &w.outsider, p.target).await, 1);

    // Специалист видел заявку и раньше: добавлен впервые, но его непрочитанное на месте.
    let was = unread_in(w, &w.manager, p.target).await;
    assert!(was > 0);
    join(w, &ident(w.manager.id, Role::Manager), p.device).await;
    assert_eq!(events_cursor(w, p.target_conv, w.manager.id), None);
    assert_eq!(unread_in(w, &w.manager, p.target).await, was);
    // Автор присоединился к своей же заявке.
    repair_support::seed_user_group(&w.ctx, w.author.id, "Комплект автора", &[]).await;
    let own = unread_in(w, &w.author, p.target).await;
    join(w, &manager(w.author.id), p.device).await;
    assert_eq!(events_cursor(w, p.target_conv, w.author.id), None);
    assert!(unread_in(w, &w.author, p.target).await >= own);
    w.ctx.shutdown.cancel();
}

/// WR-B1: автору поглощённой заявки прежние события цели прочитаны, само объединение - новое,
/// его «без уведомлений» переходит, как и раньше.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn merging_starts_events_of_the_source_author_from_that_moment() {
    let p = pair().await;
    let w = &p.w;
    let mute = json!({ "requestId": p.source.request, "muted": true });
    ok(w, "request_chat_mute", &w.participant, mute).await;
    let before = last_event(w, p.target);
    let untouched = [&w.author, &w.manager, &w.manager2];

    merge_http(&p, &p.source).await;

    let (read, new) = new_events(w, &w.participant, p.target).await;
    assert_eq!((read, new), (before, vec!["repair_merge".to_string()]));
    assert_eq!(unread_in(w, &w.participant, p.target).await, 1);
    for who in untouched {
        assert_eq!(
            events_cursor(w, p.target_conv, who.id),
            None,
            "{}",
            who.name
        );
    }
    let r = ok(w, "request_chat_unread", &w.participant, json!({})).await;
    let muted = r["mutedRequestIds"].as_array().expect("muted");
    assert!(muted.contains(&json!(p.target)), "{r}");

    // Вторая заявка того же человека: он уже участник, непрочитанное объединение не гаснет.
    let again = repair_in_work(w, &w.participant, None).await;
    merge_http(&p, &again).await;
    assert_eq!(
        events_cursor(w, p.target_conv, w.participant.id),
        Some(before)
    );
    assert_eq!(unread_in(w, &w.participant, p.target).await, 2);
    // Источник Администратора и самого автора цели.
    for who in [&w.admin, &w.author] {
        let own = repair_in_work(w, who, None).await;
        merge_http(&p, &own).await;
        assert_eq!(
            events_cursor(w, p.target_conv, who.id),
            None,
            "{}",
            who.name
        );
    }
    w.ctx.shutdown.cancel();
}

/// Два объединения подряд в одну заявку: у каждого сообщения свой источник.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn two_merges_in_a_row_keep_both_origins() {
    let p = pair().await;
    let w = &p.w;
    let second = repair_in_work(w, &w.manager2, None).await;
    let t = sent(&w.ctx, &w.author.ck, p.target_conv, "c-t", "Цель").await;
    let a = sent(&w.ctx, &w.participant.ck, p.source.conv, "c-a", "Первый").await;
    let b = sent(&w.ctx, &w.manager2.ck, second.conv, "c-b", "Второй").await;
    for (id, at) in [(b, 1_700_000_100), (a, 1_700_000_200), (t, 1_700_000_300)] {
        set_time(w, id, at).await;
    }
    merge_http(&p, &p.source).await;
    merge_http(&p, &second).await;
    let feed: Vec<(Value, Value)> = history(w, &w.author, p.target_conv)
        .await
        .iter()
        .map(|m| (m["id"].clone(), m["movedFromRequestId"].clone()))
        .collect();
    assert_eq!(
        feed,
        [
            (json!(b), json!(second.request)),
            (json!(a), json!(p.source.request)),
            (json!(t), Value::Null),
        ]
    );
    w.ctx.shutdown.cancel();
}

/// BE-IN-01: ответ на отправку потерян, до повтора заявку объединили (и ещё раз). Повтор находит
/// сообщение там, куда оно перешло; новой отправке и чужому номеру - прежний отказ.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn resend_after_merge_finds_the_moved_message() {
    let p = pair().await;
    let (w, src) = (&p.w, &p.source);
    chat_support::add_participant(&w.ctx, src.request, w.outsider.id).await;
    let mid = sent(&w.ctx, &w.participant.ck, src.conv, "rs-0001", "Дошло").await;
    sent(
        &w.ctx,
        &w.outsider.ck,
        src.conv,
        "rs-0002",
        "Без доступа к цели",
    )
    .await;
    let again = |p: &Person, cid: &'static str| {
        let ck = p.ck.clone();
        async move { request_chat_support::send(&w.ctx, &ck, src.conv, cid, "Дошло").await }
    };

    merge_http(&p, src).await;
    let total = || number(&w.ctx, "SELECT COUNT(*) FROM im_messages");
    let before = total();

    let (st, r) = again(&w.participant, "rs-0001").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(
        (&r["replay"], &r["message"]["id"]),
        (&json!(true), &json!(mid))
    );
    assert_eq!(r["message"]["conversationId"], p.target_conv);

    let refusal = again(&w.participant, "rs-new1").await;
    assert_eq!(refusal.0, StatusCode::FORBIDDEN);
    // Чужой номер и своё сообщение, к которому доступа больше нет, ответом не выдаются.
    assert_eq!(again(&w.manager, "rs-0001").await, refusal);
    assert_eq!(again(&w.outsider, "rs-0002").await, refusal);

    // Цель тоже поглощена: сообщение ищется по всей цепочке.
    let room = seed_place(&w.ctx, "Кабинет 14").await;
    let device = seed_device(&w.ctx, 1, "ПК-2", "INV-2", Some(room), None).await;
    let last = repair_in_work(w, &w.author, Some(device)).await;
    chat_support::add_participant(&w.ctx, last.request, w.participant.id).await;
    let target = p.target;
    w.ctx
        .writer
        .execute(move |conn| {
            let sql = "UPDATE requests SET printer_device_id = NULL WHERE id = ?1";
            conn.execute(sql, [target]).map_err(map_rusqlite)
        })
        .await
        .expect("устройство снято");
    let sql = format!("SELECT version FROM requests WHERE id = {target}");
    let dto = RepairMergeDto {
        request_id: target,
        version: number(&w.ctx, &sql),
        device_id: device,
    };
    let merged = w.ctx.repairs.merge_into_open(dto, &admin()).await;
    merged.expect("второе объединение");
    let (st, r) = again(&w.participant, "rs-0001").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(r["message"]["id"], mid);
    assert_eq!(r["message"]["conversationId"], last.conv);
    assert_eq!(total(), before, "повтор ничего не добавил");
    w.ctx.shutdown.cancel();
}

/// BE-IN-02: в «Истории» вложений цели есть запись о каждом перенесённом файле сообщения, как и
/// об обычном: кто и когда объединил. В ленту и в непрочитанное она не попадает.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn moved_message_files_are_in_target_history_once() {
    let p = pair().await;
    let (w, src) = (&p.w, &p.source);
    let author = &w.participant;
    let mut in_messages = Vec::new();
    for n in 0..3 {
        let id = attach(w, author, ParentKind::ImDraft, src.conv, 8 + n).await;
        let doc = json!({ "v": 1, "doc": { "type": "doc", "content": [
            { "type": "image", "attrs": { "attachmentId": id } } ] } });
        let body = json!({ "conversationId": src.conv, "clientMsgId": format!("h-file-{n}"),
                           "doc": doc.to_string() });
        let sent = ok(w, "im_send", author, body).await;
        in_messages.push((id, sent["message"]["id"].as_i64().unwrap()));
    }
    // Файл, убранный правкой, и файл, удалённый из «Вложений», живыми не считаются.
    let (st, r) = edit(&w.ctx, &author.ck, src.conv, in_messages[1].1, "без файла").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    ok(
        w,
        "attachments_delete",
        &w.manager,
        json!({ "id": in_messages[2].0 }),
    )
    .await;
    let plain = attach(w, author, ParentKind::Request, src.request, 20).await;
    let log = |request: i64| {
        let body = json!({ "parentKind": "request", "parentId": request });
        async move {
            let r = ok(w, "attachments_history", &w.manager, body).await;
            let rows = r.as_array().expect("события").iter();
            rows.map(|e| {
                let text = |k: &str| e[k].as_str().unwrap_or_default().to_string();
                (
                    text("action"),
                    e["attachmentId"].as_i64().unwrap(),
                    text("userName"),
                )
            })
            .collect::<Vec<_>>()
        }
    };
    let events = |request: i64| async move {
        let body = json!({ "requestId": request });
        ok(w, "request_chat_events", &w.manager2, body).await["events"]
            .as_array()
            .expect("события")
            .iter()
            .filter(|e| e["action"].as_str().unwrap().contains("attachment"))
            .count()
    };
    let source_log = log(src.request).await;
    assert_eq!(log(p.target).await, vec![]);

    merge_http(&p, src).await;

    let copy = *files(w, p.target).await.last().unwrap();
    assert_ne!(copy, plain);
    let added = |id: i64| ("added".to_string(), id, w.manager.name.to_string());
    let mut target_log = log(p.target).await;
    target_log.sort_by_key(|e| e.1);
    assert_eq!(target_log, [added(in_messages[0].0), added(copy)]);
    assert_eq!(
        log(src.request).await,
        source_log,
        "у источника всё прежнее"
    );
    // Файл сообщения виден в самом сообщении: событием в ленте стал только обычный.
    assert_eq!(events(p.target).await, 1);
    w.ctx.shutdown.cancel();
}
