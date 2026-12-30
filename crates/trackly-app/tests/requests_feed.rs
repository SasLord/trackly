//! Лента заявок `requests_feed` (Фаза 57-04, LRQ-01, LRQ-06): доступ, роль, предпросмотр
//! последнего, страницы и пределы запроса. Имена и тексты вымышленные.

use std::collections::BTreeSet;

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_app::services::attachment_service::ParentRef;
use trackly_core::auth::Role;
use trackly_core::domain::attachments::ParentKind;
use trackly_infra::error_conversions::map_rusqlite;

mod attachments_support;
mod chat_support;
mod im_support;
mod request_chat_support;
use chat_support::{
    add_participant, audit, ident, seed_request, set_resolution, soft_delete_request, upload,
};
use im_support::http::post;
use request_chat_support::{
    delete, react, request_conv, sent, set_status, unmigrate, world, Person, World,
};

const GROUPS: [&str; 3] = ["active", "closed", "all"];
/// Позже любого настоящего времени теста: событие с ним - последнее.
const LATER: i64 = 4_000_000_000;

async fn exec(ctx: &AppCtx, sql: String) {
    ctx.writer
        .execute(move |conn| conn.execute_batch(&sql).map_err(map_rusqlite))
        .await
        .expect("sql");
}

async fn ok(w: &World, name: &str, ck: &str, body: Value) -> Value {
    let (st, r) = post(&w.ctx, name, ck, body).await;
    assert_eq!(st, StatusCode::OK, "{name}: {r}");
    r
}

/// Успешный ответ ленты; то, что это JSON, проверяет сам `post`.
async fn feed(w: &World, p: &Person, body: Value) -> Value {
    ok(w, "requests_feed", &p.ck, body).await
}

fn ids(r: &Value) -> Vec<i64> {
    r["items"]
        .as_array()
        .expect("items")
        .iter()
        .map(|i| i["request"]["id"].as_i64().expect("id"))
        .collect()
}

fn set(ids: &[i64]) -> BTreeSet<i64> {
    let out: BTreeSet<i64> = ids.iter().copied().collect();
    assert_eq!(out.len(), ids.len(), "повтор: {ids:?}");
    out
}

/// Множество заявок группы одной страницей.
async fn group(w: &World, p: &Person, group: &str) -> BTreeSet<i64> {
    set(&ids(&feed(w, p, json!({ "group": group })).await))
}

/// Строка одной заявки, запрошенной по номеру.
async fn row(w: &World, p: &Person, id: i64) -> Value {
    let r = feed(w, p, json!({ "group": "active", "requestIds": [id] })).await;
    assert_eq!(ids(&r), [id], "{}: {r}", p.name);
    r["items"][0].clone()
}

async fn rejected(w: &World, body: Value, field: &str) {
    let (st, r) = post(&w.ctx, "requests_feed", &w.admin.ck, body).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{field}: {r}");
    assert_eq!(r["code"], "VALIDATION", "{field}: {r}");
    assert!(r.to_string().contains(field), "{field}: {r}");
}

