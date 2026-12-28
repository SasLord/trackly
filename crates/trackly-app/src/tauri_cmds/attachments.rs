//! Attachments Tauri commands — Phase 41.3 Plan 10 (ATT-02).
//!
//! Pattern (S-1): `build_*` helper + thin `#[tauri::command] #[specta::specta]`
//! wrapper. Every command resolves the identity with `resolve_tauri_identity`
//! and calls the same `AttachmentService` method as the HTTP route (D-04):
//! there is no second authorization path.
//!
//! Upload uses a raw invoke body with percent-encoded headers
//! `x-att-parent-kind`, `x-att-parent-id`, `x-att-name`.

use crate::attachments_protocol::open_for_read_or_moderation;
use crate::context::AppCtx;
use crate::dto::attachment::{
    AttachmentHistoryEventDto, AttachmentLimitDto, AttachmentListDto, AttachmentUploadDto,
    IntegrityReportDto,
};
use crate::services::attachment_service::{
    Admission, ParentRef, ReadKind, StageError, UploadTicket,
};
use crate::services::attachment_store::copy_out;
use crate::services::im_moderation_service::ModKey;
use crate::tauri_cmds::users::resolve_tauri_identity;
use trackly_core::auth::Identity;
use trackly_core::domain::attachments::{sanitize_file_name, ParentKind, RejectCode};
use trackly_core::error::AppError;

fn parent_ref(kind: &str, id: i64) -> Result<ParentRef, AppError> {
    let kind = ParentKind::parse(kind).ok_or_else(|| AppError::Validation {
        field: "parent_kind".to_string(),
        message: "Неизвестный тип родителя вложения".to_string(),
    })?;
    Ok(ParentRef { kind, id })
}

// ---------------------------------------------------------------------------
// build_* helpers (shared with axum handlers)
// ---------------------------------------------------------------------------

pub async fn build_attachments_list(
    ctx: &AppCtx,
    caller: &Identity,
    parent_kind: String,
    parent_id: i64,
) -> Result<AttachmentListDto, AppError> {
    ctx.attachments
        .list(parent_ref(&parent_kind, parent_id)?, caller)
        .await
}

pub async fn build_attachments_delete(
    ctx: &AppCtx,
    caller: &Identity,
    id: i64,
) -> Result<(), AppError> {
    ctx.attachments.delete(caller, id).await
}

pub async fn build_attachments_restore(
    ctx: &AppCtx,
    caller: &Identity,
    id: i64,
) -> Result<(), AppError> {
    ctx.attachments.restore(caller, id).await
}

pub async fn build_attachments_purge(
    ctx: &AppCtx,
    caller: &Identity,
    id: i64,
) -> Result<(), AppError> {
    ctx.attachments.purge(caller, id).await
}

pub async fn build_attachments_history(
    ctx: &AppCtx,
    caller: &Identity,
    parent_kind: String,
    parent_id: i64,
) -> Result<Vec<AttachmentHistoryEventDto>, AppError> {
    ctx.attachments
        .history(caller, parent_ref(&parent_kind, parent_id)?)
        .await
}

pub async fn build_attachments_get_limit(
    ctx: &AppCtx,
    caller: &Identity,
) -> Result<AttachmentLimitDto, AppError> {
    ctx.attachments.get_limit(caller).await
}

pub async fn build_attachments_set_limit(
    ctx: &AppCtx,
    caller: &Identity,
    bytes: i64,
) -> Result<(), AppError> {
    ctx.attachments.set_max_bytes(caller, bytes).await
}

pub async fn build_attachments_set_video_limit(
    ctx: &AppCtx,
    caller: &Identity,
    bytes: i64,
) -> Result<(), AppError> {
    ctx.attachments.set_video_max_bytes(caller, bytes).await
}

pub async fn build_attachments_report(
    ctx: &AppCtx,
    caller: &Identity,
) -> Result<Option<IntegrityReportDto>, AppError> {
    ctx.attachments.get_report(caller).await
}

