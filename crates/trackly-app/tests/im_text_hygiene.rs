//! Гигиена текста чата (Phase 48-01; GWR-03, GWR-04). Имена вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, seed_room, seed_user};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    a: i64,
    b: i64,
    ck_a: String,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let a = seed_user(&ctx, "th_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "th_b", "Петров П.П.", "employee").await;
    World {
        ck_a: cookie(&ctx, a, Role::Employee).await,
        ctx,
        _dir: dir,
        a,
        b,
    }
}

async fn create(w: &World, title: &str) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_room_create",
        &w.ck_a,
        json!({ "title": title, "memberUserIds": [w.b] }),
    )
    .await
}

async fn send(w: &World, conv: i64, id: &str, text: &str) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_send",
        &w.ck_a,
        json!({ "conversationId": conv, "clientMsgId": id, "text": text }),
    )
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn invisible_room_titles_are_rejected() {
    let w = world().await;
    for c in [
        "\u{3164}", "\u{115F}", "\u{1160}", "\u{180E}", "\u{206A}", "\u{206F}", "\u{00AD}",
        "\u{200D}",
    ] {
        let (st, body) = create(&w, &format!(" {c}{c} ")).await;
        assert_eq!(st, StatusCode::BAD_REQUEST, "{c:?}: {body}");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn visible_room_title_with_inner_zwj_is_accepted() {
    let w = world().await;
    let (st, body) = create(&w, "Бухгалтерия").await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let (st, body) = create(&w, "Семья \u{1F468}\u{200D}\u{1F469}").await;
    assert_eq!(st, StatusCode::OK, "{body}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn bidi_control_is_stripped_from_pasted_text() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Отдел", &[w.b]).await;
    let (st, body) = send(&w, conv, "th-1", "\u{202A}Привет\u{202C}").await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body["message"]["bodyText"], json!("Привет"), "{body}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn text_of_only_spoofing_chars_is_rejected() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Отдел", &[w.b]).await;
    let (st, body) = send(&w, conv, "th-2", "\u{202A}\u{200B}\u{202C}").await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn doc_with_bidi_control_stays_rejected() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Отдел", &[w.b]).await;
    let doc = json!({"v": 1, "doc": {"type": "doc", "content": [
        {"type": "paragraph", "content": [{"type": "text", "text": "При\u{202A}вет"}]}
    ]}})
    .to_string();
    let (st, body) = post(
        &w.ctx,
        "im_send",
        &w.ck_a,
        json!({ "conversationId": conv, "clientMsgId": "th-3", "doc": doc }),
    )
    .await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
}
