//! Regression coverage for the ws_broadcast → Tauri bridge gap-closure fix
//! (09-ad live-verify: browser-originated mutations never reached the
//! desktop webview, because nothing forwarded `ctx.ws_broadcast` events to
//! `app.emit("trackly-event", ...)`).
//!
//! The fix wires a second `ctx.ws_broadcast.subscribe()` consumer in
//! `main.rs`'s `.setup(...)` closure, alongside the existing browser-WS
//! consumer in `http/ws.rs::ws_handler`. This is desktop-runtime behavior
//! that can't be exercised directly without a real Tauri `AppHandle`, but
//! the property the bridge depends on — that `tokio::sync::broadcast`
//! fans the SAME event out to *every* independent subscriber, not just the
//! first one — is fully testable here. This proves a second subscriber
//! (standing in for the Tauri bridge task) receives the identical `WsEvent`
//! a browser WS client (`ws_handler`'s `ctx.ws_broadcast.subscribe()`)
//! would receive, with no loss/duplication for either side.

mod entities_support;
mod repair_support;

use std::sync::Arc;

use entities_support::fixture::{collect_events, drain, make_test_ctx};
use repair_support::{emp, manager, seed_user};
use rusqlite::params;
use serde_json::{json, Value};
use tokio::sync::broadcast::Receiver;
use trackly_app::context::AppCtx;
use trackly_app::dto::auth::LoginRequest;
use trackly_app::dto::printer::WsEvent;
use trackly_app::dto::request::{
    ApproveAdRegisterDto, RequestCreateDto, RequestDto, RequestTransitionPayload,
};
use trackly_app::services::AuthService;
use trackly_core::auth::{Identity, Role};
use trackly_infra::ad::directory_mock::MockAdDirectory;
use trackly_infra::ad::mock::MockAdClient;
use trackly_infra::clock_impl::SystemClock;
use trackly_infra::error_conversions::map_rusqlite;

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn broadcast_fans_out_identical_event_to_every_subscriber() {
    let (tx, mut browser_rx) = tokio::sync::broadcast::channel::<WsEvent>(128);
    let tx = Arc::new(tx);

    // A second subscriber, registered AFTER the first — mirrors the
    // ordering in AppCtx::build (ws_broadcast created once, shared via
    // Arc::clone) vs. main.rs's bridge subscribing inside `.setup(...)`
    // and http/ws.rs's `ws_handler` subscribing per-connection. Order of
    // `.subscribe()` calls must not matter — both get every event sent
    // after they subscribed.
    let mut desktop_rx = tx.subscribe();

    let event = WsEvent::RequestStatusChanged {
        request_id: 42,
        new_status: "completed".to_string(),
        status_changed: true,
        requested_by_user_id: 7,
        participant_user_ids: vec![],
        actor_user_id: Some(3),
    };

    let sent = tx.send(event.clone());
    assert!(
        sent.is_ok(),
        "send should succeed with at least one subscriber"
    );
    assert_eq!(
        sent.unwrap(),
        2,
        "exactly 2 receivers (browser_rx + desktop_rx) should have been notified"
    );

    let browser_got = browser_rx
        .recv()
        .await
        .expect("browser subscriber must receive the event");
    let desktop_got = desktop_rx
        .recv()
        .await
        .expect("desktop-bridge-stand-in subscriber must receive the same event");

    // Both sides must observe an identical, unwrapped WsEvent — the bridge
    // re-emits the SAME serde-serialized WsEvent via `app.emit`, no
    // wrap/rename (ui/src/lib/api/ws.ts dispatches `e.payload` directly).
    match (&browser_got, &desktop_got) {
        (
            WsEvent::RequestStatusChanged {
                request_id: rid1,
                new_status: status1,
                requested_by_user_id: uid1,
                actor_user_id: actor1,
                ..
            },
            WsEvent::RequestStatusChanged {
                request_id: rid2,
                new_status: status2,
                requested_by_user_id: uid2,
                actor_user_id: actor2,
                ..
            },
        ) => {
            assert_eq!(rid1, rid2);
            assert_eq!(status1, status2);
            assert_eq!(uid1, uid2);
            assert_eq!(*rid1, 42);
            assert_eq!(status1, "completed");
            assert_eq!(*uid1, 7);
            assert_eq!((*actor1, *actor2), (Some(3), Some(3)));
        }
        _ => panic!("expected RequestStatusChanged on both subscribers, got {browser_got:?} / {desktop_got:?}"),
    }
}

// Фаза 57 (D-14): событие называет подавшего и сделавшего. Данные вымышленные.

/// Единственное событие вида `kind`, накопленное с прошлого вызова.
fn only(rx: &mut Receiver<WsEvent>, kind: &str) -> Value {
    let mut hits: Vec<Value> = collect_events(rx)
        .iter()
        .map(|e| serde_json::to_value(e).expect("json"))
        .filter(|v| v["type"] == kind)
        .collect();
    assert_eq!(hits.len(), 1, "{kind}: {hits:?}");
    hits.remove(0)
}