// ---- Доступ ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn employee_sees_own_and_joined_staff_sees_all() {
    let w = world().await;
    let foreign = seed_request(&w.ctx, w.outsider.id, "free_form", "open").await;
    let joined = seed_request(&w.ctx, w.outsider.id, "cartridge_replace", "open").await;
    add_participant(&w.ctx, joined, w.author.id).await;
    let removed = seed_request(&w.ctx, w.author.id, "free_form", "open").await;
    soft_delete_request(&w.ctx, removed).await;

    for (who, want) in [
        (&w.author, vec![w.request, joined]),
        (&w.participant, vec![w.request]),
        (&w.outsider, vec![foreign, joined]),
        (&w.manager, vec![w.request, foreign, joined]),
        (&w.admin, vec![w.request, foreign, joined]),
    ] {
        assert_eq!(group(&w, who, "all").await, set(&want), "{}", who.name);
    }
    for (who, want) in [
        (&w.author, true),
        (&w.participant, true),
        (&w.manager, false),
    ] {
        assert_eq!(row(&w, who, w.request).await["involved"], want);
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn ad_register_is_shown_to_nobody() {
    let w = world().await;
    let mut ad = Vec::new();
    for status in ["open", "completed"] {
        // Автор - обычный сотрудник: доступ у него был бы и без роли.
        ad.push(seed_request(&w.ctx, w.author.id, "ad_register", status).await);
    }
    for who in [&w.admin, &w.system, &w.manager, &w.author] {
        for g in GROUPS {
            let got = group(&w, who, g).await;
            assert!(ad.iter().all(|id| !got.contains(id)), "{}, {g}", who.name);
        }
        let mut asked = ad.clone();
        asked.push(w.request);
        let r = feed(&w, who, json!({ "group": "all", "requestIds": asked })).await;
        assert_eq!(ids(&r), [w.request], "{}: {r}", who.name);
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn foreign_id_is_silently_absent() {
    let w = world().await;
    let foreign = seed_request(&w.ctx, w.outsider.id, "free_form", "open").await;
    let removed = seed_request(&w.ctx, w.author.id, "free_form", "open").await;
    soft_delete_request(&w.ctx, removed).await;
    let body = json!({ "group": "all", "requestIds": [foreign, removed, 999_999, w.request] });
    let r = feed(&w, &w.author, body).await;
    assert_eq!(ids(&r), [w.request], "{r}");
    let only = json!({ "group": "all", "requestIds": [foreign] });
    let r = feed(&w, &w.author, only.clone()).await;
    assert_eq!(
        r,
        json!({ "role": "employee", "migrated": true, "items": [], "nextCursor": null })
    );
    assert_eq!(ids(&feed(&w, &w.manager, only).await), [foreign]);
    w.ctx.shutdown.cancel();
}

/// Сеанс остаётся прежним, меняется только запись в БД.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn role_is_read_from_database() {
    let w = world().await;
    let foreign = seed_request(&w.ctx, w.outsider.id, "free_form", "open").await;
    let own = seed_request(&w.ctx, w.manager.id, "free_form", "open").await;
    let all = json!({ "group": "all" });
    for (who, role) in [
        (&w.admin, "admin"),
        (&w.manager, "manager"),
        (&w.author, "employee"),
    ] {
        assert_eq!(feed(&w, who, all.clone()).await["role"], role);
    }
    let everything = set(&[w.request, foreign, own]);
    for (role, want) in [
        ("employee", set(&[own])),
        ("admin", everything.clone()),
        ("manager", everything),
    ] {
        let id = w.manager.id;
        exec(
            &w.ctx,
            format!("UPDATE users SET role = '{role}' WHERE id = {id}"),
        )
        .await;
        let r = feed(&w, &w.manager, all.clone()).await;
        assert_eq!(r["role"], role, "{r}");
        assert_eq!(set(&ids(&r)), want, "{role}");
        // Маршрут сам освежает личность из БД, поэтому устаревшую роль проверяет вызов
        // сервиса: ни завышенная, ни заниженная на ответ не влияет.
        for stale in [Role::Admin, Role::Employee] {
            let req = serde_json::from_value(all.clone()).unwrap();
            let got = w.ctx.request_chat.feed(&ident(id, stale), req).await;
            assert_eq!(
                serde_json::to_value(got.expect("лента")).unwrap(),
                r,
                "{role}"
            );
        }
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn disabled_user_and_missing_session_are_rejected() {
    let w = world().await;
    let body = json!({ "group": "all" });
    let (st, r) = post(&w.ctx, "requests_feed", "", body.clone()).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED, "{r}");
    feed(&w, &w.manager, body.clone()).await;
    let id = w.manager.id;
    exec(
        &w.ctx,
        format!("UPDATE users SET is_active = 0 WHERE id = {id}"),
    )
    .await;
    let (st, r) = post(&w.ctx, "requests_feed", &w.manager.ck, body).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED, "{r}");
    // И сам сервис, без проверки сеанса: таким путём идёт десктоп.
    let req = serde_json::from_value(json!({ "group": "all" })).unwrap();
    let who = ident(id, Role::Manager);
    w.ctx
        .request_chat
        .feed(&who, req)
        .await
        .expect_err("отключённый");
    w.ctx.shutdown.cancel();
}

// ---- Последнее в заявке (D-06) ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn last_message_is_previewed() {
    let w = world().await;
    sent(&w.ctx, &w.author.ck, w.conv, "lm-0001", "первое").await;
    sent(&w.ctx, &w.manager.ck, w.conv, "lm-0002", "Заберу завтра").await;
    let r = row(&w, &w.author, w.request).await;
    let at = r["last"]["atUtc"].as_i64().expect("время");
    assert!(at > 1_700_000_000, "{r}");
    assert_eq!(
        r["last"],
        json!({
            "kind": "message", "authorUserId": w.manager.id, "authorName": w.manager.name,
            "atUtc": at, "bodyText": "Заберу завтра", "deleted": false, "files": [],
            "event": null
        })
    );
    assert_eq!(r["activityAtUtc"], at);
    assert_eq!(r["request"]["requesterName"], w.author.name);
    w.ctx.shutdown.cancel();
}

/// Сообщение из одного файла: текста нет, есть имя и вид. После удаления нет и файла.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn file_without_text_and_deleted_message() {
    let w = world().await;
    let parent = ParentRef {
        kind: ParentKind::ImDraft,
        id: w.conv,
    };
    let who = ident(w.author.id, Role::Employee);
    let png = attachments_support::png_sized(8, 9);
    let up = upload(&w.ctx, &who, parent, "фото.png", &png)
        .await
        .expect("загрузка");
    let file = up.attachment.expect("принят").id;
    let doc = json!({ "v": 1, "doc": { "type": "doc", "content": [
        { "type": "image", "attrs": { "attachmentId": file } }] } });
    let body = json!({ "conversationId": w.conv, "clientMsgId": "lf-0001",
                       "doc": doc.to_string() });
    let r = ok(&w, "im_send", &w.author.ck, body).await;
    let mid = r["message"]["id"].as_i64().expect("id");

    let last = row(&w, &w.manager, w.request).await["last"].clone();
    assert_eq!(last["kind"], "message", "{last}");
    assert_eq!(last["bodyText"], "", "{last}");
    assert_eq!(
        last["files"],
        json!([{ "name": "фото.png", "mime": "image/png" }])
    );

    let (st, r) = delete(&w.ctx, &w.author.ck, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let secret = sent(&w.ctx, &w.author.ck, w.conv, "lf-0002", "секретный текст").await;
    let (st, r) = delete(&w.ctx, &w.author.ck, w.conv, secret).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    for who in [&w.author, &w.manager, &w.admin] {
        let r = row(&w, who, w.request).await;
        let last = &r["last"];
        assert_eq!(last["kind"], "message", "{last}");
        assert_eq!(last["deleted"], true, "{last}");
        assert_eq!(
            (&last["bodyText"], &last["files"]),
            (&json!(""), &json!([]))
        );
        assert_eq!(last["authorUserId"], w.author.id, "{last}");
        assert!(!r.to_string().contains("секретный"), "{r}");
    }
    w.ctx.shutdown.cancel();
}

/// Событие в ленте - то же самое, что отдаёт чат заявки; комментарий виден только у итога.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn last_event_matches_request_chat() {
    let w = world().await;
    sent(&w.ctx, &w.author.ck, w.conv, "le-0001", "сообщение раньше").await;
    set_resolution(&w.ctx, w.request, "Заменён блок питания").await;
    let place = r#"{"notes":"Корпус 1 / Кабинет 5"}"#;
    let file = r#"{"attachment_id":999999,"name":"акт.pdf"}"#;
    for (n, (action, payload, notes)) in [
        ("custom:repair_move", Some(place), false),
        ("custom:repair_complete", None, true),
        ("custom:attachment_upload", Some(file), false),
    ]
    .into_iter()
    .enumerate()
    {
        let at = LATER + n as i64;
        let id = audit(&w.ctx, w.request, action, Some(w.manager.id), payload, at).await;
        let r = row(&w, &w.author, w.request).await;
        let last = &r["last"];
        assert_eq!(last["kind"], "event", "{action}: {last}");
        assert_eq!(last["event"]["auditId"], id, "{action}: {last}");
        assert_eq!(last["event"]["showNotes"], notes, "{action}: {last}");
        assert_eq!(last["authorUserId"], w.manager.id, "{last}");
        assert_eq!(last["authorName"], w.manager.name, "{last}");
        assert_eq!(
            (&last["atUtc"], &r["activityAtUtc"]),
            (&json!(at), &json!(at))
        );
        assert_eq!(
            (&last["bodyText"], &last["files"]),
            (&json!(""), &json!([]))
        );
        let body = json!({ "requestId": w.request });
        let chat = ok(&w, "request_chat_events", &w.author.ck, body).await;
        let want = chat["events"].as_array().expect("events").last();
        assert_eq!(Some(&last["event"]), want, "{action}");
        if notes {
            assert_eq!(last["event"]["resolutionNotes"], "Заменён блок питания");
        }
    }
    w.ctx.shutdown.cancel();
}

