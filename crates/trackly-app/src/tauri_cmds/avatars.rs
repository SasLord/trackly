//! Команды аватарок (Phase 55.3) и функции `build_avatar_*`, общие с HTTP.
//!
//! Адаптеры тонкие: личность, данные и вызов `AvatarService`. Право на чужое
//! фото и запрет D-05 проверяет только сервис.

use crate::context::AppCtx;
use crate::dto::avatar::{
    AvatarCropDto, AvatarHeicDto, AvatarNoticeDto, AvatarSaveDto, AvatarSnapshotDto,
    AvatarUploadParams,
};
use crate::services::avatar_media::{AvatarReject, CropParams, AVATAR_MAX_BYTES};
use crate::services::avatar_service::UploadBody;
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

pub(crate) fn save_rejected(code: &str) -> AvatarSaveDto {
    AvatarSaveDto {
        reject_code: Some(code.to_string()),
        rev: None,
        version: None,
    }
}

pub(crate) fn heic_rejected(code: &str) -> AvatarHeicDto {
    AvatarHeicDto {
        reject_code: Some(code.to_string()),
        jpeg_base64: None,
    }
}

/// Шаг 1 загрузки: право до приёма файла. Чужое фото без права — `Forbidden`.
pub async fn build_avatar_upload_begin(
    ctx: &AppCtx,
    caller: &Identity,
    params: &AvatarUploadParams,
) -> Result<Result<i64, &'static str>, AppError> {
    ctx.avatars.begin_change(caller, params.user_id).await
}

/// Шаг 2 загрузки: файл принят целиком. Право сервис проверит ещё раз в транзакции.
pub async fn build_avatar_upload_finish(
    ctx: &AppCtx,
    caller: &Identity,
    params: AvatarUploadParams,
    body: UploadBody,
) -> Result<AvatarSaveDto, AppError> {
    ctx.avatars
        .save(caller, params.user_id, body, params.view, params.crop)
        .await
}

pub async fn build_avatar_heic_begin(
    ctx: &AppCtx,
    caller: &Identity,
) -> Result<Result<(), &'static str>, AppError> {
    ctx.avatars.begin_heic(caller).await
}

pub async fn build_avatar_heic_finish(
    ctx: &AppCtx,
    caller: &Identity,
    body: UploadBody,
) -> Result<AvatarHeicDto, AppError> {
    ctx.avatars.heic_convert(caller, body).await
}

/// Загрузка десктопа: тело уже в памяти, но размер проверяется после права.
pub async fn build_avatar_upload_tauri(
    ctx: &AppCtx,
    caller: &Identity,
    params: AvatarUploadParams,
    body: &[u8],
) -> Result<AvatarSaveDto, AppError> {
    if let Err(code) = build_avatar_upload_begin(ctx, caller, &params).await? {
        return Ok(save_rejected(code));
    }
    if body.len() as u64 > AVATAR_MAX_BYTES {
        return Ok(save_rejected(AvatarReject::TooLarge.code()));
    }
    build_avatar_upload_finish(ctx, caller, params, body.to_vec().into()).await
}

pub async fn build_avatar_heic_tauri(
    ctx: &AppCtx,
    caller: &Identity,
    body: &[u8],
) -> Result<AvatarHeicDto, AppError> {
    if let Err(code) = build_avatar_heic_begin(ctx, caller).await? {
        return Ok(heic_rejected(code));
    }
    if body.len() as u64 > AVATAR_MAX_BYTES {
        return Ok(heic_rejected(AvatarReject::TooLarge.code()));
    }
    build_avatar_heic_finish(ctx, caller, body.to_vec().into()).await
}

fn raw_body<'a>(request: &'a tauri::ipc::Request<'_>) -> Result<&'a [u8], AppError> {
    match request.body() {
        tauri::ipc::InvokeBody::Raw(bytes) => Ok(bytes),
        _ => Err(AppError::Validation {
            field: "body".to_string(),
            message: "Ожидалось бинарное тело запроса".to_string(),
        }),
    }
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

/// Загрузка фото: тело — байты файла, заголовок `x-avatar-params` — та же строка,
/// что в запросе HTTP. Вне specta (`tauri::ipc::Request` не описывается типом),
/// поэтому команду вызывает `main.rs`.
#[tauri::command]
pub async fn avatar_upload(
    state: tauri::State<'_, AppCtx>,
    request: tauri::ipc::Request<'_>,
) -> Result<AvatarSaveDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let params = request
        .headers()
        .get("x-avatar-params")
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    let params = AvatarUploadParams::parse(params)?;
    build_avatar_upload_tauri(state.inner(), &caller, params, raw_body(&request)?).await
}

/// Перевод HEIC в JPEG для окна кадрирования: тело — байты файла. Тоже вне specta.
#[tauri::command]
pub async fn avatar_heic_convert(
    state: tauri::State<'_, AppCtx>,
    request: tauri::ipc::Request<'_>,
) -> Result<AvatarHeicDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_avatar_heic_tauri(state.inner(), &caller, raw_body(&request)?).await
}
