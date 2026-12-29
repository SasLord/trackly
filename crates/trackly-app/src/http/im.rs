//! Маршруты мессенджера — Phase 43 Plan 08 (`im_send`, `im_sync`) и Phase 47 Plan 06
//! (люди, диалоги, комнаты, состав, передача роли Автора, закрепление, список).
//! Хендлеры тонкие: авторизация (по членству в беседе и роли в ней, а не по роли
//! пользователя) и вся логика живут в `ImService`/`im_ops`; здесь только
//! `session_identity` и делегирование. Операции, нужные чату заявки в десктопе (Phase 56),
//! идут через общие `build_im_*` из `tauri_cmds/im.rs`; остальные зовут `ImService` сами:
//! раздел «Чат» в десктопе скрыт.

use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};
use tower_sessions::Session;

use crate::context::AppCtx;
use crate::dto::im::{
    ImConversationDto, ImConversationRefDto, ImDeleteRequestDto, ImDraftListResponseDto,
    ImDraftPutRequestDto, ImDraftPutResponseDto, ImEditRequestDto, ImEmojiRecentDto,
    ImEmojiUseRequestDto, ImEveryoneOverviewDto, ImEveryoneOverviewRequestDto, ImForwardRequestDto,
    ImForwardResponseDto, ImHistoryRequestDto, ImHistoryResponseDto, ImListResponseDto,
    ImMarkReadRequestDto, ImMemberDto, ImMemberRemoveRequestDto, ImMembersAddRequestDto,
    ImMentionNoticeHideRequestDto, ImMentionNoticesRequestDto, ImMentionNoticesResponseDto,
    ImMentionsSeenRequestDto, ImMessageDto, ImMessageInfoDto, ImMessageInfoRequestDto,
    ImMessagePinRequestDto, ImMuteRequestDto, ImOpenDialogRequestDto, ImPeopleSearchRequestDto,
    ImPersonDto, ImPinRequestDto, ImPinResponseDto, ImPinnedMessageDto, ImPresenceSnapshotDto,
    ImReactRequestDto, ImReactionsSeenRequestDto, ImReactionsUnreadRequestDto,
    ImReactionsUnreadResponseDto, ImRoomCreateRequestDto, ImSearchRequestDto, ImSearchResponseDto,
    ImSendOutcomeDto, ImSendRequestDto, ImSyncRequestDto, ImSyncResponseDto,
    ImTransferAuthorRequestDto, ImTypingRequestDto, LinkPrefsDto, LinkPrefsSetRequestDto,
};
use crate::error_axum::AppErrorResponse;
use crate::http::auth::session_identity;
use crate::tauri_cmds::im as cmds;

pub async fn handler_send(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImSendRequestDto>,
) -> Result<Json<ImSendOutcomeDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_im_send(&ctx, &who, p).await?))
}

pub async fn handler_sync(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImSyncRequestDto>,
) -> Result<Json<ImSyncResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_im_sync(&ctx, &who, p).await?))
}

pub async fn handler_history(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImHistoryRequestDto>,
) -> Result<Json<ImHistoryResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_im_history(&ctx, &who, p).await?))
}

pub async fn handler_people_search(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImPeopleSearchRequestDto>,
) -> Result<Json<Vec<ImPersonDto>>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(ctx.im.people_search(&who, &p.query, p.limit).await?))
}

pub async fn handler_open_dialog(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImOpenDialogRequestDto>,
) -> Result<Json<ImConversationDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(ctx.im.open_dialog(&who, p.peer_user_id).await?))
}

pub async fn handler_room_create(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImRoomCreateRequestDto>,
) -> Result<Json<ImConversationDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(
        ctx.im
            .room_create(&who, &p.title, &p.member_user_ids, p.everyone)
            .await?,
    ))
}

pub async fn handler_everyone_overview(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImEveryoneOverviewRequestDto>,
) -> Result<Json<ImEveryoneOverviewDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(
        ctx.im.everyone_overview(&who, p.query.as_deref()).await?,
    ))
}

pub async fn handler_members_add(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImMembersAddRequestDto>,
) -> Result<Json<ImConversationDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(
        ctx.im
            .members_add(&who, p.conversation_id, &p.user_ids)
            .await?,
    ))
}

