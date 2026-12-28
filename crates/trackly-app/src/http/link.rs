//! Публичные маршруты Trackly Link (Phase 44-11): enrollment, вход паролем,
//! автовход SSO, возобновление, выход.
//!
//! Маршруты стоят ВНЕ защиты сессией (вход ещё не выполнен), поэтому каждый вход
//! сначала проверяет устройство по заголовкам `x-link-device` / `x-link-secret`
//! (D-13) и только потом смотрит пароль или токен Kerberos. Тела ошибок — всегда
//! JSON `{ code, message }` без деталей Kerberos, keytab и БД. Пароли, токены и
//! заголовок `Authorization` в журнал не пишутся.

use std::net::SocketAddr;
use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::{ConnectInfo, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use link_proto::{
    DeviceStatusResponse, EnrollRequest, EnrollResponse, LinkAuthResponse, LinkError,
    LinkLoginRequest, LinkMethod, LinkUser, ResumeRequest, HEADER_DEVICE, HEADER_INSTANCE,
    HEADER_SECRET, LINK_BAD_CREDENTIALS, LINK_DEVICE_BANNED, LINK_DEVICE_EXISTS,
    LINK_INVITE_EXPIRED, LINK_INVITE_INVALID, LINK_INVITE_USED, LINK_REVOKED, LINK_SSO_CLOCK_SKEW,
    LINK_SSO_DENIED, LINK_SSO_DISABLED, LINK_USER_BLOCKED,
};
use tower_sessions::{Expiry, Session};
use trackly_core::auth::{authorize, Action, Identity, Role};
use trackly_core::error::AppError;

use crate::context::AppCtx;
use crate::dto::auth::{LoginRequest, UserDto};
use crate::dto::link::{
    BannedDeviceDto, CreateInviteRequest, InviteIssuedDto, InviteRowDto, LinkDeviceRowDto,
    LinkLoginRowDto, RevokeResultDto, UserLinkStatusDto,
};
use crate::error_axum::AppErrorResponse;
use crate::http::auth::{establish_session, session_identity};
use crate::http::sso::{negotiate_header, negotiate_identity, SsoFailure};
use crate::services::im_moderation_service::ModKey;
use crate::services::link_service::{
    DeviceError, DeviceMeta, EnrollError, LoginMethod, ResumeError,
};
use crate::tauri_cmds::link as link_cmds;

/// Ключ сессии: устройство Link, с которого выполнен вход.
pub const SESSION_DEVICE_KEY: &str = "link_device_id";
/// Ключ сессии: запись входа Link (для выхода и отзыва).
pub const SESSION_LOGIN_KEY: &str = "link_login_id";
/// Ключ сессии: отметка запуска клиента Link (D-25).
pub const SESSION_INSTANCE_KEY: &str = "link_instance";

/// Имена публичных маршрутов Link (вне session-гейта). Остальные `link_*` — админ-API.
pub const PUBLIC_ROUTES: [&str; 9] = [
    "link_enroll",
    "link_auth_login",
    "link_auth_sso",
    "link_resume",
    "link_logout",
    "link_device_status",
    "link_update_check",
    "link_update_download",
    "link_device_ws",
];

const LINK_BAD_REQUEST: &str = "LINK_BAD_REQUEST";
const LINK_DEVICE_UNKNOWN: &str = "LINK_DEVICE_UNKNOWN";
const LINK_SSO_CHALLENGE: &str = "LINK_SSO_CHALLENGE";
const LINK_NO_SESSION: &str = "LINK_NO_SESSION";
const LINK_INTERNAL: &str = "LINK_INTERNAL";

const MAX_META_LEN: usize = 128;
const MAX_INSTANCE_LEN: usize = 64;

// ---------------------------------------------------------------------------
// Ответы
// ---------------------------------------------------------------------------

pub(crate) fn link_err(status: StatusCode, code: &str, message: &str) -> Response {
    (
        status,
        Json(LinkError {
            code: code.to_string(),
            message: message.to_string(),
        }),
    )
        .into_response()
}

fn internal_err(e: &AppError) -> Response {
    tracing::error!("Link: внутренняя ошибка: {e}");
    link_err(
        StatusCode::INTERNAL_SERVER_ERROR,
        LINK_INTERNAL,
        "Внутренняя ошибка сервера",
    )
}

/// Ошибка входа/сопоставления учётки → ответ Link.
fn app_err_to_link(e: &AppError) -> Response {
    match e {
        AppError::Unauthorized => link_err(
            StatusCode::UNAUTHORIZED,
            LINK_BAD_CREDENTIALS,
            "Неверный логин или пароль",
        ),
        AppError::AccessBlocked { .. }
        | AppError::RegistrationPending { .. }
        | AppError::Forbidden => link_err(
            StatusCode::FORBIDDEN,
            LINK_USER_BLOCKED,
            "Доступ пользователя закрыт",
        ),
        other => internal_err(other),
    }
}

fn device_err(e: DeviceError) -> Response {
    match e {
        DeviceError::Banned => link_err(
            StatusCode::FORBIDDEN,
            LINK_DEVICE_BANNED,
            "Устройству запрещён вход",
        ),
        // Неизвестное устройство и неверный секрет неразличимы (без утечки причины).
        DeviceError::Unknown | DeviceError::BadSecret => link_err(
            StatusCode::UNAUTHORIZED,
            LINK_DEVICE_UNKNOWN,
            "Устройство не распознано",
        ),
        DeviceError::Internal(a) => internal_err(&a),
    }
}

fn parse_body<T: serde::de::DeserializeOwned>(body: &Bytes) -> Result<T, Box<Response>> {
    serde_json::from_slice(body).map_err(|_| {
        Box::new(link_err(
            StatusCode::BAD_REQUEST,
            LINK_BAD_REQUEST,
            "Некорректное тело запроса",
        ))
    })
}

pub(super) fn peer_ip(ci: &Option<Extension<ConnectInfo<SocketAddr>>>) -> Option<String> {
    ci.as_ref().map(|Extension(c)| c.0.ip().to_string())
}

// ---------------------------------------------------------------------------
// Проверка устройства (D-13) — ПЕРЕД паролем / токеном
// ---------------------------------------------------------------------------

/// Заголовки устройства → `device_id`; ошибка — готовый ответ.
pub(super) async fn verify_device_headers(
    ctx: &AppCtx,
    headers: &HeaderMap,
    ip: Option<&str>,
) -> Result<String, Box<Response>> {
    let get = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|v| !v.is_empty())
    };
    let (Some(device_id), Some(secret)) = (get(HEADER_DEVICE), get(HEADER_SECRET)) else {
        return Err(Box::new(device_err(DeviceError::Unknown)));
    };
    ctx.link
        .verify_device_from(device_id, secret, ip)
        .await
        .map_err(|e| Box::new(device_err(e)))?;
    Ok(device_id.to_string())
}

