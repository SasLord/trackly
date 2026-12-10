//! Серверные черновики (Phase 48-07; CHT-10; D-01/D-02/D-13). Имена вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, ident, seed_room, seed_user};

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
    let a = seed_user(&ctx, "dr_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "dr_b", "Петров П.П.", "employee").await;
    World {
        ck_a: cookie(&ctx, a, Role::Employee).await,
        ck_b: cookie(&ctx, b, Role::Employee).await,
        ctx,
        _dir: dir,
        a,
        b,
    }
}

async fn put(w: &World, ck: &str, conv: i64, body: &str) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_draft_put",
        ck,
        json!({ "conversationId": conv, "body": body }),
    )
    .await
}

async fn list(w: &World, ck: &str) -> Vec<Value> {
    let (st, v) = post(&w.ctx, "im_draft_list", ck, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{v}");
    v["drafts"].as_array().unwrap().clone()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_drafts_put_list_and_empty_deletes() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Общая", &[w.b]).await;
    let (st, r) = put(&w, &w.ck_a, conv, "abc").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert!(r["updatedAtUtc"].as_i64().is_some());
    let l = list(&w, &w.ck_a).await;
    assert_eq!(l.len(), 1);
    assert_eq!(l[0]["body"], json!("abc"));
    assert_eq!(l[0]["format"], json!("text"));
    assert_eq!(put(&w, &w.ck_a, conv, "").await.0, StatusCode::OK);
    assert!(list(&w, &w.ck_a).await.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_drafts_updated_at_strictly_grows() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Общая", &[w.b]).await;
    let (_, r1) = put(&w, &w.ck_a, conv, "one").await;
    let (_, r2) = put(&w, &w.ck_a, conv, "two").await;
    assert!(r2["updatedAtUtc"].as_i64() > r1["updatedAtUtc"].as_i64());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_drafts_foreign_conversation_is_404() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Закрытая", &[]).await;
    let (st, body) = put(&w, &w.ck_b, conv, "x").await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{body}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_drafts_other_users_are_invisible() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Общая", &[w.b]).await;
    assert_eq!(put(&w, &w.ck_a, conv, "секрет").await.0, StatusCode::OK);
    assert!(list(&w, &w.ck_b).await.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_drafts_bad_format_and_too_long_are_400() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Общая", &[w.b]).await;
    let (st, _) = post(
        &w.ctx,
        "im_draft_put",
        &w.ck_a,
        json!({ "conversationId": conv, "body": "x", "format": "doc" }),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let long = "я".repeat(trackly_core::domain::im::IM_MAX_TEXT_CHARS + 1);
    assert_eq!(
        put(&w, &w.ck_a, conv, &long).await.0,
        StatusCode::BAD_REQUEST
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_drafts_left_member_is_forbidden_and_not_listed() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Общая", &[w.b]).await;
    assert_eq!(put(&w, &w.ck_b, conv, "до выхода").await.0, StatusCode::OK);
    let (st, left) = post(
        &w.ctx,
        "im_leave",
        &w.ck_b,
        json!({ "conversationId": conv }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{left}");
    assert!(list(&w, &w.ck_b).await.is_empty());
    assert_eq!(
        put(&w, &w.ck_b, conv, "после").await.0,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_drafts_send_erases_and_replay_does_not() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Общая", &[w.b]).await;
    let a = ident(w.a, Role::Employee);
    assert_eq!(put(&w, &w.ck_a, conv, "черновик").await.0, StatusCode::OK);
    w.ctx
        .im
        .send(&a, conv, "m-0000001", "привет")
        .await
        .unwrap();
    assert!(list(&w, &w.ck_a).await.is_empty(), "отправка стирает");
    // Новый черновик, затем replay того же client_msg_id: черновик остаётся.
    assert_eq!(put(&w, &w.ck_a, conv, "новый").await.0, StatusCode::OK);
    let out = w
        .ctx
        .im
        .send(&a, conv, "m-0000001", "привет")
        .await
        .unwrap();
    assert!(out.replay);
    assert_eq!(list(&w, &w.ck_a).await.len(), 1, "replay не трогает");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_drafts_send_does_not_touch_peer_draft() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Общая", &[w.b]).await;
    assert_eq!(put(&w, &w.ck_b, conv, "мой").await.0, StatusCode::OK);
    let a = ident(w.a, Role::Employee);
    w.ctx
        .im
        .send(&a, conv, "m-0000002", "привет")
        .await
        .unwrap();
    assert_eq!(list(&w, &w.ck_b).await.len(), 1);
}

fn doc_body(text: &str, ids: &[i64]) -> String {
    let mut content = Vec::new();
    if !text.is_empty() {
        content.push(json!({"type": "paragraph", "content": [{"type": "text", "text": text}]}));
    }
    for i in ids {
        content.push(json!({"type": "image", "attrs": {"attachmentId": i}}));
    }
    if content.is_empty() {
        content.push(json!({"type": "paragraph", "content": [{"type": "text", "text": " "}]}));
    }
    json!({"v": 1, "doc": {"type": "doc", "content": content}}).to_string()
}

async fn put_doc(w: &World, conv: i64, body: &str) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_draft_put",
        &w.ck_a,
        json!({ "conversationId": conv, "body": body, "format": "doc" }),
    )
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_drafts_doc_format_roundtrip_and_empty_doc_deletes() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Общая", &[w.b]).await;
    // Прежний text-черновик читается как есть.
    assert_eq!(put(&w, &w.ck_a, conv, "старый").await.0, StatusCode::OK);
    assert_eq!(list(&w, &w.ck_a).await[0]["format"], json!("text"));
    let (st, r) = put_doc(&w, conv, &doc_body("Привет", &[])).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let l = list(&w, &w.ck_a).await;
    assert_eq!(l.len(), 1);
    assert_eq!(l[0]["format"], json!("doc"));
    // Документ только с медиа непуст; без текста и медиа - удаляет строку.
    let (st, _) = put_doc(&w, conv, &doc_body("", &[77])).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list(&w, &w.ck_a).await.len(), 1);
    let (st, r) = put_doc(&w, conv, &doc_body("", &[])).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert!(list(&w, &w.ck_a).await.is_empty());
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_drafts_invalid_doc_and_format_rejected() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Общая", &[w.b]).await;
    let (st, _) = put_doc(&w, conv, "{не json").await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    let (st, _) = post(
        &w.ctx,
        "im_draft_put",
        &w.ck_a,
        json!({ "conversationId": conv, "body": "x", "format": "html" }),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}
