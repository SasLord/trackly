//! Маршруты чата заявки `request_chat_*` (Фаза 56, план 38) ленты `requests_feed`
//! и поиска `requests_search` (Фаза 57). Обработчики тонкие:
//! `session_identity` и общий `build_request_chat_*` из `tauri_cmds/request_chat.rs`.
//! Доступ проверяет `RequestChatService`. Прокси Link пропускает их точным списком
//! `REQUESTS_ALLOWED`.

use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};
use tower_sessions::Session;

use crate::context::AppCtx;
use crate::dto::request_chat::{
    RequestChatEventsDto, RequestChatEventsReadRequestDto, RequestChatMuteRequestDto,
    RequestChatOpenDto, RequestChatPeopleDto, RequestChatRefDto, RequestChatSearchRequestDto,
    RequestChatSearchResponseDto, RequestChatUnreadDto, RequestsFeedDto, RequestsFeedRequestDto,
    RequestsSearchDto, RequestsSearchRequestDto,
};
use crate::error_axum::AppErrorResponse;
use crate::http::auth::session_identity;
use crate::tauri_cmds::request_chat as cmds;

pub async fn handler_open(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<RequestChatRefDto>,
) -> Result<Json<RequestChatOpenDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_request_chat_open(&ctx, &who, p).await?))
}

pub async fn handler_events(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<RequestChatRefDto>,
) -> Result<Json<RequestChatEventsDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_request_chat_events(&ctx, &who, p).await?))
}

pub async fn handler_events_read(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<RequestChatEventsReadRequestDto>,
) -> Result<Json<()>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    cmds::build_request_chat_events_read(&ctx, &who, p).await?;
    Ok(Json(()))
}

pub async fn handler_unread(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<RequestChatUnreadDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_request_chat_unread(&ctx, &who).await?))
}

pub async fn handler_search(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<RequestChatSearchRequestDto>,
) -> Result<Json<RequestChatSearchResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_request_chat_search(&ctx, &who, p).await?))
}

pub async fn handler_people(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<RequestChatRefDto>,
) -> Result<Json<RequestChatPeopleDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_request_chat_people(&ctx, &who, p).await?))
}

pub async fn handler_mute(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<RequestChatMuteRequestDto>,
) -> Result<Json<()>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    cmds::build_request_chat_mute(&ctx, &who, p).await?;
    Ok(Json(()))
}

pub async fn handler_feed(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<RequestsFeedRequestDto>,
) -> Result<Json<RequestsFeedDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_requests_feed(&ctx, &who, p).await?))
}

pub async fn handler_requests_search(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<RequestsSearchRequestDto>,
) -> Result<Json<RequestsSearchDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_requests_search(&ctx, &who, p).await?))
}

pub fn router() -> Router<AppCtx> {
    Router::new()
        .route("/api/v1/request_chat_open", post(handler_open))
        .route("/api/v1/request_chat_events", post(handler_events))
        .route(
            "/api/v1/request_chat_events_read",
            post(handler_events_read),
        )
        .route("/api/v1/request_chat_unread", post(handler_unread))
        .route("/api/v1/request_chat_search", post(handler_search))
        .route("/api/v1/request_chat_people", post(handler_people))
        .route("/api/v1/request_chat_mute", post(handler_mute))
        .route("/api/v1/requests_feed", post(handler_feed))
        .route("/api/v1/requests_search", post(handler_requests_search))
}
