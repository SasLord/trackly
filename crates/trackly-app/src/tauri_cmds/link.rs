//! Админ-API раздела «Link» (Phase 44-16, D-05/D-12/D-13): коды-приглашения,
//! активные входы, запрещённые компьютеры, отзыв и допуск, входы пользователя.
//!
//! `build_link_*` — общие хелперы двух транспортов: Tauri-команды ниже и
//! axum-обработчики из `http/link.rs` вызывают ровно их. Серверная проверка
//! роли (`Action::ManageUsers`, только Admin) стоит в КАЖДОМ хелпере — UI-скрытие
//! границей безопасности не является (T-44-60).
//!
//! Управление сборками (Phase 45-12) — `build_link_builds_*`. UI-контракт для
//! raw-команд (в specta/bindings их нет, вызывать рукописным `invoke`):
//! - `link_builds_upload`: тело = кадр `[u32 BE len][дескриптор][u32 BE len][подпись][установщик]`
//!   (`InvokeBody::Raw`), ответ `LinkBuildUploadDto` (`created=false` — уже загружена, `replaced` — та же
//!   версия с другим содержимым заменила прежний установщик);
//! - `link_builds_download`: заголовок `x-build-id` (необязателен; нет = текущая стабильная),
//!   ответ — байты установщика; имя файла UI берёт из `LinkBuildDto.fileName`.
//!   HTTP-маршруты с теми же именами описаны в `http/link_builds.rs`.

use crate::context::AppCtx;
use crate::dto::link::{
    BannedDeviceDto, CreateInviteRequest, DeleteDevicesResultDto, InviteIssuedDto, InviteRowDto,
    LinkBuildDto, LinkBuildUploadDto, LinkDeviceRowDto, LinkLoginRowDto, LinkTestMemberDto,
    RevokeResultDto, UpdateLaggingResultDto, UpdateNowResultDto, UserLinkStatusDto,
};
use crate::server::link_hub::LinkSignal;
use crate::server::tls;
use crate::services::link_build_frame::{parse_frame, FrameError, ParsedFrame};
use crate::services::link_build_service::{
    AssignSource, BuildError, BuildRow, Channel, SubjectKind,
};
use crate::services::link_service::{ttl_hours_to_secs, update_now_block};
use crate::tauri_cmds::users::resolve_tauri_identity;
use trackly_core::auth::{authorize, Action, Identity};
use trackly_core::error::AppError;

/// Единая серверная граница роли для админ-API Link.
pub(crate) fn require_admin(caller: &Identity) -> Result<i64, AppError> {
    authorize(caller, &Action::ManageUsers)?;
    // Системный администратор десктопа не имеет user_id: колонка без FK.
    Ok(caller.user_id.unwrap_or(0))
}

/// Код выпускается с адресом и SPKI ЗАПУЩЕННОГО сервера (T-44-64): ни хост, ни
/// отпечаток из запроса не доверяются как источник отпечатка.
pub async fn build_link_invites_create(
    ctx: &AppCtx,
    caller: &Identity,
    req: CreateInviteRequest,
) -> Result<InviteIssuedDto, AppError> {
    let admin_id = require_admin(caller)?;
    let ttl = ttl_hours_to_secs(req.ttl_hours)?;
    let Some(info) = ctx.server_tls_info().await else {
        return Err(AppError::Conflict {
            reason: "Сервер не запущен: включите режим сервера, чтобы выпустить код".into(),
        });
    };
    let spki = link_proto::parse_colon_hex(&info.spki_fingerprint_hex).map_err(|_| {
        AppError::Internal {
            source_chain: "некорректный SPKI-отпечаток запущенного сервера".into(),
        }
    })?;
    let requested = req.host.trim();
    let host = if requested.is_empty() {
        // G-5: по IP не работает автовход (нет SPN) — сначала DNS-имя из SAN.
        info.invite_host()
            .unwrap_or_else(|| tls::display_host(&info.host))
    } else {
        requested.to_string()
    };
    let issued = ctx
        .link
        .create_invite(&host, info.port, spki, ttl, admin_id)
        .await?;
    Ok(InviteIssuedDto {
        id: issued.id,
        code: issued.code,
        expires_at: issued.expires_at,
        host,
    })
}

