//! Заглушение беседы (Phase 51-05; ALR-03, D-01, D-03). Имена вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, cookie_without_user, seed_room, seed_user};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    conv: i64,
    ck_a: String,
    ck_b: String,
    ck_c: String,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let a = seed_user(&ctx, "mt_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "mt_b", "Петров П.П.", "employee").await;
    let c = seed_user(&ctx, "mt_c", "Сидорова А.А.", "employee").await;
    let conv = seed_room(&ctx, a, "Комната", &[b]).await;
    World {
        ck_a: cookie(&ctx, a, Role::Employee).await,
        ck_b: cookie(&ctx, b, Role::Employee).await,
        ck_c: cookie(&ctx, c, Role::Employee).await,
        ctx,
        _dir: dir,
        conv,
    }
}

async fn muted_in_list(w: &World, ck: &str) -> bool {
    let (st, body) = post(&w.ctx, "im_list", ck, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let c = body["conversations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == w.conv)
        .cloned()
        .expect("беседа в списке");
    c["muted"].as_bool().expect("поле muted")
}

async fn muted_in_sync(w: &World, ck: &str) -> bool {
    let (st, body) = post(
        &w.ctx,
        "im_sync",
        ck,
        json!({ "cursors": [{ "conversationId": w.conv, "rev": 0 }] }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let c = body["conversations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["conversation"]["id"] == w.conv)
        .cloned()
        .expect("беседа в sync");
    c["conversation"]["muted"].as_bool().expect("поле muted")
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mute_is_per_user_and_idempotent() {
    let w = world().await;
    assert!(!muted_in_list(&w, &w.ck_a).await);
    for _ in 0..2 {
        let (st, body) = post(
            &w.ctx,
            "im_mute",
            &w.ck_a,
            json!({"conversationId": w.conv, "muted": true}),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "{body}");
    }
    assert!(muted_in_list(&w, &w.ck_a).await);
    assert!(muted_in_sync(&w, &w.ck_a).await);
    assert!(
        !muted_in_list(&w, &w.ck_b).await,
        "у собеседника не заглушено"
    );
    let (st, body) = post(
        &w.ctx,
        "im_mute",
        &w.ck_a,
        json!({"conversationId": w.conv, "muted": false}),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert!(!muted_in_list(&w, &w.ck_a).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mute_foreign_or_missing_conversation_is_not_found() {
    let w = world().await;
    for ck in [&w.ck_c, &w.ck_a] {
        let id = if ck == &w.ck_c { w.conv } else { 999_999 };
        let (st, body) = post(
            &w.ctx,
            "im_mute",
            ck,
            json!({"conversationId": id, "muted": true}),
        )
        .await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{body}");
    }
    // чужая беседа не изменилась и у участников
    assert!(!muted_in_list(&w, &w.ck_a).await);
    assert!(!muted_in_list(&w, &w.ck_b).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mute_ignores_user_id_in_body() {
    let w = world().await;
    let (st, body) = post(
        &w.ctx,
        "im_mute",
        &w.ck_a,
        json!({"conversationId": w.conv, "muted": true, "userId": 2}),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert!(muted_in_list(&w, &w.ck_a).await);
    assert!(!muted_in_list(&w, &w.ck_b).await);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mute_requires_session_and_user_id() {
    let w = world().await;
    let body: Value = json!({"conversationId": w.conv, "muted": true});
    let (st, _) = post(&w.ctx, "im_mute", "", body.clone()).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let ck = cookie_without_user(&w.ctx, Role::Admin).await;
    let (st, b) = post(&w.ctx, "im_mute", &ck, body).await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{b}");
}