/// Upload step 1 (shared by both transports): authorization BEFORE the first
/// body byte is read, then the effective size limit. Returns the parent and
/// the limit the transport must enforce while receiving the body.
pub async fn build_attachments_upload_begin(
    ctx: &AppCtx,
    caller: &Identity,
    parent_kind: String,
    parent_id: i64,
    expected: Option<u64>,
) -> Result<Admission, AppError> {
    let parent = parent_ref(&parent_kind, parent_id)?;
    ctx.attachments.admit_upload(caller, parent, expected).await
}

/// Upload step 2 (shared): ingest a fully received staged file.
pub async fn build_attachments_upload_finish(
    ctx: &AppCtx,
    caller: &Identity,
    ticket: UploadTicket,
    name: &str,
    staged: crate::services::attachment_service::StagedUpload,
) -> Result<AttachmentUploadDto, AppError> {
    // The ticket (and its slot) lives until the file is stored.
    ctx.attachments
        .ingest(caller, ticket.parent, name, staged)
        .await
}

/// Tauri upload of one already-received buffer. Order matters: authorization
/// first, then the size check against the limit, and only then anything is
/// written to disk. The HTTP transport streams through the same two steps
/// (`build_attachments_upload_http`).
pub async fn build_attachments_upload_tauri(
    ctx: &AppCtx,
    caller: &Identity,
    parent_kind: String,
    parent_id: i64,
    name: String,
    body: &[u8],
) -> Result<AttachmentUploadDto, AppError> {
    let expected = Some(body.len() as u64);
    let ticket = match build_attachments_upload_begin(ctx, caller, parent_kind, parent_id, expected)
        .await?
    {
        Admission::Accepted(t) => t,
        Admission::Rejected(code) => {
            return Ok(AttachmentUploadDto {
                attachment: None,
                reject_code: Some(code.as_code().to_string()),
            })
        }
    };
    let limit = ticket.limit;
    if body.len() as i64 > limit {
        return Ok(AttachmentUploadDto {
            attachment: None,
            reject_code: Some(RejectCode::TooLarge.as_code().to_string()),
        });
    }
    let mut staged = ctx.attachments.begin_staging()?;
    match staged.write_chunk(body, limit) {
        Ok(()) => {}
        Err(StageError::Reject(code)) => {
            return Ok(AttachmentUploadDto {
                attachment: None,
                reject_code: Some(code.as_code().to_string()),
            });
        }
        Err(StageError::Internal(e)) => return Err(e),
    }
    build_attachments_upload_finish(ctx, caller, ticket, &name, staged).await
}

fn header_decoded(req: &tauri::ipc::Request<'_>, name: &str) -> Result<String, AppError> {
    let raw = req
        .headers()
        .get(name)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(|| AppError::Validation {
            field: name.to_string(),
            message: format!("Нет заголовка {name}"),
        })?;
    percent_encoding::percent_decode_str(raw)
        .decode_utf8()
        .map(|s| s.into_owned())
        .map_err(|_| AppError::Validation {
            field: name.to_string(),
            message: format!("Заголовок {name} не UTF-8"),
        })
}

// ---------------------------------------------------------------------------
// Tauri commands
// ---------------------------------------------------------------------------

#[tauri::command]
#[specta::specta]
pub async fn attachments_list(
    state: tauri::State<'_, AppCtx>,
    parent_kind: String,
    parent_id: i32,
) -> Result<AttachmentListDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_attachments_list(state.inner(), &caller, parent_kind, parent_id as i64).await
}

#[tauri::command]
#[specta::specta]
pub async fn attachments_delete(state: tauri::State<'_, AppCtx>, id: i32) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_attachments_delete(state.inner(), &caller, id as i64).await
}

#[tauri::command]
#[specta::specta]
pub async fn attachments_restore(state: tauri::State<'_, AppCtx>, id: i32) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_attachments_restore(state.inner(), &caller, id as i64).await
}

#[tauri::command]
#[specta::specta]
pub async fn attachments_purge(state: tauri::State<'_, AppCtx>, id: i32) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_attachments_purge(state.inner(), &caller, id as i64).await
}

