//! Общий мир для тестов стирания и удаления чужого сообщения (Фаза 52-07).
//! Имена вымышленные: «Иванов И.И.» - администратор (не участник комнаты),
//! «Петров П.П.» - автор, «Сидорова А.В.» - участник; комната «Отдел снабжения».
#![allow(dead_code)]

use axum::http::StatusCode;
use serde_json::{json, Value};

use trackly_app::context::AppCtx;
use trackly_core::auth::Role;
use trackly_infra::error_conversions::map_rusqlite;

use super::im_support::http::post;
use super::im_support::{build_ctx, cookie, seed_room, seed_user};

pub struct World {
    pub ctx: AppCtx,
    pub _dir: tempfile::TempDir,
    pub admin: i64,
    pub author: i64,
    pub peer: i64,
    pub ck_admin: String,
    pub ck_author: String,
    pub ck_peer: String,
    pub conv: i64,
}

pub async fn world() -> World {
    let (ctx, dir) = build_ctx().await;
    let admin = seed_user(&ctx, "cm_admin", "Иванов И.И.", "admin").await;
    let author = seed_user(&ctx, "cm_author", "Петров П.П.", "employee").await;
    let peer = seed_user(&ctx, "cm_peer", "Сидорова А.В.", "employee").await;
    let conv = seed_room(&ctx, author, "Отдел снабжения", &[peer]).await;
    World {
        ck_admin: cookie(&ctx, admin, Role::Admin).await,
        ck_author: cookie(&ctx, author, Role::Employee).await,
        ck_peer: cookie(&ctx, peer, Role::Employee).await,
        ctx,
        _dir: dir,
        admin,
        author,
        peer,
        conv,
    }
}

/// Отправка текстового сообщения; возвращает сообщение из ответа.
pub async fn send(
    w: &World,
    ck: &str,
    conv: i64,
    cid: &str,
    text: &str,
    reply: Option<i64>,
) -> Value {
    let (st, r) = post(
        &w.ctx,
        "im_send",
        ck,
        json!({ "conversationId": conv, "clientMsgId": cid, "text": text, "replyToId": reply }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["message"].clone()
}

/// Удаление сообщения автором через обычный маршрут.
pub async fn author_delete(w: &World, conv: i64, mid: i64) {
    let (st, r) = post(
        &w.ctx,
        "im_delete",
        &w.ck_author,
        json!({ "conversationId": conv, "messageId": mid }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
}

pub async fn mode_on(w: &World) {
    let (st, r) = post(
        &w.ctx,
        "chatmod_mode_set",
        &w.ck_admin,
        json!({ "enabled": true }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    assert_eq!(r["active"], json!(true), "{r}");
}

pub async fn purge(w: &World, ck: &str, conv: i64, mid: i64) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "chatmod_message_purge",
        ck,
        json!({ "conversationId": conv, "messageId": mid }),
    )
    .await
}

pub async fn admin_delete(w: &World, ck: &str, conv: i64, mid: i64) -> (StatusCode, Value) {
    post(
        &w.ctx,
        "chatmod_message_delete",
        ck,
        json!({ "conversationId": conv, "messageId": mid }),
    )
    .await
}

pub async fn history(w: &World, ck: &str, conv: i64) -> Vec<Value> {
    let (st, r) = post(
        &w.ctx,
        "im_history",
        ck,
        json!({ "conversationId": conv, "limit": 200 }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{r}");
    r["messages"].as_array().cloned().unwrap_or_default()
}

pub async fn sql_i64(w: &World, sql: &'static str, p: Vec<i64>) -> i64 {
    w.ctx
        .writer
        .execute(move |conn| {
            conn.query_row(sql, rusqlite::params_from_iter(p), |r| r.get::<_, i64>(0))
                .map_err(map_rusqlite)
        })
        .await
        .expect("sql_i64")
}

pub async fn sql_string(w: &World, sql: &'static str, p: Vec<i64>) -> String {
    w.ctx
        .writer
        .execute(move |conn| {
            conn.query_row(sql, rusqlite::params_from_iter(p), |r| {
                r.get::<_, String>(0)
            })
            .map_err(map_rusqlite)
        })
        .await
        .expect("sql_string")
}

pub async fn exec(w: &World, sql: &'static str, p: Vec<i64>) {
    w.ctx
        .writer
        .execute(move |conn| {
            conn.execute(sql, rusqlite::params_from_iter(p))
                .map_err(map_rusqlite)
        })
        .await
        .expect("exec");
}

/// Строки журнала модерации с действием `action`: (conversation_id, mode_id, via, detail_json).
pub async fn log_rows(
    w: &World,
    action: &'static str,
) -> Vec<(Option<i64>, Option<String>, String, String)> {
    w.ctx
        .writer
        .execute(move |conn| {
            let mut st = conn
                .prepare(
                    "SELECT conversation_id, mode_id, via, COALESCE(detail_json, '') \
                     FROM im_moderation_log WHERE action = ?1 ORDER BY id",
                )
                .map_err(map_rusqlite)?;
            let rows = st
                .query_map([action], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))
                })
                .map_err(map_rusqlite)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(map_rusqlite)
        })
        .await
        .expect("log rows")
}

pub async fn log_count(w: &World) -> i64 {
    sql_i64(w, "SELECT COUNT(*) FROM im_moderation_log", vec![]).await
}
