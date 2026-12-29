//! Маршруты модерации чата `chatmod_*` (Фаза 52). Хендлеры тонкие: `session_identity`,
//! ключ режима по сеансу (`mod_key`: браузер или Link, D-25) и делегирование в `ImModerationService`; роль
//! Admin проверяет сервис (`authorize ModerateChat`). Tauri-близнецы и общие
//! `build_chatmod_*` - в `tauri_cmds/chat_moderation.rs` (план 52-18); Link-прокси эти имена не пропускает.

use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};
use tower_sessions::Session;

use crate::context::AppCtx;
use crate::dto::chat_moderation::{
    DeletedListRequestDto, DeletedListResponseDto, DeletedShowResponseDto,
    FileDownloadLogRequestDto, MessageRefDto, ModActionResponseDto, ModAuthorAssignRequestDto,
    ModConversationOpenRequestDto, ModConversationOpenResponseDto, ModConversationsListRequestDto,
    ModConversationsListResponseDto, ModHistoryRequestDto, ModHistoryResponseDto,
    ModLogListRequestDto, ModLogListResponseDto, ModMessageInfoResponseDto,
    ModPeopleSearchRequestDto, ModPeopleSearchResponseDto, ModRequestsListRequestDto,
    ModRequestsListResponseDto, ModRevisionsResponseDto, ModRoomArchiveRequestDto,
    ModRoomOpenToAllRequestDto, ModRoomUnarchiveRequestDto, ModRoomsListRequestDto,
    ModRoomsListResponseDto, ModeSetRequestDto, ModeStateDto,
};
use crate::error_axum::AppErrorResponse;
use crate::http::auth::{mod_key, session_identity};
use crate::tauri_cmds::chat_moderation as chatmod_cmds;

pub async fn handler_mode_get(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<ModeStateDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_mode_get(&ctx, &who, key).await?,
    ))
}

pub async fn handler_mode_set(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ModeSetRequestDto>,
) -> Result<Json<ModeStateDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_mode_set(&ctx, &who, key, p).await?,
    ))
}

pub async fn handler_log_list(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ModLogListRequestDto>,
) -> Result<Json<ModLogListResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_log_list(&ctx, &who, p).await?,
    ))
}

pub async fn handler_message_purge(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<MessageRefDto>,
) -> Result<Json<ModActionResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_message_purge(&ctx, &who, key, p).await?,
    ))
}

pub async fn handler_message_delete(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<MessageRefDto>,
) -> Result<Json<ModActionResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_message_delete(&ctx, &who, key, p).await?,
    ))
}

pub async fn handler_deleted_list(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<DeletedListRequestDto>,
) -> Result<Json<DeletedListResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_deleted_list(&ctx, &who, p).await?,
    ))
}

pub async fn handler_deleted_show(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<MessageRefDto>,
) -> Result<Json<DeletedShowResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_deleted_show(&ctx, &who, key, p).await?,
    ))
}

pub async fn handler_conversations_list(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ModConversationsListRequestDto>,
) -> Result<Json<ModConversationsListResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_conversations_list(&ctx, &who, key, p).await?,
    ))
}

pub async fn handler_requests_list(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ModRequestsListRequestDto>,
) -> Result<Json<ModRequestsListResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_requests_list(&ctx, &who, key, p).await?,
    ))
}

pub async fn handler_conversation_open(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ModConversationOpenRequestDto>,
) -> Result<Json<ModConversationOpenResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_conversation_open(&ctx, &who, key, p).await?,
    ))
}

pub async fn handler_history(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ModHistoryRequestDto>,
) -> Result<Json<ModHistoryResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_history(&ctx, &who, key, p).await?,
    ))
}

pub async fn handler_message_info(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<MessageRefDto>,
) -> Result<Json<ModMessageInfoResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_message_info(&ctx, &who, key, p).await?,
    ))
}

pub async fn handler_revisions(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<MessageRefDto>,
) -> Result<Json<ModRevisionsResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_revisions(&ctx, &who, key, p).await?,
    ))
}

pub async fn handler_file_download_log(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<FileDownloadLogRequestDto>,
) -> Result<Json<ModActionResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_file_download_log(&ctx, &who, key, p).await?,
    ))
}

pub async fn handler_rooms_list(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ModRoomsListRequestDto>,
) -> Result<Json<ModRoomsListResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_rooms_list(&ctx, &who, p).await?,
    ))
}

pub async fn handler_people_search(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ModPeopleSearchRequestDto>,
) -> Result<Json<ModPeopleSearchResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_people_search(&ctx, &who, p).await?,
    ))
}

pub async fn handler_author_assign(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ModAuthorAssignRequestDto>,
) -> Result<Json<ModActionResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_author_assign(&ctx, &who, key, p).await?,
    ))
}

pub async fn handler_room_archive(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ModRoomArchiveRequestDto>,
) -> Result<Json<ModActionResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_room_archive(&ctx, &who, key, p).await?,
    ))
}

pub async fn handler_room_open_to_all(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ModRoomOpenToAllRequestDto>,
) -> Result<Json<ModActionResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_room_open_to_all(&ctx, &who, key, p).await?,
    ))
}

pub async fn handler_room_unarchive(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ModRoomUnarchiveRequestDto>,
) -> Result<Json<ModActionResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let key = mod_key(&session).await?;
    Ok(Json(
        chatmod_cmds::build_chatmod_room_unarchive(&ctx, &who, key, p).await?,
    ))
}

pub fn router() -> Router<AppCtx> {
    Router::new()
        .route("/api/v1/chatmod_mode_get", post(handler_mode_get))
        .route("/api/v1/chatmod_mode_set", post(handler_mode_set))
        .route("/api/v1/chatmod_log_list", post(handler_log_list))
        .route("/api/v1/chatmod_deleted_list", post(handler_deleted_list))
        .route("/api/v1/chatmod_deleted_show", post(handler_deleted_show))
        .route(
            "/api/v1/chatmod_conversations_list",
            post(handler_conversations_list),
        )
        .route("/api/v1/chatmod_requests_list", post(handler_requests_list))
        .route(
            "/api/v1/chatmod_conversation_open",
            post(handler_conversation_open),
        )
        .route("/api/v1/chatmod_history", post(handler_history))
        .route("/api/v1/chatmod_message_info", post(handler_message_info))
        .route("/api/v1/chatmod_revisions", post(handler_revisions))
        .route(
            "/api/v1/chatmod_file_download_log",
            post(handler_file_download_log),
        )
        .route("/api/v1/chatmod_rooms_list", post(handler_rooms_list))
        .route("/api/v1/chatmod_people_search", post(handler_people_search))
        .route("/api/v1/chatmod_author_assign", post(handler_author_assign))
        .route("/api/v1/chatmod_room_archive", post(handler_room_archive))
        .route(
            "/api/v1/chatmod_room_open_to_all",
            post(handler_room_open_to_all),
        )
        .route(
            "/api/v1/chatmod_room_unarchive",
            post(handler_room_unarchive),
        )
        .route("/api/v1/chatmod_message_purge", post(handler_message_purge))
        .route(
            "/api/v1/chatmod_message_delete",
            post(handler_message_delete),
        )
}
