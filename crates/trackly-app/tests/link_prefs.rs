//! Оформление Link/чата по маршрутам (Phase 48-08; CHT-07, LNK-13; D-08, D-10).
//! Имена вымышленные.

use axum::http::StatusCode;
use serde_json::json;

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, cookie_without_user, seed_user};

/// Полный ответ link_prefs_get: оформление, тема и настройки уведомлений (D-19/D-20).
fn prefs(direction: &str, icon: i64) -> serde_json::Value {
    json!({
        "direction": direction, "icon": icon, "theme": "system",
        "notifEnabled": true, "notifKind": "own", "notifMode": "sticky",
        "notifSound": true, "notifReactions": true, "notifSoundSet": "bright"
    })
}

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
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
