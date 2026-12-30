//! Команды чата заявки `request_chat_*` (Фаза 56, план 38) ленты `requests_feed`
//! и поиска `requests_search` (Фаза 57).
//!
//! `build_request_chat_*` - общие хелперы двух транспортов: их вызывают и команды ниже, и
//! обработчики `http/request_chat.rs`. Проверки прав здесь нет намеренно: доступ к заявке
//! проверяет `RequestChatService` по БД, посторонний получает `NotFound`.
//!
//! Аргументы команд плоские: клиент шлёт одни и те же ключи обоим транспортам.

use crate::context::AppCtx;
use crate::dto::request_chat::{
    RequestChatEventsDto, RequestChatEventsReadRequestDto, RequestChatMuteRequestDto,
    RequestChatOpenDto, RequestChatPeopleDto, RequestChatRefDto, RequestChatSearchRequestDto,
    RequestChatSearchResponseDto, RequestChatUnreadDto, RequestsFeedCursorDto, RequestsFeedDto,
    RequestsFeedRequestDto, RequestsSearchDto, RequestsSearchRequestDto,
};
use crate::tauri_cmds::users::resolve_tauri_identity;
use trackly_core::auth::Identity;
use trackly_core::error::AppError;

pub async fn build_request_chat_open(
    ctx: &AppCtx,
    caller: &Identity,
    req: RequestChatRefDto,
) -> Result<RequestChatOpenDto, AppError> {
    ctx.request_chat.open(caller, req.request_id).await
}

pub async fn build_request_chat_events(
    ctx: &AppCtx,
    caller: &Identity,
    req: RequestChatRefDto,
) -> Result<RequestChatEventsDto, AppError> {
    ctx.request_chat.events(caller, req.request_id).await
}

pub async fn build_request_chat_events_read(
    ctx: &AppCtx,
    caller: &Identity,
    req: RequestChatEventsReadRequestDto,
) -> Result<(), AppError> {
    ctx.request_chat
        .events_read(caller, req.request_id, req.up_to_audit_id)
        .await
}

pub async fn build_request_chat_unread(
    ctx: &AppCtx,
    caller: &Identity,
) -> Result<RequestChatUnreadDto, AppError> {
    ctx.request_chat.unread(caller).await
}

pub async fn build_request_chat_search(
    ctx: &AppCtx,
    caller: &Identity,
    req: RequestChatSearchRequestDto,
) -> Result<RequestChatSearchResponseDto, AppError> {
    ctx.request_chat.search(caller, &req).await
}

pub async fn build_request_chat_people(
    ctx: &AppCtx,
    caller: &Identity,
    req: RequestChatRefDto,
) -> Result<RequestChatPeopleDto, AppError> {
    ctx.request_chat.people(caller, req.request_id).await
}

pub async fn build_request_chat_mute(
    ctx: &AppCtx,
    caller: &Identity,
    req: RequestChatMuteRequestDto,
) -> Result<(), AppError> {
    ctx.request_chat
        .mute(caller, req.request_id, req.muted)
        .await
}

pub async fn build_requests_feed(
    ctx: &AppCtx,
    caller: &Identity,
    req: RequestsFeedRequestDto,
) -> Result<RequestsFeedDto, AppError> {
    ctx.request_chat.feed(caller, req).await
}

pub async fn build_requests_search(
    ctx: &AppCtx,
    caller: &Identity,
    req: RequestsSearchRequestDto,
) -> Result<RequestsSearchDto, AppError> {
    ctx.request_chat.search_requests(caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn request_chat_open(
    state: tauri::State<'_, AppCtx>,
    request_id: i32,
) -> Result<RequestChatOpenDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = RequestChatRefDto {
        request_id: i64::from(request_id),
    };
    build_request_chat_open(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn request_chat_events(
    state: tauri::State<'_, AppCtx>,
    request_id: i32,
) -> Result<RequestChatEventsDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = RequestChatRefDto {
        request_id: i64::from(request_id),
    };
    build_request_chat_events(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn request_chat_events_read(
    state: tauri::State<'_, AppCtx>,
    request_id: i32,
    up_to_audit_id: i32,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = RequestChatEventsReadRequestDto {
        request_id: i64::from(request_id),
        up_to_audit_id: i64::from(up_to_audit_id),
    };
    build_request_chat_events_read(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn request_chat_unread(
    state: tauri::State<'_, AppCtx>,
) -> Result<RequestChatUnreadDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_request_chat_unread(state.inner(), &caller).await
}

#[tauri::command]
#[specta::specta]
pub async fn request_chat_search(
    state: tauri::State<'_, AppCtx>,
    query: String,
    before_id: Option<i32>,
    limit: Option<i32>,
) -> Result<RequestChatSearchResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = RequestChatSearchRequestDto {
        query,
        before_id: before_id.map(i64::from),
        limit: limit.map(i64::from),
    };
    build_request_chat_search(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn request_chat_people(
    state: tauri::State<'_, AppCtx>,
    request_id: i32,
) -> Result<RequestChatPeopleDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = RequestChatRefDto {
        request_id: i64::from(request_id),
    };
    build_request_chat_people(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn request_chat_mute(
    state: tauri::State<'_, AppCtx>,
    request_id: i32,
    muted: bool,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = RequestChatMuteRequestDto {
        request_id: i64::from(request_id),
        muted,
    };
    build_request_chat_mute(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn requests_feed(
    state: tauri::State<'_, AppCtx>,
    group: String,
    cursor: Option<RequestsFeedCursorDto>,
    limit: Option<i32>,
    request_ids: Option<Vec<i32>>,
) -> Result<RequestsFeedDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = RequestsFeedRequestDto {
        group,
        cursor,
        limit: limit.map(i64::from),
        request_ids: request_ids.map(|ids| ids.into_iter().map(i64::from).collect()),
    };
    build_requests_feed(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn requests_search(
    state: tauri::State<'_, AppCtx>,
    query: String,
    cursor: Option<RequestsFeedCursorDto>,
    limit: Option<i32>,
    include_ad_register: Option<bool>,
) -> Result<RequestsSearchDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = RequestsSearchRequestDto {
        query,
        cursor,
        limit: limit.map(i64::from),
        include_ad_register,
    };
    build_requests_search(state.inner(), &caller, req).await
}