async fn create(ctx: &AppCtx, who: &Identity) -> RequestDto {
    ctx.requests
        .create(
            RequestCreateDto {
                request_type: "free_form".to_string(),
                printer_device_id: None,
                cartridge_model_id: None,
                category_id: None,
                description: Some("Не работает свет".to_string()),
                client_request_id: None,
            },
            who,
        )
        .await
        .expect("create")
}

#[tokio::test]
async fn request_events_name_author_and_actor() {
    let (ctx, _d) = make_test_ctx().await;
    let ivanov = seed_user(&ctx, "ivanov", "Иванов И.И.").await;
    let petrov = seed_user(&ctx, "petrov", "Петров П.П.").await;
    let mut rx = ctx.ws_broadcast.subscribe();

    let r = create(&ctx, &emp(ivanov)).await;
    let ev = only(&mut rx, "new_request");
    assert_eq!(ev["requestedByUserId"], json!(ivanov));

    ctx.requests
        .transition(
            RequestTransitionPayload::Accept {
                request_id: r.id,
                version: r.version,
                assigned_to_user_id: None,
            },
            &manager(petrov),
        )
        .await
        .expect("accept");
    let ev = only(&mut rx, "request_status_changed");
    assert_eq!(ev["actorUserId"], json!(petrov));
    assert_eq!(ev["requestedByUserId"], json!(ivanov));

    let r = create(&ctx, &emp(ivanov)).await;
    drain(&mut rx);
    ctx.requests
        .cancel(r.id, r.version, &emp(ivanov))
        .await
        .expect("cancel");
    let ev = only(&mut rx, "request_status_changed");
    assert_eq!(ev["actorUserId"], json!(ivanov));
}

/// Заявка на доступ называет самого пользователя, решение по ней - администратора. Запасная ветка
/// `reuse_or_create_pending_registration` (заявка исчезла между чтением и записью) без гонки
/// недостижима и здесь не проверяется.
#[tokio::test]
async fn ad_register_events_name_author_and_actor() {
    let (ctx, _d) = make_test_ctx().await;
    let boss = Identity {
        user_id: Some(seed_user(&ctx, "sidorov", "Сидоров С.С.").await),
        role: Role::Admin,
    };
    let auth = AuthService::new(
        ctx.writer.clone(),
        ctx.readers.clone(),
        Arc::new(SystemClock),
        Arc::new(MockAdClient::default_fixtures()),
        ctx.ws_broadcast.clone(),
        Arc::new(MockAdDirectory::default_fixtures()),
    );
    auth.set_ad_enabled(true, &boss).await.expect("enable AD");
    let login = |login: &str, password: &str| LoginRequest {
        login: login.to_string(),
        password: password.to_string(),
        remember: false,
    };
    let mut rx = ctx.ws_broadcast.subscribe();

    // Вход с одобрением: пользователь создан неактивным.
    auth.login(login("us100", "Passw0rd!"))
        .await
        .expect_err("ждёт одобрения");
    let ev = only(&mut rx, "new_request");
    let pending = author_of(&ctx, &ev).await;
    assert_eq!(ev["requestedByUserId"], json!(pending));

    // Отказ администратора.
    ctx.requests
        .transition(
            RequestTransitionPayload::Reject {
                request_id: ev["requestId"].as_i64().expect("id"),
                version: 1,
                notes: None,
            },
            &boss,
        )
        .await
        .expect("reject");
    let status = only(&mut rx, "request_status_changed");
    assert_eq!(status["actorUserId"], json!(boss.user_id));

    // Просьба вернуть доступ и её одобрение.
    auth.request_ad_restore("us100", "Passw0rd!")
        .await
        .expect("restore");
    let ev = only(&mut rx, "new_request");
    assert_eq!(ev["requestedByUserId"], json!(pending));
    ctx.requests
        .approve_ad_register(
            ApproveAdRegisterDto {
                request_id: ev["requestId"].as_i64().expect("id"),
                version: 1,
                role: None,
            },
            &boss,
        )
        .await
        .expect("approve");
    let status = only(&mut rx, "request_status_changed");
    assert_eq!(status["actorUserId"], json!(boss.user_id));

    // Вход без одобрения: пользователь сразу активен.
    auth.set_ad_auto_accept(true, &boss)
        .await
        .expect("auto accept");
    let user = auth
        .login(login("us200", "Secret123"))
        .await
        .expect("auto accept login");
    let ev = only(&mut rx, "new_request");
    assert_eq!(ev["requestedByUserId"], json!(user.id));
}

/// Автор заявки из базы, а не из события.
async fn author_of(ctx: &AppCtx, ev: &Value) -> i64 {
    let id = ev["requestId"].as_i64().expect("requestId");
    ctx.writer
        .execute(move |conn| {
            conn.query_row(
                "SELECT requested_by_user_id FROM requests WHERE id = ?1",
                params![id],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("author")
}