/// Отметка запуска из заголовка; пустая, если заголовка нет или он не годится.
fn launch_instance(headers: &HeaderMap) -> String {
    headers
        .get(HEADER_INSTANCE)
        .and_then(|v| v.to_str().ok())
        .filter(|v| v.len() <= MAX_INSTANCE_LEN && v.is_ascii())
        .unwrap_or_default()
        .to_string()
}

/// Сессия для устройства Link: identity + привязка к устройству, запуску и входу.
async fn open_link_session(
    ctx: &AppCtx,
    session: &Session,
    user: &UserDto,
    device_id: &str,
    instance: &str,
    login_id: i64,
) -> Result<(), AppError> {
    // Ключ режима, который получит новый сеанс (D-25).
    let keep = ModKey::Link {
        device_id: device_id.to_string(),
        instance: instance.to_string(),
        user_id: user.id,
    };
    // flush → insert identity → expiry (T-05-SF) — внутри establish_session.
    establish_session(
        ctx,
        session,
        user,
        Expiry::OnInactivity(time::Duration::days(30)),
        Some(&keep),
    )
    .await?;
    for (k, v) in [
        (SESSION_DEVICE_KEY, device_id),
        (SESSION_INSTANCE_KEY, instance),
    ] {
        session.insert(k, v).await.map_err(|e| AppError::Internal {
            source_chain: format!("session insert (link device): {e}"),
        })?;
    }
    session
        .insert(SESSION_LOGIN_KEY, login_id)
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("session insert (link login): {e}"),
        })?;
    // D-25: режимы прежних запусков и других пользователей этого устройства закрываются
    // причиной «Link был закрыт». Сбой журнала вход не срывает.
    if let Err(e) = ctx
        .chatmod
        .close_link_modes(device_id, Some((instance, user.id)))
        .await
    {
        tracing::warn!("chatmod: не удалось закрыть прежние режимы Link: {e}");
    }
    Ok(())
}

/// Право модерации по серверной матрице ролей, а не по строке роли у клиента (D-25).
fn can_moderate(user: &UserDto) -> bool {
    Role::from_str(&user.role).is_ok_and(|role| {
        let who = Identity {
            user_id: Some(user.id),
            role,
        };
        authorize(&who, &Action::ModerateChat).is_ok()
    })
}

fn auth_response(user: &UserDto, method: LinkMethod, device_token: Option<String>) -> Response {
    (
        StatusCode::OK,
        Json(LinkAuthResponse {
            user: LinkUser {
                id: user.id,
                login: user.login.clone(),
                display_name: user.full_name.clone(),
                can_moderate: can_moderate(user),
            },
            method,
            device_token,
        }),
    )
        .into_response()
}

