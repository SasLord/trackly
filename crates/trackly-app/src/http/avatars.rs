//! Маршруты аватарок (Phase 55.3). Каждый обработчик передаёт личность из сессии
//! в `build_avatar_*` из `tauri_cmds/avatars.rs`; право проверяет `AvatarService`.
//! Событие `avatar_changed` рассылает тоже сервис.

use axum::extract::State;
use axum::routing::post;
use axum::{Json, Router};
use tower_sessions::Session;

use crate::context::AppCtx;
use crate::dto::avatar::{AvatarCropDto, AvatarNoticeDto, AvatarSaveDto, AvatarSnapshotDto};
use crate::error_axum::AppErrorResponse;
use crate::http::auth::session_identity;
use crate::services::avatar_media::CropParams;
use crate::tauri_cmds::avatars::{
    build_avatar_crop_get, build_avatar_crop_set, build_avatar_delete, build_avatar_notice_take,
    build_avatar_snapshot,
};

/// Без `userId` речь о своём фото.
#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TargetPayload {
    pub user_id: Option<i64>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CropSetPayload {
    pub user_id: Option<i64>,
    pub version: String,
    pub cx: f64,
    pub cy: f64,
    pub size: f64,
    pub rotation: u16,
}

pub async fn handler_snapshot(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<AvatarSnapshotDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(build_avatar_snapshot(&ctx, &who).await?))
}

pub async fn handler_crop_get(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<TargetPayload>,
) -> Result<Json<AvatarCropDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(build_avatar_crop_get(&ctx, &who, p.user_id).await?))
}

pub async fn handler_crop_set(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<CropSetPayload>,
) -> Result<Json<AvatarSaveDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    let crop = CropParams {
        cx: p.cx,
        cy: p.cy,
        size: p.size,
        rotation: p.rotation,
    };
    Ok(Json(
        build_avatar_crop_set(&ctx, &who, p.user_id, p.version, crop).await?,
    ))
}

pub async fn handler_delete(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<TargetPayload>,
) -> Result<Json<AvatarSaveDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(build_avatar_delete(&ctx, &who, p.user_id).await?))
}

pub async fn handler_notice_take(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<AvatarNoticeDto>, AppErrorResponse> {
    let who = session_identity(&session).await?;
    Ok(Json(build_avatar_notice_take(&ctx, &who).await?))
}

pub fn router() -> Router<AppCtx> {
    Router::new()
        .route("/api/v1/avatar_snapshot", post(handler_snapshot))
        .route("/api/v1/avatar_crop_get", post(handler_crop_get))
        .route("/api/v1/avatar_crop_set", post(handler_crop_set))
        .route("/api/v1/avatar_delete", post(handler_delete))
        .route("/api/v1/avatar_notice_take", post(handler_notice_take))
}