pub async fn build_link_invites_list(
    ctx: &AppCtx,
    caller: &Identity,
) -> Result<Vec<InviteRowDto>, AppError> {
    require_admin(caller)?;
    ctx.link.list_invite_dtos().await
}

pub async fn build_link_invites_revoke(
    ctx: &AppCtx,
    caller: &Identity,
    id: i64,
) -> Result<(), AppError> {
    let admin_id = require_admin(caller)?;
    ctx.link.revoke_invite(id, admin_id).await
}

pub async fn build_link_logins_list(
    ctx: &AppCtx,
    caller: &Identity,
) -> Result<Vec<LinkLoginRowDto>, AppError> {
    require_admin(caller)?;
    ctx.link.list_login_dtos().await
}

pub async fn build_link_logins_revoke(
    ctx: &AppCtx,
    caller: &Identity,
    login_id: i64,
) -> Result<(), AppError> {
    let admin_id = require_admin(caller)?;
    ctx.link.revoke_login(login_id, admin_id).await
}

pub async fn build_link_devices_list(
    ctx: &AppCtx,
    caller: &Identity,
) -> Result<Vec<BannedDeviceDto>, AppError> {
    require_admin(caller)?;
    ctx.link.list_banned_dtos().await
}

pub async fn build_link_devices_allow(
    ctx: &AppCtx,
    caller: &Identity,
    device_id: String,
) -> Result<(), AppError> {
    require_admin(caller)?;
    ctx.link.allow_device(&device_id).await
}

pub async fn build_link_devices_all(
    ctx: &AppCtx,
    caller: &Identity,
) -> Result<Vec<LinkDeviceRowDto>, AppError> {
    require_admin(caller)?;
    device_rows(ctx).await
}

/// Общий сборщик списка (без авторизации): канал и целевая версия, присутствие
/// из хаба (D-13), причина недоступности «Обновить сейчас» единой формулой (D-07)
/// уже ПОСЛЕ подмешивания целевой версии.
async fn device_rows(ctx: &AppCtx) -> Result<Vec<LinkDeviceRowDto>, AppError> {
    let mut rows = ctx.link.list_device_dtos().await?;
    let info = ctx.link_builds.resolve_many_info().await?;
    for row in rows.iter_mut() {
        if crate::services::link_service::is_windows_os(&row.os) {
            if let Some(i) = info.get(&row.device_id) {
                row.channel = Some(i.channel.as_str().to_string());
                row.channel_source = i.source.map(|s| match s {
                    AssignSource::Device => "device".to_string(),
                    AssignSource::User => "user".to_string(),
                });
                row.target_version = i.version.clone();
            }
        }
        row.online = ctx.link_hub.is_online(&row.device_id);
        row.update_now_block = update_now_block(row).map(String::from);
    }
    Ok(rows)
}

/// D-05/D-07: «Обновить сейчас» одному компьютеру. Установка всё равно только
/// в простое на клиенте; принудительной установки нет.
pub async fn build_link_devices_update_now(
    ctx: &AppCtx,
    caller: &Identity,
    device_id: String,
) -> Result<UpdateNowResultDto, AppError> {
    require_admin(caller)?;
    let rows = device_rows(ctx).await?;
    let Some(row) = rows.iter().find(|r| r.device_id == device_id) else {
        return Err(AppError::NotFound {
            entity: "link_device",
            id: 0,
        });
    };
    if let Some(code) = update_now_block(row) {
        return Err(validation("deviceId", code));
    }
    let ids = [device_id];
    ctx.link_builds.mark_update_now(&ids).await?;
    let n = ctx.link_hub.signal_devices(&ids, LinkSignal::UpdateNow);
    Ok(UpdateNowResultDto { delivered: n > 0 })
}