// ---- Личное ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn counters_mute_and_draft_are_personal() {
    let w = world().await;
    let me = &w.participant;
    let mine = sent(&w.ctx, &me.ck, w.conv, "ct-0001", "моё").await;
    sent(&w.ctx, &w.author.ck, w.conv, "ct-0002", "вопрос").await;
    let reply = json!({ "conversationId": w.conv, "clientMsgId": "ct-0003", "text": "ответ",
                        "replyToId": mine });
    ok(&w, "im_send", &w.manager.ck, reply).await;
    let (st, r) = react(&w.ctx, &w.author.ck, w.conv, mine, "👍", true).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let mute = json!({ "requestId": w.request, "muted": true });
    ok(&w, "request_chat_mute", &me.ck, mute).await;
    let draft = json!({ "conversationId": w.conv, "body": "черновик участника" });
    ok(&w, "im_draft_put", &me.ck, draft).await;

    let r = row(&w, me, w.request).await;
    assert_eq!(r["unread"], 2, "{r}");
    assert_eq!(r["mentions"], 1, "{r}");
    assert_eq!(r["reactions"], 1, "{r}");
    assert_eq!(r["muted"], true, "{r}");
    assert_eq!(r["draft"]["body"], "черновик участника", "{r}");
    assert_eq!(r["draft"]["conversationId"], w.conv, "{r}");
    let unread = ok(&w, "request_chat_unread", &me.ck, json!({})).await;
    let items = unread["items"].as_array().expect("items");
    assert_eq!(items.len(), 1, "{unread}");
    assert_eq!(items[0]["requestId"], w.request, "{unread}");
    assert_eq!(items[0]["count"], 2, "{unread}");

    for who in [&w.author, &w.manager, &w.admin] {
        let r = row(&w, who, w.request).await;
        assert_eq!(r["draft"], Value::Null, "{}: {r}", who.name);
        assert_eq!(r["muted"], false, "{}: {r}", who.name);
        assert_eq!(
            (&r["mentions"], &r["reactions"]),
            (&json!(0), &json!(0)),
            "{}: {r}",
            who.name
        );
    }
    w.ctx.shutdown.cancel();
}

