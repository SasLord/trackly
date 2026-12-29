//! Команды-близнецы модерации чата `chatmod_*` (Фаза 52, план 52-18; D-02, D-17).
//!
//! `build_chatmod_*` - общие хелперы двух транспортов: Tauri-команды ниже и
//! axum-обработчики из `http/chat_moderation.rs` вызывают ровно их. Первая строка каждого
//! хелпера - `authorize(caller, ModerateChat)`; роль проверяется так же, как в HTTP
//! (UI-скрытие границей безопасности не является). Канал `via` выводится из ключа режима
//! (`ModKey::Desktop` -> `desktop`, `ModKey::Session` -> `browser`), подпись
//! «Администратор (десктоп)» собирает сервис. Бизнес-логики здесь нет.
//!
//! Десктоп действует от identity, полученной `resolve_tauri_identity` (никогда не
//! аварийной identity без пользователя): без `user_id` сервис отвечает `Forbidden`.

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
use crate::services::im_moderation_service::ModKey;
use crate::tauri_cmds::users::resolve_tauri_identity;
use trackly_core::auth::{authorize, Action, Identity};
use trackly_core::error::AppError;

pub async fn build_chatmod_mode_get(
    ctx: &AppCtx,
    caller: &Identity,
    key: ModKey,
) -> Result<ModeStateDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.mode_get(caller, key).await
}

pub async fn build_chatmod_mode_set(
    ctx: &AppCtx,
    caller: &Identity,
    key: ModKey,
    req: ModeSetRequestDto,
) -> Result<ModeStateDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.mode_set(caller, key, req.enabled).await
}

pub async fn build_chatmod_log_list(
    ctx: &AppCtx,
    caller: &Identity,
    req: ModLogListRequestDto,
) -> Result<ModLogListResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.log_list(caller, req).await
}

pub async fn build_chatmod_message_purge(
    ctx: &AppCtx,
    caller: &Identity,
    key: ModKey,
    req: MessageRefDto,
) -> Result<ModActionResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.message_purge(caller, key, &req).await
}

pub async fn build_chatmod_message_delete(
    ctx: &AppCtx,
    caller: &Identity,
    key: ModKey,
    req: MessageRefDto,
) -> Result<ModActionResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.message_delete(caller, key, &req).await
}

pub async fn build_chatmod_deleted_list(
    ctx: &AppCtx,
    caller: &Identity,
    req: DeletedListRequestDto,
) -> Result<DeletedListResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.deleted_list(caller, req).await
}

pub async fn build_chatmod_deleted_show(
    ctx: &AppCtx,
    caller: &Identity,
    key: ModKey,
    req: MessageRefDto,
) -> Result<DeletedShowResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.deleted_show(caller, key, &req).await
}

pub async fn build_chatmod_conversations_list(
    ctx: &AppCtx,
    caller: &Identity,
    key: ModKey,
    req: ModConversationsListRequestDto,
) -> Result<ModConversationsListResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.conversations_list(caller, key, req).await
}

pub async fn build_chatmod_requests_list(
    ctx: &AppCtx,
    caller: &Identity,
    key: ModKey,
    req: ModRequestsListRequestDto,
) -> Result<ModRequestsListResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.requests_list(caller, key, req).await
}

pub async fn build_chatmod_conversation_open(
    ctx: &AppCtx,
    caller: &Identity,
    key: ModKey,
    req: ModConversationOpenRequestDto,
) -> Result<ModConversationOpenResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.conversation_open(caller, key, &req).await
}

pub async fn build_chatmod_history(
    ctx: &AppCtx,
    caller: &Identity,
    key: ModKey,
    req: ModHistoryRequestDto,
) -> Result<ModHistoryResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.history(caller, key, &req).await
}

pub async fn build_chatmod_message_info(
    ctx: &AppCtx,
    caller: &Identity,
    key: ModKey,
    req: MessageRefDto,
) -> Result<ModMessageInfoResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.message_info(caller, key, &req).await
}

pub async fn build_chatmod_revisions(
    ctx: &AppCtx,
    caller: &Identity,
    key: ModKey,
    req: MessageRefDto,
) -> Result<ModRevisionsResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.revisions(caller, key, &req).await
}

