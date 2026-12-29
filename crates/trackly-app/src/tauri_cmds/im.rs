//! Общие помощники и команды операций чата `im_*` (Фаза 56, планы 11 и 12).
//!
//! `build_im_*` и `build_link_prefs_get` зовут и обработчики `http/im.rs`, и команды десктопа
//! ниже (план 12). Проверки прав здесь нет намеренно: доступ к беседе проверяет
//! `ImService` в транзакции, посторонний получает `NotFound`.
//!
//! Аргументы команд плоские: клиент шлёт одни и те же ключи обоим транспортам.
//!
//! Помощников и команд нет у списка бесед, комнат, пересылки, поиска и `link_prefs_set`: раздел «Чат»
//! в десктопе скрыт.

use crate::context::AppCtx;
use crate::dto::im::{
    ImConversationDto, ImCursorDto, ImDeleteRequestDto, ImDraftPutRequestDto,
    ImDraftPutResponseDto, ImEditRequestDto, ImEmojiRecentDto, ImEmojiUseRequestDto,
    ImHistoryRequestDto, ImHistoryResponseDto, ImMarkReadRequestDto, ImMentionNoticeHideRequestDto,
    ImMentionNoticesRequestDto, ImMentionNoticesResponseDto, ImMentionsSeenRequestDto,
    ImMessageDto, ImMessageInfoDto, ImMessageInfoRequestDto, ImMessagePinRequestDto,
    ImMuteRequestDto, ImPinnedMessageDto, ImPresenceSnapshotDto, ImReactRequestDto,
    ImReactionsSeenRequestDto, ImReactionsUnreadRequestDto, ImReactionsUnreadResponseDto,
    ImSendOutcomeDto, ImSendRequestDto, ImSyncRequestDto, ImSyncResponseDto, ImTypingRequestDto,
    LinkPrefsDto, TypingState,
};
use crate::tauri_cmds::users::resolve_tauri_identity;
use trackly_core::auth::Identity;
use trackly_core::error::AppError;

pub async fn build_im_send(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImSendRequestDto,
) -> Result<ImSendOutcomeDto, AppError> {
    ctx.im.send_request(caller, &req).await
}

pub async fn build_im_sync(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImSyncRequestDto,
) -> Result<ImSyncResponseDto, AppError> {
    ctx.im.sync(caller, &req).await
}

pub async fn build_im_history(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImHistoryRequestDto,
) -> Result<ImHistoryResponseDto, AppError> {
    ctx.im.history(caller, &req).await
}

pub async fn build_im_edit(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImEditRequestDto,
) -> Result<ImMessageDto, AppError> {
    ctx.im.edit(caller, &req).await
}

pub async fn build_im_delete(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImDeleteRequestDto,
) -> Result<ImMessageDto, AppError> {
    ctx.im.delete(caller, &req).await
}

pub async fn build_im_react(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImReactRequestDto,
) -> Result<ImMessageDto, AppError> {
    ctx.im.react(caller, &req).await
}

pub async fn build_im_reactions_unread(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImReactionsUnreadRequestDto,
) -> Result<ImReactionsUnreadResponseDto, AppError> {
    ctx.im.reactions_unread(caller, &req).await
}

pub async fn build_im_reactions_seen(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImReactionsSeenRequestDto,
) -> Result<(), AppError> {
    ctx.im.reactions_seen(caller, &req).await
}

pub async fn build_im_mentions_seen(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImMentionsSeenRequestDto,
) -> Result<(), AppError> {
    ctx.im.mentions_seen(caller, &req).await
}

pub async fn build_im_mention_notices(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImMentionNoticesRequestDto,
) -> Result<ImMentionNoticesResponseDto, AppError> {
    ctx.im.mention_notices(caller, &req).await
}

pub async fn build_im_mention_notice_hide(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImMentionNoticeHideRequestDto,
) -> Result<(), AppError> {
    ctx.im.mention_notice_hide(caller, &req).await
}

