//! Отметка прочтения im_mark_read (Phase 48-04; CHT-07/CHT-08, D-07). Имена вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;

mod im_support;
use im_support::http::post;
use im_support::{
    build_ctx, cookie, cookie_without_user, create_conversation, ident, remove_member, seed_user,
};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    ck_a: String,
    ck_b: String,
    conv: i64,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let a = seed_user(&ctx, "rd_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "rd_b", "Петров П.П.", "employee").await;
    let conv = create_conversation(&ctx, a, "dialog", None, &[b])
        .await
        .unwrap();
    for i in 0..4 {
        ctx.im
            .send(&ident(a, Role::Employee), conv, &format!("rd-{i}"), "текст")
            .await
            .unwrap();
    }
    World {
        ck_a: cookie(&ctx, a, Role::Employee).await,
        ck_b: cookie(&ctx, b, Role::Employee).await,
        ctx,
        _dir: dir,
        conv,
    }
}

async fn mark(w: &World, ck: &str, up_to: i64) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_mark_read",
        ck,
        json!({ "conversationId": w.conv, "upToSeq": up_to }),
    )
    .await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mark_read_advances_and_reduces_unread() {
    let w = world().await;
    let (st, body) = mark(&w, &w.ck_b, 2).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body["lastReadSeq"], json!(2));
    assert_eq!(body["unreadCount"], json!(2));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mark_read_is_monotonic_and_idempotent() {
    let w = world().await;
    mark(&w, &w.ck_b, 3).await;
    let (st, body) = mark(&w, &w.ck_b, 1).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body["lastReadSeq"], json!(3));
    let (_, again) = mark(&w, &w.ck_b, 3).await;
    assert_eq!(again["lastReadSeq"], json!(3));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mark_read_clamps_to_last_seq() {
    let w = world().await;
    let (st, body) = mark(&w, &w.ck_b, 9999).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body["lastReadSeq"], body["lastSeq"]);
    assert_eq!(body["unreadCount"], json!(0));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mark_read_rejects_non_positive() {
    let w = world().await;
    let (st, _) = mark(&w, &w.ck_b, 0).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mark_read_left_member_is_noop_with_summary() {
    let (ctx, dir) = build_ctx().await;
    let a = seed_user(&ctx, "rd_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "rd_b", "Петров П.П.", "employee").await;
    let conv = im_support::seed_room(&ctx, a, "Комната", &[b]).await;
    ctx.im
        .send(&ident(a, Role::Employee), conv, "rl-1", "текст")
        .await
        .unwrap();
    remove_member(&ctx, conv, b).await.unwrap();
    let ck = cookie(&ctx, b, Role::Employee).await;
    let (st, body) = post(
        &ctx,
        "im_mark_read",
        &ck,
        json!({ "conversationId": conv, "upToSeq": 50 }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body["unreadCount"], json!(0));
    drop(dir);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mark_read_non_member_is_404_without_session_401_without_user_403() {
    let w = world().await;
    let c = seed_user(&w.ctx, "rd_c", "Сидоров С.С.", "employee").await;
    let ck_c = cookie(&w.ctx, c, Role::Employee).await;
    let (st, _) = mark(&w, &ck_c, 1).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    let (st, _) = mark(&w, "", 1).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);
    let no_user = cookie_without_user(&w.ctx, Role::Employee).await;
    let (st, _) = mark(&w, &no_user, 1).await;
    assert_eq!(st, StatusCode::FORBIDDEN);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mark_read_changes_peer_last_read_seq_for_sender() {
    let w = world().await;
    mark(&w, &w.ck_b, 3).await;
    let (st, list) = post(&w.ctx, "im_list", &w.ck_a, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{list}");
    let c = list["conversations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == json!(w.conv))
        .unwrap();
    assert_eq!(c["peerLastReadSeq"], json!(3));
}

/// Фаза 50-14 (D-24): продвижение курсора пишет ровно одну строку im_read_advances,
/// повтор и откат назад - ни одной.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mark_read_writes_one_advance_row_per_cursor_advance() {
    let w = world().await;
    let count = |w: &World| {
        let conv = w.conv;
        let writer = w.ctx.writer.clone();
        async move {
            writer
                .execute(move |conn| {
                    conn.query_row(
                        "SELECT COUNT(*) FROM im_read_advances WHERE conversation_id = ?1 \
                         AND at_utc IS NOT NULL",
                        [conv],
                        |r| r.get::<_, i64>(0),
                    )
                    .map_err(trackly_infra::error_conversions::map_rusqlite)
                })
                .await
                .unwrap()
        }
    };
    assert_eq!(count(&w).await, 0);
    assert_eq!(mark(&w, &w.ck_b, 2).await.0, StatusCode::OK);
    assert_eq!(count(&w).await, 1);
    assert_eq!(mark(&w, &w.ck_b, 2).await.0, StatusCode::OK);
    assert_eq!(mark(&w, &w.ck_b, 1).await.0, StatusCode::OK);
    assert_eq!(count(&w).await, 1);
    assert_eq!(mark(&w, &w.ck_b, 3).await.0, StatusCode::OK);
    assert_eq!(count(&w).await, 2);
}
