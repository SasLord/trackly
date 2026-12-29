//! Общий мир тестов чата заявок на модели `im_*` (Фаза 56). Имена вымышленные.
//!
//! Подключающий файл объявляет рядом `mod chat_support;` и `mod im_support;`.
#![allow(dead_code)]

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::{request_chat, request_chat_backfill};

use super::chat_support::{add_participant, seed_request};
use super::im_support::http::post;
use super::im_support::{build_ctx, cookie, seed_user};

pub struct Person {
    pub id: i64,
    pub name: &'static str,
    pub ck: String,
}

pub struct World {
    pub ctx: AppCtx,
    pub _dir: tempfile::TempDir,
    pub admin: Person,
    pub manager: Person,
    pub manager2: Person,
    /// Автор заявки, сотрудник.
    pub author: Person,
    /// Участник заявки, сотрудник.
    pub participant: Person,
    /// Действующий сотрудник без доступа к заявке.
    pub outsider: Person,
    /// Системный «Администратор» десктопа (заведён миграцией).
    pub system: Person,
    /// Открытая заявка на ремонт.
    pub request: i64,
    pub conv: i64,
}

async fn person(ctx: &AppCtx, login: &str, name: &'static str, role: Role) -> Person {
    let id = seed_user(ctx, login, name, role.as_str()).await;
    Person {
        id,
        name,
        ck: cookie(ctx, id, role).await,
    }
}

pub async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    ready(&ctx).await;
    let admin = person(&ctx, "rc_admin", "Иванов И.И.", Role::Admin).await;
    let manager = person(&ctx, "rc_manager", "Петров П.П.", Role::Manager).await;
    let manager2 = person(&ctx, "rc_manager2", "Волков В.В.", Role::Manager).await;
    let author = person(&ctx, "rc_author", "Сидоров С.С.", Role::Employee).await;
    let participant = person(&ctx, "rc_part", "Орлов О.О.", Role::Employee).await;
    let outsider = person(&ctx, "rc_out", "Белов Б.Б.", Role::Employee).await;
    let system_id = system_user_id(&ctx);
    let system = Person {
        id: system_id,
        name: "Администратор",
        ck: cookie(&ctx, system_id, Role::Admin).await,
    };
    let request = seed_request(&ctx, author.id, "repair", "open").await;
    add_participant(&ctx, request, participant.id).await;
    let conv = request_conv(&ctx, request).await;
    World {
        ctx,
        _dir: dir,
        admin,
        manager,
        manager2,
        author,
        participant,
        outsider,
        system,
        request,
        conv,
    }
}

pub fn system_user_id(ctx: &AppCtx) -> i64 {
    ctx.readers
        .acquire()
        .query_row("SELECT id FROM users WHERE is_system = 1", [], |r| r.get(0))
        .expect("системная запись")
}

/// Чат заявок уже на новой модели: перенос выполнил сам запуск.
pub async fn ready(ctx: &AppCtx) {
    let done = request_chat::migrated_flag_on(&ctx.readers.acquire()).expect("признак");
    assert!(done, "запуск не перенёс переписку заявок");
}

/// Состояние «перенос не прошёл»: признака нет, остальное на месте.
pub async fn unmigrate(ctx: &AppCtx) {
    ctx.writer
        .execute(|conn| {
            let sql = "DELETE FROM app_settings WHERE key = 'request_chat_im_migrated'";
            conn.execute(sql, []).map_err(map_rusqlite)
        })
        .await
        .expect("признак снят");
}

/// Перенос старой переписки, засеянной уже после запуска: снимает признак и повторяет то
/// же, что делает запуск.
pub async fn migrate_seeded(ctx: &AppCtx) {
    unmigrate(ctx).await;
    let now = ctx.clock.unix_seconds();
    ctx.writer
        .execute(move |conn| {
            let tx = conn.transaction().map_err(map_rusqlite)?;
            request_chat_backfill::run_on(&tx, now)?;
            tx.commit().map_err(map_rusqlite)
        })
        .await
        .expect("перенос чата заявок");
}

/// Беседа заявки: существующая или заведённая боевым кодом.
pub async fn request_conv(ctx: &AppCtx, request_id: i64) -> i64 {
    let now = ctx.clock.unix_seconds();
    ctx.writer
        .execute(move |conn| {
            let author: i64 = conn
                .query_row(
                    "SELECT requested_by_user_id FROM requests WHERE id = ?1",
                    [request_id],
                    |r| r.get(0),
                )
                .map_err(map_rusqlite)?;
            request_chat::ensure_conversation_on(conn, request_id, author, now)?;
            request_chat::conversation_id_on(conn, request_id)
        })
        .await
        .expect("беседа заявки")
        .expect("беседы нет")
}

pub async fn set_status(ctx: &AppCtx, request_id: i64, status: &'static str) {
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE requests SET status = ?2 WHERE id = ?1",
                rusqlite::params![request_id, status],
            )
            .map_err(map_rusqlite)
        })
        .await
        .expect("статус заявки");
}

pub async fn send(ctx: &AppCtx, ck: &str, conv: i64, cid: &str, text: &str) -> (StatusCode, Value) {
    post(
        ctx,
        "im_send",
        ck,
        json!({ "conversationId": conv, "clientMsgId": cid, "text": text }),
    )
    .await
}

/// Успешная отправка; возвращает id сообщения.
pub async fn sent(ctx: &AppCtx, ck: &str, conv: i64, cid: &str, text: &str) -> i64 {
    let (st, r) = send(ctx, ck, conv, cid, text).await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["message"]["id"].as_i64().expect("id сообщения")
}

pub async fn react(
    ctx: &AppCtx,
    ck: &str,
    conv: i64,
    mid: i64,
    emoji: &str,
    present: bool,
) -> (StatusCode, Value) {
    post(
        ctx,
        "im_react",
        ck,
        json!({ "conversationId": conv, "messageId": mid, "emoji": emoji, "present": present }),
    )
    .await
}

pub async fn edit(ctx: &AppCtx, ck: &str, conv: i64, mid: i64, text: &str) -> (StatusCode, Value) {
    post(
        ctx,
        "im_edit",
        ck,
        json!({ "conversationId": conv, "messageId": mid, "text": text }),
    )
    .await
}

pub async fn delete(ctx: &AppCtx, ck: &str, conv: i64, mid: i64) -> (StatusCode, Value) {
    post(
        ctx,
        "im_delete",
        ck,
        json!({ "conversationId": conv, "messageId": mid }),
    )
    .await
}
