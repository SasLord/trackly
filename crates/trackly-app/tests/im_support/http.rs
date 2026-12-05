//! HTTP-помощники для тестов IM на уровне маршрутов (Phase 47-10).
//! Каждый ответ обязан быть JSON: SPA-fallback отдаёт 200 index.html для
//! неподключённых путей, поэтому проверка content-type — часть теста.
#![allow(dead_code)]

use axum::body::Body;
use axum::http::{header, Request, StatusCode};
use serde_json::Value;
use tower::ServiceExt;

use trackly_app::context::AppCtx;
use trackly_app::http::build_router;
use trackly_app::server::rusqlite_session_store::RusqliteSessionStore;

pub fn app(ctx: &AppCtx) -> axum::Router {
    build_router(
        ctx,
        RusqliteSessionStore::new(ctx.writer.clone(), ctx.readers.clone()),
    )
}

/// POST `/api/v1/{name}` с cookie сессии; возвращает статус и JSON-тело.
pub async fn post(ctx: &AppCtx, name: &str, cookie: &str, body: Value) -> (StatusCode, Value) {
    let res = app(ctx)
        .oneshot(
            Request::builder()
                .method("POST")
                .uri(format!("/api/v1/{name}"))
                .header("content-type", "application/json")
                .header("cookie", cookie)
                .body(Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let ct = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .to_string();
    let bytes = axum::body::to_bytes(res.into_body(), 4 * 1024 * 1024)
        .await
        .unwrap();
    assert!(
        ct.contains("application/json"),
        "{name}: ожидался JSON, получен {ct:?} (spa_fallback?)"
    );
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

/// Прямая правка `joined_at_utc` (для проверки порядка преемников).
pub async fn set_joined(ctx: &AppCtx, conv: i64, user: i64, ts: i64) {
    ctx.writer
        .execute(move |conn| {
            conn.execute(
                "UPDATE im_members SET joined_at_utc = ?3 WHERE conversation_id = ?1 AND user_id = ?2",
                rusqlite::params![conv, user, ts],
            )
            .map_err(trackly_infra::error_conversions::map_rusqlite)?;
            Ok(())
        })
        .await
        .unwrap();
}