/// D-08: массовое обновление отстающих. Онлайн получают UpdateHint (разброс
/// 0-2 мин решает клиент, D-02), офлайн получают отметку (D-06).
pub async fn build_link_devices_update_lagging(
    ctx: &AppCtx,
    caller: &Identity,
    device_ids: Vec<String>,
) -> Result<UpdateLaggingResultDto, AppError> {
    require_admin(caller)?;
    let rows = device_rows(ctx).await?;
    let mut seen: Vec<String> = Vec::new();
    let (mut online, mut offline) = (Vec::<String>::new(), Vec::<String>::new());
    let mut skipped = 0i32;
    for id in device_ids {
        if seen.contains(&id) {
            continue;
        }
        seen.push(id.clone());
        match rows.iter().find(|r| r.device_id == id) {
            Some(r) if update_now_block(r).is_none() => {
                if r.online {
                    online.push(id);
                } else {
                    offline.push(id);
                }
            }
            _ => skipped += 1,
        }
    }
    let signaled = ctx.link_hub.signal_devices(&online, LinkSignal::UpdateHint);
    let queued = if offline.is_empty() {
        0
    } else {
        ctx.link_builds.mark_update_now(&offline).await?
    };
    let to_i32 = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
    Ok(UpdateLaggingResultDto {
        signaled: to_i32(signaled),
        queued: to_i32(queued),
        skipped,
    })
}

pub async fn build_link_devices_hide(
    ctx: &AppCtx,
    caller: &Identity,
    device_id: String,
) -> Result<(), AppError> {
    require_admin(caller)?;
    ctx.link.hide_device(&device_id).await
}

pub async fn build_link_devices_show(
    ctx: &AppCtx,
    caller: &Identity,
    device_id: String,
) -> Result<(), AppError> {
    require_admin(caller)?;
    ctx.link.show_device(&device_id).await
}

/// D-16/D-17: стирает ровно перечисленные записи (правило stale сервер не пересчитывает).
pub async fn build_link_devices_delete(
    ctx: &AppCtx,
    caller: &Identity,
    device_ids: Vec<String>,
) -> Result<DeleteDevicesResultDto, AppError> {
    require_admin(caller)?;
    let out = ctx.link.delete_devices(&device_ids).await?;
    Ok(DeleteDevicesResultDto {
        deleted: i32::try_from(out.deleted).unwrap_or(i32::MAX),
        skipped_online: i32::try_from(out.skipped_online).unwrap_or(i32::MAX),
    })
}

pub async fn build_link_devices_ban(
    ctx: &AppCtx,
    caller: &Identity,
    device_id: String,
) -> Result<(), AppError> {
    let admin_id = require_admin(caller)?;
    ctx.link.ban_device(&device_id, admin_id).await
}

pub async fn build_users_link_status(
    ctx: &AppCtx,
    caller: &Identity,
    user_id: i64,
) -> Result<UserLinkStatusDto, AppError> {
    require_admin(caller)?;
    ctx.link.user_link_status(user_id).await
}

/// «Отозвать входы Link»: все входы пользователя сразу, устройства под запрет.
pub async fn build_users_revoke_link(
    ctx: &AppCtx,
    caller: &Identity,
    user_id: i64,
) -> Result<RevokeResultDto, AppError> {
    let admin_id = require_admin(caller)?;
    let n = ctx.link.revoke_user_logins(user_id, admin_id, true).await?;
    Ok(RevokeResultDto {
        revoked: i32::try_from(n).unwrap_or(i32::MAX),
    })
}

// ---------------------------------------------------------------------------
// Сборки Link (Phase 45-12)
// ---------------------------------------------------------------------------

fn validation(field: &str, message: impl Into<String>) -> AppError {
    AppError::Validation {
        field: field.to_string(),
        message: message.into(),
    }
}

const MSG_TOO_LARGE: &str = "Файл слишком большой. Установщик Link должен быть меньше 150 МБ.";
const MSG_MISMATCH: &str =
    "Установщик не соответствует описанию сборки. Скачайте все три файла из одного релиза заново.";

/// Тексты ошибок загрузки: UI-SPEC §14.
pub fn build_error_to_app(e: BuildError) -> AppError {
    match e {
        BuildError::BadSignature => validation(
            "signature",
            "Подпись сборки недействительна. Загружайте только файлы из официального релиза Link — сборки, подписанные другим ключом, сервер не принимает.",
        ),
        BuildError::HashMismatch | BuildError::BadDescriptor | BuildError::NotPe => {
            validation("hash", MSG_MISMATCH)
        }
        BuildError::BadVersion => validation(
            "version",
            "В описании сборки неверный номер версии. Нужен вид 1.2.3.",
        ),
        BuildError::TooLarge => validation("size", MSG_TOO_LARGE),
        BuildError::Internal(e) => e,
    }
}

