//! Непрочитанные реакции (Phase 51-10; ALR-02, ALR-08, ALR-11; D-07, D-08, D-13, D-31).
//! Имена вымышленные.

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_app::services::im_hub::ImSignal;
use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;

mod im_support;
use im_support::http::post;
use im_support::{build_ctx, cookie, drain, seed_room, seed_user, table_doc};

struct World {
    ctx: AppCtx,
    _dir: tempfile::TempDir,
    ivanov: i64,
    petrov: i64,
    conv: i64,
    ck_i: String,
    ck_p: String,
}

async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let ivanov = seed_user(&ctx, "ru_ivanov", "Иванов И.И.", "employee").await;
    let petrov = seed_user(&ctx, "ru_petrov", "Петров П.П.", "employee").await;
    let conv = seed_room(&ctx, ivanov, "Общая", &[petrov]).await;
    World {
        ck_i: cookie(&ctx, ivanov, Role::Employee).await,
        ck_p: cookie(&ctx, petrov, Role::Employee).await,
        ctx,
        _dir: dir,
        ivanov,
        petrov,
        conv,
    }
}

async fn send(w: &World, ck: &str, cid: &str, text: &str) -> i64 {
    let (st, r) = post(
        &w.ctx,
        "im_send",
        ck,
        json!({ "conversationId": w.conv, "clientMsgId": cid, "text": text }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["message"]["id"].as_i64().unwrap()
}

async fn react(w: &World, ck: &str, mid: i64, emoji: &str, present: bool) {
    let (st, r) = post(
        &w.ctx,
        "im_react",
        ck,
        json!({ "conversationId": w.conv, "messageId": mid, "emoji": emoji, "present": present }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
}

async fn unread_list(w: &World, ck: &str, conv: Option<i64>) -> Vec<Value> {
    let body = match conv {
        Some(c) => json!({ "conversationId": c }),
        None => json!({}),
    };
    let (st, r) = post(&w.ctx, "im_reactions_unread", ck, body).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["items"].as_array().expect("items").clone()
}

async fn conv_count(w: &World, ck: &str) -> i64 {
    let (st, body) = post(&w.ctx, "im_list", ck, json!({})).await;
    assert_eq!(st, StatusCode::OK, "{body}");
    body["conversations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == w.conv)
        .expect("беседа")["unreadReactionCount"]
        .as_i64()
        .expect("поле unreadReactionCount")
}

async fn seen(w: &World, ck: &str, conv: i64, ids: Value) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_reactions_seen",
        ck,
        json!({ "conversationId": conv, "messageIds": ids }),
    )
    .await
}

fn reaction_scopes(sigs: &[ImSignal]) -> usize {
    sigs.iter()
        .filter(|s| matches!(s, ImSignal::StateChanged { scope, .. } if scope == "reaction"))
        .count()
}

#[tokio::test(flavor = "multi_thread")]
async fn u1_foreign_reaction_creates_unread_and_targeted_signal() {
    let w = world().await;
    let mid = send(&w, &w.ck_i, "c1", "Привет").await;
    let mut rx_i = w.ctx.im_hub.subscribe(w.ivanov);
    let mut rx_p = w.ctx.im_hub.subscribe(w.petrov);
    react(&w, &w.ck_p, mid, "👍", true).await;
    assert_eq!(conv_count(&w, &w.ck_i).await, 1);
    let items = unread_list(&w, &w.ck_i, Some(w.conv)).await;
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["messageId"], mid);
    assert_eq!(items[0]["reactorFullName"], "Петров П.П.");
    assert_eq!(items[0]["emoji"], "👍");
    assert_eq!(items[0]["messagePreview"], "Привет");
    assert_eq!(reaction_scopes(&drain(&mut rx_i)), 1);
    assert_eq!(reaction_scopes(&drain(&mut rx_p)), 0, "реактору не шлётся");
    // Реактор свою реакцию как непрочитанную не видит.
    assert_eq!(conv_count(&w, &w.ck_p).await, 0);
    assert!(unread_list(&w, &w.ck_p, None).await.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn u2_self_reaction_is_not_unread() {
    let w = world().await;
    let mid = send(&w, &w.ck_i, "c1", "Моё").await;
    let mut rx_i = w.ctx.im_hub.subscribe(w.ivanov);
    react(&w, &w.ck_i, mid, "👍", true).await;
    assert_eq!(conv_count(&w, &w.ck_i).await, 0);
    assert!(unread_list(&w, &w.ck_i, None).await.is_empty());
    assert_eq!(reaction_scopes(&drain(&mut rx_i)), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn u3_removing_reaction_erases_unread() {
    let w = world().await;
    let mid = send(&w, &w.ck_i, "c1", "Привет").await;
    react(&w, &w.ck_p, mid, "👍", true).await;
    assert_eq!(conv_count(&w, &w.ck_i).await, 1);
    let mut rx_i = w.ctx.im_hub.subscribe(w.ivanov);
    react(&w, &w.ck_p, mid, "👍", false).await;
    assert_eq!(conv_count(&w, &w.ck_i).await, 0);
    assert!(unread_list(&w, &w.ck_i, None).await.is_empty());
    assert_eq!(reaction_scopes(&drain(&mut rx_i)), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn u4_repeat_reaction_does_not_duplicate() {
    let w = world().await;
    let mid = send(&w, &w.ck_i, "c1", "Привет").await;
    react(&w, &w.ck_p, mid, "👍", true).await;
    react(&w, &w.ck_p, mid, "👍", true).await;
    assert_eq!(unread_list(&w, &w.ck_i, None).await.len(), 1);
    react(&w, &w.ck_p, mid, "❤️", true).await;
    // Две строки (две реакции), но одно сообщение.
    assert_eq!(unread_list(&w, &w.ck_i, None).await.len(), 2);
    assert_eq!(conv_count(&w, &w.ck_i).await, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn u5_seen_erases_only_own_and_rejects_foreign() {
    let w = world().await;
    let m1 = send(&w, &w.ck_i, "c1", "Один").await;
    let m2 = send(&w, &w.ck_i, "c2", "Два").await;
    let mp = send(&w, &w.ck_p, "c3", "Чужое").await;
    react(&w, &w.ck_p, m1, "👍", true).await;
    react(&w, &w.ck_p, m2, "👍", true).await;
    let mut rx_i = w.ctx.im_hub.subscribe(w.ivanov);
    let mut rx_p = w.ctx.im_hub.subscribe(w.petrov);
    // Сообщение Петрова: у Иванова оно «чужое» -> 404, ничего не стёрто.
    let (st, _) = seen(&w, &w.ck_i, w.conv, json!([m1, mp])).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    assert_eq!(unread_list(&w, &w.ck_i, None).await.len(), 2);
    // Беседа вне доступа -> 404.
    let (st, _) = seen(&w, &w.ck_i, 9999, json!([m1])).await;
    assert_eq!(st, StatusCode::NOT_FOUND);
    // Потолок 200 id -> 400.
    let many: Vec<i64> = (1..=201).collect();
    let (st, _) = seen(&w, &w.ck_i, w.conv, json!(many)).await;
    assert_eq!(st, StatusCode::BAD_REQUEST);
    drain(&mut rx_i);
    // Штатный вызов: стирается только m1, сигнал только себе.
    let (st, r) = seen(&w, &w.ck_i, w.conv, json!([m1])).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let left = unread_list(&w, &w.ck_i, None).await;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0]["messageId"], m2);
    assert_eq!(reaction_scopes(&drain(&mut rx_i)), 1);
    assert_eq!(reaction_scopes(&drain(&mut rx_p)), 0);
    // Повтор идемпотентен и тихий.
    let (st, _) = seen(&w, &w.ck_i, w.conv, json!([m1])).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(reaction_scopes(&drain(&mut rx_i)), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn u6_deleting_message_erases_unread() {
    let w = world().await;
    let mid = send(&w, &w.ck_i, "c1", "Привет").await;
    react(&w, &w.ck_p, mid, "👍", true).await;
    assert_eq!(conv_count(&w, &w.ck_i).await, 1);
    let (st, r) = post(
        &w.ctx,
        "im_delete",
        &w.ck_i,
        json!({ "conversationId": w.conv, "messageId": mid }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(conv_count(&w, &w.ck_i).await, 0);
    assert!(unread_list(&w, &w.ck_i, None).await.is_empty());
    let rows: i64 = w
        .ctx
        .writer
        .execute(move |conn| {
            conn.query_row(
                "SELECT COUNT(*) FROM im_reaction_unread WHERE message_id = ?1",
                [mid],
                |r| r.get(0),
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("sql");
    assert_eq!(rows, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn u7_message_outside_visibility_window_is_not_listed() {
    let w = world().await;
    let mid = send(&w, &w.ck_i, "c1", "Привет").await;
    react(&w, &w.ck_p, mid, "👍", true).await;
    assert_eq!(unread_list(&w, &w.ck_i, None).await.len(), 1);
    // Окно видимости владельца сдвигается за сообщение.
    let (conv, ivanov) = (w.conv, w.ivanov);
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE im_members SET visible_from_seq = (SELECT last_seq + 1 FROM im_conversations WHERE id = ?1) \
                 WHERE conversation_id = ?1 AND user_id = ?2",
                [conv, ivanov],
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("sql");
    assert!(unread_list(&w, &w.ck_i, None).await.is_empty());
    assert_eq!(conv_count(&w, &w.ck_i).await, 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn u8_accounting_ignores_notif_reactions_pref() {
    let w = world().await;
    // Владелец выключает «Уведомлять о реакциях» - учёт идёт всё равно (D-31).
    let (st, r) = post(
        &w.ctx,
        "link_prefs_set",
        &w.ck_i,
        json!({ "notifReactions": false }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let mid = send(&w, &w.ck_i, "c1", "Привет").await;
    react(&w, &w.ck_p, mid, "👍", true).await;
    assert_eq!(conv_count(&w, &w.ck_i).await, 1);
    assert_eq!(unread_list(&w, &w.ck_i, None).await.len(), 1);
    // Заглушение беседы тоже не влияет на учёт (D-09).
    let (st, r) = post(
        &w.ctx,
        "im_mute",
        &w.ck_i,
        json!({ "conversationId": w.conv, "muted": true }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(conv_count(&w, &w.ck_i).await, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn u9_list_and_sync_expose_unread_reaction_count() {
    let w = world().await;
    let mid = send(&w, &w.ck_i, "c1", "Привет").await;
    react(&w, &w.ck_p, mid, "👍", true).await;
    assert_eq!(conv_count(&w, &w.ck_i).await, 1);
    let (st, body) = post(
        &w.ctx,
        "im_sync",
        &w.ck_i,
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
    assert_eq!(c["conversation"]["unreadReactionCount"], 1, "{body}");
}

#[tokio::test(flavor = "multi_thread")]
async fn u10_table_message_preview_lists_cells() {
    let w = world().await;
    let (st, r) = post(
        &w.ctx,
        "im_send",
        &w.ck_i,
        json!({ "conversationId": w.conv, "clientMsgId": "ru-t001",
                "doc": table_doc(&[&["Картридж", "CE285A"]]) }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    react(
        &w,
        &w.ck_p,
        r["message"]["id"].as_i64().unwrap(),
        "👍",
        true,
    )
    .await;
    let items = unread_list(&w, &w.ck_i, Some(w.conv)).await;
    assert_eq!(items.len(), 1, "{items:?}");
    let text = items[0].to_string();
    assert!(text.contains("Картридж · CE285A"), "{text}");
}
