//! Операции в беседе заявки: закреп и упоминания (Фаза 56-05, D-12, D-14, D-30).
//! Имена вымышленные.

use axum::http::StatusCode;
use rusqlite::OptionalExtension;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_app::dto::im::ImMessagePinRequestDto;
use trackly_core::auth::Role;
use trackly_core::error::AppError;

mod chat_support;
mod im_support;
mod request_chat_support;
use chat_support::ident;
use im_support::count_messages;
use im_support::http::post;
use request_chat_support::{delete, edit, react, ready, send, sent, set_status, world, World};

async fn pin(w: &World, ck: &str, mid: Option<i64>) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_message_pin",
        ck,
        json!({ "conversationId": w.conv, "messageId": mid }),
    )
    .await
}

/// (id закреплённого, кто закрепил) из базы.
fn pinned(ctx: &AppCtx, conv: i64) -> (Option<i64>, Option<i64>) {
    ctx.readers
        .acquire()
        .query_row(
            "SELECT pinned_message_id, pinned_by_user_id FROM im_conversations WHERE id = ?1",
            [conv],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .expect("закреп")
        .expect("беседа")
}

fn mention(attrs: Value) -> String {
    json!({"v": 1, "doc": {"type": "doc", "content": [
        {"type": "paragraph", "content": [{"type": "mention", "attrs": attrs}]}]}})
    .to_string()
}

fn mention_user(id: i64, label: &str) -> String {
    mention(json!({ "kind": "user", "userId": id, "label": label }))
}

fn mention_all() -> String {
    mention(json!({ "kind": "all", "label": "все" }))
}

async fn send_doc(w: &World, ck: &str, cid: &str, doc: &str) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_send",
        ck,
        json!({ "conversationId": w.conv, "clientMsgId": cid, "doc": doc }),
    )
    .await
}

async fn edit_doc(w: &World, ck: &str, mid: i64, doc: &str) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "im_edit",
        ck,
        json!({ "conversationId": w.conv, "messageId": mid, "doc": doc }),
    )
    .await
}

/// Документ отклонён и при отправке, и при правке; в беседе ничего не изменилось.
async fn assert_doc_rejected(w: &World, ck: &str, tag: &str, doc: &str) -> [String; 2] {
    let mid = sent(&w.ctx, ck, w.conv, &format!("{tag}-own"), "исходный").await;
    let before = count_messages(&w.ctx, w.conv).await;
    let (sst, sr) = send_doc(w, ck, &format!("{tag}-doc"), doc).await;
    let (est, er) = edit_doc(w, ck, mid, doc).await;
    for (name, st, r) in [("send", sst, &sr), ("edit", est, &er)] {
        assert_eq!(st, StatusCode::BAD_REQUEST, "{tag} {name}: {r}");
        assert_eq!(r["details"]["field"], json!("doc"), "{tag} {name}: {r}");
    }
    assert_eq!(count_messages(&w.ctx, w.conv).await, before, "{tag}");
    let body: String = w
        .ctx
        .readers
        .acquire()
        .query_row(
            "SELECT body_text FROM im_messages WHERE id = ?1",
            [mid],
            |r| r.get(0),
        )
        .expect("текст");
    assert_eq!(body, "исходный", "{tag}: правка не прошла");
    [sr.to_string(), er.to_string()]
}

// ---- Закреп (D-14) ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pin_manager_ok() {
    let w = world().await;
    let first = sent(&w.ctx, &w.author.ck, w.conv, "pm-0001", "первое").await;
    let second = sent(&w.ctx, &w.participant.ck, w.conv, "pm-0002", "второе").await;

    let (st, r) = pin(&w, &w.manager.ck, Some(first)).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(pinned(&w.ctx, w.conv), (Some(first), Some(w.manager.id)));

    // Второй закреп заменяет первый: он в беседе один.
    let (st, r) = pin(&w, &w.admin.ck, Some(second)).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(pinned(&w.ctx, w.conv), (Some(second), Some(w.admin.id)));

    // Открепляет не только тот, кто закрепил.
    let (st, r) = pin(&w, &w.manager2.ck, None).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(pinned(&w.ctx, w.conv), (None, None));

    // Системный «Администратор» десктопа (D-30).
    let (st, r) = pin(&w, &w.system.ck, Some(first)).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(pinned(&w.ctx, w.conv), (Some(first), Some(w.system.id)));
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pin_employee_403() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "pe-0001", "своё").await;
    for p in [&w.author, &w.participant] {
        let (st, r) = pin(&w, &p.ck, Some(mid)).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "{}: {r}", p.name);
    }
    assert_eq!(pinned(&w.ctx, w.conv), (None, None));

    let (st, _) = pin(&w, &w.manager.ck, Some(mid)).await;
    assert_eq!(st, StatusCode::OK);
    for p in [&w.author, &w.participant] {
        let (st, r) = pin(&w, &p.ck, None).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "открепить, {}: {r}", p.name);
    }
    assert_eq!(pinned(&w.ctx, w.conv), (Some(mid), Some(w.manager.id)));
    w.ctx.shutdown.cancel();
}

