//! HTTP-транспорт IM (Phase 43-08, DLV-03, D-02, D-11): сессия, членство,
//! идемпотентный повтор, границы sync, JSON 404 на неизвестный im_-маршрут.
//! Router-level (`oneshot`); имена вымышленные.

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use serde_json::{json, Value};
use tower::ServiceExt;

use trackly_app::context::AppCtx;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;
use trackly_core::auth::Role;

mod im_support;
use im_support::{build_ctx, cookie, cookie_without_user, seed_user, seed_user_with};

fn app(ctx: &AppCtx) -> axum::Router {
    build_router(
        ctx,
        RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()),
    )
}

async fn post(ctx: &AppCtx, name: &str, cookie: Option<&str>, body: Value) -> (StatusCode, Value) {
    let mut b = Request::builder()
        .method("POST")
        .uri(format!("/api/v1/{name}"))
        .header("content-type", "application/json");
    if let Some(c) = cookie {
        b = b.header("cookie", c);
    }
    let res = app(ctx)
        .oneshot(b.body(Body::from(body.to_string())).unwrap())
        .await
        .unwrap();
    let status = res.status();
    let ct = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let bytes = axum::body::to_bytes(res.into_body(), 4 * 1024 * 1024)
        .await
        .unwrap();
    if status != StatusCode::UNAUTHORIZED {
        assert!(
            ct.contains("application/json"),
            "{name}: ожидался JSON, получен {ct:?} (spa_fallback?)"
        );
    }
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

struct Env {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    conv: i64,
    other_conv: i64,
    member: String,
    stranger: String,
    left: String,
    employee: String,
    b_id: i64,
}

async fn env() -> Env {
    let (ctx, dir) = build_ctx().await;
    let a = seed_user(&ctx, "ih_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "ih_b", "Петров П.П.", "employee").await;
    let c = seed_user(&ctx, "ih_c", "Сидорова А.А.", "employee").await;
    let d = seed_user(&ctx, "ih_d", "Кузнецов К.К.", "admin").await;
    let conv = im_support::create_conversation(&ctx, a, "room", Some("Общая"), &[b, c])
        .await
        .unwrap();
    let other_conv = im_support::create_conversation(&ctx, d, "room", Some("Закрытая"), &[])
        .await
        .unwrap();
    im_support::remove_member(&ctx, conv, c).await.unwrap();
    Env {
        member: cookie(&ctx, a, Role::Employee).await,
        employee: cookie(&ctx, b, Role::Employee).await,
        left: cookie(&ctx, c, Role::Employee).await,
        stranger: cookie(&ctx, d, Role::Admin).await,
        ctx,
        _dir: dir,
        conv,
        other_conv,
        b_id: b,
    }
}

fn send_body(conv: i64, id: &str, text: &str) -> Value {
    json!({ "conversationId": conv, "clientMsgId": id, "text": text })
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_send_session_membership_and_replay() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let e = env().await;
        let (st, _) = post(&e.ctx, "im_send", None, send_body(e.conv, "m1", "привет")).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);

        // Админ без членства — 404, а не 200 с пустым телом.
        let (st, body) = post(
            &e.ctx,
            "im_send",
            Some(&e.stranger),
            send_body(e.conv, "m1", "привет"),
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{body}");
        assert!(body["code"].is_string(), "{body}");

        let (st, body) = post(
            &e.ctx,
            "im_send",
            Some(&e.left),
            send_body(e.conv, "m1", "привет"),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{body}");

        let (st, first) = post(
            &e.ctx,
            "im_send",
            Some(&e.member),
            send_body(e.conv, "m1", "привет"),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{first}");
        assert_eq!(first["replay"], json!(false));
        assert!(first["message"]["id"].is_i64(), "{first}");

        let (st, again) = post(
            &e.ctx,
            "im_send",
            Some(&e.member),
            send_body(e.conv, "m1", "другой текст"),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{again}");
        assert_eq!(again["replay"], json!(true));
        assert_eq!(again["message"]["id"], first["message"]["id"]);
        assert_eq!(im_support::count_messages(&e.ctx, e.conv).await, 1);

        // Сотрудник (роль employee), участник беседы — допущен: доступ по членству.
        let (st, body) = post(
            &e.ctx,
            "im_send",
            Some(&e.employee),
            send_body(e.conv, "m2", "ответ"),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{body}");
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_sync_membership_limit_and_unknown_route() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let e = env().await;
        let (st, _) = post(&e.ctx, "im_sync", None, json!({})).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);

        for i in 0..205 {
            let (st, b) = post(
                &e.ctx,
                "im_send",
                Some(&e.member),
                send_body(e.conv, &format!("s{i}"), "текст"),
            )
            .await;
            assert_eq!(st, StatusCode::OK, "{b}");
        }

        // Employee-участник получает свою беседу; limit ограничен сервером.
        let (st, body) = post(
            &e.ctx,
            "im_sync",
            Some(&e.employee),
            json!({ "limit": 1_000_000 }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{body}");
        let convs = body["conversations"].as_array().expect("conversations");
        assert_eq!(convs.len(), 1, "{body}");
        assert_eq!(convs[0]["conversation"]["id"], json!(e.conv));
        let n = convs[0]["messages"].as_array().unwrap().len() as i64;
        assert!(n <= trackly_core::domain::im::SYNC_PAGE_MAX, "n={n}");
        assert!(n > 0);

        // Курсор на чужую беседу её не раскрывает.
        let (st, body) = post(
            &e.ctx,
            "im_sync",
            Some(&e.employee),
            json!({ "cursors": [{ "conversationId": e.other_conv, "rev": 0 }] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{body}");
        for c in body["conversations"].as_array().unwrap() {
            assert_ne!(c["conversation"]["id"], json!(e.other_conv), "{body}");
        }

        // Неизвестный im_-маршрут — JSON 404, не index.html.
        let (st, _) = post(&e.ctx, "im_unknown", Some(&e.member), json!({})).await;
        assert_eq!(st, StatusCode::NOT_FOUND);
    })
    .await
    .expect("exceeded 60s");
}

// ---------------------------------------------------------------------------
// Phase 47-06: люди, диалоги, комнаты, состав, роль Автора, закрепление, список.
// ---------------------------------------------------------------------------

const NEW_ROUTES: [&str; 34] = [
    "im_people_search",
    "im_open_dialog",
    "im_room_create",
    "im_members_add",
    "im_member_remove",
    "im_leave",
    "im_transfer_author",
    "im_members_list",
    "im_pin",
    "im_mark_read",
    "im_history",
    "im_list",
    "im_draft_put",
    "im_draft_list",
    "im_hide",
    "im_mute",
    "link_prefs_get",
    "link_prefs_set",
    "im_emoji_recent_list",
    "im_emoji_use",
    "im_presence_snapshot",
    "im_typing",
    "im_edit",
    "im_delete",
    "im_react",
    "im_reactions_unread",
    "im_reactions_seen",
    "im_mentions_seen",
    "im_mention_notices",
    "im_mention_notice_hide",
    "im_message_pin",
    "im_forward",
    "im_message_info",
    "im_search",
];

fn route_body(name: &str) -> Value {
    match name {
        "im_people_search" => json!({ "query": "" }),
        "im_open_dialog" => json!({ "peerUserId": 1 }),
        "im_room_create" => json!({ "title": "Т", "memberUserIds": [] }),
        "im_members_add" => json!({ "conversationId": 1, "userIds": [] }),
        "im_member_remove" => json!({ "conversationId": 1, "userId": 1 }),
        "im_leave" | "im_members_list" => json!({ "conversationId": 1 }),
        "im_transfer_author" => json!({ "conversationId": 1, "userId": 1 }),
        "im_pin" => json!({ "conversationId": 1, "pinned": true }),
        "im_mark_read" => json!({ "conversationId": 1, "upToSeq": 1 }),
        "im_history" => json!({ "conversationId": 1 }),
        "im_draft_put" => json!({ "conversationId": 1, "body": "x" }),
        "im_hide" => json!({ "conversationId": 1 }),
        "im_mute" => json!({ "conversationId": 1, "muted": true }),
        "link_prefs_set" => json!({ "icon": 1 }),
        "im_emoji_use" => json!({ "emoji": "🙂" }),
        "im_typing" => json!({ "conversationId": 1, "state": "typing" }),
        "im_delete" => json!({ "conversationId": 1, "messageId": 1 }),
        "im_reactions_unread" => json!({}),
        "im_reactions_seen" => json!({ "conversationId": 1, "messageIds": [1] }),
        "im_mentions_seen" | "im_mention_notices" => json!({ "conversationId": 1 }),
        "im_mention_notice_hide" => json!({ "conversationId": 1, "messageId": 1 }),
        "im_react" => {
            json!({ "conversationId": 1, "messageId": 1, "emoji": "🙂", "present": true })
        }
        "im_forward" => json!({
            "sourceConversationId": 1,
            "messageId": 1,
            "targets": [{ "conversationId": 2, "clientMsgId": "f-0001" }]
        }),
        "im_message_pin" | "im_message_info" => json!({ "conversationId": 1, "messageId": 1 }),
        "im_edit" => json!({ "conversationId": 1, "messageId": 1, "text": "правка" }),
        "im_search" => json!({ "query": "тонер" }),
        _ => json!({}),
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn new_routes_require_session_and_user_id() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let (ctx, _dir) = build_ctx().await;
        let no_user = cookie_without_user(&ctx, Role::Employee).await;
        for name in NEW_ROUTES {
            let (st, _) = post(&ctx, name, None, route_body(name)).await;
            assert_eq!(st, StatusCode::UNAUTHORIZED, "{name} без сессии");
            let (st, body) = post(&ctx, name, Some(&no_user), route_body(name)).await;
            assert_eq!(st, StatusCode::FORBIDDEN, "{name} без user_id: {body}");
            assert!(body["code"].is_string(), "{name}: {body}");
        }
        let a = seed_user(&ctx, "r6_u", "Иванов И.И.", "employee").await;
        let c = cookie(&ctx, a, Role::Employee).await;
        let (st, _) = post(&ctx, "im_nope", Some(&c), json!({})).await;
        assert_eq!(st, StatusCode::NOT_FOUND);
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_people_search_filters_and_hides_login() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let (ctx, _dir) = build_ctx().await;
        let me = seed_user(&ctx, "ps_me", "Иванов И.И.", "employee").await;
        let fed = seed_user(&ctx, "ps_login_secret", "Фёдорова Е.Е.", "admin").await;
        let _off = seed_user_with(
            &ctx,
            "ps_off",
            "Фёдоров Отключённый",
            "employee",
            false,
            false,
        )
        .await;
        // Системный «Администратор» заводится самим AppCtx (is_system уникален) — он тоже не в выдаче.
        let c = cookie(&ctx, me, Role::Employee).await;

        let (st, body) = post(
            &ctx,
            "im_people_search",
            Some(&c),
            json!({ "query": "ФЕДОР" }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{body}");
        let arr = body.as_array().expect("массив");
        assert_eq!(arr.len(), 1, "{body}");
        assert_eq!(arr[0]["userId"], json!(fed));
        assert_eq!(arr[0]["fullName"], json!("Фёдорова Е.Е."));
        let keys: Vec<&String> = arr[0].as_object().unwrap().keys().collect();
        assert_eq!(keys.len(), 2, "только userId и fullName: {body}");
        assert!(!body.to_string().contains("ps_login_secret"));

        // Пустой запрос: все активные, кроме себя, отключённого и системного.
        let (_, all) = post(&ctx, "im_people_search", Some(&c), json!({})).await;
        assert_eq!(all.as_array().unwrap().len(), 1, "{all}");

        // Подстрока ищется и в середине ФИО.
        let (_, mid) = post(
            &ctx,
            "im_people_search",
            Some(&c),
            json!({ "query": "е.е." }),
        )
        .await;
        assert_eq!(mid.as_array().unwrap().len(), 1);
        let (_, none) = post(
            &ctx,
            "im_people_search",
            Some(&c),
            json!({ "query": "иванов" }),
        )
        .await;
        assert!(none.as_array().unwrap().is_empty(), "сам ищущий исключён");
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_open_dialog_rules_and_idempotency() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let (ctx, _dir) = build_ctx().await;
        let a = seed_user(&ctx, "od_a", "Иванов И.И.", "employee").await;
        let b = seed_user(&ctx, "od_b", "Петров П.П.", "employee").await;
        let off = seed_user_with(&ctx, "od_off", "Сидоров С.С.", "employee", false, false).await;
        let ca = cookie(&ctx, a, Role::Employee).await;
        let cb = cookie(&ctx, b, Role::Employee).await;

        let (st, body) = post(
            &ctx,
            "im_open_dialog",
            Some(&ca),
            json!({ "peerUserId": a }),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
        let (st, body) = post(
            &ctx,
            "im_open_dialog",
            Some(&ca),
            json!({ "peerUserId": off }),
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{body}");

        let (st, d1) = post(
            &ctx,
            "im_open_dialog",
            Some(&ca),
            json!({ "peerUserId": b }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{d1}");
        assert_eq!(d1["kind"], json!("dialog"));
        assert_eq!(d1["peerUserId"], json!(b));
        assert_eq!(d1["peerFullName"], json!("Петров П.П."));
        assert_eq!(d1["readOnly"], json!(false));
        // Со стороны собеседника — тот же диалог.
        let (_, d2) = post(
            &ctx,
            "im_open_dialog",
            Some(&cb),
            json!({ "peerUserId": a }),
        )
        .await;
        assert_eq!(d2["id"], d1["id"], "идемпотентно по dialog_key");
        assert_eq!(d2["peerUserId"], json!(a));
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_room_lifecycle_roles_and_members() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let (ctx, _dir) = build_ctx().await;
        let a = seed_user(&ctx, "rl_a", "Иванов И.И.", "employee").await;
        let b = seed_user(&ctx, "rl_b", "Петров П.П.", "employee").await;
        let c = seed_user(&ctx, "rl_c", "Сидорова А.А.", "employee").await;
        let d = seed_user(&ctx, "rl_d", "Кузнецов К.К.", "employee").await;
        let (ca, cb, cc) = (
            cookie(&ctx, a, Role::Employee).await,
            cookie(&ctx, b, Role::Employee).await,
            cookie(&ctx, c, Role::Employee).await,
        );

        // Название: пусто и слишком длинное — 400; пробелы обрезаются.
        let (st, _) = post(&ctx, "im_room_create", Some(&ca), json!({ "title": "   " })).await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
        let long = "я".repeat(81);
        let (st, _) = post(&ctx, "im_room_create", Some(&ca), json!({ "title": long })).await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
        let (st, room) = post(
            &ctx,
            "im_room_create",
            Some(&ca),
            json!({ "title": "  Общая  ", "memberUserIds": [b, c] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{room}");
        assert_eq!(room["title"], json!("Общая"));
        assert_eq!(room["myRole"], json!("creator"));
        assert_eq!(room["kind"], json!("room"));
        assert!(!room.to_string().contains("Создатель"));
        let conv = room["id"].as_i64().unwrap();
        // Одинаковое название допустимо (D-15).
        let (st, dup) = post(
            &ctx,
            "im_room_create",
            Some(&ca),
            json!({ "title": "Общая" }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{dup}");
        assert_ne!(dup["id"], room["id"]);

        // Состав: видит участник, посторонний — 404.
        let (st, list) = post(
            &ctx,
            "im_members_list",
            Some(&cb),
            json!({ "conversationId": conv }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{list}");
        let roles: Vec<(&str, &str)> = list
            .as_array()
            .unwrap()
            .iter()
            .map(|m| (m["fullName"].as_str().unwrap(), m["role"].as_str().unwrap()))
            .collect();
        assert_eq!(roles.len(), 3, "{list}");
        assert!(roles.contains(&("Иванов И.И.", "creator")));
        let cd = cookie(&ctx, d, Role::Employee).await;
        let (st, _) = post(
            &ctx,
            "im_members_list",
            Some(&cd),
            json!({ "conversationId": conv }),
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND);

        // Не Автор: добавлять, исключать, передавать — 403.
        let (st, _) = post(
            &ctx,
            "im_members_add",
            Some(&cb),
            json!({ "conversationId": conv, "userIds": [d] }),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);
        let (st, _) = post(
            &ctx,
            "im_member_remove",
            Some(&cb),
            json!({ "conversationId": conv, "userId": c }),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);
        let (st, _) = post(
            &ctx,
            "im_transfer_author",
            Some(&cb),
            json!({ "conversationId": conv, "userId": c }),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);

        // Автор добавляет, исключает.
        let (st, r) = post(
            &ctx,
            "im_members_add",
            Some(&ca),
            json!({ "conversationId": conv, "userIds": [d] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        let (st, _) = post(
            &ctx,
            "im_member_remove",
            Some(&ca),
            json!({ "conversationId": conv, "userId": d }),
        )
        .await;
        assert_eq!(st, StatusCode::OK);

        // Выход: участник выходит, дальше состав ему недоступен (403), вернуть может только Автор.
        let (st, left) = post(
            &ctx,
            "im_leave",
            Some(&cc),
            json!({ "conversationId": conv }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{left}");
        assert_eq!(left["readOnly"], json!(true));
        assert_eq!(left["readOnlyReason"], json!("left"));
        let (st, _) = post(
            &ctx,
            "im_members_list",
            Some(&cc),
            json!({ "conversationId": conv }),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);
        let (st, _) = post(
            &ctx,
            "im_members_add",
            Some(&cc),
            json!({ "conversationId": conv, "userIds": [c] }),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN, "сам вышедший вернуться не может");
        let (st, _) = post(
            &ctx,
            "im_members_add",
            Some(&ca),
            json!({ "conversationId": conv, "userIds": [c] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK);

        // Передача роли: Автор -> b; теперь b может добавлять, a — нет.
        let (st, t) = post(
            &ctx,
            "im_transfer_author",
            Some(&ca),
            json!({ "conversationId": conv, "userId": b }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{t}");
        assert_eq!(t["myRole"], json!("member"));
        let (st, _) = post(
            &ctx,
            "im_members_add",
            Some(&ca),
            json!({ "conversationId": conv, "userIds": [d] }),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);
        let (st, _) = post(
            &ctx,
            "im_members_add",
            Some(&cb),
            json!({ "conversationId": conv, "userIds": [d] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK);

        // Потолок одной операции добавления — 200.
        let ids: Vec<i64> = (1000..1201).collect();
        let (st, _) = post(
            &ctx,
            "im_members_add",
            Some(&cb),
            json!({ "conversationId": conv, "userIds": ids }),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST);
    })
    .await
    .expect("exceeded 60s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_pin_limit_and_list_order() {
    tokio::time::timeout(std::time::Duration::from_secs(120), async {
        let (ctx, _dir) = build_ctx().await;
        let a = seed_user(&ctx, "pl_a", "Иванов И.И.", "employee").await;
        let b = seed_user(&ctx, "pl_b", "Петров П.П.", "employee").await;
        let ca = cookie(&ctx, a, Role::Employee).await;
        let cb = cookie(&ctx, b, Role::Employee).await;

        let mut convs = Vec::new();
        for i in 0..11 {
            let (st, r) = post(
                &ctx,
                "im_room_create",
                Some(&ca),
                json!({ "title": format!("Комната {i}"), "memberUserIds": [b] }),
            )
            .await;
            assert_eq!(st, StatusCode::OK, "{r}");
            convs.push(r["id"].as_i64().unwrap());
        }
        for c in &convs[..10] {
            let (st, r) = post(
                &ctx,
                "im_pin",
                Some(&ca),
                json!({ "conversationId": c, "pinned": true }),
            )
            .await;
            assert_eq!(st, StatusCode::OK, "{r}");
        }
        let (st, r) = post(
            &ctx,
            "im_pin",
            Some(&ca),
            json!({ "conversationId": convs[10], "pinned": true }),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{r}");
        assert!(
            r.to_string().contains("Можно закрепить не более 10 бесед"),
            "{r}"
        );
        // Повторное закрепление уже закреплённой — идемпотентно, не 11-я.
        let (st, r) = post(
            &ctx,
            "im_pin",
            Some(&ca),
            json!({ "conversationId": convs[0], "pinned": true }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");
        assert_eq!(r["pinnedCount"], json!(10));
        // Закреп личный: у b его нет.
        let (_, lb) = post(&ctx, "im_list", Some(&cb), json!({})).await;
        assert!(lb["conversations"]
            .as_array()
            .unwrap()
            .iter()
            .all(|c| c["pinnedAtUtc"].is_null()));
        // Не участник — 404.
        let stranger = seed_user(&ctx, "pl_x", "Кузнецов К.К.", "employee").await;
        let cs = cookie(&ctx, stranger, Role::Employee).await;
        let (st, _) = post(
            &ctx,
            "im_pin",
            Some(&cs),
            json!({ "conversationId": convs[0], "pinned": true }),
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND);

        // Открепить освобождает место; в списке закреплённые идут первыми.
        let (_, r) = post(
            &ctx,
            "im_pin",
            Some(&ca),
            json!({ "conversationId": convs[0], "pinned": false }),
        )
        .await;
        assert_eq!(r["pinnedCount"], json!(9));
        let (st, r) = post(
            &ctx,
            "im_pin",
            Some(&ca),
            json!({ "conversationId": convs[10], "pinned": true }),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{r}");

        let (st, list) = post(&ctx, "im_list", Some(&ca), json!({})).await;
        assert_eq!(st, StatusCode::OK, "{list}");
        let arr = list["conversations"].as_array().unwrap();
        assert_eq!(arr.len(), 11);
        let pinned_flags: Vec<bool> = arr.iter().map(|c| !c["pinnedAtUtc"].is_null()).collect();
        assert_eq!(pinned_flags.iter().filter(|p| **p).count(), 10);
        assert!(
            pinned_flags[..10].iter().all(|p| *p),
            "закреплённые первыми: {pinned_flags:?}"
        );
        assert!(!pinned_flags[10]);
        assert_eq!(arr[10]["id"], json!(convs[0]));
        assert!(
            arr[0]["lastMessage"]["bodyText"].is_string(),
            "превью: {list}"
        );
    })
    .await
    .expect("exceeded 120s");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_mutators_signal_after_commit_only_on_real_change() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let (ctx, _dir) = build_ctx().await;
        let a = seed_user(&ctx, "sg_a", "Иванов И.И.", "employee").await;
        let b = seed_user(&ctx, "sg_b", "Петров П.П.", "employee").await;
        let c = seed_user(&ctx, "sg_c", "Сидорова А.А.", "employee").await;
        let (ca, cb) = (
            cookie(&ctx, a, Role::Employee).await,
            cookie(&ctx, b, Role::Employee).await,
        );
        let mut rb = ctx.im_hub.subscribe(b);
        let (_, room) = post(
            &ctx,
            "im_room_create",
            Some(&ca),
            json!({ "title": "Сигналы", "memberUserIds": [b] }),
        )
        .await;
        let conv = room["id"].as_i64().unwrap();
        assert_eq!(im_support::drain(&mut rb).len(), 1, "создание комнаты");

        // Добавление уже состоящего — без изменений, без сигнала.
        let (st, _) = post(
            &ctx,
            "im_members_add",
            Some(&ca),
            json!({ "conversationId": conv, "userIds": [b] }),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert!(im_support::drain(&mut rb).is_empty());
        // Реальное добавление — сигнал; закрепление и диалог — нет (seq не растёт).
        post(
            &ctx,
            "im_members_add",
            Some(&ca),
            json!({ "conversationId": conv, "userIds": [c] }),
        )
        .await;
        assert!(!im_support::drain(&mut rb).is_empty());
        post(
            &ctx,
            "im_pin",
            Some(&cb),
            json!({ "conversationId": conv, "pinned": true }),
        )
        .await;
        post(
            &ctx,
            "im_open_dialog",
            Some(&cb),
            json!({ "peerUserId": a }),
        )
        .await;
        assert!(im_support::drain(&mut rb).is_empty());
        // Отклонённая операция сигнала не даёт.
        let (st, _) = post(
            &ctx,
            "im_member_remove",
            Some(&cb),
            json!({ "conversationId": conv, "userId": c }),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);
        assert!(im_support::drain(&mut rb).is_empty());
        post(
            &ctx,
            "im_transfer_author",
            Some(&ca),
            json!({ "conversationId": conv, "userId": b }),
        )
        .await;
        assert_eq!(im_support::drain(&mut rb).len(), 1);
    })
    .await
    .expect("exceeded 60s");
}

/// Прочитать `body_text` сообщения из ответа im_send.
fn sent_text(v: &Value) -> String {
    v["message"]["body"]
        .as_str()
        .or_else(|| v["message"]["bodyText"].as_str())
        .unwrap_or_default()
        .to_string()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_send_text_normalizes_line_endings_and_reports_field() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let e = env().await;
        let cases = [
            ("n1", "строка1\r\nстрока2", "строка1\nстрока2"),
            ("n2", "а\rб", "а\nб"),
            ("n3", "а\r\n\r\nб", "а\n\nб"),
        ];
        for (id, raw, want) in cases {
            let (st, body) = post(
                &e.ctx,
                "im_send",
                Some(&e.member),
                send_body(e.conv, id, raw),
            )
            .await;
            assert_eq!(st, StatusCode::OK, "{id}: {body}");
            assert_eq!(sent_text(&body), want, "{id}: {body}");
        }
        // Повтор CRLF-текста с тем же client_msg_id — replay.
        let (st, again) = post(
            &e.ctx,
            "im_send",
            Some(&e.member),
            send_body(e.conv, "n1", "строка1\r\nстрока2"),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{again}");
        assert_eq!(again["replay"], json!(true));

        // Длина считается после нормализации: 20000 пар CRLF = 20000 знаков (в пределе).
        let ok_len = "\r\n".repeat(10_000) + &"а".repeat(10_000);
        let (st, body) = post(
            &e.ctx,
            "im_send",
            Some(&e.member),
            send_body(e.conv, "n4", &ok_len),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{}", body);

        // Управляющий символ в text: поле text, русское сообщение без кода.
        let (st, body) = post(
            &e.ctx,
            "im_send",
            Some(&e.member),
            send_body(e.conv, "n5", "а\u{1}б"),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
        let text = body.to_string();
        assert!(text.contains("\"text\""), "{body}");
        assert!(!text.contains("control_char"), "{body}");

        // CR в text-узле документа по-прежнему отклоняется, поле doc.
        let doc = json!({"v":1,"doc":{"type":"doc","content":[
            {"type":"paragraph","content":[{"type":"text","text":"а\rб"}]}]}})
        .to_string();
        let (st, body) = post(
            &e.ctx,
            "im_send",
            Some(&e.member),
            json!({"conversationId": e.conv, "clientMsgId": "n6", "doc": doc}),
        )
        .await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
        let text = body.to_string();
        assert!(text.contains("\"doc\""), "{body}");
        assert!(!text.contains("control_char"), "{body}");
    })
    .await
    .expect("exceeded 60s");
}

fn mention_send(conv: i64, id: &str, kind: &str, uid: Option<i64>, label: &str) -> Value {
    let mut attrs = json!({"kind": kind, "label": label});
    if let Some(u) = uid {
        attrs["userId"] = json!(u);
    }
    let doc = json!({"v":1,"doc":{"type":"doc","content":[{"type":"paragraph","content":[
        {"type":"text","text":"привет "},
        {"type":"mention","attrs":attrs}]}]}})
    .to_string();
    json!({"conversationId": conv, "clientMsgId": id, "doc": doc})
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_send_mention_label_comes_from_users_not_client() {
    tokio::time::timeout(std::time::Duration::from_secs(60), async {
        let e = env().await;
        // Автор a упоминает участника b с подменной подписью.
        let (st, body) = post(
            &e.ctx,
            "im_send",
            Some(&e.member),
            mention_send(e.conv, "mm1", "user", Some(e.b_id), "Администратор Системы"),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{body}");
        let stored = body["message"]["bodyJson"].as_str().unwrap_or_default();
        assert!(stored.contains("Петров П.П."), "{body}");
        assert!(!stored.contains("Администратор"), "{body}");
        assert_eq!(sent_text(&body), "привет @Петров П.П.", "{body}");

        // im_sync отдаёт подпись сервера.
        let (st, sync) = post(
            &e.ctx,
            "im_sync",
            Some(&e.member),
            json!({"cursors": [], "limit": 50}),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{sync}");
        let all = sync.to_string();
        assert!(all.contains("Петров П.П."), "{sync}");
        assert!(!all.contains("Администратор"), "{sync}");

        // @все от рядового участника остаётся 403.
        let (st, body) = post(
            &e.ctx,
            "im_send",
            Some(&e.employee),
            mention_send(e.conv, "mm2", "all", None, "любая"),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{body}");

        // От Автора комнаты (a) подпись «все».
        let (st, body) = post(
            &e.ctx,
            "im_send",
            Some(&e.member),
            mention_send(e.conv, "mm3", "all", None, "любая"),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{body}");
        assert_eq!(sent_text(&body), "привет @все", "{body}");
    })
    .await
    .expect("exceeded 60s");
}