pub async fn build_im_message_pin(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImMessagePinRequestDto,
) -> Result<Option<ImPinnedMessageDto>, AppError> {
    ctx.im.message_pin(caller, &req).await
}

pub async fn build_im_message_info(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImMessageInfoRequestDto,
) -> Result<ImMessageInfoDto, AppError> {
    ctx.im.message_info(caller, &req).await
}

pub async fn build_im_mark_read(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImMarkReadRequestDto,
) -> Result<ImConversationDto, AppError> {
    ctx.im
        .mark_read(caller, req.conversation_id, req.up_to_seq)
        .await
}

pub async fn build_im_draft_put(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImDraftPutRequestDto,
) -> Result<ImDraftPutResponseDto, AppError> {
    ctx.im.draft_put(caller, &req).await
}

pub async fn build_im_mute(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImMuteRequestDto,
) -> Result<(), AppError> {
    ctx.im.mute(caller, req.conversation_id, req.muted).await
}

pub async fn build_im_typing(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImTypingRequestDto,
) -> Result<(), AppError> {
    ctx.im.typing(caller, req).await
}

pub async fn build_im_presence_snapshot(
    ctx: &AppCtx,
    caller: &Identity,
) -> Result<ImPresenceSnapshotDto, AppError> {
    ctx.im.presence_snapshot(caller).await
}

pub async fn build_im_emoji_recent_list(
    ctx: &AppCtx,
    caller: &Identity,
) -> Result<ImEmojiRecentDto, AppError> {
    ctx.im.emoji_recent_list(caller).await
}

pub async fn build_im_emoji_use(
    ctx: &AppCtx,
    caller: &Identity,
    req: ImEmojiUseRequestDto,
) -> Result<ImEmojiRecentDto, AppError> {
    ctx.im.emoji_use(caller, &req).await
}

