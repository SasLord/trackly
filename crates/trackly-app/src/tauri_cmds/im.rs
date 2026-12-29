//! Общие помощники операций чата `im_*` (Фаза 56, план 11).
//!
//! `build_im_*` и `build_link_prefs_get` зовут обработчики `http/im.rs`, а команды десктопа
//! будут звать их же (план 12). Проверки прав здесь нет намеренно: доступ к беседе проверяет
//! `ImService` в транзакции, посторонний получает `NotFound`.
//!
//! Помощников нет у списка бесед, комнат, пересылки, поиска и `link_prefs_set`: раздел «Чат»
//! в десктопе скрыт.

use crate::context::AppCtx;
use crate::dto::im::{
    ImConversationDto, ImDeleteRequestDto, ImDraftPutRequestDto, ImDraftPutResponseDto,
    ImEditRequestDto, ImEmojiRecentDto, ImEmojiUseRequestDto, ImHistoryRequestDto,
    ImHistoryResponseDto, ImMarkReadRequestDto, ImMentionNoticeHideRequestDto,
    ImMentionNoticesRequestDto, ImMentionNoticesResponseDto, ImMentionsSeenRequestDto,
    ImMessageDto, ImMessageInfoDto, ImMessageInfoRequestDto, ImMessagePinRequestDto,
    ImMuteRequestDto, ImPinnedMessageDto, ImPresenceSnapshotDto, ImReactRequestDto,
    ImReactionsSeenRequestDto, ImReactionsUnreadRequestDto, ImReactionsUnreadResponseDto,
    ImSendOutcomeDto, ImSendRequestDto, ImSyncRequestDto, ImSyncResponseDto, ImTypingRequestDto,
    LinkPrefsDto,
};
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