// ---------------------------------------------------------------------------
// link_enroll
// ---------------------------------------------------------------------------

fn valid_meta(r: &EnrollRequest) -> bool {
    uuid::Uuid::parse_str(&r.device_id).is_ok()
        && [&r.hostname, &r.os, &r.arch, &r.client_version]
            .iter()
            .all(|s| s.chars().count() <= MAX_META_LEN)
}

/// `POST /api/v1/link_enroll` — погашение кода; только `deviceSecret`, без сессии (D-04).
pub async fn handler_enroll(
    State(ctx): State<AppCtx>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    body: Bytes,
) -> Response {
    let req: EnrollRequest = match parse_body(&body) {
        Ok(r) => r,
        Err(resp) => return *resp,
    };
    if !valid_meta(&req) {
        return link_err(
            StatusCode::BAD_REQUEST,
            LINK_BAD_REQUEST,
            "Некорректные данные устройства",
        );
    }
    let meta = DeviceMeta {
        device_id: req.device_id.clone(),
        hostname: req.hostname.clone(),
        os: req.os.clone(),
        arch: req.arch.clone(),
        client_version: req.client_version.clone(),
        ip: peer_ip(&connect_info),
    };
    match ctx.link.enroll(&req.secret, meta).await {
        Ok(device_secret) => {
            (StatusCode::OK, Json(EnrollResponse { device_secret })).into_response()
        }
        Err(EnrollError::InviteInvalid) | Err(EnrollError::InviteRevoked) => link_err(
            StatusCode::BAD_REQUEST,
            LINK_INVITE_INVALID,
            "Код не распознан",
        ),
        Err(EnrollError::InviteExpired) => link_err(
            StatusCode::GONE,
            LINK_INVITE_EXPIRED,
            "Срок действия кода истёк",
        ),
        Err(EnrollError::InviteUsed) => link_err(
            StatusCode::CONFLICT,
            LINK_INVITE_USED,
            "Код уже использован",
        ),
        Err(EnrollError::DeviceExists) => link_err(
            StatusCode::CONFLICT,
            LINK_DEVICE_EXISTS,
            "Устройство уже зарегистрировано",
        ),
        Err(EnrollError::Internal(AppError::Validation { .. })) => link_err(
            StatusCode::BAD_REQUEST,
            LINK_BAD_REQUEST,
            "Некорректные данные устройства",
        ),
        Err(EnrollError::Internal(e)) => internal_err(&e),
    }
}

// ---------------------------------------------------------------------------
// link_auth_login
// ---------------------------------------------------------------------------

/// `POST /api/v1/link_auth_login` — вход паролем; выдаёт `deviceToken` (D-10).
pub async fn handler_login(
    State(ctx): State<AppCtx>,
    session: Session,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    // D-13: устройство — раньше пароля.
    let device_id =
        match verify_device_headers(&ctx, &headers, peer_ip(&connect_info).as_deref()).await {
            Ok(d) => d,
            Err(resp) => return *resp,
        };
    let req: LinkLoginRequest = match parse_body(&body) {
        Ok(r) => r,
        Err(resp) => return *resp,
    };
    let user = match ctx
        .auth
        .login(LoginRequest {
            login: req.login.clone(),
            password: req.password.clone(),
            remember: true,
        })
        .await
    {
        Ok(u) => u,
        Err(e) => return app_err_to_link(&e),
    };
    let issued = match ctx
        .link
        .record_login(&device_id, user.id, LoginMethod::Password)
        .await
    {
        Ok(i) => i,
        Err(e) => return internal_err(&e),
    };
    let instance = launch_instance(&headers);
    if let Err(e) = open_link_session(
        &ctx,
        &session,
        &user,
        &device_id,
        &instance,
        issued.login_id,
    )
    .await
    {
        return internal_err(&e);
    }
    auth_response(&user, LinkMethod::Password, issued.device_token)
}

// ---------------------------------------------------------------------------
// link_auth_sso
// ---------------------------------------------------------------------------

fn sso_challenge(reply: Option<&[u8]>) -> Response {
    let mut resp = link_err(
        StatusCode::UNAUTHORIZED,
        LINK_SSO_CHALLENGE,
        "Требуется вход через Active Directory",
    );
    if let Some(hv) = negotiate_header(reply) {
        resp.headers_mut().insert(header::WWW_AUTHENTICATE, hv);
    }
    resp
}