pub fn frame_error_to_app(e: FrameError) -> AppError {
    match e {
        FrameError::InstallerTooLarge | FrameError::HeaderTooLarge => {
            validation("size", MSG_TOO_LARGE)
        }
        FrameError::Truncated | FrameError::EmptyInstaller | FrameError::BadUtf8 => {
            validation("body", "Файлы загрузки повреждены или переданы не полностью. Загрузите три файла релиза заново.")
        }
        FrameError::Io(e) => AppError::Internal {
            source_chain: format!("link build upload: {e}"),
        },
    }
}

/// Общая точка приёма разобранного кадра для обоих транспортов.
pub async fn build_link_builds_upload_parsed(
    ctx: &AppCtx,
    caller: &Identity,
    frame: ParsedFrame,
) -> Result<LinkBuildUploadDto, AppError> {
    // Транспорты проверяют права до чтения тела; здесь — серверная граница
    // хелпера, как у каждого build_* (гейт link_admin).
    require_admin(caller)?;
    let ParsedFrame {
        descriptor,
        signature,
        staged,
        size,
        sha256,
    } = frame;
    let uploaded_by = caller.user_id;
    let out = ctx
        .link_builds
        .add_build(
            staged,
            size,
            sha256,
            descriptor,
            signature,
            String::new(),
            uploaded_by,
        )
        .await
        .map_err(build_error_to_app)?;
    // Замена установщика той же версии: устройствам с этой сборкой — update_hint
    // после коммита (у кого прежняя сборка скачана, но не поставлена, она отбросится
    // по несовпадению sha256).
    ctx.link_hub.hint_devices(&out.affected_device_ids);
    Ok(LinkBuildUploadDto {
        build: out.build,
        created: out.created,
        replaced: out.replaced,
    })
}

/// Tauri-вариант: тело уже в памяти; авторизация до разбора.
pub async fn link_builds_upload_from_bytes(
    ctx: &AppCtx,
    caller: &Identity,
    body: &[u8],
) -> Result<LinkBuildUploadDto, AppError> {
    require_admin(caller)?;
    let staged = ctx
        .link_builds
        .begin_staging()
        .map_err(|e| AppError::Internal {
            source_chain: format!("staging: {e}"),
        })?;
    let frame = parse_frame(body, staged, link_proto::update::MAX_INSTALLER_BYTES)
        .map_err(frame_error_to_app)?;
    build_link_builds_upload_parsed(ctx, caller, frame).await
}

pub async fn build_link_builds_list(
    ctx: &AppCtx,
    caller: &Identity,
) -> Result<Vec<LinkBuildDto>, AppError> {
    require_admin(caller)?;
    ctx.link_builds.list_builds().await
}

/// Назначение сборки каналу (или снятие при `None`); откат (D-12) без условий.
pub async fn build_link_builds_assign(
    ctx: &AppCtx,
    caller: &Identity,
    channel: String,
    build_id: Option<i64>,
) -> Result<(), AppError> {
    let admin_id = require_admin(caller)?;
    let ch = Channel::parse(&channel)
        .ok_or_else(|| validation("channel", "Неизвестный канал обновления"))?;
    let outcome = ctx
        .link_builds
        .assign_channel(ch, build_id, Some(admin_id))
        .await?;
    // D-08: сигнал после коммита, вне замыкания писателя.
    ctx.link_hub.hint_devices(&outcome.affected_device_ids);
    Ok(())
}

/// Удаление сборки (55.4 D-10): только администратор; назначенную каналу сервис не отдаст.
pub async fn build_link_builds_delete(
    ctx: &AppCtx,
    caller: &Identity,
    build_id: i64,
) -> Result<(), AppError> {
    let admin_id = require_admin(caller)?;
    let version = ctx
        .link_builds
        .delete_build(build_id, Some(admin_id))
        .await?;
    tracing::info!(admin_id, build_id, %version, "сборка Link удалена");
    Ok(())
}