#[tauri::command]
#[specta::specta]
pub async fn attachments_history(
    state: tauri::State<'_, AppCtx>,
    parent_kind: String,
    parent_id: i32,
) -> Result<Vec<AttachmentHistoryEventDto>, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_attachments_history(state.inner(), &caller, parent_kind, parent_id as i64).await
}

#[tauri::command]
#[specta::specta]
pub async fn attachments_get_limit(
    state: tauri::State<'_, AppCtx>,
) -> Result<AttachmentLimitDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_attachments_get_limit(state.inner(), &caller).await
}

#[tauri::command]
#[specta::specta]
pub async fn attachments_set_limit(
    state: tauri::State<'_, AppCtx>,
    bytes: i32,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_attachments_set_limit(state.inner(), &caller, bytes as i64).await
}

#[tauri::command]
#[specta::specta]
pub async fn attachments_set_video_limit(
    state: tauri::State<'_, AppCtx>,
    bytes: i32,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_attachments_set_video_limit(state.inner(), &caller, bytes as i64).await
}

#[tauri::command]
#[specta::specta]
pub async fn attachments_report(
    state: tauri::State<'_, AppCtx>,
) -> Result<Option<IntegrityReportDto>, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_attachments_report(state.inner(), &caller).await
}

/// Raw-body upload: headers `x-att-parent-kind`, `x-att-parent-id`,
/// `x-att-name` (percent-encoded), body = file bytes (`InvokeBody::Raw`).
///
/// Not registered with specta (`tauri::ipc::Request` has no `Type`): it is
/// dispatched by `main.rs` next to the specta handler and called from the UI
/// via a hand-written `invoke` wrapper.
#[tauri::command]
pub async fn attachments_upload(
    state: tauri::State<'_, AppCtx>,
    request: tauri::ipc::Request<'_>,
) -> Result<AttachmentUploadDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let kind = header_decoded(&request, "x-att-parent-kind")?;
    let id: i64 = header_decoded(&request, "x-att-parent-id")?
        .parse()
        .map_err(|_| AppError::Validation {
            field: "x-att-parent-id".to_string(),
            message: "Некорректный идентификатор родителя".to_string(),
        })?;
    let name = header_decoded(&request, "x-att-name")?;
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(AppError::Validation {
            field: "body".to_string(),
            message: "Ожидалось бинарное тело запроса".to_string(),
        });
    };
    build_attachments_upload_tauri(state.inner(), &caller, kind, id, name, bytes).await
}

/// «Скачать» of the desktop window: the user picks the path in the native
/// dialog, the server side copies the file. Neither the path nor the bytes pass
/// through the webview. Answers `"saved"` or `"cancelled"`.
///
/// Not registered with specta: the browser has no such command, it downloads by
/// the link of the file route.
#[tauri::command]
pub async fn attachments_save(
    app: tauri::AppHandle,
    window: tauri::WebviewWindow,
    state: tauri::State<'_, AppCtx>,
    id: i64,
) -> Result<String, AppError> {
    use tauri_plugin_dialog::DialogExt;
    let caller = resolve_tauri_identity(state.inner()).await?;
    let opened =
        open_for_read_or_moderation(state.inner(), &caller, ModKey::Desktop, id, ReadKind::File)
            .await?;
    let name = sanitize_file_name(&opened.original_name);
    let mut dialog = app.dialog().file().set_parent(&window).set_file_name(&name);
    if let Some(ext) = std::path::Path::new(&name)
        .extension()
        .and_then(|e| e.to_str())
    {
        dialog = dialog.add_filter(ext.to_uppercase(), &[ext]);
    }
    let failed = |e: String| AppError::Internal {
        source_chain: format!("attachment save: {e}"),
    };
    // The dialog blocks: neither the main thread nor an async worker may wait.
    tokio::task::spawn_blocking(move || {
        let Some(path) = dialog.blocking_save_file().and_then(|p| p.into_path().ok()) else {
            return Ok("cancelled".to_string());
        };
        copy_out(&opened.path, &path).map_err(|e| failed(e.to_string()))?;
        Ok("saved".to_string())
    })
    .await
    .map_err(|e| AppError::Internal {
        source_chain: format!("attachment save: {e}"),
    })?
}