/// Завершение SSO-входа после проверенного билета: сопоставление учётки,
/// запись входа, сессия. Вынесено, чтобы тестироваться без настоящего Kerberos.
pub async fn complete_sso_login(
    ctx: &AppCtx,
    session: &Session,
    headers: &HeaderMap,
    device_id: &str,
    ad_username: &str,
    reply_token: &[u8],
) -> Response {
    let user = match ctx.auth.sso_login(ad_username, ad_username).await {
        Ok(u) => u,
        Err(AppError::Unauthorized) => {
            return link_err(
                StatusCode::UNAUTHORIZED,
                LINK_SSO_DENIED,
                "Не удалось подтвердить вход через Active Directory",
            )
        }
        Err(e) => return app_err_to_link(&e),
    };
    if !user.is_active {
        return link_err(
            StatusCode::FORBIDDEN,
            LINK_USER_BLOCKED,
            "Доступ пользователя закрыт",
        );
    }
    let issued = match ctx
        .link
        .record_login(device_id, user.id, LoginMethod::Sso)
        .await
    {
        Ok(i) => i,
        Err(e) => return internal_err(&e),
    };
    let instance = launch_instance(headers);
    if let Err(e) =
        open_link_session(ctx, session, &user, device_id, &instance, issued.login_id).await
    {
        return internal_err(&e);
    }
    let mut resp = auth_response(&user, LinkMethod::Sso, None);
    if !reply_token.is_empty() {
        if let Some(hv) = negotiate_header(Some(reply_token)) {
            resp.headers_mut().insert(header::WWW_AUTHENTICATE, hv);
        }
    }
    resp
}

/// `GET /api/v1/link_auth_sso` — автовход по Kerberos (D-09).
pub async fn handler_sso(
    State(ctx): State<AppCtx>,
    session: Session,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
) -> Response {
    // D-13: устройство — раньше токена Kerberos.
    let device_id =
        match verify_device_headers(&ctx, &headers, peer_ip(&connect_info).as_deref()).await {
            Ok(d) => d,
            Err(resp) => return *resp,
        };
    match negotiate_identity(&ctx, &headers).await {
        Ok(n) => {
            complete_sso_login(
                &ctx,
                &session,
                &headers,
                &device_id,
                &n.username,
                &n.reply_token,
            )
            .await
        }
        Err(SsoFailure::Disabled) | Err(SsoFailure::KeytabUnavailable) => link_err(
            StatusCode::SERVICE_UNAVAILABLE,
            LINK_SSO_DISABLED,
            "Вход через Active Directory недоступен на этом сервере",
        ),
        Err(SsoFailure::Challenge(reply)) => sso_challenge(reply.as_deref()),
        Err(SsoFailure::ClockSkew) => link_err(
            StatusCode::UNAUTHORIZED,
            LINK_SSO_CLOCK_SKEW,
            crate::http::sso::CLOCK_SKEW_MESSAGE,
        ),
        Err(SsoFailure::BadToken) | Err(SsoFailure::Denied) => link_err(
            StatusCode::UNAUTHORIZED,
            LINK_SSO_DENIED,
            "Не удалось подтвердить вход через Active Directory",
        ),
    }
}

// ---------------------------------------------------------------------------
// link_device_status
// ---------------------------------------------------------------------------

/// `POST /api/v1/link_device_status` — запрещено ли устройство (G-2). Только
/// сообщает статус (D-13: снимает запрет лишь администратор), без сессии (D-14).
pub async fn handler_device_status(
    State(ctx): State<AppCtx>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
) -> Response {
    let get = |name: &str| {
        headers
            .get(name)
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|v| !v.is_empty())
    };
    let (Some(device_id), Some(secret)) = (get(HEADER_DEVICE), get(HEADER_SECRET)) else {
        return device_err(DeviceError::Unknown);
    };
    let ip = peer_ip(&connect_info);
    match ctx
        .link
        .verify_device_from(device_id, secret, ip.as_deref())
        .await
    {
        Ok(()) => {
            // W-3: владелец входа отключён или удалён — тот же ответ, что у запрещённого
            // устройства, без раскрытия причины.
            match ctx.link.device_owner_blocked(device_id).await {
                Ok(banned) => {
                    (StatusCode::OK, Json(DeviceStatusResponse { banned })).into_response()
                }
                Err(e) => crate::error_axum::AppErrorResponse(e).into_response(),
            }
        }
        Err(DeviceError::Banned) => {
            (StatusCode::OK, Json(DeviceStatusResponse { banned: true })).into_response()
        }
        Err(e) => device_err(e),
    }
}

// ---------------------------------------------------------------------------
// link_update_check / link_update_download (UPD-05, D-14)
// ---------------------------------------------------------------------------

/// Одинаковый ответ на любой «нельзя» при скачивании: не раскрываем существование сборок.
fn download_not_found() -> Response {
    StatusCode::NOT_FOUND.into_response()
}