/// Роль берётся из базы, а не из личности вызывающего.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pin_uses_role_from_db() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "pr-0001", "текст").await;
    let req = ImMessagePinRequestDto {
        conversation_id: w.conv,
        message_id: Some(mid),
    };
    let res = w
        .ctx
        .im
        .message_pin(&ident(w.author.id, Role::Admin), &req)
        .await;
    assert!(matches!(res, Err(AppError::Forbidden)), "{res:?}");
    assert_eq!(pinned(&w.ctx, w.conv), (None, None));
    w.ctx
        .im
        .message_pin(&ident(w.manager.id, Role::Employee), &req)
        .await
        .expect("Менеджер по базе");
    assert_eq!(pinned(&w.ctx, w.conv), (Some(mid), Some(w.manager.id)));
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pin_closed_403() {
    let w = world().await;
    let kept = sent(&w.ctx, &w.author.ck, w.conv, "pc-0001", "закреплено").await;
    let other = sent(&w.ctx, &w.author.ck, w.conv, "pc-0002", "другое").await;
    let (st, _) = pin(&w, &w.manager.ck, Some(kept)).await;
    assert_eq!(st, StatusCode::OK);
    for status in ["completed", "rejected", "cancelled"] {
        set_status(&w.ctx, w.request, status).await;
        for p in [&w.manager, &w.admin, &w.system] {
            for mid in [Some(other), None] {
                let (st, r) = pin(&w, &p.ck, mid).await;
                assert_eq!(st, StatusCode::FORBIDDEN, "{status}/{}: {r}", p.name);
            }
        }
    }
    assert_eq!(pinned(&w.ctx, w.conv), (Some(kept), Some(w.manager.id)));
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn pin_outsider_404() {
    let w = world().await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "po-0001", "текст").await;
    for m in [Some(mid), None] {
        let (st, r) = pin(&w, &w.outsider.ck, m).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
    }
    assert_eq!(pinned(&w.ctx, w.conv), (None, None));
    w.ctx.shutdown.cancel();
}

// ---- Упоминания (D-12, D-30) ----

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mention_insiders_ok() {
    let w = world().await;
    let targets = [&w.admin, &w.manager, &w.manager2, &w.author, &w.participant];
    for (n, p) in targets.into_iter().enumerate() {
        // Подпись клиента не доверяется: в сообщение попадает имя из базы.
        let doc = mention_user(p.id, "Подмена");
        let (st, r) = send_doc(&w, &w.author.ck, &format!("mi-{n:04}"), &doc).await;
        assert_eq!(st, StatusCode::OK, "{}: {r}", p.name);
        let body = r["message"]["bodyText"].as_str().expect("текст");
        assert!(body.contains(p.name), "{body}");
        assert!(!body.contains("Подмена"), "{body}");
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mention_all_rejected() {
    let w = world().await;
    for (tag, p) in [
        ("ma-adm", &w.admin),
        ("ma-mgr", &w.manager),
        ("ma-aut", &w.author),
        ("ma-sys", &w.system),
    ] {
        assert_doc_rejected(&w, &p.ck, tag, &mention_all()).await;
    }
    w.ctx.shutdown.cancel();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mention_system_rejected() {
    let w = world().await;
    let doc = mention_user(w.system.id, w.system.name);
    assert_doc_rejected(&w, &w.author.ck, "ms-aut", &doc).await;
    assert_doc_rejected(&w, &w.admin.ck, "ms-adm", &doc).await;
    w.ctx.shutdown.cancel();
}

/// Посторонний, системный и несуществующий получают один и тот же отказ.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn mention_outsider_rejected() {
    let w = world().await;
    let outsider = mention_user(w.outsider.id, w.outsider.name);
    let missing = mention_user(987_654, "Никто");
    let system = mention_user(w.system.id, w.system.name);
    let a = assert_doc_rejected(&w, &w.manager.ck, "mo-out", &outsider).await;
    let b = assert_doc_rejected(&w, &w.manager.ck, "mo-mis", &missing).await;
    let c = assert_doc_rejected(&w, &w.manager.ck, "mo-sys", &system).await;
    assert_eq!(a, b, "по ответу виден посторонний");
    assert_eq!(a, c, "по ответу виден системный");
    w.ctx.shutdown.cancel();
}

// ---- Основа тестов ----

/// `ready` повторяется без вреда, а обычные операции идут через общие маршруты.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn support_world_is_ready_and_repeatable() {
    let w = world().await;
    ready(&w.ctx).await;
    let mid = sent(&w.ctx, &w.author.ck, w.conv, "sw-0001", "текст").await;
    let (st, r) = react(&w.ctx, &w.manager.ck, w.conv, mid, "👍", true).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (st, r) = edit(&w.ctx, &w.author.ck, w.conv, mid, "правка").await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (st, r) = delete(&w.ctx, &w.author.ck, w.conv, mid).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    let (st, r) = send(&w.ctx, &w.outsider.ck, w.conv, "sw-0002", "чужое").await;
    assert_eq!(st, StatusCode::NOT_FOUND, "{r}");
    w.ctx.shutdown.cancel();
}
