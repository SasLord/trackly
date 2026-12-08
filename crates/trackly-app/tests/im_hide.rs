//! «Убрать из списка» (Phase 48-08; D-14): только для вышедшего/исключённого,
//! возврат в комнату сбрасывает скрытие. Имена вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;

mod im_support;
use im_support::http::post;
use im_support::{
    add_member, build_ctx, cookie, cookie_without_user, remove_member, seed_room, seed_user,
};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    b: i64,
    conv: i64,
    ck_a: String,
    ck_b: String,
    ck_c: String,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let a = seed_user(&ctx, "hd_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "hd_b", "Петров П.П.", "employee").await;
    let c = seed_user(&ctx, "hd_c", "Сидорова А.А.", "employee").await;
    let conv = seed_room(&ctx, a, "Комната", &[b]).await;
    World {
        ck_a: cookie(&ctx, a, Role::Employee).await,
        ck_b: cookie(&ctx, b, Role::Employee).await,
        ck_c: cookie(&ctx, c, Role::Employee).await,
        ctx,
        _dir: dir,
        b,
        conv,
    }
}

async fn list_ids(w: &World, ck: &str) -> Vec<i64> {
    let (st, body) = post(&w.ctx, "im_list", ck, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    body["conversations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_i64().unwrap())
        .collect()
}

async fn hide(w: &World, ck: &str) -> (StatusCode, Value) {
    post(&w.ctx, "im_hide", ck, json!({"conversationId": w.conv})).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hide_after_exclusion_removes_from_list_and_sync() {
    let w = world().await;
    remove_member(&w.ctx, w.conv, w.b).await.unwrap();
    assert!(list_ids(&w, &w.ck_b).await.contains(&w.conv));
    let (st, body) = hide(&w, &w.ck_b).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert!(!list_ids(&w, &w.ck_b).await.contains(&w.conv));
    let (st, sync) = post(&w.ctx, "im_sync", &w.ck_b, json!({"cursors": []})).await;
    assert_eq!(st, StatusCode::OK, "{sync}");
    let in_sync = sync["conversations"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["conversation"]["id"] == json!(w.conv));
    assert!(!in_sync, "{sync}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hide_is_idempotent() {
    let w = world().await;
    remove_member(&w.ctx, w.conv, w.b).await.unwrap();
    for _ in 0..2 {
        let (st, body) = hide(&w, &w.ck_b).await;
        assert_eq!(st, StatusCode::OK, "{body}");
    }
}

/// WR-14: скрытая комната не занимает место закрепления (открепить её уже негде).
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hide_frees_pin_slot() {
    let w = world().await;
    let pin = |conv: i64, pinned: bool| json!({"conversationId": conv, "pinned": pinned});
    let (st, body) = post(&w.ctx, "im_pin", &w.ck_b, pin(w.conv, true)).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body["pinnedCount"], json!(1));
    let other = seed_room(&w.ctx, w.b, "Другая", &[]).await;
    remove_member(&w.ctx, w.conv, w.b).await.unwrap();
    let (st, body) = hide(&w, &w.ck_b).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let (st, body) = post(&w.ctx, "im_pin", &w.ck_b, pin(other, true)).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(
        body["pinnedCount"],
        json!(1),
        "закрепление скрытой осталось"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hide_active_member_is_400_and_stranger_is_404() {
    let w = world().await;
    let (st, body) = hide(&w, &w.ck_a).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    assert!(list_ids(&w, &w.ck_a).await.contains(&w.conv));
    let (st, body) = hide(&w, &w.ck_c).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{body}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn hide_requires_session_and_user_id() {
    let w = world().await;
    let (st, _) = hide(&w, "").await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let ck = cookie_without_user(&w.ctx, Role::Admin).await;
    let (st, body) = hide(&w, &ck).await;
    assert_eq!(st, StatusCode::FORBIDDEN, "{body}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn rejoin_resets_hide() {
    let w = world().await;
    remove_member(&w.ctx, w.conv, w.b).await.unwrap();
    let (st, _) = hide(&w, &w.ck_b).await;
    assert_eq!(st, StatusCode::OK);
    assert!(!list_ids(&w, &w.ck_b).await.contains(&w.conv));
    add_member(&w.ctx, w.conv, w.b).await.unwrap();
    assert!(list_ids(&w, &w.ck_b).await.contains(&w.conv));
}