pub async fn build_link_builds_test_members(
    ctx: &AppCtx,
    caller: &Identity,
) -> Result<Vec<LinkTestMemberDto>, AppError> {
    require_admin(caller)?;
    ctx.link_builds.members_list().await
}

fn parse_kind(kind: &str) -> Result<SubjectKind, AppError> {
    SubjectKind::parse(kind).ok_or_else(|| validation("kind", "Неизвестный вид участника"))
}

pub async fn build_link_builds_member_add(
    ctx: &AppCtx,
    caller: &Identity,
    kind: String,
    subject_id: String,
) -> Result<(), AppError> {
    let admin_id = require_admin(caller)?;
    let kind = parse_kind(&kind)?;
    let outcome = ctx
        .link_builds
        .member_add(kind, &subject_id, Some(admin_id))
        .await?;
    ctx.link_hub.hint_devices(&outcome.affected_device_ids);
    Ok(())
}

pub async fn build_link_builds_member_remove(
    ctx: &AppCtx,
    caller: &Identity,
    kind: String,
    subject_id: String,
) -> Result<(), AppError> {
    require_admin(caller)?;
    let kind = parse_kind(&kind)?;
    let outcome = ctx.link_builds.member_remove(kind, &subject_id).await?;
    ctx.link_hub.hint_devices(&outcome.affected_device_ids);
    Ok(())
}

/// D-24: закрепить компьютер за стабильным каналом / снять закрепление.
pub async fn build_link_builds_device_pin(
    ctx: &AppCtx,
    caller: &Identity,
    device_id: String,
    pinned: bool,
) -> Result<(), AppError> {
    let admin_id = require_admin(caller)?;
    let outcome = if pinned {
        ctx.link_builds
            .device_pin_stable(&device_id, Some(admin_id))
            .await?
    } else {
        ctx.link_builds.device_unpin_stable(&device_id).await?
    };
    ctx.link_hub.hint_devices(&outcome.affected_device_ids);
    Ok(())
}

/// Сборка и путь блоба для скачивания (D-18): `None` = текущая стабильная.
pub async fn build_link_builds_download(
    ctx: &AppCtx,
    caller: &Identity,
    build_id: Option<i64>,
) -> Result<(BuildRow, std::path::PathBuf), AppError> {
    require_admin(caller)?;
    let Some(row) = ctx.link_builds.build_for_download(build_id).await? else {
        return Err(AppError::NotFound {
            entity: "link_build",
            id: build_id.unwrap_or(0),
        });
    };
    let path = ctx.link_builds.blob_path_for(&row)?;
    Ok((row, path))
}

// ---------------------------------------------------------------------------
// Tauri commands
// ---------------------------------------------------------------------------