/// `POST /api/v1/link_update_check` — «твоя» сборка. 204: обновлять нечего (сборки
/// нет или версия клиента равна назначенной). Сравнение только на равенство (D-12):
/// после отката устройство получает прежнюю, более старую сборку. Без сессии.
pub async fn handler_update_check(
    State(ctx): State<AppCtx>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let ip = peer_ip(&connect_info);
    let device_id = match verify_device_headers(&ctx, &headers, ip.as_deref()).await {
        Ok(d) => d,
        Err(r) => return *r,
    };
    let req: link_proto::UpdateCheckRequest = match parse_body(&body) {
        Ok(r) => r,
        Err(r) => return *r,
    };
    if let Err(e) = ctx
        .link_builds
        .record_check(&device_id, &req.current_version)
        .await
    {
        return internal_err(&e);
    }
    let target = match ctx.link_builds.resolve_target(&device_id).await {
        Ok(t) => t,
        Err(e) => return internal_err(&e),
    };
    let Some(target) = target else {
        return StatusCode::NO_CONTENT.into_response();
    };
    if target.build.version == req.current_version {
        return StatusCode::NO_CONTENT.into_response();
    }
    let b = target.build;
    (
        StatusCode::OK,
        Json(link_proto::UpdateTarget {
            version: b.version,
            sha256: b.sha256,
            size: u64::try_from(b.size).unwrap_or(0),
            descriptor: b.descriptor,
            signature: b.signature,
        }),
    )
        .into_response()
}

#[derive(serde::Deserialize)]
pub struct DownloadQuery {
    sha256: Option<String>,
}

/// `GET /api/v1/link_update_download?sha256=...` — отдаёт только сборку, которую
/// резолвер выбрал для ЭТОГО устройства; всё остальное — одинаковый 404 (T-45-29).
pub async fn handler_update_download(
    State(ctx): State<AppCtx>,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    axum::extract::Query(q): axum::extract::Query<DownloadQuery>,
    headers: HeaderMap,
    req: axum::extract::Request,
) -> Response {
    use tower::ServiceExt;
    let ip = peer_ip(&connect_info);
    let device_id = match verify_device_headers(&ctx, &headers, ip.as_deref()).await {
        Ok(d) => d,
        Err(r) => return *r,
    };
    let wanted = q.sha256.unwrap_or_default().to_ascii_lowercase();
    if wanted.len() != 64 || !wanted.bytes().all(|b| b.is_ascii_hexdigit()) {
        return download_not_found();
    }
    let target = match ctx.link_builds.resolve_target(&device_id).await {
        Ok(Some(t)) => t,
        Ok(None) => return download_not_found(),
        Err(e) => return internal_err(&e),
    };
    // Единственная проверка соответствия резолверу (якорь мутационной проверки).
    if target.build.sha256.to_ascii_lowercase() != wanted {
        return download_not_found();
    }
    let path = match ctx.link_builds.blob_path_for(&target.build) {
        Ok(p) => p,
        Err(_) => return download_not_found(),
    };
    let Some(permit) = ctx.link_builds.try_acquire_download() else {
        let mut r = StatusCode::SERVICE_UNAVAILABLE.into_response();
        r.headers_mut()
            .insert(header::RETRY_AFTER, header::HeaderValue::from_static("30"));
        return r;
    };
    let served = tower_http::services::ServeFile::new(&path)
        .oneshot(req)
        .await;
    let res = match served {
        Ok(r) => r,
        Err(never) => match never {},
    };
    // Разрешение семафора живёт, пока живёт поток тела ответа: тело файла
    // читается лениво при отдаче, поэтому `drop(permit)` до тела снял бы лимит
    // одновременных передач. Разрешение уходит в замыкание потока и освобождается
    // при его дропе (тело дочитано, клиент отвалился или ответ отброшен).
    let mut res = res.map(move |body| {
        use futures_util::StreamExt;
        let stream = axum::body::Body::new(body).into_data_stream();
        axum::body::Body::from_stream(stream.map(move |chunk| {
            let _keep = &permit;
            chunk
        }))
    });
    let h = res.headers_mut();
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        header::HeaderValue::from_static("nosniff"),
    );
    h.insert(
        header::CACHE_CONTROL,
        header::HeaderValue::from_static("private, no-store"),
    );
    h.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("application/octet-stream"),
    );
    h.insert(
        header::CONTENT_DISPOSITION,
        header::HeaderValue::from_static("attachment; filename=\"trackly-link-setup.exe\""),
    );
    res
}

// ---------------------------------------------------------------------------
// link_resume
// ---------------------------------------------------------------------------

