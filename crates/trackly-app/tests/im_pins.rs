//! Закрепление бесед по маршрутам (Phase 47-10; CHT-06; D-16): личное, потолок 10,
//! порядок im_list, идемпотентность. Имена вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, ident, last_seq, seed_room, seed_user, table_doc};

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
    let a = seed_user(&ctx, "pn_a", "Иванов И.И.", "employee").await;
    let b = seed_user(&ctx, "pn_b", "Петров П.П.", "employee").await;
    World {
        ck_a: cookie(&ctx, a, Role::Employee).await,
        ck_b: cookie(&ctx, b, Role::Employee).await,
        ctx,
        _dir: dir,
        a,
        b,
    }
}

async fn pin(w: &World, ck: &str, conv: i64, pinned: bool) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_pin",
        ck,
        json!({ "conversationId": conv, "pinned": pinned }),
    )
    .await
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

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_pin_limit_is_ten_with_d16_text() {
    let w = world().await;
    let mut rooms = Vec::new();
    for i in 0..11 {
        rooms.push(seed_room(&w.ctx, w.a, &format!("Комната {i}"), &[w.b]).await);
    }
    for (i, conv) in rooms.iter().take(10).enumerate() {
        let (st, body) = pin(&w, &w.ck_a, *conv, true).await;
        assert_eq!(st, StatusCode::OK, "{body}");
        assert_eq!(body["pinnedCount"], json!(i as i64 + 1));
    }
    let (st, body) = pin(&w, &w.ck_a, rooms[10], true).await;
    assert_eq!(st, StatusCode::BAD_REQUEST, "{body}");
    assert!(
        body.to_string()
            .contains("Можно закрепить не более 10 бесед"),
        "{body}"
    );
    // Отказ ничего не закрепил.
    let (_, list) = post(&w.ctx, "im_list", &w.ck_a, json!({})).await;
    let n = list["conversations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| !c["pinnedAtUtc"].is_null())
        .count();
    assert_eq!(n, 10);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_pin_is_idempotent_even_at_the_limit() {
    let w = world().await;
    let mut rooms = Vec::new();
    for i in 0..10 {
        rooms.push(seed_room(&w.ctx, w.a, &format!("Комната {i}"), &[]).await);
    }
    for conv in &rooms {
        assert_eq!(pin(&w, &w.ck_a, *conv, true).await.0, StatusCode::OK);
    }
    // Повтор уже закреплённой при полном лимите — не ошибка и счёт не растёт.
    let (st, body) = pin(&w, &w.ck_a, rooms[3], true).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body["pinnedCount"], json!(10));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_pin_is_personal() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Общая", &[w.b]).await;
    assert_eq!(pin(&w, &w.ck_a, conv, true).await.0, StatusCode::OK);
    let (_, la) = post(&w.ctx, "im_list", &w.ck_a, json!({})).await;
    let (_, lb) = post(&w.ctx, "im_list", &w.ck_b, json!({})).await;
    assert!(!la["conversations"][0]["pinnedAtUtc"].is_null(), "{la}");
    assert!(lb["conversations"][0]["pinnedAtUtc"].is_null(), "{lb}");
    // Чужой лимит и счётчик не затронуты.
    let (st, body) = pin(&w, &w.ck_b, conv, true).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body["pinnedCount"], json!(1));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_pin_unpin_and_does_not_touch_seq() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Общая", &[w.b]).await;
    let before = last_seq(&w.ctx, conv).await;
    assert_eq!(pin(&w, &w.ck_a, conv, true).await.0, StatusCode::OK);
    assert_eq!(
        last_seq(&w.ctx, conv).await,
        before,
        "закрепление не растит seq"
    );
    let (st, body) = pin(&w, &w.ck_a, conv, false).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    assert_eq!(body["pinnedCount"], json!(0));
    let (_, list) = post(&w.ctx, "im_list", &w.ck_a, json!({})).await;
    assert!(list["conversations"][0]["pinnedAtUtc"].is_null(), "{list}");
    assert_eq!(last_seq(&w.ctx, conv).await, before);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_pin_foreign_conversation_is_404() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Закрытая", &[]).await;
    let (st, body) = pin(&w, &w.ck_b, conv, true).await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{body}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_list_pinned_first_then_by_last_message() {
    let w = world().await;
    let a = ident(w.a, Role::Employee);
    let r1 = seed_room(&w.ctx, w.a, "Первая", &[]).await;
    let r2 = seed_room(&w.ctx, w.a, "Вторая", &[]).await;
    let r3 = seed_room(&w.ctx, w.a, "Третья", &[]).await;
    // Разные метки последнего сообщения: r1 старее всех, r3 новее.
    for (conv, ts) in [
        (r1, 1_800_000_100_i64),
        (r2, 1_800_000_200),
        (r3, 1_800_000_300),
    ] {
        w.ctx
            .im
            .send(&a, conv, &format!("m{conv}"), "текст")
            .await
            .unwrap();
        w.ctx
            .writer
            .execute(move |c| {
                c.execute(
                    "UPDATE im_messages SET created_at_utc = ?2 WHERE conversation_id = ?1",
                    rusqlite::params![conv, ts],
                )
                .map_err(trackly_infra::error_conversions::map_rusqlite)?;
                Ok(())
            })
            .await
            .unwrap();
    }
    // Без закреплений: по последнему сообщению, новые выше.
    assert_eq!(list_ids(&w, &w.ck_a).await, vec![r3, r2, r1]);
    // Закрепили самую старую — она первая, остальные по порядку.
    assert_eq!(pin(&w, &w.ck_a, r1, true).await.0, StatusCode::OK);
    assert_eq!(list_ids(&w, &w.ck_a).await, vec![r1, r3, r2]);
    // Закрепили ещё r2: оба закреплённых впереди, внутри — по последнему сообщению.
    assert_eq!(pin(&w, &w.ck_a, r2, true).await.0, StatusCode::OK);
    assert_eq!(list_ids(&w, &w.ck_a).await, vec![r2, r1, r3]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn im_pin_works_for_member_who_left() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Общая", &[w.b]).await;
    let (st, left) = post(
        &w.ctx,
        "im_leave",
        &w.ck_b,
        json!({ "conversationId": conv }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{left}");
    assert_eq!(left["readOnly"], json!(true));
    let (st, body) = pin(&w, &w.ck_b, conv, true).await;
    assert_eq!(st, StatusCode::OK, "закрепление не запись в беседу: {body}");
    assert_eq!(body["pinnedCount"], json!(1));
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pinned_table_message_preview_lists_cells() {
    let w = world().await;
    let conv = seed_room(&w.ctx, w.a, "Склад", &[w.b]).await;
    let (st, r) = post(
        &w.ctx,
        "im_send",
        &w.ck_a,
        json!({ "conversationId": conv, "clientMsgId": "pt-0001",
                "doc": table_doc(&[&["Картридж", "CE285A"], &["Кол-во", "2 шт."]]) }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (st, r) = post(
        &w.ctx,
        "im_message_pin",
        &w.ck_a,
        json!({ "conversationId": conv, "messageId": r["message"]["id"] }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (st, body) = post(&w.ctx, "im_list", &w.ck_b, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    let c = body["conversations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == json!(conv))
        .expect("беседа");
    assert_eq!(
        c["pinnedMessage"]["preview"],
        json!("Картридж · CE285A · Кол-во · 2 шт."),
        "{c}"
    );
}
