//! Оформление Link/чата по маршрутам (Phase 48-08; CHT-07, LNK-13; D-08, D-10).
//! Имена вымышленные.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use serde_json::json;
use tower::ServiceExt;

use trackly_app::context::AppCtx;
use trackly_app::services::im_hub::ImSignal;
use trackly_core::auth::Role;

mod im_support;
use im_support::http::{app, post};
use im_support::{build_ctx, cookie, cookie_without_user, drain, seed_user};

/// Полный ответ link_prefs_get: оформление, тема и настройки уведомлений (D-19/D-20).
fn prefs(direction: &str, icon: i64) -> serde_json::Value {
    json!({
        "direction": direction, "icon": icon, "theme": "system",
        "notifEnabled": true, "notifKind": "own", "notifMode": "sticky",
        "notifSound": true, "notifReactions": true, "notifSoundSet": "bright",
        "notifChatMessages": true, "notifChatMentions": true, "notifChatReactions": true,
        "notifReqMessages": true, "notifReqMentions": true, "notifReqReactions": true,
        "notifReqNew": true, "notifReqStatus": true, "notifReqOther": true
    })
}

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    a: i64,
    b: i64,
    ck_a: String,
    ck_b: String,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let a = seed_user(&ctx, "lp_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "lp_b", "Петров П.П.", "employee").await;
    World {
        ck_a: cookie(&ctx, a, Role::Employee).await,
        ck_b: cookie(&ctx, b, Role::Employee).await,
        ctx,
        _dir: dir,
        a,
        b,
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn link_prefs_get_defaults_without_row() {
    let w = world().await;
    let (st, body) = post(&w.ctx, "link_prefs_get", &w.ck_a, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body, prefs("A", 3));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn link_prefs_set_is_partial() {
    let w = world().await;
    let (st, body) = post(&w.ctx, "link_prefs_set", &w.ck_a, json!({"direction": "V"})).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let (_, got) = post(&w.ctx, "link_prefs_get", &w.ck_a, json!({})).await;
    assert_eq!(got, prefs("V", 3));
    let (st, body) = post(&w.ctx, "link_prefs_set", &w.ck_a, json!({"icon": 2})).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let (_, got) = post(&w.ctx, "link_prefs_get", &w.ck_a, json!({})).await;
    assert_eq!(got, prefs("V", 2));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn link_prefs_set_rejects_values_outside_whitelist() {
    let w = world().await;
    for bad in [
        json!({"direction": "X"}),
        json!({"icon": 0}),
        json!({"icon": 4}),
        json!({}),
    ] {
        let (st, body) = post(&w.ctx, "link_prefs_set", &w.ck_a, bad.clone()).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{bad}: {body}");
    }
    let (_, got) = post(&w.ctx, "link_prefs_get", &w.ck_a, json!({})).await;
    assert_eq!(got, prefs("A", 3));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn link_prefs_are_per_user_and_user_id_in_body_is_ignored() {
    let w = world().await;
    let (st, body) = post(
        &w.ctx,
        "link_prefs_set",
        &w.ck_a,
        json!({"direction": "B", "icon": 1, "userId": 999}),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let (_, a) = post(&w.ctx, "link_prefs_get", &w.ck_a, json!({})).await;
    let (_, b) = post(&w.ctx, "link_prefs_get", &w.ck_b, json!({})).await;
    assert_eq!(a, prefs("B", 1));
    assert_eq!(b, prefs("A", 3));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn link_prefs_require_session() {
    let w = world().await;
    for name in ["link_prefs_get", "link_prefs_set"] {
        let (st, _) = post(&w.ctx, name, "", json!({"icon": 1})).await;
        assert_eq!(st, StatusCode::UNAUTHORIZED, "{name}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn link_prefs_forbidden_without_user_id() {
    let w = world().await;
    let ck = cookie_without_user(&w.ctx, Role::Admin).await;
    for name in ["link_prefs_get", "link_prefs_set"] {
        let (st, body) = post(&w.ctx, name, &ck, json!({"icon": 1})).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{name}: {body}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn link_prefs_extended_fields_partial_and_whitelisted() {
    let w = world().await;
    let (st, body) = post(
        &w.ctx,
        "link_prefs_set",
        &w.ck_a,
        json!({"theme": "dark", "notifSound": false, "notifMode": "timed", "notifSoundSet": "soft"}),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let (_, got) = post(&w.ctx, "link_prefs_get", &w.ck_a, json!({})).await;
    let mut want = prefs("A", 3);
    want["theme"] = json!("dark");
    want["notifSound"] = json!(false);
    want["notifMode"] = json!("timed");
    want["notifSoundSet"] = json!("soft");
    assert_eq!(got, want);
    // второй частичный запрос не затирает прежнее
    let (st, _) = post(
        &w.ctx,
        "link_prefs_set",
        &w.ck_a,
        json!({"notifEnabled": false}),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let (_, got) = post(&w.ctx, "link_prefs_get", &w.ck_a, json!({})).await;
    want["notifEnabled"] = json!(false);
    assert_eq!(got, want);
    for bad in [
        json!({"theme": "red"}),
        json!({"notifKind": "all"}),
        json!({"notifMode": "never"}),
        json!({"notifSoundSet": "loud"}),
    ] {
        let (st, body) = post(&w.ctx, "link_prefs_set", &w.ck_a, bad.clone()).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{bad}: {body}");
    }
    // у другого пользователя умолчания
    let (_, b) = post(&w.ctx, "link_prefs_get", &w.ck_b, json!({})).await;
    assert_eq!(b, prefs("A", 3));
}

/// Девять поводов (D-18): имя поля в JSON.
const REASONS: [&str; 9] = [
    "notifChatMessages",
    "notifChatMentions",
    "notifChatReactions",
    "notifReqMessages",
    "notifReqMentions",
    "notifReqReactions",
    "notifReqNew",
    "notifReqStatus",
    "notifReqOther",
];

async fn set(w: &World, ck: &str, patch: serde_json::Value) -> serde_json::Value {
    let (st, body) = post(&w.ctx, "link_prefs_set", ck, patch.clone()).await;
    assert_eq!(st, StatusCode::OK, "{patch}: {body}");
    let (st, got) = post(&w.ctx, "link_prefs_get", ck, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{got}");
    assert_eq!(body, got, "ответ записи равен чтению");
    got
}

/// Запись одного повода не трогает остальные и чужую строку.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn link_prefs_each_reason_is_independent_and_own() {
    let w = world().await;
    let mut want = prefs("A", 3);
    for r in REASONS {
        want[r] = json!(false);
        if r == "notifChatReactions" {
            // прежнее поле повторяет группу «Чат»
            want["notifReactions"] = json!(false);
        }
        assert_eq!(set(&w, &w.ck_a, json!({ r: false })).await, want, "{r}");
    }
    let (_, b) = post(&w.ctx, "link_prefs_get", &w.ck_b, json!({})).await;
    assert_eq!(b, prefs("A", 3), "чужие настройки не изменились");
    // мусор вместо bool не принимается и ничего не пишет
    for bad in [json!({"notifReqNew": 1}), json!({"notifReqNew": "true"})] {
        // отказ разбора axum отвечает текстом, поэтому не через post() (он требует JSON)
        let req = Request::post("/api/v1/link_prefs_set")
            .header("content-type", "application/json")
            .header("cookie", &w.ck_a)
            .body(Body::from(bad.to_string()))
            .unwrap();
        let st = app(&w.ctx).oneshot(req).await.unwrap().status();
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{bad}");
    }
    let (_, a) = post(&w.ctx, "link_prefs_get", &w.ck_a, json!({})).await;
    assert_eq!(a, want);
}

/// Старый Link шлёт только `notifReactions`: меняются обе группы, остальное цело (D-19).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn link_prefs_old_reactions_field_changes_both_groups() {
    let w = world().await;
    let mut want = prefs("A", 3);
    for v in [false, true] {
        for k in ["notifReactions", "notifChatReactions", "notifReqReactions"] {
            want[k] = json!(v);
        }
        assert_eq!(
            set(&w, &w.ck_a, json!({"notifReactions": v})).await,
            want,
            "{v}"
        );
    }
    // группа «Заявки» прежнее поле не меняет
    want["notifReqReactions"] = json!(false);
    assert_eq!(
        set(&w, &w.ck_a, json!({"notifReqReactions": false})).await,
        want
    );
}

/// Запись повода шлёт прежний сигнал scope=prefs только владельцу.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn link_prefs_reason_change_sends_prefs_signal() {
    let w = world().await;
    let mut rx_a = w.ctx.im_hub.subscribe(w.a);
    let mut rx_b = w.ctx.im_hub.subscribe(w.b);
    set(&w, &w.ck_a, json!({"notifReqStatus": false})).await;
    let want = ImSignal::StateChanged {
        conversation_id: None,
        scope: "prefs".to_string(),
    };
    assert_eq!(drain(&mut rx_a), vec![want]);
    assert!(drain(&mut rx_b).is_empty(), "чужой сигнал");
}