pub async fn build_link_prefs_get(
    ctx: &AppCtx,
    caller: &Identity,
) -> Result<LinkPrefsDto, AppError> {
    ctx.im.link_prefs_get(caller).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_send(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    client_msg_id: String,
    text: Option<String>,
    doc: Option<String>,
    reply_to_id: Option<i32>,
) -> Result<ImSendOutcomeDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImSendRequestDto {
        conversation_id: i64::from(conversation_id),
        client_msg_id,
        text,
        doc,
        reply_to_id: reply_to_id.map(i64::from),
    };
    build_im_send(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_sync(
    state: tauri::State<'_, AppCtx>,
    cursors: Option<Vec<ImCursorDto>>,
    limit: Option<i32>,
    conversation_ids: Option<Vec<i32>>,
) -> Result<ImSyncResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImSyncRequestDto {
        cursors: cursors.unwrap_or_default(),
        limit: limit.map(i64::from),
        conversation_ids: conversation_ids.map(|ids| ids.into_iter().map(i64::from).collect()),
    };
    build_im_sync(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_history(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    before_seq: Option<i32>,
    after_seq: Option<i32>,
    around_seq: Option<i32>,
    limit: Option<i32>,
) -> Result<ImHistoryResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImHistoryRequestDto {
        conversation_id: i64::from(conversation_id),
        before_seq: before_seq.map(i64::from),
        after_seq: after_seq.map(i64::from),
        around_seq: around_seq.map(i64::from),
        limit: limit.map(i64::from),
    };
    build_im_history(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_edit(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    message_id: i32,
    text: Option<String>,
    doc: Option<String>,
    tables_supported: Option<bool>,
) -> Result<ImMessageDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImEditRequestDto {
        conversation_id: i64::from(conversation_id),
        message_id: i64::from(message_id),
        text,
        doc,
        tables_supported: tables_supported.unwrap_or_default(),
    };
    build_im_edit(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_delete(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    message_id: i32,
) -> Result<ImMessageDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImDeleteRequestDto {
        conversation_id: i64::from(conversation_id),
        message_id: i64::from(message_id),
    };
    build_im_delete(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_react(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    message_id: i32,
    emoji: String,
    present: bool,
) -> Result<ImMessageDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImReactRequestDto {
        conversation_id: i64::from(conversation_id),
        message_id: i64::from(message_id),
        emoji,
        present,
    };
    build_im_react(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_reactions_unread(
    state: tauri::State<'_, AppCtx>,
    conversation_id: Option<i32>,
) -> Result<ImReactionsUnreadResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImReactionsUnreadRequestDto {
        conversation_id: conversation_id.map(i64::from),
    };
    build_im_reactions_unread(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_reactions_seen(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    message_ids: Vec<i32>,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImReactionsSeenRequestDto {
        conversation_id: i64::from(conversation_id),
        message_ids: message_ids.into_iter().map(i64::from).collect(),
    };
    build_im_reactions_seen(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_mentions_seen(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImMentionsSeenRequestDto {
        conversation_id: i64::from(conversation_id),
    };
    build_im_mentions_seen(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_mention_notices(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
) -> Result<ImMentionNoticesResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImMentionNoticesRequestDto {
        conversation_id: i64::from(conversation_id),
    };
    build_im_mention_notices(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_mention_notice_hide(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    message_id: i32,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImMentionNoticeHideRequestDto {
        conversation_id: i64::from(conversation_id),
        message_id: i64::from(message_id),
    };
    build_im_mention_notice_hide(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_message_pin(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    message_id: Option<i32>,
) -> Result<Option<ImPinnedMessageDto>, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImMessagePinRequestDto {
        conversation_id: i64::from(conversation_id),
        message_id: message_id.map(i64::from),
    };
    build_im_message_pin(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_message_info(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    message_id: i32,
) -> Result<ImMessageInfoDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImMessageInfoRequestDto {
        conversation_id: i64::from(conversation_id),
        message_id: i64::from(message_id),
    };
    build_im_message_info(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_mark_read(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    up_to_seq: i32,
) -> Result<ImConversationDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImMarkReadRequestDto {
        conversation_id: i64::from(conversation_id),
        up_to_seq: i64::from(up_to_seq),
    };
    build_im_mark_read(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_draft_put(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    body: String,
    format: Option<String>,
) -> Result<ImDraftPutResponseDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImDraftPutRequestDto {
        conversation_id: i64::from(conversation_id),
        body,
        format,
    };
    build_im_draft_put(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_mute(
    state: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    muted: bool,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImMuteRequestDto {
        conversation_id: i64::from(conversation_id),
        muted,
    };
    build_im_mute(state.inner(), &caller, req).await
}

/// `state` - ключ клиента (что делает собеседник), поэтому контекст здесь зовётся `ctx`.
#[tauri::command]
#[specta::specta]
pub async fn im_typing(
    ctx: tauri::State<'_, AppCtx>,
    conversation_id: i32,
    state: TypingState,
    device: Option<String>,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(ctx.inner()).await?;
    let req = ImTypingRequestDto {
        conversation_id: i64::from(conversation_id),
        state,
        device: device.unwrap_or_default(),
    };
    build_im_typing(ctx.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_presence_snapshot(
    state: tauri::State<'_, AppCtx>,
) -> Result<ImPresenceSnapshotDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_im_presence_snapshot(state.inner(), &caller).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_emoji_recent_list(
    state: tauri::State<'_, AppCtx>,
) -> Result<ImEmojiRecentDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_im_emoji_recent_list(state.inner(), &caller).await
}

#[tauri::command]
#[specta::specta]
pub async fn im_emoji_use(
    state: tauri::State<'_, AppCtx>,
    emoji: String,
) -> Result<ImEmojiRecentDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let req = ImEmojiUseRequestDto { emoji };
    build_im_emoji_use(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_prefs_get(state: tauri::State<'_, AppCtx>) -> Result<LinkPrefsDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_prefs_get(state.inner(), &caller).await
}