pub async fn handler_member_remove(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImMemberRemoveRequestDto>,
) -> Result<Json<ImConversationDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(
        ctx.im
            .member_remove(&who, p.conversation_id, p.user_id)
            .await?,
    ))
}

pub async fn handler_leave(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImConversationRefDto>,
) -> Result<Json<ImConversationDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(ctx.im.leave(&who, p.conversation_id).await?))
}

pub async fn handler_room_return(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImConversationRefDto>,
) -> Result<Json<ImConversationDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(ctx.im.room_return(&who, p.conversation_id).await?))
}

pub async fn handler_room_open_to_all(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImConversationRefDto>,
) -> Result<Json<ImConversationDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(
        ctx.im.room_open_to_all(&who, p.conversation_id).await?,
    ))
}

pub async fn handler_transfer_author(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImTransferAuthorRequestDto>,
) -> Result<Json<ImConversationDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(
        ctx.im
            .transfer_author(&who, p.conversation_id, p.user_id)
            .await?,
    ))
}

pub async fn handler_members_list(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImConversationRefDto>,
) -> Result<Json<Vec<ImMemberDto>>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(ctx.im.members_list(&who, p.conversation_id).await?))
}

pub async fn handler_pin(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImPinRequestDto>,
) -> Result<Json<ImPinResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(ctx.im.pin(&who, p.conversation_id, p.pinned).await?))
}

pub async fn handler_edit(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImEditRequestDto>,
) -> Result<Json<ImMessageDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_im_edit(&ctx, &who, p).await?))
}

pub async fn handler_delete(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImDeleteRequestDto>,
) -> Result<Json<ImMessageDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_im_delete(&ctx, &who, p).await?))
}

pub async fn handler_react(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImReactRequestDto>,
) -> Result<Json<ImMessageDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_im_react(&ctx, &who, p).await?))
}

pub async fn handler_reactions_unread(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImReactionsUnreadRequestDto>,
) -> Result<Json<ImReactionsUnreadResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_im_reactions_unread(&ctx, &who, p).await?))
}

pub async fn handler_reactions_seen(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImReactionsSeenRequestDto>,
) -> Result<Json<serde_json::Value>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    cmds::build_im_reactions_seen(&ctx, &who, p).await?;
    Ok(Json(serde_json::json!({})))
}

pub async fn handler_mentions_seen(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImMentionsSeenRequestDto>,
) -> Result<Json<serde_json::Value>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    cmds::build_im_mentions_seen(&ctx, &who, p).await?;
    Ok(Json(serde_json::json!({})))
}

pub async fn handler_mention_notices(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImMentionNoticesRequestDto>,
) -> Result<Json<ImMentionNoticesResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_im_mention_notices(&ctx, &who, p).await?))
}

pub async fn handler_mention_notice_hide(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImMentionNoticeHideRequestDto>,
) -> Result<Json<serde_json::Value>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    cmds::build_im_mention_notice_hide(&ctx, &who, p).await?;
    Ok(Json(serde_json::json!({})))
}

pub async fn handler_message_pin(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImMessagePinRequestDto>,
) -> Result<Json<Option<ImPinnedMessageDto>>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_im_message_pin(&ctx, &who, p).await?))
}

pub async fn handler_forward(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImForwardRequestDto>,
) -> Result<Json<ImForwardResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(ctx.im.forward(&who, &p).await?))
}

pub async fn handler_message_info(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImMessageInfoRequestDto>,
) -> Result<Json<ImMessageInfoDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_im_message_info(&ctx, &who, p).await?))
}

pub async fn handler_search(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImSearchRequestDto>,
) -> Result<Json<ImSearchResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(ctx.im.search(&who, &p).await?))
}

pub async fn handler_mark_read(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImMarkReadRequestDto>,
) -> Result<Json<ImConversationDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_im_mark_read(&ctx, &who, p).await?))
}

pub async fn handler_list(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<ImListResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(ctx.im.list(&who).await?))
}

pub async fn handler_draft_put(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImDraftPutRequestDto>,
) -> Result<Json<ImDraftPutResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_im_draft_put(&ctx, &who, p).await?))
}

pub async fn handler_draft_list(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<ImDraftListResponseDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(ctx.im.draft_list(&who).await?))
}

pub async fn handler_link_prefs_get(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<LinkPrefsDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_link_prefs_get(&ctx, &who).await?))
}