pub async fn build_chatmod_file_download_log(
    ctx: &AppCtx,
    caller: &Identity,
    key: ModKey,
    req: FileDownloadLogRequestDto,
) -> Result<ModActionResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.file_download_log(caller, key, &req).await
}

pub async fn build_chatmod_rooms_list(
    ctx: &AppCtx,
    caller: &Identity,
    req: ModRoomsListRequestDto,
) -> Result<ModRoomsListResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.rooms_list(caller, req).await
}

pub async fn build_chatmod_people_search(
    ctx: &AppCtx,
    caller: &Identity,
    req: ModPeopleSearchRequestDto,
) -> Result<ModPeopleSearchResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.people_search(caller, req).await
}

pub async fn build_chatmod_author_assign(
    ctx: &AppCtx,
    caller: &Identity,
    key: ModKey,
    req: ModAuthorAssignRequestDto,
) -> Result<ModActionResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.author_assign(caller, key, &req).await
}

pub async fn build_chatmod_room_archive(
    ctx: &AppCtx,
    caller: &Identity,
    key: ModKey,
    req: ModRoomArchiveRequestDto,
) -> Result<ModActionResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.room_archive(caller, key, &req).await
}

pub async fn build_chatmod_room_open_to_all(
    ctx: &AppCtx,
    caller: &Identity,
    key: ModKey,
    req: ModRoomOpenToAllRequestDto,
) -> Result<ModActionResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.room_open_to_all(caller, key, &req).await
}

pub async fn build_chatmod_room_unarchive(
    ctx: &AppCtx,
    caller: &Identity,
    key: ModKey,
    req: ModRoomUnarchiveRequestDto,
) -> Result<ModActionResponseDto, AppError> {
    authorize(caller, &Action::ModerateChat)?;
    ctx.chatmod.room_unarchive(caller, key, &req).await
}

// ---------------------------------------------------------------------------
// Команды Tauri: identity десктопа + ключ ModKey::Desktop. Аргументы плоские: клиент
// шлёт поля DTO отдельными ключами (гейт `tauri_flat_args_gate`).
// ---------------------------------------------------------------------------