// ---- Группы, порядок, страницы ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn groups_follow_statuses() {
    let w = world().await;
    let (mut active, mut closed) = (vec![w.request], Vec::new());
    for s in ["open", "in_progress", "in_repair"] {
        active.push(seed_request(&w.ctx, w.author.id, "repair", s).await);
    }
    for s in ["completed", "rejected", "cancelled"] {
        closed.push(seed_request(&w.ctx, w.author.id, "repair", s).await);
    }
    for who in [&w.author, &w.manager, &w.admin] {
        assert_eq!(group(&w, who, "active").await, set(&active), "{}", who.name);
        assert_eq!(group(&w, who, "closed").await, set(&closed), "{}", who.name);
        let all: Vec<i64> = active.iter().chain(&closed).copied().collect();
        assert_eq!(group(&w, who, "all").await, set(&all), "{}", who.name);
    }
    // По номерам группа не действует: клиент сам решает, входит ли строка в фильтр.
    let r = feed(
        &w,
        &w.author,
        json!({ "group": "active", "requestIds": closed }),
    )
    .await;
    assert_eq!(set(&ids(&r)), set(&closed));
    set_status(&w.ctx, w.request, "completed").await;
    assert!(!group(&w, &w.author, "active").await.contains(&w.request));
    assert!(group(&w, &w.author, "closed").await.contains(&w.request));
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn message_or_event_raises_the_request() {
    let w = world().await;
    let newer = seed_request(&w.ctx, w.author.id, "free_form", "open").await;
    let conv = request_conv(&w.ctx, newer).await;
    // Обе заявки созданы в одну секунду: наверх поднимает только сообщение или событие.
    sent(&w.ctx, &w.author.ck, conv, "rs-0001", "свежее").await;
    let all = json!({ "group": "all" });
    let r = feed(&w, &w.author, all.clone()).await;
    assert_eq!(ids(&r), [newer, w.request], "{r}");
    audit(&w.ctx, w.request, "accept", Some(w.manager.id), None, LATER).await;
    let r = feed(&w, &w.author, all).await;
    assert_eq!(ids(&r), [w.request, newer], "{r}");
    w.ctx.shutdown.cancel();
}