pub async fn handler_link_prefs_set(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<LinkPrefsSetRequestDto>,
) -> Result<Json<LinkPrefsDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(ctx.im.link_prefs_set(&who, &p).await?))
}

pub async fn handler_presence_snapshot(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<ImPresenceSnapshotDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_im_presence_snapshot(&ctx, &who).await?))
}

pub async fn handler_typing(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImTypingRequestDto>,
) -> Result<Json<serde_json::Value>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    cmds::build_im_typing(&ctx, &who, p).await?;
    Ok(Json(serde_json::json!({})))
}

pub async fn handler_im_emoji_recent_list(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<ImEmojiRecentDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_im_emoji_recent_list(&ctx, &who).await?))
}

pub async fn handler_im_emoji_use(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImEmojiUseRequestDto>,
) -> Result<Json<ImEmojiRecentDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(cmds::build_im_emoji_use(&ctx, &who, p).await?))
}

pub async fn handler_hide(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImConversationRefDto>,
) -> Result<Json<serde_json::Value>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    ctx.im.hide(&who, p.conversation_id).await?;
    Ok(Json(serde_json::json!({})))
}

pub async fn handler_mute(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<ImMuteRequestDto>,
) -> Result<Json<serde_json::Value>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    cmds::build_im_mute(&ctx, &who, p).await?;
    Ok(Json(serde_json::json!({})))
}

pub fn router() -> Router<AppCtx> {
    Router::new()
        .route("/api/v1/im_send", post(handler_send))
        .route("/api/v1/im_sync", post(handler_sync))
        .route("/api/v1/im_history", post(handler_history))
        .route("/api/v1/im_people_search", post(handler_people_search))
        .route("/api/v1/im_open_dialog", post(handler_open_dialog))
        .route("/api/v1/im_room_create", post(handler_room_create))
        .route(
            "/api/v1/im_everyone_overview",
            post(handler_everyone_overview),
        )
        .route("/api/v1/im_members_add", post(handler_members_add))
        .route("/api/v1/im_member_remove", post(handler_member_remove))
        .route("/api/v1/im_leave", post(handler_leave))
        .route("/api/v1/im_room_return", post(handler_room_return))
        .route(
            "/api/v1/im_room_open_to_all",
            post(handler_room_open_to_all),
        )
        .route("/api/v1/im_transfer_author", post(handler_transfer_author))
        .route("/api/v1/im_members_list", post(handler_members_list))
        .route("/api/v1/im_pin", post(handler_pin))
        .route("/api/v1/im_edit", post(handler_edit))
        .route("/api/v1/im_delete", post(handler_delete))
        .route("/api/v1/im_react", post(handler_react))
        .route(
            "/api/v1/im_reactions_unread",
            post(handler_reactions_unread),
        )
        .route("/api/v1/im_reactions_seen", post(handler_reactions_seen))
        .route("/api/v1/im_mentions_seen", post(handler_mentions_seen))
        .route("/api/v1/im_mention_notices", post(handler_mention_notices))
        .route(
            "/api/v1/im_mention_notice_hide",
            post(handler_mention_notice_hide),
        )
        .route("/api/v1/im_message_pin", post(handler_message_pin))
        .route("/api/v1/im_forward", post(handler_forward))
        .route("/api/v1/im_message_info", post(handler_message_info))
        .route("/api/v1/im_search", post(handler_search))
        .route("/api/v1/im_mark_read", post(handler_mark_read))
        .route("/api/v1/im_list", post(handler_list))
        .route("/api/v1/im_draft_put", post(handler_draft_put))
        .route("/api/v1/im_draft_list", post(handler_draft_list))
        .route("/api/v1/im_hide", post(handler_hide))
        .route("/api/v1/im_mute", post(handler_mute))
        .route(link_proto::PATH_PREFS_GET, post(handler_link_prefs_get))
        .route("/api/v1/link_prefs_set", post(handler_link_prefs_set))
        .route(
            "/api/v1/im_emoji_recent_list",
            post(handler_im_emoji_recent_list),
        )
        .route("/api/v1/im_emoji_use", post(handler_im_emoji_use))
        .route(
            "/api/v1/im_presence_snapshot",
            post(handler_presence_snapshot),
        )
        .route("/api/v1/im_typing", post(handler_typing))
}