#[tauri::command]
#[specta::specta]
pub async fn chatmod_mode_get(state: tauri::State<'_, AppCtx>) -> Result<ModeStateDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_chatmod_mode_get(state.inner(), &caller, ModKey::Desktop).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_mode_set(
    state: tauri::State<'_, AppCtx>,
    enabled: bool,
) -> Result<ModeStateDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ModeSetRequestDto { enabled };
    build_chatmod_mode_set(state.inner(), &caller, ModKey::Desktop, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_log_list(
    state: tauri::State<'_, AppCtx>,
    action_group: Option<String>,
    actor_user_id: Option<i32>,
    conversation_query: Option<String>,
    before_id: Option<i32>,
    limit: Option<i32>,
) -> Result<ModLogListResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ModLogListRequestDto {
        action_group,
        actor_user_id: actor_user_id.map(i64::from),
        conversation_query,
        before_id: before_id.map(i64::from),
        limit: limit.map(i64::from),
    };
    build_chatmod_log_list(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_message_purge(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    message_id: i32,
) -> Result<ModActionResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = MessageRefDto {
        conversation_id: i64::from(conversation_id),
        message_id: i64::from(message_id),
    };
    build_chatmod_message_purge(state.inner(), &caller, ModKey::Desktop, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_message_delete(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    message_id: i32,
) -> Result<ModActionResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = MessageRefDto {
        conversation_id: i64::from(conversation_id),
        message_id: i64::from(message_id),
    };
    build_chatmod_message_delete(state.inner(), &caller, ModKey::Desktop, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_deleted_list(
    state: tauri::State<'_, AppCtx>,
    query: Option<String>,
    before_id: Option<i32>,
    limit: Option<i32>,
) -> Result<DeletedListResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = DeletedListRequestDto {
        query,
        before_id: before_id.map(i64::from),
        limit: limit.map(i64::from),
    };
    build_chatmod_deleted_list(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_deleted_show(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    message_id: i32,
) -> Result<DeletedShowResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = MessageRefDto {
        conversation_id: i64::from(conversation_id),
        message_id: i64::from(message_id),
    };
    build_chatmod_deleted_show(state.inner(), &caller, ModKey::Desktop, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_conversations_list(
    state: tauri::State<'_, AppCtx>,
    query: Option<String>,
    offset: Option<i32>,
    limit: Option<i32>,
) -> Result<ModConversationsListResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ModConversationsListRequestDto {
        query,
        offset: offset.map(i64::from),
        limit: limit.map(i64::from),
    };
    build_chatmod_conversations_list(state.inner(), &caller, ModKey::Desktop, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_requests_list(
    state: tauri::State<'_, AppCtx>,
    query: Option<String>,
    offset: Option<i32>,
    limit: Option<i32>,
) -> Result<ModRequestsListResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ModRequestsListRequestDto {
        query,
        offset: offset.map(i64::from),
        limit: limit.map(i64::from),
    };
    build_chatmod_requests_list(state.inner(), &caller, ModKey::Desktop, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_conversation_open(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
) -> Result<ModConversationOpenResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ModConversationOpenRequestDto {
        conversation_id: i64::from(conversation_id),
    };
    build_chatmod_conversation_open(state.inner(), &caller, ModKey::Desktop, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_history(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    before_seq: Option<i32>,
    limit: Option<i32>,
) -> Result<ModHistoryResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ModHistoryRequestDto {
        conversation_id: i64::from(conversation_id),
        before_seq: before_seq.map(i64::from),
        limit: limit.map(i64::from),
    };
    build_chatmod_history(state.inner(), &caller, ModKey::Desktop, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_message_info(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    message_id: i32,
) -> Result<ModMessageInfoResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = MessageRefDto {
        conversation_id: i64::from(conversation_id),
        message_id: i64::from(message_id),
    };
    build_chatmod_message_info(state.inner(), &caller, ModKey::Desktop, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_revisions(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    message_id: i32,
) -> Result<ModRevisionsResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = MessageRefDto {
        conversation_id: i64::from(conversation_id),
        message_id: i64::from(message_id),
    };
    build_chatmod_revisions(state.inner(), &caller, ModKey::Desktop, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_file_download_log(
    state: tauri::State<'_, AppCtx>,
    attachment_id: i32,
) -> Result<ModActionResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = FileDownloadLogRequestDto {
        attachment_id: i64::from(attachment_id),
    };
    build_chatmod_file_download_log(state.inner(), &caller, ModKey::Desktop, req).await
}

// `state` здесь - ключ клиента (фильтр «Состояние»), поэтому контекст назван `ctx`.
#[tauri::command]
#[specta::specta]
pub async fn chatmod_rooms_list(
    ctx: tauri::State<'_, AppCtx>,
    query: Option<String>,
    state: Option<String>,
    offset: Option<i32>,
    limit: Option<i32>,
) -> Result<ModRoomsListResponseDto, AppError> {
    let caller = resolve_tauri_identity(ctx.inner()).await?;
    let req = ModRoomsListRequestDto {
        query,
        state,
        offset: offset.map(i64::from),
        limit: limit.map(i64::from),
    };
    build_chatmod_rooms_list(ctx.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_people_search(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    query: String,
) -> Result<ModPeopleSearchResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ModPeopleSearchRequestDto {
        conversation_id: i64::from(conversation_id),
        query,
    };
    build_chatmod_people_search(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_author_assign(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    author_user_id: i32,
) -> Result<ModActionResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ModAuthorAssignRequestDto {
        conversation_id: i64::from(conversation_id),
        author_user_id: i64::from(author_user_id),
    };
    build_chatmod_author_assign(state.inner(), &caller, ModKey::Desktop, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_room_archive(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
) -> Result<ModActionResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ModRoomArchiveRequestDto {
        conversation_id: i64::from(conversation_id),
    };
    build_chatmod_room_archive(state.inner(), &caller, ModKey::Desktop, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_room_unarchive(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    author_user_id: Option<i32>,
) -> Result<ModActionResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ModRoomUnarchiveRequestDto {
        conversation_id: i64::from(conversation_id),
        author_user_id: author_user_id.map(i64::from),
    };
    build_chatmod_room_unarchive(state.inner(), &caller, ModKey::Desktop, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn chatmod_room_open_to_all(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
) -> Result<ModActionResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ModRoomOpenToAllRequestDto {
        conversation_id: i64::from(conversation_id),
    };
    build_chatmod_room_open_to_all(state.inner(), &caller, ModKey::Desktop, req).await
}