/// `POST /api/v1/link_resume` — вход по токену устройства без пароля.
pub async fn handler_resume(
    State(ctx): State<AppCtx>,
    session: Session,
    connect_info: Option<Extension<ConnectInfo<SocketAddr>>>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let device_id =
        match verify_device_headers(&ctx, &headers, peer_ip(&connect_info).as_deref()).await {
            Ok(d) => d,
            Err(resp) => return *resp,
        };
    let req: ResumeRequest = match parse_body(&body) {
        Ok(r) => r,
        Err(resp) => return *resp,
    };
    let row = match ctx
        .link
        .resume_by_token(&req.device_token, &device_id)
        .await
    {
        Ok(r) => r,
        Err(ResumeError::Invalid) => {
            return link_err(
                StatusCode::UNAUTHORIZED,
                LINK_BAD_CREDENTIALS,
                "Токен входа недействителен",
            )
        }
        Err(ResumeError::Revoked) => {
            return link_err(
                StatusCode::UNAUTHORIZED,
                LINK_REVOKED,
                "Вход отозван, требуется повторный вход",
            )
        }
        Err(ResumeError::DeviceBanned) => {
            return link_err(
                StatusCode::FORBIDDEN,
                LINK_DEVICE_BANNED,
                "Устройству запрещён вход",
            )
        }
        Err(ResumeError::UserInactive) => {
            return link_err(
                StatusCode::FORBIDDEN,
                LINK_USER_BLOCKED,
                "Доступ пользователя закрыт",
            )
        }
        Err(ResumeError::Internal(e)) => return internal_err(&e),
    };
    let user = match ctx.auth.get_user_by_id(row.user_id).await {
        Ok(u) => u,
        Err(e) => return internal_err(&e),
    };
    if !user.is_active {
        return link_err(
            StatusCode::FORBIDDEN,
            LINK_USER_BLOCKED,
            "Доступ пользователя закрыт",
        );
    }
    let instance = launch_instance(&headers);
    if let Err(e) = open_link_session(
        &ctx,
        &session,
        &user,
        &row.device_id,
        &instance,
        row.login_id,
    )
    .await
    {
        return internal_err(&e);
    }
    let method = if row.method == "sso" {
        LinkMethod::Sso
    } else {
        LinkMethod::Password
    };
    auth_response(&user, method, None)
}

// ---------------------------------------------------------------------------
// link_logout
// ---------------------------------------------------------------------------

/// `POST /api/v1/link_logout` — отзыв токена входа (устройство НЕ банится, D-11).
pub async fn handler_logout(State(ctx): State<AppCtx>, session: Session) -> Response {
    let login_id = match session.get::<i64>(SESSION_LOGIN_KEY).await {
        Ok(Some(id)) => id,
        _ => {
            return link_err(
                StatusCode::UNAUTHORIZED,
                LINK_NO_SESSION,
                "Нет активного входа Link",
            )
        }
    };
    if let Err(e) = ctx.link.logout(login_id).await {
        return internal_err(&e);
    }
    // D-25: выход выключает режим Link этого запуска («выход из учётной записи»).
    crate::http::auth::close_session_mode(
        &ctx,
        &session,
        crate::services::im_moderation_service::ModeOffReason::Logout,
    )
    .await;
    if let Err(e) = session.flush().await {
        tracing::error!("Link: не удалось сбросить сессию при выходе: {e}");
        return link_err(
            StatusCode::INTERNAL_SERVER_ERROR,
            LINK_INTERNAL,
            "Внутренняя ошибка сервера",
        );
    }
    (StatusCode::OK, Json(serde_json::json!({ "ok": true }))).into_response()
}

// ---------------------------------------------------------------------------
// Админ-API Link (Phase 44-16): под сессией, роль Admin проверяют `build_link_*`
// ---------------------------------------------------------------------------

#[derive(Debug, serde::Deserialize)]
struct CreateInvitePayload {
    req: CreateInviteRequest,
}

#[derive(Debug, serde::Deserialize)]
struct IdPayload {
    id: i64,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct LoginIdPayload {
    login_id: i64,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeviceIdPayload {
    device_id: String,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeviceIdsPayload {
    device_ids: Vec<String>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct UserIdPayload {
    user_id: i64,
}

async fn admin_invites_create(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<CreateInvitePayload>,
) -> Result<Json<InviteIssuedDto>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    Ok(Json(
        link_cmds::build_link_invites_create(&ctx, &caller, p.req).await?,
    ))
}

async fn admin_invites_list(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<Vec<InviteRowDto>>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    Ok(Json(
        link_cmds::build_link_invites_list(&ctx, &caller).await?,
    ))
}

async fn admin_invites_revoke(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<IdPayload>,
) -> Result<Json<()>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    link_cmds::build_link_invites_revoke(&ctx, &caller, p.id).await?;
    Ok(Json(()))
}

async fn admin_logins_list(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<Vec<LinkLoginRowDto>>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    Ok(Json(
        link_cmds::build_link_logins_list(&ctx, &caller).await?,
    ))
}

async fn admin_logins_revoke(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<LoginIdPayload>,
) -> Result<Json<()>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    link_cmds::build_link_logins_revoke(&ctx, &caller, p.login_id).await?;
    Ok(Json(()))
}

async fn admin_devices_list(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<Vec<BannedDeviceDto>>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    Ok(Json(
        link_cmds::build_link_devices_list(&ctx, &caller).await?,
    ))
}

async fn admin_devices_all(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<Vec<LinkDeviceRowDto>>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    Ok(Json(
        link_cmds::build_link_devices_all(&ctx, &caller).await?,
    ))
}

async fn admin_devices_ban(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<DeviceIdPayload>,
) -> Result<Json<()>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    link_cmds::build_link_devices_ban(&ctx, &caller, p.device_id).await?;
    Ok(Json(()))
}