#[tauri::command]
#[specta::specta]
pub async fn link_invites_create(
    state: tauri::State<'_, AppCtx>,
    req: CreateInviteRequest,
) -> Result<InviteIssuedDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_invites_create(state.inner(), &caller, req).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_invites_list(
    state: tauri::State<'_, AppCtx>,
) -> Result<Vec<InviteRowDto>, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_invites_list(state.inner(), &caller).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_invites_revoke(state: tauri::State<'_, AppCtx>, id: i32) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_invites_revoke(state.inner(), &caller, i64::from(id)).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_logins_list(
    state: tauri::State<'_, AppCtx>,
) -> Result<Vec<LinkLoginRowDto>, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_logins_list(state.inner(), &caller).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_logins_revoke(
    state: tauri::State<'_, AppCtx>,
    login_id: i32,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_logins_revoke(state.inner(), &caller, i64::from(login_id)).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_devices_list(
    state: tauri::State<'_, AppCtx>,
) -> Result<Vec<BannedDeviceDto>, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_devices_list(state.inner(), &caller).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_devices_allow(
    state: tauri::State<'_, AppCtx>,
    device_id: String,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_devices_allow(state.inner(), &caller, device_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_devices_all(
    state: tauri::State<'_, AppCtx>,
) -> Result<Vec<LinkDeviceRowDto>, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_devices_all(state.inner(), &caller).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_devices_ban(
    state: tauri::State<'_, AppCtx>,
    device_id: String,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_devices_ban(state.inner(), &caller, device_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_devices_update_now(
    state: tauri::State<'_, AppCtx>,
    device_id: String,
) -> Result<UpdateNowResultDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_devices_update_now(state.inner(), &caller, device_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_devices_update_lagging(
    state: tauri::State<'_, AppCtx>,
    device_ids: Vec<String>,
) -> Result<UpdateLaggingResultDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_devices_update_lagging(state.inner(), &caller, device_ids).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_devices_hide(
    state: tauri::State<'_, AppCtx>,
    device_id: String,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_devices_hide(state.inner(), &caller, device_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_devices_show(
    state: tauri::State<'_, AppCtx>,
    device_id: String,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_devices_show(state.inner(), &caller, device_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_devices_delete(
    state: tauri::State<'_, AppCtx>,
    device_ids: Vec<String>,
) -> Result<DeleteDevicesResultDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_devices_delete(state.inner(), &caller, device_ids).await
}

#[tauri::command]
#[specta::specta]
pub async fn users_link_status(
    state: tauri::State<'_, AppCtx>,
    user_id: i32,
) -> Result<UserLinkStatusDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_users_link_status(state.inner(), &caller, i64::from(user_id)).await
}

#[tauri::command]
#[specta::specta]
pub async fn users_revoke_link(
    state: tauri::State<'_, AppCtx>,
    user_id: i32,
) -> Result<RevokeResultDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_users_revoke_link(state.inner(), &caller, i64::from(user_id)).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_builds_list(
    state: tauri::State<'_, AppCtx>,
) -> Result<Vec<LinkBuildDto>, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_builds_list(state.inner(), &caller).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_builds_assign(
    state: tauri::State<'_, AppCtx>,
    channel: String,
    build_id: Option<i32>,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_builds_assign(state.inner(), &caller, channel, build_id.map(i64::from)).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_builds_delete(
    state: tauri::State<'_, AppCtx>,
    build_id: i32,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_builds_delete(state.inner(), &caller, i64::from(build_id)).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_builds_test_members(
    state: tauri::State<'_, AppCtx>,
) -> Result<Vec<LinkTestMemberDto>, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_builds_test_members(state.inner(), &caller).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_builds_member_add(
    state: tauri::State<'_, AppCtx>,
    kind: String,
    subject_id: String,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_builds_member_add(state.inner(), &caller, kind, subject_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_builds_member_remove(
    state: tauri::State<'_, AppCtx>,
    kind: String,
    subject_id: String,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_builds_member_remove(state.inner(), &caller, kind, subject_id).await
}

#[tauri::command]
#[specta::specta]
pub async fn link_builds_device_pin(
    state: tauri::State<'_, AppCtx>,
    device_id: String,
    pinned: bool,
) -> Result<(), AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    build_link_builds_device_pin(state.inner(), &caller, device_id, pinned).await
}

/// Raw-команда загрузки сборки (не в specta): тело = кадр, см. шапку модуля.
#[tauri::command]
pub async fn link_builds_upload(
    state: tauri::State<'_, AppCtx>,
    request: tauri::ipc::Request<'_>,
) -> Result<LinkBuildUploadDto, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let tauri::ipc::InvokeBody::Raw(bytes) = request.body() else {
        return Err(validation("body", "Ожидалось бинарное тело запроса"));
    };
    link_builds_upload_from_bytes(state.inner(), &caller, bytes).await
}

/// Raw-команда скачивания установщика (не в specta): ответ — байты файла.
#[tauri::command]
pub async fn link_builds_download(
    state: tauri::State<'_, AppCtx>,
    request: tauri::ipc::Request<'_>,
) -> Result<tauri::ipc::Response, AppError> {
    let caller = resolve_tauri_identity(state.inner()).await?;
    let build_id = match request.headers().get("x-build-id") {
        None => None,
        Some(v) => Some(
            v.to_str()
                .ok()
                .and_then(|t| t.parse::<i64>().ok())
                .ok_or_else(|| validation("x-build-id", "Некорректный номер сборки"))?,
        ),
    };
    let (_row, path) = build_link_builds_download(state.inner(), &caller, build_id).await?;
    let bytes = tokio::fs::read(&path)
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("read build blob: {e}"),
        })?;
    Ok(tauri::ipc::Response::new(bytes))
}