/// 120 заявок, по три на одну секунду: страницы складываются ровно в полный набор.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn cursor_walks_all_120_requests_once() {
    let w = world().await;
    exec(
        &w.ctx,
        format!(
            "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 118) \
             INSERT INTO requests (request_type, status, requested_by_user_id, \
                                   created_at_utc, updated_at_utc) \
             SELECT 'free_form', 'open', {}, 1700000000 + i / 3, 1700000000 FROM n",
            w.author.id
        ),
    )
    .await;
    let want: BTreeSet<i64> = {
        let conn = w.ctx.readers.acquire();
        let mut st = conn.prepare("SELECT id FROM requests").unwrap();
        let rows = st.query_map([], |r| r.get(0)).unwrap();
        rows.collect::<Result<_, _>>().unwrap()
    };
    assert_eq!(want.len(), 120);
    for who in [&w.author, &w.admin] {
        // Без `limit` страница - 50 заявок.
        for limit in [json!(7), json!(50), Value::Null] {
            let size = limit.as_i64().unwrap_or(50) as usize;
            let mut got: Vec<i64> = Vec::new();
            let mut cursor = Value::Null;
            loop {
                let body = json!({ "group": "all", "cursor": cursor, "limit": limit });
                let r = feed(&w, who, body).await;
                let page = ids(&r);
                got.extend(&page);
                assert!(got.len() <= want.len(), "{limit}: лишние строки");
                cursor = r["nextCursor"].clone();
                if cursor.is_null() {
                    break;
                }
                assert_eq!(page.len(), size, "{limit}");
                assert_eq!(cursor["id"], json!(page.last()), "{r}");
            }
            assert_eq!(set(&got), want, "{}, {limit}", who.name);
        }
    }
    w.ctx.shutdown.cancel();
}

// ---- Пределы запроса и состояние до переноса ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn bad_requests_are_validation_errors() {
    let w = world().await;
    for limit in [0, 51, -1] {
        rejected(&w, json!({ "group": "all", "limit": limit }), "limit").await;
    }
    for group in ["", "open", "ALL"] {
        rejected(&w, json!({ "group": group }), "group").await;
    }
    let many: Vec<i64> = (1..=51).collect();
    let body = json!({ "group": "all", "requestIds": many });
    rejected(&w, body, "requestIds").await;

    // Границы допустимы.
    for limit in [1, 50] {
        let r = feed(&w, &w.admin, json!({ "group": "all", "limit": limit })).await;
        assert_eq!(ids(&r), [w.request], "{limit}: {r}");
    }
    let mut fifty: Vec<i64> = (900_001..=900_049).collect();
    fifty.push(w.request);
    let r = feed(&w, &w.admin, json!({ "group": "all", "requestIds": fifty })).await;
    assert_eq!(ids(&r), [w.request], "{r}");
    let r = feed(&w, &w.admin, json!({ "group": "all", "requestIds": [] })).await;
    assert!(ids(&r).is_empty(), "{r}");
    w.ctx.shutdown.cancel();
}

/// Без признака переноса заявки видны, данных чата нет (D-26 фазы 56).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn requests_are_listed_before_migration() {
    let w = world().await;
    sent(&w.ctx, &w.manager.ck, w.conv, "um-0001", "ещё не видно").await;
    let ev = audit(
        &w.ctx,
        w.request,
        "accept",
        Some(w.manager.id),
        None,
        1_700_000_100,
    )
    .await;
    assert_eq!(
        row(&w, &w.author, w.request).await["last"]["kind"],
        "message"
    );
    unmigrate(&w.ctx).await;
    for who in [&w.author, &w.manager] {
        let r = feed(&w, who, json!({ "group": "active" })).await;
        assert_eq!(r["migrated"], false, "{r}");
        assert_eq!(ids(&r), [w.request], "{r}");
        let item = &r["items"][0];
        assert_eq!(item["last"]["event"]["auditId"], ev, "{r}");
        assert_eq!(item["unread"], 0, "{r}");
        assert_eq!(item["activityAtUtc"], 1_700_000_100, "{r}");
    }
    w.ctx.shutdown.cancel();
}