async fn admin_devices_allow(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<DeviceIdPayload>,
) -> Result<Json<()>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    link_cmds::build_link_devices_allow(&ctx, &caller, p.device_id).await?;
    Ok(Json(()))
}

async fn admin_devices_update_now(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<DeviceIdPayload>,
) -> Result<Json<crate::dto::link::UpdateNowResultDto>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    Ok(Json(
        link_cmds::build_link_devices_update_now(&ctx, &caller, p.device_id).await?,
    ))
}

async fn admin_devices_update_lagging(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<DeviceIdsPayload>,
) -> Result<Json<crate::dto::link::UpdateLaggingResultDto>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    Ok(Json(
        link_cmds::build_link_devices_update_lagging(&ctx, &caller, p.device_ids).await?,
    ))
}

async fn admin_devices_hide(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<DeviceIdPayload>,
) -> Result<Json<()>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    link_cmds::build_link_devices_hide(&ctx, &caller, p.device_id).await?;
    Ok(Json(()))
}

async fn admin_devices_show(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<DeviceIdPayload>,
) -> Result<Json<()>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    link_cmds::build_link_devices_show(&ctx, &caller, p.device_id).await?;
    Ok(Json(()))
}

async fn admin_devices_delete(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<DeviceIdsPayload>,
) -> Result<Json<crate::dto::link::DeleteDevicesResultDto>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    Ok(Json(
        link_cmds::build_link_devices_delete(&ctx, &caller, p.device_ids).await?,
    ))
}

async fn admin_users_link_status(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<UserIdPayload>,
) -> Result<Json<UserLinkStatusDto>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    Ok(Json(
        link_cmds::build_users_link_status(&ctx, &caller, p.user_id).await?,
    ))
}

async fn admin_users_revoke_link(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<UserIdPayload>,
) -> Result<Json<RevokeResultDto>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    Ok(Json(
        link_cmds::build_users_revoke_link(&ctx, &caller, p.user_id).await?,
    ))
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct AssignPayload {
    channel: String,
    build_id: Option<i64>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct MemberPayload {
    kind: String,
    subject_id: String,
}

#[derive(Debug, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct PinPayload {
    device_id: String,
    pinned: bool,
}

async fn admin_builds_list(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<Vec<crate::dto::link::LinkBuildDto>>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    Ok(Json(
        link_cmds::build_link_builds_list(&ctx, &caller).await?,
    ))
}

async fn admin_builds_assign(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<AssignPayload>,
) -> Result<Json<()>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    link_cmds::build_link_builds_assign(&ctx, &caller, p.channel, p.build_id).await?;
    Ok(Json(()))
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeleteBuildPayload {
    build_id: i64,
}

async fn admin_builds_delete(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<DeleteBuildPayload>,
) -> Result<Json<()>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    link_cmds::build_link_builds_delete(&ctx, &caller, p.build_id).await?;
    Ok(Json(()))
}

async fn admin_builds_test_members(
    State(ctx): State<AppCtx>,
    session: Session,
) -> Result<Json<Vec<crate::dto::link::LinkTestMemberDto>>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    Ok(Json(
        link_cmds::build_link_builds_test_members(&ctx, &caller).await?,
    ))
}

async fn admin_builds_member_add(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<MemberPayload>,
) -> Result<Json<()>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    link_cmds::build_link_builds_member_add(&ctx, &caller, p.kind, p.subject_id).await?;
    Ok(Json(()))
}

async fn admin_builds_member_remove(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<MemberPayload>,
) -> Result<Json<()>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    link_cmds::build_link_builds_member_remove(&ctx, &caller, p.kind, p.subject_id).await?;
    Ok(Json(()))
}

async fn admin_builds_device_pin(
    State(ctx): State<AppCtx>,
    session: Session,
    Json(p): Json<PinPayload>,
) -> Result<Json<()>, AppErrorResponse> {
    let caller = session_identity(&session).await?;
    link_cmds::build_link_builds_device_pin(&ctx, &caller, p.device_id, p.pinned).await?;
    Ok(Json(()))
}

