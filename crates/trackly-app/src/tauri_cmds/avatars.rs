//! Команды аватарок (Phase 55.3) и функции `build_avatar_*`, общие с HTTP.
//!
//! Адаптеры тонкие: личность, данные и вызов `AvatarService`. Право на чужое
//! фото и запрет D-05 проверяет только сервис.

use crate::context::AppCtx;
use crate::dto::avatar::{AvatarCropDto, AvatarNoticeDto, AvatarSaveDto, AvatarSnapshotDto};
use crate::services::avatar_media::CropParams;
use crate::tauri_cmds::users::resolve_tauri_identity;
use trackly_core::auth::Identity;
use trackly_core::error::AppError;

// ---------------------------------------------------------------------------
// build_*: общие для команд Tauri и axum
// ---------------------------------------------------------------------------

pub async fn build_avatar_snapshot(
    ctx: &AppCtx,
    caller: &Identity,
) -> Result<AvatarSnapshotDto, AppError> {
    ctx.avatars.snapshot(caller).await
}

pub async fn build_avatar_crop_get(
    ctx: &AppCtx,
    caller: &Identity,
    user_id: Option<i64>,
) -> Result<AvatarCropDto, AppError> {
    ctx.avatars.crop_get(caller, user_id).await
}

pub async fn build_avatar_crop_set(
    ctx: &AppCtx,
    caller: &Identity,
    user_id: Option<i64>,
    version: String,
    crop: CropParams,
) -> Result<AvatarSaveDto, AppError> {
    ctx.avatars.crop_set(caller, user_id, version, crop).await
}

pub async fn build_avatar_delete(
    ctx: &AppCtx,
    caller: &Identity,
    user_id: Option<i64>,
) -> Result<AvatarSaveDto, AppError> {
    ctx.avatars.delete(caller, user_id).await
}

/// Необратимо: повторный вызов уведомление не вернёт (D-21).
pub async fn build_avatar_notice_take(
    ctx: &AppCtx,
    caller: &Identity,
) -> Result<AvatarNoticeDto, AppError> {
    ctx.avatars.notice_take(caller).await
}

// ---------------------------------------------------------------------------
// Команды Tauri
// ---------------------------------------------------------------------------

#[tauri::command]
#[specta::specta]
pub async fn avatar_snapshot(
    state: tauri::State<'_, AppCtx>,
) -> Result<AvatarSnapshotDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_avatar_snapshot(state.inner(), &caller).await
}

#[tauri::command]
#[specta::specta]
pub async fn avatar_crop_get(
    state: tauri::State<'_, AppCtx>,
    user_id: Option<i32>,
) -> Result<AvatarCropDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_avatar_crop_get(state.inner(), &caller, user_id.map(i64::from)).await
}

#[tauri::command]
#[specta::specta]
pub async fn avatar_crop_set(
    state: tauri::State<'_, AppCtx>,
    user_id: Option<i32>,
    version: String,
    cx: f64,
    cy: f64,
    size: f64,
    rotation: u16,
) -> Result<AvatarSaveDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let crop = CropParams {
        cx,
        cy,
        size,
        rotation,
    };
    build_avatar_crop_set(
        state.inner(),
        &caller,
        user_id.map(i64::from),
        version,
        crop,
    )
    .await
}

#[tauri::command]
#[specta::specta]
pub async fn avatar_delete(
    state: tauri::State<'_, AppCtx>,
    user_id: Option<i32>,
) -> Result<AvatarSaveDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_avatar_delete(state.inner(), &caller, user_id.map(i64::from)).await
}

#[tauri::command]
#[specta::specta]
pub async fn avatar_notice_take(
    state: tauri::State<'_, AppCtx>,
) -> Result<AvatarNoticeDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_avatar_notice_take(state.inner(), &caller).await
}