/// Админ-маршруты Link: сессия обязательна (401), роль Admin — в `build_link_*` (403).
fn admin_router() -> Router<AppCtx> {
    Router::new()
        .route("/api/v1/link_invites_create", post(admin_invites_create))
        .route("/api/v1/link_invites_list", post(admin_invites_list))
        .route("/api/v1/link_invites_revoke", post(admin_invites_revoke))
        .route("/api/v1/link_logins_list", post(admin_logins_list))
        .route("/api/v1/link_logins_revoke", post(admin_logins_revoke))
        .route("/api/v1/link_devices_list", post(admin_devices_list))
        .route("/api/v1/link_devices_allow", post(admin_devices_allow))
        .route("/api/v1/link_devices_all", post(admin_devices_all))
        .route("/api/v1/link_devices_ban", post(admin_devices_ban))
        .route(
            "/api/v1/link_devices_update_now",
            post(admin_devices_update_now),
        )
        .route(
            "/api/v1/link_devices_update_lagging",
            post(admin_devices_update_lagging),
        )
        .route("/api/v1/link_devices_hide", post(admin_devices_hide))
        .route("/api/v1/link_devices_show", post(admin_devices_show))
        .route("/api/v1/link_devices_delete", post(admin_devices_delete))
        .route("/api/v1/users_link_status", post(admin_users_link_status))
        .route("/api/v1/users_revoke_link", post(admin_users_revoke_link))
        .route("/api/v1/link_builds_list", post(admin_builds_list))
        .route("/api/v1/link_builds_assign", post(admin_builds_assign))
        .route("/api/v1/link_builds_delete", post(admin_builds_delete))
        .route(
            "/api/v1/link_builds_test_members",
            post(admin_builds_test_members),
        )
        .route(
            "/api/v1/link_builds_member_add",
            post(admin_builds_member_add),
        )
        .route(
            "/api/v1/link_builds_member_remove",
            post(admin_builds_member_remove),
        )
        .route(
            "/api/v1/link_builds_device_pin",
            post(admin_builds_device_pin),
        )
}

// ---------------------------------------------------------------------------
// Router
// ---------------------------------------------------------------------------

/// Свой rate limit (1 запрос/с, burst 5, по IP пира) — корзина не общая с auth_login.
macro_rules! own_governor {
    () => {
        tower_governor::GovernorLayer::new(Arc::new(
            tower_governor::governor::GovernorConfigBuilder::default()
                .per_second(1)
                .burst_size(5)
                .finish()
                .expect("governor config build failed"),
        ))
    };
}

/// Публичный router Link; сливается в `build_router` вне защищённых маршрутов.
pub fn router() -> Router<AppCtx> {
    // Свои корзины rate limit у enroll и у входа паролем: не делим с auth_login.
    let enroll = Router::new()
        .route(link_proto::PATH_ENROLL, post(handler_enroll))
        .route_layer(own_governor!());
    let login = Router::new()
        .route(link_proto::PATH_AUTH_LOGIN, post(handler_login))
        .route_layer(own_governor!());
    let status = Router::new()
        .route(link_proto::PATH_DEVICE_STATUS, post(handler_device_status))
        .route_layer(own_governor!());
    // Проверка обновления: на RDS/NAT за одним IP сидит много Link, поэтому burst
    // с запасом (60 с шагом 1/с); скачивание — отдельная корзина и семафор сервиса.
    let update_check = Router::new()
        .route(link_proto::PATH_UPDATE_CHECK, post(handler_update_check))
        .route_layer(tower_governor::GovernorLayer::new(Arc::new(
            tower_governor::governor::GovernorConfigBuilder::default()
                .per_second(1)
                .burst_size(60)
                .finish()
                .expect("governor config build failed"),
        )));
    let update_download = Router::new()
        .route(
            link_proto::PATH_UPDATE_DOWNLOAD,
            get(handler_update_download),
        )
        .route_layer(tower_governor::GovernorLayer::new(Arc::new(
            tower_governor::governor::GovernorConfigBuilder::default()
                .per_second(1)
                .burst_size(20)
                .finish()
                .expect("governor config build failed"),
        )));
    // Связь устройства (WS по заголовкам, без сессии): burst с запасом на NAT/RDS.
    let device_ws = Router::new()
        .route(
            link_proto::PATH_DEVICE_WS,
            get(super::link_device_ws::handler_device_ws),
        )
        .route_layer(tower_governor::GovernorLayer::new(Arc::new(
            tower_governor::governor::GovernorConfigBuilder::default()
                .per_second(1)
                .burst_size(60)
                .finish()
                .expect("governor config build failed"),
        )));
    Router::new()
        .merge(admin_router())
        .merge(device_ws)
        .merge(update_check)
        .merge(update_download)
        .merge(enroll)
        .merge(login)
        .merge(status)
        .route(link_proto::PATH_AUTH_SSO, get(handler_sso))
        .route(link_proto::PATH_RESUME, post(handler_resume))
        .route(link_proto::PATH_LOGOUT, post(handler_logout))
}
