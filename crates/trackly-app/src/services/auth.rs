//! `AuthService` — application service для управления пользователями и аутентификации.
//!
//! Обеспечивает:
//! - bootstrap-проверку (первый запуск без пользователей)
//! - login с argon2id верификацией
//! - CRUD пользователей с optimistic locking
//! - desktop_identity attribution (D-Desktop-01)
//! - desktop_lock_enabled r/w (D-Desktop-02)
//!
//! **Безопасность:** все argon2 операции (hash + verify) выполняются в
//! `spawn_blocking` (T-05-03 mitigate — CPU-bound, не блокируют async).

use std::sync::Arc;

use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Algorithm, Argon2, Params, Version,
};
use rusqlite::Connection;
use rusqlite::OptionalExtension;
use tracing::warn;

use trackly_core::auth::{authorize, Action, Identity, Role};
use trackly_core::error::AppError;
use trackly_core::ports::ad::{AdClient, AuthOutcome};
use trackly_core::ports::ad_directory::{AdDirectory, DirectoryError, DirectoryResult};
use trackly_core::primitives::clock::Clock;
use trackly_core::primitives::secret::Secret;
use trackly_infra::db::{pools::ReaderPool, writer_worker::WriterHandle};
use trackly_infra::error_conversions::map_rusqlite;

use crate::dto::auth::{
    ChangePasswordRequest, LoginRequest, UserDto, UserFilter, UserListResponse, UserNew, UserPatch,
};
use crate::dto::device::Pagination;
use crate::dto::printer::WsEvent;
use crate::services::access_broadcast::send_access_changed;
use crate::services::link_service::revoke_user_logins_on;

// ---------------------------------------------------------------------------
// Free functions (CPU-bound crypto — always spawn_blocking)
// ---------------------------------------------------------------------------

/// Хэширует пароль через argon2id (OWASP 2024+ params: m=19456 KiB, t=2, p=1).
///
/// Возвращает PHC-formatted string (includes salt + params).
pub fn hash_password(password: &Secret<String>) -> Result<String, AppError> {
    let params = Params::new(19456, 2, 1, None).map_err(|e| AppError::Internal {
        source_chain: format!("argon2 params: {e}"),
    })?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let salt = SaltString::generate(&mut OsRng);
    let hash = argon2
        .hash_password(password.expose().as_bytes(), &salt)
        .map_err(|e| AppError::Internal {
            source_chain: format!("argon2 hash: {e}"),
        })?;
    Ok(hash.to_string())
}

/// Фиксированный argon2id PHC-хэш для «пустой» верификации (CR-05).
///
/// Когда логин не найден, `login` всё равно прогоняет `verify_password`
/// против этого хэша, чтобы время ответа для существующих и несуществующих
/// аккаунтов было сопоставимо (устраняет user-enumeration timing oracle).
///
/// Вычисляется один раз лениво с теми же параметрами argon2id
/// (m=19456, t=2, p=1), что и реальные хэши — гарантирует одинаковую
/// CPU-стоимость verify. Salt фиксирован, поэтому строка стабильна.
fn dummy_password_hash() -> &'static str {
    use std::sync::OnceLock;
    static DUMMY: OnceLock<String> = OnceLock::new();
    DUMMY
        .get_or_init(|| {
            let params = Params::new(19456, 2, 1, None).expect("argon2 dummy params");
            let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
            // Фиксированный валидный base64-salt (без padding).
            let salt = SaltString::from_b64("c29tZWZpeGVkc2FsdDEy").expect("argon2 dummy salt");
            argon2
                .hash_password(b"trackly-dummy-password", &salt)
                .expect("argon2 dummy hash")
                .to_string()
        })
        .as_str()
}

/// Верифицирует пароль против argon2 hash-строки.
///
/// Возвращает `true` если пароль совпадает.
pub fn verify_password(password: &Secret<String>, hash: &str) -> bool {
    let Ok(parsed) = PasswordHash::new(hash) else {
        warn!("verify_password: не удалось распарсить hash");
        return false;
    };
    Argon2::default()
        .verify_password(password.expose().as_bytes(), &parsed)
        .is_ok()
}

/// Внутренний исход `try_local_login` — нужен `login()`, чтобы решить,
/// делать ли AD fallback (только когда `UnknownLogin`, не `BadPassword` —
/// иначе локальный пользователь с забытым паролем мог бы случайно
/// аутентифицироваться через AD bind по тому же login).
enum LocalLoginOutcome {
    Success(UserDto),
    UnknownLogin,
    BadPassword,
}

/// Состояние МОСТ-РЕЦЕНТНОЙ заявки восстановления доступа для пользователя
/// (read seam, 09-AD-GAPS restoration-flow UX) — питает `AppError::AccessBlocked`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
struct RestoreRequestState {
    /// `true`, если уже существует открытая заявка восстановления.
    pending: bool,
    /// Причина отклонения последней заявки, если последняя заявка была
    /// отклонена и сейчас нет открытой.
    rejection_reason: Option<String>,
}

/// Результат `find_user_any_state` — состояние пользователя в БД без
/// active/non-deleted фильтра (read seam для AD-bind-success branching).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserAnyState {
    pub id: i64,
    pub role: String,
    pub is_active: bool,
    pub deleted: bool,
    /// `true` если есть открытая заявка `ad_register`/`ad_subtype='register'`
    /// для этого пользователя — значит, регистрация ещё ни разу не была
    /// одобрена (pending). Отличает "pending" (`is_active=0`, никогда не
    /// активировался) от "blocked" (`is_active=0`, но был одобрен/активен
    /// ранее и затем заблокирован админом) — обе ветки имеют одинаковые
    /// `is_active=false, deleted=false`, но требуют разной обработки в
    /// `on_ad_bind_success` (09-AD-GAPS, lower-priority item).
    pub has_open_register_request: bool,
}

/// Provenance of a `display_name` handed to `on_ad_bind_success` (quick task
/// 260805-wik, closes SSO-01 gap: existing active users' `full_name` was
/// never refreshed after directory-side ФИО changes).
///
/// Both callers of `on_ad_bind_success` can pass a `display_name` that is
/// really just the bare login — `sso_login` falls back to it on every
/// `DirectoryError` (D-1), and the password-bind path
/// (`try_ad_login`/`RealAdClient` at `trackly-infra/src/ad/real.rs:119/121`)
/// falls back to the login too (D-2). `NameSource` is the anti-corruption
/// signal that lets `sync_active_user_name` tell these apart from a
/// genuinely directory-resolved name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NameSource {
    /// The name came from a live, successful `AdDirectory::resolve` call
    /// (`sso_login`'s `Ok(DirectoryResult { .. })` match arm ONLY) — genuinely
    /// trustworthy, safe to write to `users.full_name` (D-1).
    Directory,
    /// Bare login, or any degraded/error-path value (`DirectoryError::
    /// NotConfigured`/`Unreachable`/`ServiceBindFailed`, or the entire
    /// password-bind path per D-2) — must NEVER overwrite a stored name.
    Fallback,
}

/// Имя из каталога, которое разрешено записать в `full_name`, или `None`
/// (quick task 260805-wik, SSO-01). Anti-corruption guards:
/// 1. `name_source != NameSource::Directory` (D-1) — имя, переданное
///    вызывающим, не доказуемо получено из каталога (сбой AD или весь путь
///    проверки пароля, D-2). Безусловная запись позволила бы одному сбою AD
///    затереть ФИО всех активных пользователей голыми логинами.
/// 2. Пустое или пробельное имя (D-3 №1).
/// 3. Имя равно логину без учёта регистра (D-3 №2) — на случай ошибочно
///    проставленного `Directory` у запасного значения.
fn directory_name_to_store<'a>(
    login: &str,
    candidate_name: &'a str,
    name_source: NameSource,
) -> Option<&'a str> {
    if name_source != NameSource::Directory {
        return None;
    }
    let trimmed = candidate_name.trim();
    if trimmed.is_empty() || trimmed.eq_ignore_ascii_case(login.trim()) {
        return None;
    }
    Some(trimmed)
}

/// Записывает ФИО из каталога на переданном соединении или транзакции
/// (DBT-02: ветки принудительного админа пишут его вместе с ролью). Совпадающее
/// имя не поднимает `version` (D-5). Строки `audit_log` нет: это обычная
/// системная синхронизация поля из каталога.
fn sync_active_user_name_on(
    conn: &Connection,
    user_id: i64,
    login: &str,
    candidate_name: &str,
    name_source: NameSource,
    now: i64,
) -> Result<(), AppError> {
    let Some(name) = directory_name_to_store(login, candidate_name, name_source) else {
        return Ok(());
    };
    conn.execute(
        "UPDATE users SET full_name = ?1, updated_at_utc = ?2, version = version + 1 \
         WHERE id = ?3 AND deleted_at_utc IS NULL AND full_name <> ?1",
        rusqlite::params![name, now, user_id],
    )
    .map(|_| ())
    .map_err(map_rusqlite)
}

/// Normalize a login for `admin_logins` matching (Phase 32, SSO-02, D-09):
/// strip `@domain` (UPN) suffix, strip `DOMAIN\` (NetBIOS) prefix, lowercase.
///
/// Independent copy of the same technique used by
/// `RealAdDirectory::cache_key`/`MockAdDirectory::lookup_key` — NOT shared,
/// per this codebase's established "small independent adapters" convention
/// (see `trackly-infra::ad::directory` module doc) AND because this check
/// must remain structurally decoupled from the `AdDirectory` port (D-10:
/// works even when the directory is unreachable/unconfigured).
fn normalize_login_for_admin_check(login: &str) -> String {
    let without_upn_suffix = login.split('@').next().unwrap_or(login);
    let without_netbios_prefix = without_upn_suffix
        .rsplit('\\')
        .next()
        .unwrap_or(without_upn_suffix);
    without_netbios_prefix.to_lowercase()
}

// ---------------------------------------------------------------------------
// AuthService
// ---------------------------------------------------------------------------

/// То, с чем сверяется сессия на каждом запросе (см. [`AuthService::session_state`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionState {
    pub role: String,
    pub epoch: i64,
}

/// Application service для аутентификации и управления пользователями.
///
/// `Arc`-wrapped fields → Clone O(1) (Tauri State + axum State).
#[derive(Clone)]
pub struct AuthService {
    pub writer: Arc<WriterHandle>,
    pub readers: Arc<ReaderPool>,
    pub(crate) clock: Arc<dyn Clock + Send + Sync>,
    /// AD client — `RealAdClient` in prod, `MockAdClient` on dev macOS
    /// (D-Mock-01). Used by `login()`'s local→AD fallback (USR-08).
    pub(crate) ad_client: Arc<dyn AdClient + Send + Sync>,
    /// AD directory — `RealAdDirectory` in prod, `MockAdDirectory` on dev
    /// macOS (D-Mock-01). Used by `sso_login`'s displayName/role enrichment
    /// (SSO-01/SSO-03).
    pub(crate) directory: Arc<dyn AdDirectory + Send + Sync>,
    /// WS broadcast sender — shared with `RequestService` (same `AppCtx`
    /// channel) so `ad_register` requests created from `on_ad_bind_success`
    /// emit `WsEvent::NewRequest` to admins too (REQ-04 reuse, Phase 9 Plan 03).
    pub(crate) ws_tx: Arc<tokio::sync::broadcast::Sender<WsEvent>>,
    /// Список нормализованных доменных логинов, получающих принудительную
    /// роль admin при AD-bind (Phase 32, SSO-02). Пустой набор (дефолт из
    /// `new()`) = фича выключена — существующие call sites/тесты не
    /// затронуты. Заполняется через `with_admin_logins`.
    pub(crate) admin_logins: Arc<std::collections::HashSet<String>>,
    /// Link (Phase 44, D-12): блокировка/удаление пользователя отзывает его входы
    /// Link. `None` = хук выключен (тесты, не собирающие Link).
    pub(crate) link: Option<Arc<crate::services::link_service::LinkService>>,
    /// Хаб сигналов чата: каскад отключения публикует im_changed после коммита (D-10).
    pub(crate) im_hub: Option<Arc<crate::services::im_hub::ImHub>>,
}

impl AuthService {
    /// Создать новый `AuthService`.
    pub fn new(
        writer: Arc<WriterHandle>,
        readers: Arc<ReaderPool>,
        clock: Arc<dyn Clock + Send + Sync>,
        ad_client: Arc<dyn AdClient + Send + Sync>,
        ws_tx: Arc<tokio::sync::broadcast::Sender<WsEvent>>,
        directory: Arc<dyn AdDirectory + Send + Sync>,
    ) -> Self {
        Self {
            writer,
            readers,
            clock,
            ad_client,
            ws_tx,
            directory,
            admin_logins: Arc::new(std::collections::HashSet::new()),
            link: None,
            im_hub: None,
        }
    }

    /// Builder: подключить хаб чата — сигналы каскада отключения (D-10).
    #[must_use]
    pub fn with_im_hub(mut self, hub: Arc<crate::services::im_hub::ImHub>) -> Self {
        self.im_hub = Some(hub);
        self
    }

    /// Публикует эффекты каскада отключения ПОСЛЕ коммита писателя (D-10).
    fn publish_im_effects(&self, effects: &[trackly_infra::repos::im_ops::ImEffect]) {
        if let Some(hub) = &self.im_hub {
            for e in effects {
                hub.publish(
                    &e.recipients,
                    crate::services::im_hub::ImSignal::Changed {
                        conversation_id: e.conversation_id,
                        rev: e.rev,
                    },
                );
            }
        }
    }

    /// Builder: подключить сервис Link, чтобы блокировка и удаление пользователя
    /// отзывали его входы (Phase 44, D-12).
    pub fn with_link(mut self, link: Arc<crate::services::link_service::LinkService>) -> Self {
        self.link = Some(link);
        self
    }

    /// Builder: настроить список доверенных доменных логинов, получающих
    /// принудительную роль admin при AD-bind (Phase 32, SSO-02). Пустой
    /// список (дефолт из `new()`) = фича выключена — существующие call
    /// sites/тесты не затронуты. Каждый логин нормализуется (lowercase, без
    /// UPN/NetBIOS аффиксов) при построении множества.
    pub fn with_admin_logins(mut self, logins: Vec<String>) -> Self {
        self.admin_logins = Arc::new(
            logins
                .iter()
                .map(|l| normalize_login_for_admin_check(l))
                .collect(),
        );
        self
    }

    /// Локальная set-проверка членства в `admin_logins` (D-10 — БЕЗ
    /// обращения к каталогу). Требует нормализации ОБЕИХ сторон одинаково
    /// (запись в конфиге И логин на входе) — иначе `us100` в конфиге не
    /// сматчится с `us100@example.local`/`EXAMPLE\us100`, приходящими с SSO.
    fn is_admin_login(&self, login: &str) -> bool {
        self.admin_logins
            .contains(&normalize_login_for_admin_check(login))
    }

    // -----------------------------------------------------------------------
    // Bootstrap
    // -----------------------------------------------------------------------

    /// Проверяет, нужна ли начальная настройка (нет ни одного admin-пользователя).
    ///
    /// Возвращает `true` если в таблице `users` нет admin-пользователей (системный «Администратор» считается).
    pub async fn needs_bootstrap(&self) -> Result<bool, AppError> {
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || -> Result<bool, AppError> {
            let conn = readers.acquire();
            Ok(count_active_admins(&conn)? == 0)
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking needs_bootstrap: {e}"),
        })?
    }

    // -----------------------------------------------------------------------
    // Login / auth
    // -----------------------------------------------------------------------

    /// Получить хэш пароля для активного пользователя.
    ///
    /// `password_hash IS NOT NULL` исключает AD-only пользователей
    /// (`password_hash = NULL`, см. V002 — "NULL for AD users (bind-only)").
    /// Без этого условия `r.get::<_, String>(0)` вернул бы
    /// `InvalidColumnType` для NULL вместо `QueryReturnedNoRows`, и AD
    /// fallback в `try_local_login` никогда бы не сработал для AD-only
    /// пользователей (Rule 1 fix, Phase 9 Plan 02).
    async fn get_password_hash(&self, login: &str) -> Result<String, AppError> {
        let readers = self.readers.clone();
        let login = login.to_string();
        tokio::task::spawn_blocking(move || -> Result<String, AppError> {
            let conn = readers.acquire();
            let result: rusqlite::Result<String> = conn.query_row(
                "SELECT password_hash FROM users \
                 WHERE login = ?1 AND deleted_at_utc IS NULL AND is_active = 1 \
                   AND password_hash IS NOT NULL",
                rusqlite::params![login],
                |r| r.get(0),
            );
            match result {
                Ok(h) => Ok(h),
                Err(rusqlite::Error::QueryReturnedNoRows) => Err(AppError::Unauthorized),
                Err(e) => Err(map_rusqlite(e)),
            }
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking get_password_hash: {e}"),
        })?
    }

    /// Аутентифицировать пользователя по логину и паролю.
    ///
    /// Сначала пробует локальный (argon2id) логин. Если локальный логин не
    /// найден (а не "пароль неверный" — см. `try_local_login`) и AD включён
    /// (`ad_enabled` в `app_settings`), пробует AD bind как fallback (USR-08).
    ///
    /// Верификация argon2 выполняется в `spawn_blocking` (T-05-03).
    pub async fn login(&self, req: LoginRequest) -> Result<UserDto, AppError> {
        match self.try_local_login(&req).await? {
            LocalLoginOutcome::Success(dto) => Ok(dto),
            LocalLoginOutcome::UnknownLogin => {
                // Локальный пользователь с таким login не найден (в отличие
                // от "пароль неверный для известного login" — см. ниже).
                // Только в этом случае пробуем AD fallback: если бы мы
                // пробовали AD и для known-but-wrong-password случая, мы
                // бы создали оракул (AD bind timing отличается от argon2
                // timing) — но т.к. для known-login случая мы уже вернули
                // Unauthorized с потраченным constant-time CPU, branching
                // здесь безопасен (CR-05 защищает именно ветку "логин
                // неизвестен локально").
                if !self.ad_enabled().await? {
                    return Err(AppError::Unauthorized);
                }
                self.try_ad_login(&req).await
            }
            LocalLoginOutcome::BadPassword => Err(AppError::Unauthorized),
        }
    }

    /// Passwordless AD SSO login (spike-002 / Kerberos-SPNEGO).
    ///
    /// The caller (`/api/v1/auth_ad_sso` HTTP handler) has ALREADY authenticated the user
    /// by validating their Kerberos ticket against the service keytab server-side — there
    /// is no LDAP bind and no password here. We only run the *same* provisioning seam the
    /// LDAPS-bind path uses (`on_ad_bind_success`), so an SSO user resolves to a Trackly
    /// account with identical semantics to plain AD login: active → session-eligible
    /// `UserDto`; pending/blocked → the same `RegistrationPending`/`AccessBlocked` errors.
    ///
    /// SSO requires AD to be enabled (same gate as `try_ad_login`'s fallback).
    ///
    /// Resolves a real ФИО (displayName) + AD-group role hint via the
    /// injected `AdDirectory` (service-account bind, SSO-01/SSO-03) before
    /// delegating to the same `on_ad_bind_success` provisioning seam the
    /// LDAPS-bind path uses. Directory enrichment is fail-closed and
    /// availability-preserving: any non-`Ok` outcome degrades to the
    /// bare login / no role elevation rather than failing the login itself
    /// (T-31-03b — SSO availability must not depend on the OPTIONAL
    /// directory-enrichment feature).
    pub async fn sso_login(
        &self,
        ad_username: &str,
        display_name: &str,
    ) -> Result<UserDto, AppError> {
        if !self.ad_enabled().await? {
            return Err(AppError::Unauthorized);
        }
        let (resolved_display_name, role_hint, name_source) = match self
            .directory
            .resolve(ad_username)
            .await
        {
            Ok(DirectoryResult {
                display_name: resolved,
                role,
            }) => (resolved, role, NameSource::Directory),
            // Expected, silent-degrade steady state (Pitfall 5) — directory
            // enrichment is an optional feature, not configuring it is not
            // an operational error worth logging per request. Fallback
            // provenance (260805-wik D-1) — must not overwrite a stored name.
            Err(DirectoryError::NotConfigured) => {
                (display_name.to_string(), None, NameSource::Fallback)
            }
            // Loggable — distinguishable from the silent NotConfigured case
            // (T-31-03c): an admin can tell "AD is down" from "AD directory
            // enrichment isn't configured". Fallback provenance (260805-wik
            // D-1) — must not overwrite a stored name.
            Err(err @ (DirectoryError::Unreachable | DirectoryError::ServiceBindFailed)) => {
                tracing::warn!(
                    login = ad_username,
                    error = ?err,
                    "AD directory lookup failed during SSO enrichment; degrading to bare login, role not elevated"
                );
                (display_name.to_string(), None, NameSource::Fallback)
            }
        };
        self.on_ad_bind_success(ad_username, &resolved_display_name, role_hint, name_source)
            .await
    }

    /// Пробует локальный (argon2id) логин. Не делает constant-time
    /// различия между "пользователь не найден" и "пароль неверный" по
    /// времени (CR-05 dummy-hash verify), но возвращает разные исходы
    /// вызывающей стороне, чтобы `login()` мог решить про AD fallback
    /// (AD fallback должен срабатывать только когда местный пользователь
    /// отсутствует — иначе локальный пользователь с забытым паролем мог
    /// бы случайно аутентифицироваться через AD bind с тем же логином).
    async fn try_local_login(&self, req: &LoginRequest) -> Result<LocalLoginOutcome, AppError> {
        // CR-05: устранение user-enumeration timing oracle.
        // Если логин не найден (или неактивен), get_password_hash возвращает
        // Unauthorized. Вместо немедленного отказа мы всё равно прогоняем
        // argon2-verify против фиксированного dummy-хэша — обе ветки тратят
        // сопоставимый CPU, после чего возвращаем Unauthorized.
        let (hash, user_known) = match self.get_password_hash(&req.login).await {
            Ok(h) => (h, true),
            Err(AppError::Unauthorized) => (dummy_password_hash().to_string(), false),
            Err(e) => return Err(e),
        };
        let password = Secret::new(req.password.clone());

        // CPU-bound verify — в spawn_blocking (T-05-03)
        let verified = tokio::task::spawn_blocking(move || verify_password(&password, &hash))
            .await
            .map_err(|e| AppError::Internal {
                source_chain: format!("spawn_blocking verify_password: {e}"),
            })?;

        if !user_known {
            return Ok(LocalLoginOutcome::UnknownLogin);
        }
        if !verified {
            return Ok(LocalLoginOutcome::BadPassword);
        }

        self.get_by_login(&req.login)
            .await
            .map(LocalLoginOutcome::Success)
    }

    /// AD bind fallback (USR-08). Вызывается только когда локальный
    /// пользователь с этим login не найден и `ad_enabled = true`.
    async fn try_ad_login(&self, req: &LoginRequest) -> Result<UserDto, AppError> {
        // Pitfall 1 (CRITICAL, RFC 4513 §5.1.2): пустой/whitespace-only
        // пароль ДО какого-либо AD bind — LDAP simple bind с пустым
        // паролем — это anonymous bind, который многие AD-серверы
        // принимают как "успех" независимо от пароля.
        if req.password.trim().is_empty() {
            return Err(AppError::Unauthorized);
        }

        let password = Secret::new(req.password.clone());
        let outcome = self.ad_client.authenticate(&req.login, &password).await?;

        match outcome {
            AuthOutcome::BadCreds => Err(AppError::Unauthorized),
            AuthOutcome::Unreachable => Err(AppError::ServiceUnavailable { service: "ad" }),
            AuthOutcome::Ok { display_name } => {
                // Password-bind path has no directory-resolved role hint
                // (out of scope for this phase — only SSO's service-account
                // bind resolves roles); existing hardcoded-'employee'
                // default behavior for this path is unchanged.
                //
                // NameSource::Fallback is hardcoded here, not derived from
                // anything — deliberate, documented limitation (260805-wik
                // D-2): this path has no way to distinguish a real directory
                // name from the login-fallback value baked into
                // `trackly-infra/src/ad/real.rs:119/121`'s `AuthOutcome::Ok`,
                // so it must always degrade to "not trusted" until that
                // port's `AuthOutcome::Ok` shape is extended (follow-up, if
                // ever wanted: add provenance to `trackly-core::ports::ad`
                // and its mocks).
                self.on_ad_bind_success(&req.login, &display_name, None, NameSource::Fallback)
                    .await
            }
        }
    }

    /// После успешного AD bind — определяет, что делать с локальной
    /// учётной записью (read seam: `find_user_any_state`).
    ///
    /// Три ветки (Phase 9 Plan 03):
    /// - active user → обычная сессия.
    /// - blocked/soft-deleted user → READ-ONLY (09-AD-GAPS restoration-flow
    ///   UX): plain login НЕ создаёт заявку восстановления больше — только
    ///   читает состояние последней заявки и возвращает обогащённый
    ///   `AppError::AccessBlocked`. Явное создание — `request_ad_restore`.
    /// - unknown (нет в БД) → auto-accept (создать сразу + info-заявка) или
    ///   pending (inactive user + заявка, `AppError::RegistrationPending`)
    ///   в зависимости от `ad_auto_accept`.
    async fn on_ad_bind_success(
        &self,
        login: &str,
        display_name: &str,
        role_hint: Option<Role>,
        name_source: NameSource,
    ) -> Result<UserDto, AppError> {
        // Phase 32 (SSO-02): a login on the deployment-time admin_logins
        // list is forced into an active Administrator, overriding EVERY
        // branch below (unknown/pending/blocked/active-non-admin/
        // active-admin) — see `force_admin_provisioning`. This check is a
        // pure local set lookup (D-10), independent of AD/directory
        // reachability, so it applies identically to BOTH callers of this
        // function: `sso_login` (passwordless SSO) and `try_ad_login`
        // (LDAPS password bind) — D-04..D-08 locked in 32-CONTEXT.md.
        if self.is_admin_login(login) {
            return self
                .force_admin_provisioning(login, display_name, name_source)
                .await;
        }
        match self.find_user_any_state(login).await? {
            Some(found) if found.is_active && !found.deleted => {
                self.sync_active_user_name(found.id, login, display_name, name_source)
                    .await
            }
            // Pending registration (never approved yet): `is_active=0`,
            // NOT soft-deleted, AND an open 'register'-subtype request still
            // exists — distinct from blocked (also `is_active=0`, not
            // deleted, but WAS approved/active before being blocked by an
            // admin: that user has no open 'register' request because it
            // was completed at approval time). Re-attempting login here must
            // stay on the registration-pending path (reuse the existing
            // 'register' request), not be routed into the restore branch,
            // which would surface a SECOND ('restore'-subtype) request state
            // for a user who was never approved in the first place.
            Some(pending)
                if !pending.is_active && !pending.deleted && pending.has_open_register_request =>
            {
                self.reuse_or_create_pending_registration(pending.id, login, display_name)
                    .await
            }
            Some(blocked_or_deleted) => self.report_blocked_access(blocked_or_deleted.id).await,
            None => {
                if self.ad_auto_accept().await? {
                    self.auto_register_ad_user(login, display_name, role_hint)
                        .await
                } else {
                    self.create_pending_registration(login, display_name, role_hint)
                        .await
                }
            }
        }
    }

    /// Forced-admin provisioning state machine (Phase 32, SSO-02). Called
    /// ONLY when `is_admin_login(login)` is true, from the top of
    /// `on_ad_bind_success` — overrides ALL FIVE pre-existing user states
    /// (D-04..D-07):
    /// - unknown → INSERT an active admin user directly, NO `ad_register`/
    ///   `requests` row created (bypass, not auto-accept-with-info-request).
    /// - pending (never approved, open `ad_register`/`register` request) →
    ///   activate+promote to admin AND auto-complete the dangling open
    ///   request, in the SAME writer tx (Pitfall 2).
    /// - blocked/soft-deleted → revive as active admin (D-07 — overrides
    ///   manual block).
    /// - active, role != admin → escalate to admin (D-06).
    /// - active, role == admin already → NO-OP (idempotency — do not bump
    ///   `version`/`updated_at_utc` on every login).
    ///
    /// Every write branch inserts a mandatory `audit_log` row
    /// (`action='ad_auto_admin'`, `payload_json: {"prior_state": ...}`) in
    /// the SAME writer transaction as the `users`/`requests` mutation
    /// (T-32-04, V9 ASVS — durable trail for this explicit, config-authored
    /// privilege escalation).
    ///
    /// 260806-wk1 (WK1-01/WK1-02): all branches EXCEPT `unknown -> INSERT`
    /// (D-3 — first-creation write is correct as-is) now also resync
    /// `full_name` via the existing `sync_active_user_name` helper, reused
    /// verbatim (D-1) — the same 4 anti-corruption guards from 260805-wik
    /// (directory-only `NameSource`, non-empty, name != login, name !=
    /// current) apply identically to forced-admin logins, so an
    /// unreachable/degraded directory can never overwrite a forced-admin
    /// user's stored ФИО. Role escalation, pending-activation, and
    /// blocked/soft-delete revival write shapes are unchanged (D-5) — the
    /// only new write is the already-guarded `full_name` UPDATE inside
    /// `sync_active_user_name` itself.
    async fn force_admin_provisioning(
        &self,
        login: &str,
        display_name: &str,
        name_source: NameSource,
    ) -> Result<UserDto, AppError> {
        match self.find_user_any_state(login).await? {
            None => self.force_admin_insert_unknown(login, display_name).await,
            Some(u) if u.is_active && !u.deleted && u.role == "admin" => {
                // Already active admin — no write of its own, but still
                // resync full_name (guarded) from the directory.
                self.sync_active_user_name(u.id, login, display_name, name_source)
                    .await
            }
            Some(u) if u.is_active && !u.deleted => {
                self.force_admin_escalate_active(u.id, u.role, login, display_name, name_source)
                    .await
            }
            Some(u) if !u.is_active && !u.deleted && u.has_open_register_request => {
                self.force_admin_activate_pending(u.id, login, display_name, name_source)
                    .await
            }
            Some(u) => {
                self.force_admin_revive_blocked(u.id, login, display_name, name_source)
                    .await
            }
        }
    }

    /// Forced-admin, unknown login (D-04): INSERT an active admin user
    /// directly — NO `ad_register`/`requests` row at all (this is a
    /// bypass path, not an auto-accept-with-info-request path).
    async fn force_admin_insert_unknown(
        &self,
        login: &str,
        display_name: &str,
    ) -> Result<UserDto, AppError> {
        let now = self.clock.unix_seconds();
        let login_owned = login.to_string();
        let display_name_owned = display_name.to_string();

        let user_id = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;

                tx.execute(
                    "INSERT INTO users \
                     (login, full_name, password_hash, role, ad_user, is_active, \
                      created_at_utc, updated_at_utc, version) \
                     VALUES (?1, ?2, NULL, 'admin', 1, 1, ?3, ?3, 1)",
                    rusqlite::params![login_owned, display_name_owned, now],
                )
                .map_err(map_rusqlite)?;
                let user_id = tx.last_insert_rowid();

                tx.execute(
                    "INSERT INTO audit_log \
                     (entity_type, entity_id, action, user_id, before_json, after_json, \
                      payload_json, created_at_utc) \
                     VALUES ('user', ?1, 'ad_auto_admin', ?1, NULL, NULL, ?2, ?3)",
                    rusqlite::params![
                        user_id,
                        serde_json::json!({ "prior_state": "unknown" }).to_string(),
                        now
                    ],
                )
                .map_err(map_rusqlite)?;

                tx.commit().map_err(map_rusqlite)?;
                Ok(user_id)
            })
            .await?;

        self.get_user_by_id(user_id).await
    }

    /// Forced-admin, pending login (D-04, D-07, Pitfall 2): activate+promote
    /// to admin (no `deleted_at_utc` touch — was never active) AND
    /// auto-complete the dangling open `ad_register`/`register` request in
    /// the SAME writer tx, so it doesn't linger for an admin to
    /// approve/reject a user who is already an active Administrator.
    async fn force_admin_activate_pending(
        &self,
        user_id: i64,
        login: &str,
        display_name: &str,
        name_source: NameSource,
    ) -> Result<UserDto, AppError> {
        let now = self.clock.unix_seconds();
        let (login, display_name) = (login.to_string(), display_name.to_string());

        let effects = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;

                tx.execute(
                    "UPDATE users SET role = 'admin', is_active = 1, \
                     updated_at_utc = ?1, version = version + 1 WHERE id = ?2",
                    rusqlite::params![now, user_id],
                )
                .map_err(map_rusqlite)?;

                // Unconditional WHERE ... status='open' (no version=? clause)
                // — this is a system-triggered transition, not an admin UI
                // action with a caller-supplied version to optimistic-lock
                // against (mirrors request_service.rs::approve_ad_register's
                // completion UPDATE shape, minus the version check).
                tx.execute(
                    "UPDATE requests SET status = 'completed', updated_at_utc = ?1, \
                     version = version + 1 \
                     WHERE requested_by_user_id = ?2 AND request_type = 'ad_register' \
                       AND ad_subtype = 'register' AND status = 'open' \
                       AND deleted_at_utc IS NULL",
                    rusqlite::params![now, user_id],
                )
                .map_err(map_rusqlite)?;

                tx.execute(
                    "INSERT INTO audit_log \
                     (entity_type, entity_id, action, user_id, before_json, after_json, \
                      payload_json, created_at_utc) \
                     VALUES ('user', ?1, 'ad_auto_admin', ?1, NULL, NULL, ?2, ?3)",
                    rusqlite::params![
                        user_id,
                        serde_json::json!({ "prior_state": "pending" }).to_string(),
                        now
                    ],
                )
                .map_err(map_rusqlite)?;

                sync_active_user_name_on(&tx, user_id, &login, &display_name, name_source, now)?;

                // WR-01: возврат пользователя — собеседники узнают о снятии read-only.
                let effects =
                    trackly_infra::repos::im_ops::dialog_effects_of_user_on(&tx, user_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(effects)
            })
            .await?;
        self.publish_im_effects(&effects);
        send_access_changed(&self.ws_tx, user_id);

        self.get_user_by_id(user_id).await
    }

    /// Forced-admin, blocked/soft-deleted login (D-07 — explicit override of
    /// manual block/soft-delete): revive as active admin
    /// (`deleted_at_utc = NULL`), mirroring
    /// `request_service.rs::approve_ad_register`'s "restore" branch shape.
    async fn force_admin_revive_blocked(
        &self,
        user_id: i64,
        login: &str,
        display_name: &str,
        name_source: NameSource,
    ) -> Result<UserDto, AppError> {
        let now = self.clock.unix_seconds();
        let (login, display_name) = (login.to_string(), display_name.to_string());

        let effects = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;

                tx.execute(
                    "UPDATE users SET role = 'admin', is_active = 1, deleted_at_utc = NULL, \
                     updated_at_utc = ?1, version = version + 1 WHERE id = ?2",
                    rusqlite::params![now, user_id],
                )
                .map_err(map_rusqlite)?;

                tx.execute(
                    "INSERT INTO audit_log \
                     (entity_type, entity_id, action, user_id, before_json, after_json, \
                      payload_json, created_at_utc) \
                     VALUES ('user', ?1, 'ad_auto_admin', ?1, NULL, NULL, ?2, ?3)",
                    rusqlite::params![
                        user_id,
                        serde_json::json!({ "prior_state": "blocked" }).to_string(),
                        now
                    ],
                )
                .map_err(map_rusqlite)?;

                sync_active_user_name_on(&tx, user_id, &login, &display_name, name_source, now)?;

                // WR-01: возврат пользователя — собеседники узнают о снятии read-only.
                let effects =
                    trackly_infra::repos::im_ops::dialog_effects_of_user_on(&tx, user_id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(effects)
            })
            .await?;
        self.publish_im_effects(&effects);
        send_access_changed(&self.ws_tx, user_id);

        self.get_user_by_id(user_id).await
    }

    /// Forced-admin, active-non-admin login (D-06 — escalation of an
    /// existing user): UPDATE role only, `is_active` already 1, no
    /// `deleted_at_utc` touch.
    async fn force_admin_escalate_active(
        &self,
        user_id: i64,
        prior_role: String,
        login: &str,
        display_name: &str,
        name_source: NameSource,
    ) -> Result<UserDto, AppError> {
        let now = self.clock.unix_seconds();
        let (login, display_name) = (login.to_string(), display_name.to_string());

        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;

                tx.execute(
                    "UPDATE users SET role = 'admin', updated_at_utc = ?1, \
                     version = version + 1 WHERE id = ?2",
                    rusqlite::params![now, user_id],
                )
                .map_err(map_rusqlite)?;

                tx.execute(
                    "INSERT INTO audit_log \
                     (entity_type, entity_id, action, user_id, before_json, after_json, \
                      payload_json, created_at_utc) \
                     VALUES ('user', ?1, 'ad_auto_admin', ?1, NULL, NULL, ?2, ?3)",
                    rusqlite::params![
                        user_id,
                        serde_json::json!({ "prior_state": format!("active_{prior_role}") })
                            .to_string(),
                        now
                    ],
                )
                .map_err(map_rusqlite)?;

                sync_active_user_name_on(&tx, user_id, &login, &display_name, name_source, now)?;

                tx.commit().map_err(map_rusqlite)?;
                Ok(())
            })
            .await?;
        send_access_changed(&self.ws_tx, user_id);

        self.get_user_by_id(user_id).await
    }

    /// Re-attempted bind for a user already in the pending-registration
    /// state (`is_active=0`, not soft-deleted, an open `ad_register`/
    /// `ad_subtype='register'` request already exists for them).
    ///
    /// Reuses the existing open request instead of calling
    /// `create_pending_registration` (which always INSERTs a new `users`
    /// row — wrong here, the row already exists) or `create_restore_request`
    /// (wrong subtype — this user was never approved, there is nothing to
    /// "restore").
    async fn reuse_or_create_pending_registration(
        &self,
        existing_user_id: i64,
        login: &str,
        display_name: &str,
    ) -> Result<UserDto, AppError> {
        let now = self.clock.unix_seconds();
        let display_name_owned = display_name.to_string();
        let login_owned = login.to_string();

        let (request_id, reused) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;

                let existing: Option<i64> = tx
                    .query_row(
                        "SELECT id FROM requests \
                         WHERE request_type = 'ad_register' AND ad_subtype = 'register' \
                           AND requested_by_user_id = ?1 AND status = 'open' \
                           AND deleted_at_utc IS NULL",
                        rusqlite::params![existing_user_id],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(map_rusqlite)?;

                if let Some(request_id) = existing {
                    tx.commit().map_err(map_rusqlite)?;
                    return Ok((request_id, true));
                }

                // Defensive fallback: user is pending but somehow has no
                // open 'register' request (shouldn't happen via normal
                // flow, but don't leave the user stuck with no request).
                tx.execute(
                    "INSERT INTO requests \
                     (request_type, status, requested_by_user_id, description, ad_subtype, \
                      created_at_utc, updated_at_utc, version) \
                     VALUES ('ad_register', 'open', ?1, ?2, 'register', ?3, ?3, 1)",
                    rusqlite::params![existing_user_id, display_name_owned, now],
                )
                .map_err(map_rusqlite)?;
                let request_id = tx.last_insert_rowid();

                tx.execute(
                    "INSERT INTO audit_log \
                     (entity_type, entity_id, action, user_id, before_json, after_json, \
                      payload_json, created_at_utc) \
                     VALUES ('request', ?1, 'create', ?2, NULL, NULL, ?3, ?4)",
                    rusqlite::params![
                        request_id,
                        existing_user_id,
                        serde_json::json!({ "login": login_owned }).to_string(),
                        now
                    ],
                )
                .map_err(map_rusqlite)?;

                tx.commit().map_err(map_rusqlite)?;
                Ok((request_id, false))
            })
            .await?;

        if !reused {
            let _ = self.ws_tx.send(WsEvent::NewRequest {
                request_id,
                request_type: "ad_register".to_string(),
                requester_name: display_name.to_string(),
            });
        }

        Err(AppError::RegistrationPending { request_id })
    }

    /// auto-accept ON, unknown AD user (USR-11/SET-10): создаёт активного
    /// пользователя СРАЗУ + информационную заявку `ad_register` (ad_subtype='register')
    /// в ОДНОЙ writer-транзакции, затем возвращает сессию для нового пользователя.
    ///
    /// Reject этой заявки в дальнейшем soft-delete'ит пользователя
    /// (см. `RequestService::approve_ad_register`/reject branching, Task 2).
    async fn auto_register_ad_user(
        &self,
        login: &str,
        display_name: &str,
        role_hint: Option<Role>,
    ) -> Result<UserDto, AppError> {
        let now = self.clock.unix_seconds();
        let login_owned = login.to_string();
        let display_name_owned = display_name.to_string();
        let role = role_hint.map(|r| r.as_str()).unwrap_or("employee");

        let (user_id, request_id) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;

                tx.execute(
                    "INSERT INTO users \
                     (login, full_name, password_hash, role, ad_user, is_active, \
                      created_at_utc, updated_at_utc, version) \
                     VALUES (?1, ?2, NULL, ?4, 1, 1, ?3, ?3, 1)",
                    rusqlite::params![login_owned, display_name_owned, now, role],
                )
                .map_err(map_rusqlite)?;
                let user_id = tx.last_insert_rowid();

                tx.execute(
                    "INSERT INTO audit_log \
                     (entity_type, entity_id, action, user_id, before_json, after_json, \
                      payload_json, created_at_utc) \
                     VALUES ('user', ?1, 'ad_auto_register', ?1, NULL, NULL, NULL, ?2)",
                    rusqlite::params![user_id, now],
                )
                .map_err(map_rusqlite)?;

                tx.execute(
                    "INSERT INTO requests \
                     (request_type, status, requested_by_user_id, description, ad_subtype, \
                      created_at_utc, updated_at_utc, version) \
                     VALUES ('ad_register', 'open', ?1, ?2, 'register', ?3, ?3, 1)",
                    rusqlite::params![user_id, display_name_owned, now],
                )
                .map_err(map_rusqlite)?;
                let request_id = tx.last_insert_rowid();

                tx.execute(
                    "INSERT INTO audit_log \
                     (entity_type, entity_id, action, user_id, before_json, after_json, \
                      payload_json, created_at_utc) \
                     VALUES ('request', ?1, 'create', ?2, NULL, NULL, NULL, ?3)",
                    rusqlite::params![request_id, user_id, now],
                )
                .map_err(map_rusqlite)?;

                tx.commit().map_err(map_rusqlite)?;
                Ok((user_id, request_id))
            })
            .await?;

        // WS push (REQ-04 reuse) — admins получают уведомление о новой заявке.
        let _ = self.ws_tx.send(WsEvent::NewRequest {
            request_id,
            request_type: "ad_register".to_string(),
            requester_name: display_name.to_string(),
        });

        self.get_user_by_id(user_id).await
    }

    /// auto-accept OFF, unknown AD user (USR-09/USR-11): создаёт НЕактивного
    /// пользователя (Pitfall 4 — FK-таргет для `requested_by_user_id`) +
    /// заявку `ad_register` (ad_subtype='register') в ОДНОЙ writer-транзакции.
    /// Сессия НЕ выдаётся — возвращает `AppError::RegistrationPending`.
    async fn create_pending_registration(
        &self,
        login: &str,
        display_name: &str,
        role_hint: Option<Role>,
    ) -> Result<UserDto, AppError> {
        let now = self.clock.unix_seconds();
        let login_owned = login.to_string();
        let display_name_owned = display_name.to_string();
        let role = role_hint.map(|r| r.as_str()).unwrap_or("employee");

        let (_user_id, request_id) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;

                tx.execute(
                    "INSERT INTO users \
                     (login, full_name, password_hash, role, ad_user, is_active, \
                      created_at_utc, updated_at_utc, version) \
                     VALUES (?1, ?2, NULL, ?4, 1, 0, ?3, ?3, 1)",
                    rusqlite::params![login_owned, display_name_owned, now, role],
                )
                .map_err(map_rusqlite)?;
                let user_id = tx.last_insert_rowid();

                tx.execute(
                    "INSERT INTO audit_log \
                     (entity_type, entity_id, action, user_id, before_json, after_json, \
                      payload_json, created_at_utc) \
                     VALUES ('user', ?1, 'ad_pending_register', ?1, NULL, NULL, NULL, ?2)",
                    rusqlite::params![user_id, now],
                )
                .map_err(map_rusqlite)?;

                tx.execute(
                    "INSERT INTO requests \
                     (request_type, status, requested_by_user_id, description, ad_subtype, \
                      created_at_utc, updated_at_utc, version) \
                     VALUES ('ad_register', 'open', ?1, ?2, 'register', ?3, ?3, 1)",
                    rusqlite::params![user_id, display_name_owned, now],
                )
                .map_err(map_rusqlite)?;
                let request_id = tx.last_insert_rowid();

                tx.execute(
                    "INSERT INTO audit_log \
                     (entity_type, entity_id, action, user_id, before_json, after_json, \
                      payload_json, created_at_utc) \
                     VALUES ('request', ?1, 'create', ?2, NULL, NULL, NULL, ?3)",
                    rusqlite::params![request_id, user_id, now],
                )
                .map_err(map_rusqlite)?;

                tx.commit().map_err(map_rusqlite)?;
                Ok((user_id, request_id))
            })
            .await?;

        let _ = self.ws_tx.send(WsEvent::NewRequest {
            request_id,
            request_type: "ad_register".to_string(),
            requester_name: display_name.to_string(),
        });

        Err(AppError::RegistrationPending { request_id })
    }

    /// Blocked/soft-deleted AD user успешно прошёл bind (D-REG-03):
    /// READ-ONLY (09-AD-GAPS restoration-flow UX) — НЕ создаёт заявку
    /// восстановления. Только читает состояние МОСТ-РЕЦЕНТНОЙ заявки
    /// восстановления (`ad_register`/`ad_subtype='restore'`) для этого
    /// пользователя и возвращает обогащённый `AppError::AccessBlocked`:
    /// - открытая заявка существует → `pending=true`.
    /// - нет открытой, но последняя была отклонена → `rejection_reason`.
    /// - заявок не было вообще → оба поля пустые/false.
    ///
    /// Явное создание новой заявки — `request_ad_restore` (требует AD bind
    /// заново, т.к. у блокированного пользователя нет сессии).
    async fn report_blocked_access(&self, existing_user_id: i64) -> Result<UserDto, AppError> {
        let state = self.latest_restore_request_state(existing_user_id).await?;
        Err(AppError::AccessBlocked {
            pending: state.pending,
            rejection_reason: state.rejection_reason,
        })
    }

    /// Читает состояние МОСТ-РЕЦЕНТНОЙ заявки восстановления
    /// (`ad_register`/`ad_subtype='restore'`) для пользователя:
    /// - есть открытая → `{ pending: true, rejection_reason: None }`.
    /// - последняя (по `id`) — отклонена и сейчас нет открытой →
    ///   `{ pending: false, rejection_reason: Some(notes) }` (notes из
    ///   `requests.resolution_notes` — канонического столбца, который
    ///   `transition_in_tx`/reject записывает, см. requests_sqlite.rs).
    /// - заявок не было вообще (или последняя была одобрена, что не должно
    ///   приводить пользователя сюда, но обрабатываем защитно) →
    ///   `{ pending: false, rejection_reason: None }`.
    async fn latest_restore_request_state(
        &self,
        user_id: i64,
    ) -> Result<RestoreRequestState, AppError> {
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || -> Result<RestoreRequestState, AppError> {
            let conn = readers.acquire();

            let has_open: bool = conn
                .query_row(
                    "SELECT EXISTS ( \
                         SELECT 1 FROM requests \
                         WHERE request_type = 'ad_register' AND ad_subtype = 'restore' \
                           AND requested_by_user_id = ?1 AND status = 'open' \
                           AND deleted_at_utc IS NULL \
                     )",
                    rusqlite::params![user_id],
                    |r| r.get::<_, i64>(0),
                )
                .map_err(map_rusqlite)?
                != 0;

            if has_open {
                return Ok(RestoreRequestState {
                    pending: true,
                    rejection_reason: None,
                });
            }

            // No open request — look at the most recent restore request
            // (any status) for a rejection reason. `resolution_notes` is
            // the canonical store for reject notes (see
            // `requests_sqlite.rs::transition_in_tx`'s `UPDATE ... SET
            // resolution_notes = COALESCE(?2, resolution_notes)`).
            let latest: Option<(String, Option<String>)> = conn
                .query_row(
                    "SELECT status, resolution_notes FROM requests \
                     WHERE request_type = 'ad_register' AND ad_subtype = 'restore' \
                       AND requested_by_user_id = ?1 AND deleted_at_utc IS NULL \
                     ORDER BY id DESC LIMIT 1",
                    rusqlite::params![user_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()
                .map_err(map_rusqlite)?;

            let rejection_reason = match latest {
                Some((status, notes)) if status == "rejected" => notes,
                _ => None,
            };

            Ok(RestoreRequestState {
                pending: false,
                rejection_reason,
            })
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking latest_restore_request_state: {e}"),
        })?
    }

    /// EXPLICIT re-request action (09-AD-GAPS restoration-flow UX):
    /// блокированный/soft-deleted пользователь явно запрашивает
    /// восстановление доступа из `BlockedScreen`. Требует ПОВТОРНОГО AD
    /// bind с логином+паролем (у пользователя нет сессии — это
    /// неаутентифицированный вызов, который сам несёт credentials, как
    /// `auth_login`), затем идемпотентно создаёт (или переиспользует)
    /// открытую заявку восстановления.
    ///
    /// **Anti-enumeration:** неверные credentials возвращают тот же
    /// generic `AppError::Unauthorized`, что и обычный `login()` — не
    /// раскрывает существование/состояние аккаунта.
    pub async fn request_ad_restore(&self, login: &str, password: &str) -> Result<(), AppError> {
        // Pitfall 1 (RFC 4513 §5.1.2): empty/whitespace password is an
        // anonymous bind trap — reject before any AD bind (mirrors
        // `try_ad_login`).
        if password.trim().is_empty() {
            return Err(AppError::Unauthorized);
        }
        if !self.ad_enabled().await? {
            return Err(AppError::Unauthorized);
        }

        let secret = Secret::new(password.to_string());
        let outcome = self.ad_client.authenticate(login, &secret).await?;

        let display_name = match outcome {
            AuthOutcome::BadCreds => return Err(AppError::Unauthorized),
            AuthOutcome::Unreachable => return Err(AppError::ServiceUnavailable { service: "ad" }),
            AuthOutcome::Ok { display_name } => display_name,
        };

        // Bind succeeded — confirm the user is actually blocked/soft-deleted.
        // A caller who somehow has valid AD creds for an active/unknown/
        // pending-registration user gets the SAME generic Unauthorized —
        // this endpoint exists ONLY for the already-blocked restoration
        // flow, not as an alternate login path.
        let target_user_id = match self.find_user_any_state(login).await? {
            Some(found) if found.is_active && !found.deleted => return Err(AppError::Unauthorized),
            Some(pending)
                if !pending.is_active && !pending.deleted && pending.has_open_register_request =>
            {
                return Err(AppError::Unauthorized)
            }
            Some(blocked_or_deleted) => blocked_or_deleted.id,
            None => return Err(AppError::Unauthorized),
        };

        self.ensure_open_restore_request(target_user_id, login, &display_name)
            .await
    }

    /// Idempotent INSERT helper (09-AD-GAPS Defect 1 fix, reused by the
    /// explicit `request_ad_restore` action): check-then-insert inside ONE
    /// writer transaction for an existing OPEN restore request; if found,
    /// reuse it instead of inserting a duplicate. No race window with a
    /// concurrent call for the same user — both run on the single writer
    /// connection.
    async fn ensure_open_restore_request(
        &self,
        existing_user_id: i64,
        login: &str,
        display_name: &str,
    ) -> Result<(), AppError> {
        let now = self.clock.unix_seconds();
        let display_name_owned = display_name.to_string();
        let login_owned = login.to_string();

        let (request_id, reused) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;

                let existing: Option<i64> = tx
                    .query_row(
                        "SELECT id FROM requests \
                         WHERE request_type = 'ad_register' AND ad_subtype = 'restore' \
                           AND requested_by_user_id = ?1 AND status = 'open' \
                           AND deleted_at_utc IS NULL",
                        rusqlite::params![existing_user_id],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(map_rusqlite)?;

                if let Some(request_id) = existing {
                    tx.commit().map_err(map_rusqlite)?;
                    return Ok((request_id, true));
                }

                tx.execute(
                    "INSERT INTO requests \
                     (request_type, status, requested_by_user_id, description, ad_subtype, \
                      created_at_utc, updated_at_utc, version) \
                     VALUES ('ad_register', 'open', ?1, ?2, 'restore', ?3, ?3, 1)",
                    rusqlite::params![existing_user_id, display_name_owned, now],
                )
                .map_err(map_rusqlite)?;
                let request_id = tx.last_insert_rowid();

                tx.execute(
                    "INSERT INTO audit_log \
                     (entity_type, entity_id, action, user_id, before_json, after_json, \
                      payload_json, created_at_utc) \
                     VALUES ('request', ?1, 'create', ?2, NULL, NULL, ?3, ?4)",
                    rusqlite::params![
                        request_id,
                        existing_user_id,
                        serde_json::json!({ "login": login_owned }).to_string(),
                        now
                    ],
                )
                .map_err(map_rusqlite)?;

                tx.commit().map_err(map_rusqlite)?;
                Ok((request_id, false))
            })
            .await?;

        if !reused {
            let _ = self.ws_tx.send(WsEvent::NewRequest {
                request_id,
                request_type: "ad_register".to_string(),
                requester_name: display_name.to_string(),
            });
        }

        Ok(())
    }

    /// Читает `ad_enabled` из `app_settings`. По умолчанию `false`
    /// (AD fallback выключен, пока админ явно не включит).
    pub async fn ad_enabled(&self) -> Result<bool, AppError> {
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || -> Result<bool, AppError> {
            let conn = readers.acquire();
            let result: rusqlite::Result<String> = conn.query_row(
                "SELECT value FROM app_settings WHERE key = 'ad_enabled'",
                [],
                |r| r.get(0),
            );
            match result {
                Ok(v) => Ok(v == "1"),
                Err(rusqlite::Error::QueryReturnedNoRows) => Ok(false),
                Err(e) => Err(map_rusqlite(e)),
            }
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking ad_enabled: {e}"),
        })?
    }

    /// Устанавливает `ad_enabled` в `app_settings`. Требует `ManageSettings`.
    pub async fn set_ad_enabled(&self, enabled: bool, caller: &Identity) -> Result<(), AppError> {
        authorize(caller, &Action::ManageSettings)?;
        let value = if enabled { "1" } else { "0" };
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO app_settings (key, value, created_at_utc, updated_at_utc) \
                     VALUES ('ad_enabled', ?1, ?2, ?2) \
                     ON CONFLICT(key) DO UPDATE SET value = ?1, updated_at_utc = ?2",
                    rusqlite::params![value, now],
                )
                .map(|_| ())
                .map_err(map_rusqlite)
            })
            .await
    }

    /// Записывает `ad_enabled`, `ad_auto_accept` и `ad_sso_enabled` одной
    /// транзакцией (сохранение формы настроек AD). Требует `ManageSettings`.
    pub async fn set_ad_settings(
        &self,
        enabled: bool,
        auto_accept: bool,
        sso_enabled: bool,
        caller: &Identity,
    ) -> Result<(), AppError> {
        authorize(caller, &Action::ManageSettings)?;
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                for (key, enabled) in [
                    ("ad_enabled", enabled),
                    ("ad_auto_accept", auto_accept),
                    ("ad_sso_enabled", sso_enabled),
                ] {
                    let value = if enabled { "1" } else { "0" };
                    tx.execute(
                        "INSERT INTO app_settings (key, value, created_at_utc, updated_at_utc) \
                         VALUES (?1, ?2, ?3, ?3) \
                         ON CONFLICT(key) DO UPDATE SET value = ?2, updated_at_utc = ?3",
                        rusqlite::params![key, value, now],
                    )
                    .map_err(map_rusqlite)?;
                }
                tx.commit().map_err(map_rusqlite)
            })
            .await
    }

    /// Читает `ad_sso_enabled` из `app_settings` (passwordless Kerberos/SPNEGO
    /// вход). По умолчанию `false`. Отдельный тумблер от `ad_enabled`: LDAPS-вход
    /// логином/паролем и AD-SSO включаются независимо.
    pub async fn ad_sso_enabled(&self) -> Result<bool, AppError> {
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || -> Result<bool, AppError> {
            let conn = readers.acquire();
            let result: rusqlite::Result<String> = conn.query_row(
                "SELECT value FROM app_settings WHERE key = 'ad_sso_enabled'",
                [],
                |r| r.get(0),
            );
            match result {
                Ok(v) => Ok(v == "1"),
                Err(rusqlite::Error::QueryReturnedNoRows) => Ok(false),
                Err(e) => Err(map_rusqlite(e)),
            }
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking ad_sso_enabled: {e}"),
        })?
    }

    /// Устанавливает `ad_sso_enabled` в `app_settings`. Требует `ManageSettings`.
    pub async fn set_ad_sso_enabled(
        &self,
        enabled: bool,
        caller: &Identity,
    ) -> Result<(), AppError> {
        authorize(caller, &Action::ManageSettings)?;
        let value = if enabled { "1" } else { "0" };
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO app_settings (key, value, created_at_utc, updated_at_utc) \
                     VALUES ('ad_sso_enabled', ?1, ?2, ?2) \
                     ON CONFLICT(key) DO UPDATE SET value = ?1, updated_at_utc = ?2",
                    rusqlite::params![value, now],
                )
                .map(|_| ())
                .map_err(map_rusqlite)
            })
            .await
    }

    /// Проверяет доступность AD-сервера БЕЗ учётных данных пользователя
    /// (admin-действие "Проверить подключение", Phase 9 gap-closure).
    ///
    /// Требует `ManageSettings` (тот же gate, что и `set_ad_enabled`) — это
    /// admin-only диагностика, не login-путь. Делегирует в `AdClient::
    /// test_connection`, который выполняет TCP+TLS connect (опционально
    /// anonymous bind) без пароля конечного пользователя.
    pub async fn test_ad_connection(&self, caller: &Identity) -> Result<(), AppError> {
        authorize(caller, &Action::ManageSettings)?;
        match self.ad_client.test_connection().await? {
            AuthOutcome::Ok { .. } => Ok(()),
            AuthOutcome::Unreachable => Err(AppError::ServiceUnavailable { service: "ad" }),
            // test_connection never presents credentials, so BadCreds is
            // not a reachable outcome here — treat defensively as Unreachable.
            AuthOutcome::BadCreds => Err(AppError::ServiceUnavailable { service: "ad" }),
        }
    }

    /// Читает `ad_auto_accept` из `app_settings`. По умолчанию `false`
    /// (заявки на регистрацию/восстановление требуют ручного подтверждения
    /// администратором — auto-accept — explicit opt-in, план 09-03 consumer).
    pub async fn ad_auto_accept(&self) -> Result<bool, AppError> {
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || -> Result<bool, AppError> {
            let conn = readers.acquire();
            let result: rusqlite::Result<String> = conn.query_row(
                "SELECT value FROM app_settings WHERE key = 'ad_auto_accept'",
                [],
                |r| r.get(0),
            );
            match result {
                Ok(v) => Ok(v == "1"),
                Err(rusqlite::Error::QueryReturnedNoRows) => Ok(false),
                Err(e) => Err(map_rusqlite(e)),
            }
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking ad_auto_accept: {e}"),
        })?
    }

    /// Устанавливает `ad_auto_accept` в `app_settings`. Требует `ManageSettings`.
    pub async fn set_ad_auto_accept(
        &self,
        enabled: bool,
        caller: &Identity,
    ) -> Result<(), AppError> {
        authorize(caller, &Action::ManageSettings)?;
        let value = if enabled { "1" } else { "0" };
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                conn.execute(
                    "INSERT INTO app_settings (key, value, created_at_utc, updated_at_utc) \
                     VALUES ('ad_auto_accept', ?1, ?2, ?2) \
                     ON CONFLICT(key) DO UPDATE SET value = ?1, updated_at_utc = ?2",
                    rusqlite::params![value, now],
                )
                .map(|_| ())
                .map_err(map_rusqlite)
            })
            .await
    }

    /// Read seam (Open Question 3, resolved): найти пользователя по login
    /// БЕЗ фильтра active/non-deleted — возвращает состояние независимо
    /// от того, активен/удалён ли пользователь, чтобы post-AD-bind логика
    /// могла различить active / blocked / soft-deleted / unknown.
    ///
    /// Возвращает `None`, если такого login вообще нет в таблице `users`
    /// (включая soft-deleted записи — не путать с "найден, но deleted").
    pub async fn find_user_any_state(&self, login: &str) -> Result<Option<UserAnyState>, AppError> {
        let readers = self.readers.clone();
        let login = login.to_string();
        tokio::task::spawn_blocking(move || -> Result<Option<UserAnyState>, AppError> {
            let conn = readers.acquire();
            let result = conn.query_row(
                "SELECT u.id, u.role, u.is_active, u.deleted_at_utc IS NOT NULL AS deleted, \
                        EXISTS ( \
                            SELECT 1 FROM requests r \
                            WHERE r.request_type = 'ad_register' AND r.ad_subtype = 'register' \
                              AND r.requested_by_user_id = u.id AND r.status = 'open' \
                              AND r.deleted_at_utc IS NULL \
                        ) AS has_open_register_request \
                 FROM users u WHERE u.login = ?1",
                rusqlite::params![login],
                |row| {
                    let is_active_i64: i64 = row.get(2)?;
                    let deleted_i64: i64 = row.get(3)?;
                    let has_open_register_i64: i64 = row.get(4)?;
                    Ok(UserAnyState {
                        id: row.get(0)?,
                        role: row.get(1)?,
                        is_active: is_active_i64 != 0,
                        deleted: deleted_i64 != 0,
                        has_open_register_request: has_open_register_i64 != 0,
                    })
                },
            );
            match result {
                Ok(found) => Ok(Some(found)),
                Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
                Err(e) => Err(map_rusqlite(e)),
            }
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking find_user_any_state: {e}"),
        })?
    }

    // -----------------------------------------------------------------------
    // User CRUD
    // -----------------------------------------------------------------------

    /// Создать нового пользователя.
    ///
    /// Требует права `ManageUsers`. Пароль хэшируется через argon2id в `spawn_blocking`.
    pub async fn create_user(&self, new: UserNew, caller: &Identity) -> Result<UserDto, AppError> {
        authorize(caller, &Action::ManageUsers)?;
        Self::validate_user_new(&new)?;

        let now = self.clock.unix_seconds();
        let caller_id = caller.user_id;
        let password = Secret::new(new.password.clone());

        // CPU-bound hash — в spawn_blocking (T-05-03)
        let hash = tokio::task::spawn_blocking(move || hash_password(&password))
            .await
            .map_err(|e| AppError::Internal {
                source_chain: format!("spawn_blocking hash_password: {e}"),
            })??;

        let login = new.login.clone();
        let full_name = new.full_name.clone();
        let role = new.role.clone();
        let email = new.email.clone();

        let (id, effects) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                let id = insert_user_in_tx(
                    &tx,
                    caller_id,
                    None,
                    // Аутентифицированный админ: ревайв мягко удалённого
                    // логина намеренный (сохраняет id ради FK).
                    true,
                    &NewUserRow {
                        login: &login,
                        full_name: &full_name,
                        password_hash: &hash,
                        role: &role,
                        email: email.as_deref(),
                        now,
                        audit_payload: None,
                    },
                )?;
                // WR-01: ревайв мягко удалённого логина возвращает его диалоги.
                let effects = trackly_infra::repos::im_ops::dialog_effects_of_user_on(&tx, id)?;
                tx.commit().map_err(map_rusqlite)?;
                Ok((id, effects))
            })
            .await?;
        self.publish_im_effects(&effects);

        self.get_user_by_id(id).await
    }

    /// Создать ПЕРВОГО администратора на чистой установке (INT-03).
    ///
    /// **Метод ПУБЛИЧЕН: `authorize` намеренно не вызывается** — у вызывающего
    /// ещё нет ни учётной записи, ни сессии. Это допустимо только потому, что
    /// окно живёт до первой регистрации: единственная граница безопасности —
    /// условие «в БД нет активного администратора» (тот же предикат, что у
    /// `needs_bootstrap`, один владелец — `count_active_admins`). Авторитетная
    /// проверка выполняется ВНУТРИ той же writer-транзакции, что создаёт
    /// пользователя; `WriterHandle` исполняет замыкания строго последовательно,
    /// поэтому check+insert атомарны и из двух параллельных вызовов успех один,
    /// второй получает `AppError::Conflict`.
    ///
    /// Роль присланного `UserNew` игнорируется (mass assignment): сервер
    /// навязывает `admin` до валидации. Запись в `audit_log` — без автора
    /// (`user_id = NULL`, `action = 'custom:bootstrap'`), `payload_json` —
    /// JSON-объект `{"login": .., "peer": ..}`: `peer` — IP пира TCP-соединения
    /// (`ConnectInfo`, не заголовки — их подделывает клиент) на LAN-маршруте и
    /// `null` на пути Tauri. Так аудит отвечает на вопрос D-13 «какой хост занял
    /// установку» (WR-05 ревью 41.7). Формат `payload_json` у `create_user` —
    /// прежний (голый логин).
    ///
    /// Путь умеет ТОЛЬКО вставлять: `insert_user_in_tx` вызывается с
    /// `allow_revive = false`, поэтому занятый логин — в том числе мягко
    /// удалённый — даёт `Conflict`, а не ревайв (WR-01). Ревайв остаётся
    /// поведением `create_user`, где вызывающий аутентифицирован.
    ///
    /// Принятый риск (T-41.7-09): окно откроется снова, если мягко удалён или
    /// деактивирован последний активный администратор; след остаётся в аудите.
    pub async fn bootstrap_first_admin(
        &self,
        mut new: UserNew,
        peer: Option<String>,
    ) -> Result<UserDto, AppError> {
        // Mass assignment: присланная роль не имеет значения (ДО валидации).
        new.role = "admin".to_string();
        Self::validate_user_new(&new)?;

        // Дешёвая предпроверка ДО argon2 — закрытая установка не жжёт CPU.
        if !self.needs_bootstrap().await? {
            return Err(bootstrap_closed());
        }

        let now = self.clock.unix_seconds();
        let password = Secret::new(new.password.clone());
        let hash = tokio::task::spawn_blocking(move || hash_password(&password))
            .await
            .map_err(|e| AppError::Internal {
                source_chain: format!("spawn_blocking hash_password: {e}"),
            })??;

        let login = new.login.clone();
        let full_name = new.full_name.clone();
        let role = new.role.clone();
        let email = new.email.clone();
        let audit_payload = serde_json::json!({ "login": login, "peer": peer }).to_string();

        let id = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                // Авторитетная проверка в той же транзакции, что и вставка.
                if count_active_admins(&tx)? != 0 {
                    return Err(bootstrap_closed());
                }
                let id = insert_user_in_tx(
                    &tx,
                    None,
                    Some("custom:bootstrap"),
                    // ПУБЛИЧНЫЙ анонимный путь: только INSERT. Ревайв здесь —
                    // захват личности мягко удалённого логина (WR-01).
                    false,
                    &NewUserRow {
                        login: &login,
                        full_name: &full_name,
                        password_hash: &hash,
                        role: &role,
                        email: email.as_deref(),
                        now,
                        audit_payload: Some(&audit_payload),
                    },
                )?;
                tx.commit().map_err(map_rusqlite)?;
                Ok(id)
            })
            .await?;

        self.get_user_by_id(id).await
    }

    /// Получить пользователя по ID.
    pub async fn get_user_by_id(&self, id: i64) -> Result<UserDto, AppError> {
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || -> Result<UserDto, AppError> {
            let conn = readers.acquire();
            let result = conn.query_row(
                "SELECT id, version, login, full_name, role, email, is_active, \
                        created_at_utc, updated_at_utc \
                 FROM users \
                 WHERE id = ?1 AND deleted_at_utc IS NULL",
                rusqlite::params![id],
                row_to_user_dto,
            );
            match result {
                Ok(dto) => Ok(dto),
                Err(rusqlite::Error::QueryReturnedNoRows) => {
                    Err(AppError::NotFound { entity: "user", id })
                }
                Err(e) => Err(map_rusqlite(e)),
            }
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking get_user_by_id: {e}"),
        })?
    }

    /// Текущие роль и поколение сессий годного (активного, не удалённого) пользователя
    /// (T-47-11-01). Отключённый или удалённый — `NotFound`.
    pub async fn session_state(&self, id: i64) -> Result<SessionState, AppError> {
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || -> Result<SessionState, AppError> {
            let conn = readers.acquire();
            let result = conn.query_row(
                "SELECT role, session_epoch FROM users \
                 WHERE id = ?1 AND is_active = 1 AND deleted_at_utc IS NULL",
                rusqlite::params![id],
                |r| {
                    Ok(SessionState {
                        role: r.get(0)?,
                        epoch: r.get(1)?,
                    })
                },
            );
            match result {
                Ok(state) => Ok(state),
                Err(rusqlite::Error::QueryReturnedNoRows) => {
                    Err(AppError::NotFound { entity: "user", id })
                }
                Err(e) => Err(map_rusqlite(e)),
            }
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking session_state: {e}"),
        })?
    }

    /// Получить пользователя по логину.
    pub async fn get_by_login(&self, login: &str) -> Result<UserDto, AppError> {
        let readers = self.readers.clone();
        let login = login.to_string();
        tokio::task::spawn_blocking(move || -> Result<UserDto, AppError> {
            let conn = readers.acquire();
            let result = conn.query_row(
                "SELECT id, version, login, full_name, role, email, is_active, \
                        created_at_utc, updated_at_utc \
                 FROM users \
                 WHERE login = ?1 AND deleted_at_utc IS NULL",
                rusqlite::params![login],
                row_to_user_dto,
            );
            match result {
                Ok(dto) => Ok(dto),
                Err(rusqlite::Error::QueryReturnedNoRows) => Err(AppError::Unauthorized),
                Err(e) => Err(map_rusqlite(e)),
            }
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking get_by_login: {e}"),
        })?
    }

    /// Синхронизация ФИО уже активного пользователя (в том числе уже
    /// действующего принудительного админа). Защиты — в
    /// [`directory_name_to_store`]; без изменения имени писатель не трогается.
    async fn sync_active_user_name(
        &self,
        user_id: i64,
        login: &str,
        candidate_name: &str,
        name_source: NameSource,
    ) -> Result<UserDto, AppError> {
        let current = self.get_by_login(login).await?;
        match directory_name_to_store(login, candidate_name, name_source) {
            // D-5: no-op when the resolved name already matches what's stored.
            Some(name) if name != current.full_name => {}
            _ => return Ok(current),
        }

        let now = self.clock.unix_seconds();
        let (login, candidate_name) = (login.to_string(), candidate_name.to_string());
        self.writer
            .execute(move |conn| {
                sync_active_user_name_on(conn, user_id, &login, &candidate_name, name_source, now)
            })
            .await?;

        self.get_user_by_id(user_id).await
    }

    /// Список пользователей с опциональным фильтром поиска и пагинацией.
    ///
    /// **Безопасность (CR-03):** управление пользователями — Admin only.
    /// Чтение списка пользователей раскрывает логины, роли, email — требует
    /// `ManageUsers`, иначе любой Employee мог бы перечислить все аккаунты.
    pub async fn list_users(
        &self,
        filter: UserFilter,
        pagination: Pagination,
        caller: &Identity,
    ) -> Result<UserListResponse, AppError> {
        authorize(caller, &Action::ManageUsers)?;
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || -> Result<UserListResponse, AppError> {
            let conn = readers.acquire();

            let needle = filter
                .search
                .as_deref()
                .map(|s| s.trim().to_lowercase())
                .filter(|s| !s.is_empty());
            let (items, total) = if let Some(needle) = needle {
                // WR-06 (фаза 45): SQLite `LIKE` регистронезависим только для ASCII, поэтому
                // «иван» не находил «Иванов», а `%`/`_` в запросе работали как шаблон.
                // Список пользователей организации мал — фильтруем в Rust по Unicode-
                // нижнему регистру, затем применяем пагинацию.
                let mut stmt = conn
                    .prepare(
                        "SELECT id, version, login, full_name, role, email, is_active, \
                                created_at_utc, updated_at_utc \
                         FROM users \
                         WHERE deleted_at_utc IS NULL \
                         ORDER BY created_at_utc DESC",
                    )
                    .map_err(map_rusqlite)?;
                let matched: Vec<UserDto> = stmt
                    .query_map([], row_to_user_dto)
                    .map_err(map_rusqlite)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(map_rusqlite)?
                    .into_iter()
                    .filter(|u| {
                        u.login.to_lowercase().contains(&needle)
                            || u.full_name.to_lowercase().contains(&needle)
                    })
                    .collect();
                let total = matched.len() as i64;
                let rows: Vec<UserDto> = matched
                    .into_iter()
                    .skip(pagination.offset as usize)
                    .take(pagination.limit as usize)
                    .collect();

                (rows, total)
            } else {
                let total: i64 = conn
                    .query_row(
                        "SELECT COUNT(*) FROM users WHERE deleted_at_utc IS NULL",
                        [],
                        |r| r.get(0),
                    )
                    .map_err(map_rusqlite)?;

                let mut stmt = conn
                    .prepare(
                        "SELECT id, version, login, full_name, role, email, is_active, \
                                created_at_utc, updated_at_utc \
                         FROM users \
                         WHERE deleted_at_utc IS NULL \
                         ORDER BY created_at_utc DESC \
                         LIMIT ?1 OFFSET ?2",
                    )
                    .map_err(map_rusqlite)?;

                let limit = pagination.limit as i64;
                let offset = pagination.offset as i64;
                let rows: Vec<UserDto> = stmt
                    .query_map(rusqlite::params![limit, offset], row_to_user_dto)
                    .map_err(map_rusqlite)?
                    .collect::<Result<Vec<_>, _>>()
                    .map_err(map_rusqlite)?;

                (rows, total)
            };

            Ok(UserListResponse { items, total })
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking list_users: {e}"),
        })?
    }

    /// Обновить пользователя с optimistic-lock.
    pub async fn update_user(
        &self,
        id: i64,
        version: i64,
        patch: UserPatch,
        caller: &Identity,
    ) -> Result<UserDto, AppError> {
        authorize(caller, &Action::ManageUsers)?;

        if let Some(ref role_str) = patch.role {
            // Validate role string
            Role::from_str(role_str)?;
        }
        let deactivates_user = patch.is_active == Some(false);
        let changes_access = patch.role.is_some() || patch.is_active.is_some();

        // WR-01: optional password change on edit. Empty string / None → no
        // change; a non-empty new password is validated (len >= 8, same rule
        // and message as create) and hashed via argon2id off the writer thread
        // (CPU-bound → spawn_blocking, mirroring `create_user`).
        let new_password_hash: Option<String> = match patch.password.as_deref() {
            Some(pw) if !pw.is_empty() => {
                if pw.len() < 8 {
                    return Err(AppError::Validation {
                        field: "password".to_string(),
                        message: "Пароль должен быть не менее 8 символов".to_string(),
                    });
                }
                let password = Secret::new(pw.to_string());
                let hash = tokio::task::spawn_blocking(move || hash_password(&password))
                    .await
                    .map_err(|e| AppError::Internal {
                        source_chain: format!("spawn_blocking hash update_user: {e}"),
                    })??;
                Some(hash)
            }
            _ => None,
        };

        let now = self.clock.unix_seconds();
        let caller_id = caller.user_id;

        let revoke_link = deactivates_user && self.link.is_some();

        let (effects, revoked) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;

                // Check version (optimistic lock)
                let current_version: i64 = tx
                    .query_row(
                        "SELECT version FROM users WHERE id = ?1 AND deleted_at_utc IS NULL",
                        rusqlite::params![id],
                        |r| r.get(0),
                    )
                    .map_err(|e| {
                        if e == rusqlite::Error::QueryReturnedNoRows {
                            AppError::NotFound {
                                entity: "user",
                                id,
                            }
                        } else {
                            map_rusqlite(e)
                        }
                    })?;

                // Системного «Администратора» нельзя понизить или деактивировать.
                let target_is_system: i64 = tx
                    .query_row(
                        "SELECT is_system FROM users WHERE id = ?1 AND deleted_at_utc IS NULL",
                        rusqlite::params![id],
                        |r| r.get(0),
                    )
                    .unwrap_or(0);
                if target_is_system == 1 {
                    if matches!(patch.role.as_deref(), Some(r) if r != "admin") {
                        return Err(AppError::Validation {
                            field: "role".to_string(),
                            message: SYSTEM_ADMIN_NO_DEMOTE.to_string(),
                        });
                    }
                    if patch.is_active == Some(false) {
                        return Err(AppError::Validation {
                            field: "is_active".to_string(),
                            message: SYSTEM_ADMIN_NO_DEMOTE.to_string(),
                        });
                    }
                }

                if current_version != version {
                    return Err(AppError::Conflict {
                        reason: format!(
                            "optimistic lock: version {version} != current {current_version}"
                        ),
                    });
                }

                // CR-04: prevent demoting / deactivating the LAST active admin —
                // doing so would permanently lock administration out of server mode.
                let downgrades_role = matches!(
                    patch.role.as_deref(),
                    Some("employee") | Some("manager")
                );
                let deactivates = patch.is_active == Some(false);
                if downgrades_role || deactivates {
                    let active_admins: i64 = tx
                        .query_row(
                            "SELECT COUNT(*) FROM users \
                             WHERE role = 'admin' AND is_active = 1 AND deleted_at_utc IS NULL \
                               AND is_system = 0",
                            [],
                            |r| r.get(0),
                        )
                        .map_err(map_rusqlite)?;
                    let is_target_active_admin: i64 = tx
                        .query_row(
                            "SELECT CASE WHEN role = 'admin' AND is_active = 1 THEN 1 ELSE 0 END \
                             FROM users WHERE id = ?1 AND deleted_at_utc IS NULL",
                            rusqlite::params![id],
                            |r| r.get(0),
                        )
                        .map_err(map_rusqlite)?;
                    if active_admins <= 1 && is_target_active_admin == 1 {
                        return Err(AppError::Conflict {
                            reason: "нельзя понизить или деактивировать последнего администратора"
                                .to_string(),
                        });
                    }
                }

                // WR-02: explicit UPDATE — COALESCE leaves unset columns untouched;
                // the email CASE handles Some(None) (clear to NULL) vs None (keep).
                // WR-01: password_hash COALESCE — Some(new hash) rotates the
                // password, None leaves it untouched (empty/None input above).
                let rows_changed = tx
                    .execute(
                        "UPDATE users SET \
                         updated_at_utc = ?1, \
                         version = version + 1, \
                         full_name = COALESCE(?2, full_name), \
                         role = COALESCE(?3, role), \
                         email = CASE WHEN ?4 = 1 THEN ?5 ELSE email END, \
                         is_active = COALESCE(?6, is_active), \
                         password_hash = COALESCE(?7, password_hash) \
                         WHERE id = ?8 AND version = ?9 AND deleted_at_utc IS NULL",
                        rusqlite::params![
                            now,
                            patch.full_name,
                            patch.role,
                            patch.email.is_some() as i64,
                            patch.email.flatten(),
                            patch.is_active.map(|b| b as i64),
                            new_password_hash,
                            id,
                            version
                        ],
                    )
                    .map_err(map_rusqlite)?;

                if rows_changed == 0 {
                    return Err(AppError::Conflict {
                        reason: "optimistic lock: version mismatch".to_string(),
                    });
                }

                // Audit log
                tx.execute(
                    "INSERT INTO audit_log \
                     (entity_type, entity_id, action, user_id, before_json, after_json, payload_json, created_at_utc) \
                     VALUES ('user', ?1, 'update', ?2, NULL, NULL, NULL, ?3)",
                    rusqlite::params![id, caller_id, now],
                )
                .map_err(map_rusqlite)?;

                let mut effects = if deactivates_user {
                    trackly_infra::repos::im_ops::detach_user_on(&tx, id, now)?
                } else {
                    Vec::new()
                };
                // WR-01: смена активности меняет состояние диалогов собеседников.
                if patch.is_active.is_some() {
                    effects.extend(trackly_infra::repos::im_ops::dialog_effects_of_user_on(&tx, id)?);
                }

                // DBT-02: входы Link отзываются той же транзакцией — сбой отзыва
                // откатывает всю операцию.
                let revoked = if revoke_link {
                    Some(revoke_user_logins_on(
                        &tx,
                        id,
                        caller_id.unwrap_or(0),
                        false,
                        now,
                    )?)
                } else {
                    None
                };

                tx.commit().map_err(map_rusqlite)?;
                Ok((effects, revoked))
            })
            .await?;
        self.publish_im_effects(&effects);
        if changes_access {
            send_access_changed(&self.ws_tx, id);
        }

        // Разрыв соединений Link — только после успешного коммита.
        if let (Some(link), Some((_, devices))) = (&self.link, &revoked) {
            link.apply_user_revoke_effects(id, devices);
        }

        self.get_user_by_id(id).await
    }

    /// Мягкое удаление пользователя (soft-delete) с optimistic-lock.
    pub async fn delete_user(
        &self,
        id: i64,
        version: i64,
        caller: &Identity,
    ) -> Result<(), AppError> {
        authorize(caller, &Action::ManageUsers)?;

        let now = self.clock.unix_seconds();
        let caller_id = caller.user_id;

        let revoke_link = self.link.is_some();

        let (effects, revoked) = self
            .writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;

                let target_is_system: i64 = tx
                    .query_row(
                        "SELECT is_system FROM users WHERE id = ?1 AND deleted_at_utc IS NULL",
                        rusqlite::params![id],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(map_rusqlite)?
                    .unwrap_or(0);
                if target_is_system == 1 {
                    return Err(AppError::Validation {
                        field: "id".to_string(),
                        message: SYSTEM_ADMIN_NO_DELETE.to_string(),
                    });
                }

                // CR-04: refuse to soft-delete the LAST active admin.
                let active_admins: i64 = tx
                    .query_row(
                        "SELECT COUNT(*) FROM users \
                         WHERE role = 'admin' AND is_active = 1 AND deleted_at_utc IS NULL \
                               AND is_system = 0",
                        [],
                        |r| r.get(0),
                    )
                    .map_err(map_rusqlite)?;
                let is_target_active_admin: i64 = tx
                    .query_row(
                        "SELECT CASE WHEN role = 'admin' AND is_active = 1 THEN 1 ELSE 0 END \
                         FROM users WHERE id = ?1 AND deleted_at_utc IS NULL",
                        rusqlite::params![id],
                        |r| r.get(0),
                    )
                    .optional()
                    .map_err(map_rusqlite)?
                    .unwrap_or(0);
                if active_admins <= 1 && is_target_active_admin == 1 {
                    return Err(AppError::Conflict {
                        reason: "нельзя удалить последнего администратора".to_string(),
                    });
                }

                let rows_changed = tx
                    .execute(
                        "UPDATE users SET deleted_at_utc = ?1, version = version + 1 \
                         WHERE id = ?2 AND version = ?3 AND deleted_at_utc IS NULL",
                        rusqlite::params![now, id, version],
                    )
                    .map_err(map_rusqlite)?;

                if rows_changed == 0 {
                    return Err(AppError::Conflict {
                        reason: "optimistic lock: version mismatch or user not found".to_string(),
                    });
                }

                // Audit log
                tx.execute(
                    "INSERT INTO audit_log \
                     (entity_type, entity_id, action, user_id, before_json, after_json, payload_json, created_at_utc) \
                     VALUES ('user', ?1, 'delete', ?2, NULL, NULL, NULL, ?3)",
                    rusqlite::params![id, caller_id, now],
                )
                .map_err(map_rusqlite)?;

                let mut effects = trackly_infra::repos::im_ops::detach_user_on(&tx, id, now)?;
                effects.extend(trackly_infra::repos::im_ops::dialog_effects_of_user_on(&tx, id)?);

                // DBT-02: входы Link отзываются той же транзакцией — сбой отзыва
                // откатывает всю операцию.
                let revoked = if revoke_link {
                    Some(revoke_user_logins_on(
                        &tx,
                        id,
                        caller_id.unwrap_or(0),
                        false,
                        now,
                    )?)
                } else {
                    None
                };

                tx.commit().map_err(map_rusqlite)?;
                Ok((effects, revoked))
            })
            .await?;
        self.publish_im_effects(&effects);
        send_access_changed(&self.ws_tx, id);

        // Разрыв соединений Link — только после успешного коммита.
        if let (Some(link), Some((_, devices))) = (&self.link, &revoked) {
            link.apply_user_revoke_effects(id, devices);
        }
        Ok(())
    }

    /// Сменить пароль пользователя (пользователь меняет себе).
    pub async fn change_password(
        &self,
        user_id: i64,
        req: ChangePasswordRequest,
    ) -> Result<(), AppError> {
        // Validate new password length
        if req.new_password.len() < 8 {
            return Err(AppError::Validation {
                field: "new_password".to_string(),
                message: "Пароль должен быть не менее 8 символов".to_string(),
            });
        }

        // Load current hash
        let readers = self.readers.clone();
        let uid = user_id;
        let current_hash = tokio::task::spawn_blocking(move || -> Result<String, AppError> {
            let conn = readers.acquire();
            let result: rusqlite::Result<String> = conn.query_row(
                "SELECT password_hash FROM users WHERE id = ?1 AND deleted_at_utc IS NULL",
                rusqlite::params![uid],
                |r| r.get(0),
            );
            match result {
                Ok(h) => Ok(h),
                Err(rusqlite::Error::QueryReturnedNoRows) => Err(AppError::NotFound {
                    entity: "user",
                    id: uid,
                }),
                Err(e) => Err(map_rusqlite(e)),
            }
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking change_password load: {e}"),
        })??;

        // Verify old password (T-05-03)
        let old_password = Secret::new(req.old_password.clone());
        let hash_clone = current_hash.clone();
        let verified =
            tokio::task::spawn_blocking(move || verify_password(&old_password, &hash_clone))
                .await
                .map_err(|e| AppError::Internal {
                    source_chain: format!("spawn_blocking verify old: {e}"),
                })?;

        if !verified {
            return Err(AppError::Unauthorized);
        }

        // Hash new password (T-05-03)
        let new_password = Secret::new(req.new_password.clone());
        let new_hash = tokio::task::spawn_blocking(move || hash_password(&new_password))
            .await
            .map_err(|e| AppError::Internal {
                source_chain: format!("spawn_blocking hash new: {e}"),
            })??;

        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                conn.execute(
                    "UPDATE users SET password_hash = ?1, updated_at_utc = ?2, version = version + 1 \
                     WHERE id = ?3 AND deleted_at_utc IS NULL",
                    rusqlite::params![new_hash, now, user_id],
                )
                .map(|_| ())
                .map_err(map_rusqlite)
            })
            .await
    }

    /// Сбросить пароль пользователя (admin-операция).
    pub async fn reset_password(
        &self,
        user_id: i64,
        new_password: String,
        caller: &Identity,
    ) -> Result<(), AppError> {
        authorize(caller, &Action::ManageUsers)?;

        if new_password.len() < 8 {
            return Err(AppError::Validation {
                field: "new_password".to_string(),
                message: "Пароль должен быть не менее 8 символов".to_string(),
            });
        }

        let password = Secret::new(new_password);
        let new_hash = tokio::task::spawn_blocking(move || hash_password(&password))
            .await
            .map_err(|e| AppError::Internal {
                source_chain: format!("spawn_blocking reset hash: {e}"),
            })??;

        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                conn.execute(
                    "UPDATE users SET password_hash = ?1, updated_at_utc = ?2, version = version + 1 \
                     WHERE id = ?3 AND deleted_at_utc IS NULL",
                    rusqlite::params![new_hash, now, user_id],
                )
                .map_err(map_rusqlite)
                .and_then(|n| {
                    // Несуществующий или удалённый пользователь — не «успех».
                    if n == 0 {
                        Err(AppError::NotFound {
                            entity: "user",
                            id: user_id,
                        })
                    } else {
                        Ok(())
                    }
                })
            })
            .await
    }

    // -----------------------------------------------------------------------
    // Desktop attribution (D-Desktop-01)
    // -----------------------------------------------------------------------

    /// Возвращает идентификатор для десктоп-режима без входа.
    ///
    /// **D-Desktop-01/02:** если в БД ровно один активный НЕ-системный admin —
    /// атрибутирует его (`user_id = Some(id)`). Иначе — системный
    /// «Администратор» (`system_admin_identity`); `trusted_admin()` (user_id =
    /// None) остаётся лишь аварийным вариантом, если системного не удалось
    /// получить. Системный исключён из подсчёта, чтобы не маскировать
    /// отсутствие/множественность настоящих админов.
    pub async fn desktop_identity(&self) -> Identity {
        let readers = self.readers.clone();
        let result = tokio::task::spawn_blocking(move || -> Result<Vec<i64>, AppError> {
            let conn = readers.acquire();
            let mut stmt = conn
                .prepare(
                    "SELECT id FROM users \
                     WHERE role = 'admin' AND deleted_at_utc IS NULL AND is_active = 1 \
                       AND is_system = 0 \
                     LIMIT 2",
                )
                .map_err(map_rusqlite)?;
            let ids: Vec<i64> = stmt
                .query_map([], |r| r.get(0))
                .map_err(map_rusqlite)?
                .collect::<Result<Vec<_>, _>>()
                .map_err(map_rusqlite)?;
            Ok(ids)
        })
        .await;

        match result {
            Ok(Ok(ids)) if ids.len() == 1 => Identity {
                user_id: Some(ids[0]),
                role: Role::Admin,
            },
            _ => self
                .system_admin_identity()
                .await
                .unwrap_or_else(|_| Identity::trusted_admin()),
        }
    }

    /// Identity системного пользователя «Администратор» (десктоп без входа).
    /// Если строки нет или она неактивна — создаёт/чинит через `ensure_system_admin`.
    pub async fn system_admin_identity(&self) -> Result<Identity, AppError> {
        let readers = self.readers.clone();
        let found = tokio::task::spawn_blocking(move || -> Result<Option<i64>, AppError> {
            let conn = readers.acquire();
            conn.query_row(
                "SELECT id FROM users WHERE is_system = 1 AND is_active = 1 \
                   AND deleted_at_utc IS NULL AND role = 'admin'",
                [],
                |r| r.get(0),
            )
            .optional()
            .map_err(map_rusqlite)
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking system_admin_identity: {e}"),
        })??;
        let id = match found {
            Some(id) => id,
            None => self.ensure_system_admin().await?,
        };
        Ok(Identity {
            user_id: Some(id),
            role: Role::Admin,
        })
    }

    /// Идемпотентно гарантирует ровно одного системного пользователя
    /// «Администратор» (role admin, без пароля — войти по LAN нельзя, пока
    /// пароль не задан). Логин `admin`, если свободен (включая мягко удалённые
    /// строки), иначе `admin-system`, `admin-system-2`… Чужую строку не
    /// присваивает. Повреждённую системную (удалена/неактивна/не admin) чинит.
    pub async fn ensure_system_admin(&self) -> Result<i64, AppError> {
        let now = self.clock.unix_seconds();
        self.writer
            .execute(move |conn| {
                let tx = conn.transaction().map_err(map_rusqlite)?;
                let existing: Option<(i64, Option<i64>, i64, String)> = tx
                    .query_row(
                        "SELECT id, deleted_at_utc, is_active, role FROM users WHERE is_system = 1",
                        [],
                        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                    )
                    .optional()
                    .map_err(map_rusqlite)?;
                let id = if let Some((id, deleted, active, role)) = existing {
                    if deleted.is_some() || active != 1 || role != "admin" {
                        tx.execute(
                            "UPDATE users SET deleted_at_utc = NULL, is_active = 1, \
                             role = 'admin', updated_at_utc = ?1, version = version + 1 \
                             WHERE id = ?2",
                            rusqlite::params![now, id],
                        )
                        .map_err(map_rusqlite)?;
                    }
                    id
                } else {
                    let mut n = 0u32;
                    let login = loop {
                        let candidate = match n {
                            0 => "admin".to_string(),
                            1 => "admin-system".to_string(),
                            k => format!("admin-system-{k}"),
                        };
                        let taken: Option<i64> = tx
                            .query_row(
                                "SELECT 1 FROM users WHERE login = ?1",
                                rusqlite::params![candidate],
                                |r| r.get(0),
                            )
                            .optional()
                            .map_err(map_rusqlite)?;
                        if taken.is_none() {
                            break candidate;
                        }
                        n += 1;
                    };
                    tx.execute(
                        "INSERT INTO users (login, full_name, password_hash, role, ad_user, \
                         is_system, is_active, created_at_utc, updated_at_utc, version) \
                         VALUES (?1, 'Администратор', NULL, 'admin', 0, 1, 1, ?2, ?2, 1)",
                        rusqlite::params![login, now],
                    )
                    .map_err(map_rusqlite)?;
                    tx.last_insert_rowid()
                };
                tx.commit().map_err(map_rusqlite)?;
                Ok(id)
            })
            .await
    }

    // -----------------------------------------------------------------------
    // Desktop lock (D-Desktop-02)
    // -----------------------------------------------------------------------

    /// Читает флаг `desktop_lock_enabled` из таблицы `app_settings`.
    ///
    /// '1' → true, любое другое значение или отсутствие записи → false.
    pub async fn get_desktop_lock_enabled(&self) -> Result<bool, AppError> {
        let readers = self.readers.clone();
        tokio::task::spawn_blocking(move || -> Result<bool, AppError> {
            let conn = readers.acquire();
            let result: rusqlite::Result<String> = conn.query_row(
                "SELECT value FROM app_settings WHERE key = 'desktop_lock_enabled'",
                [],
                |r| r.get(0),
            );
            match result {
                Ok(v) => Ok(v == "1"),
                Err(rusqlite::Error::QueryReturnedNoRows) => Ok(false),
                Err(e) => Err(map_rusqlite(e)),
            }
        })
        .await
        .map_err(|e| AppError::Internal {
            source_chain: format!("spawn_blocking get_desktop_lock_enabled: {e}"),
        })?
    }

    /// Устанавливает флаг `desktop_lock_enabled` в таблице `app_settings`.
    ///
    /// Требует права `ManageSettings` (D-Desktop-02).
    pub async fn set_desktop_lock_enabled(
        &self,
        enabled: bool,
        caller: &Identity,
    ) -> Result<(), AppError> {
        authorize(caller, &Action::ManageSettings)?;

        let value = if enabled { "1" } else { "0" };
        let now = self.clock.unix_seconds();

        self.writer
            .execute(move |conn| {
                // WR-03: upsert — a security toggle must not silently no-op
                // (fail open) if the settings row is missing.
                conn.execute(
                    "INSERT INTO app_settings (key, value, created_at_utc, updated_at_utc) \
                     VALUES ('desktop_lock_enabled', ?1, ?2, ?2) \
                     ON CONFLICT(key) DO UPDATE SET value = ?1, updated_at_utc = ?2",
                    rusqlite::params![value, now],
                )
                .map(|_| ())
                .map_err(map_rusqlite)
            })
            .await
    }

    // -----------------------------------------------------------------------
    // Validation helpers
    // -----------------------------------------------------------------------

    fn validate_user_new(new: &UserNew) -> Result<(), AppError> {
        if new.login.len() < 3 {
            return Err(AppError::Validation {
                field: "login".to_string(),
                message: "Логин должен быть не менее 3 символов".to_string(),
            });
        }
        if new.password.len() < 8 {
            return Err(AppError::Validation {
                field: "password".to_string(),
                message: "Пароль должен быть не менее 8 символов".to_string(),
            });
        }
        // Validate role
        Role::from_str(&new.role)?;
        Ok(())
    }
}

// ---------------------------------------------------------------------------
// User insert helpers (shared by create_user and bootstrap_first_admin)
// ---------------------------------------------------------------------------

/// Число активных администраторов. ЕДИНСТВЕННЫЙ владелец предиката
/// «нужна начальная настройка» — им пользуются и `needs_bootstrap`, и
/// `bootstrap_first_admin` (D-12): расхождение предикатов открыло бы публичный
/// маршрут там, где мастер уже не показывается (или наоборот).
///
/// Системный «Администратор» (`is_system`) СЧИТАЕТСЯ: он создаётся при каждом
/// старте (`ensure_system_admin`), поэтому на рабочем приложении мастер первого
/// запуска не показывается и `bootstrap_first_admin` отказывает. Для D-Desktop-02
/// и guard «последний администратор» системный, наоборот, исключается отдельно.
fn count_active_admins(conn: &rusqlite::Connection) -> Result<i64, AppError> {
    conn.query_row(
        "SELECT COUNT(*) FROM users \
         WHERE role = 'admin' AND deleted_at_utc IS NULL",
        [],
        |r| r.get(0),
    )
    .map_err(map_rusqlite)
}

const SYSTEM_ADMIN_NO_DEMOTE: &str =
    "Системного пользователя «Администратор» нельзя понизить или деактивировать — от него зависит работа десктопа.";
const SYSTEM_ADMIN_NO_DELETE: &str =
    "Системного пользователя «Администратор» нельзя удалить — от него зависит работа десктопа.";

fn bootstrap_closed() -> AppError {
    AppError::Conflict {
        reason: "Первоначальная настройка уже выполнена".to_string(),
    }
}

struct NewUserRow<'a> {
    login: &'a str,
    full_name: &'a str,
    password_hash: &'a str,
    role: &'a str,
    email: Option<&'a str>,
    now: i64,
    /// `payload_json` аудита; `None` — голый логин (формат `create_user`).
    audit_payload: Option<&'a str>,
}

/// Вставка пользователя (или ревайв мягко удалённого с тем же логином) и запись
/// в `audit_log` внутри транзакции вызывающего. `action_override` задаёт метку
/// действия в аудите (`None` -> «create»/«revive»). Коммит — на вызывающем.
///
/// `allow_revive` разделяет ДВА вызывающих с разным уровнем доверия (WR-01):
///
/// * `true` — [`AuthService::create_user`]: вызывающий аутентифицирован и имеет
///   `ManageUsers`. Ревайв здесь НАМЕРЕННЫЙ: схема держит безусловный
///   `UNIQUE(login)`, а мягкое удаление оставляет строку с её логином, поэтому
///   «создать» занятый удалённый логин обязано переиспользовать тот же `id` —
///   иначе FK на акты и историю осиротеют.
/// * `false` — [`AuthService::bootstrap_first_admin`]: маршрут ПУБЛИЧНЫЙ,
///   вызывающий АНОНИМЕН. Ревайв там означал бы захват исторической личности:
///   кто угодно из LAN, зная мягко удалённый логин, получил бы его `id` с ролью
///   `admin` и своим паролем, унаследовав всё, что на этот `id` ссылается, а
///   аудит (`custom:bootstrap`, `before_json = NULL`) не отличил бы захват от
///   честного создания. Поэтому публичный путь умеет ТОЛЬКО вставлять и на
///   занятый логин (в любом состоянии) отвечает `Conflict`.
fn insert_user_in_tx(
    tx: &rusqlite::Transaction<'_>,
    caller_id: Option<i64>,
    action_override: Option<&str>,
    allow_revive: bool,
    row: &NewUserRow<'_>,
) -> Result<i64, AppError> {
    let NewUserRow {
        login,
        full_name,
        password_hash: hash,
        role,
        email,
        now,
        audit_payload,
    } = *row;

    // Soft-delete leaves the row (with its login) behind, but the schema
    // enforces an unconditional UNIQUE(login). Re-creating a login that
    // belongs to a soft-deleted user must REVIVE that row (reuse its id so
    // act/history foreign keys stay intact) rather than fail on UNIQUE.
    let existing: Option<(i64, Option<i64>)> = match tx.query_row(
        "SELECT id, deleted_at_utc FROM users WHERE login = ?1",
        rusqlite::params![login],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?)),
    ) {
        Ok(v) => Some(v),
        Err(rusqlite::Error::QueryReturnedNoRows) => None,
        Err(e) => return Err(map_rusqlite(e)),
    };

    let (id, action): (i64, &str) = match existing {
        // Active row already owns this login -> genuine conflict.
        Some((_, None)) => {
            return Err(AppError::Conflict {
                reason: format!("Логин '{login}' уже занят"),
            });
        }
        // Soft-deleted row, but the caller is not allowed to revive (public
        // bootstrap path) -> refuse. Deliberately the SAME message as the
        // active-row conflict above: an anonymous caller must not be able to
        // use the error text to distinguish «логин свободен» from «логин
        // принадлежит мягко удалённой записи».
        Some((_, Some(_))) if !allow_revive => {
            return Err(AppError::Conflict {
                reason: format!("Логин '{login}' уже занят"),
            });
        }
        // Soft-deleted row -> revive in place.
        Some((existing_id, Some(_))) => {
            tx.execute(
                "UPDATE users SET \
                   full_name = ?1, password_hash = ?2, role = ?3, email = ?4, \
                   is_active = 1, deleted_at_utc = NULL, updated_at_utc = ?5, \
                   version = version + 1 \
                 WHERE id = ?6",
                rusqlite::params![full_name, hash, role, email, now, existing_id],
            )
            .map_err(map_rusqlite)?;
            (existing_id, "revive")
        }
        // No such login -> fresh insert.
        None => {
            tx.execute(
                "INSERT INTO users \
                 (login, full_name, password_hash, role, email, \
                  is_active, created_at_utc, updated_at_utc, version) \
                 VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?6, 1)",
                rusqlite::params![login, full_name, hash, role, email, now],
            )
            .map_err(map_rusqlite)?;
            (tx.last_insert_rowid(), "create")
        }
    };
    let action = action_override.unwrap_or(action);

    // Audit log
    tx.execute(
        "INSERT INTO audit_log \
         (entity_type, entity_id, action, user_id, before_json, after_json, payload_json, created_at_utc) \
         VALUES ('user', ?1, ?2, ?3, NULL, NULL, ?4, ?5)",
        rusqlite::params![id, action, caller_id, audit_payload.unwrap_or(login), now],
    )
    .map_err(map_rusqlite)?;

    Ok(id)
}

// ---------------------------------------------------------------------------
// Row mapper
// ---------------------------------------------------------------------------

fn row_to_user_dto(row: &rusqlite::Row<'_>) -> rusqlite::Result<UserDto> {
    let is_active_i64: i64 = row.get(6)?;
    Ok(UserDto {
        id: row.get(0)?,
        version: row.get(1)?,
        login: row.get(2)?,
        full_name: row.get(3)?,
        role: row.get(4)?,
        email: row.get(5)?,
        is_active: is_active_i64 != 0,
        created_at_utc: row.get(7)?,
        updated_at_utc: row.get(8)?,
    })
}

// ---------------------------------------------------------------------------
// Tests — sso_login's AdDirectory resolve + fail-closed degrade (SSO-01/SSO-03)
// ---------------------------------------------------------------------------
//
// Scoped deliberately small (2 tests) — full end-to-end SSO coverage lives in
// Plan 31-04's dedicated integration test file. These prove `sso_login`'s
// body actually calls `self.directory.resolve(...)` and branches correctly
// on both the happy path and the fail-closed degrade path, not just that it
// compiles.
#[cfg(test)]
mod tests {
    use super::*;
    use trackly_infra::ad::directory_mock::MockAdDirectory;
    use trackly_infra::ad::mock::MockAdClient;
    use trackly_infra::clock_impl::SystemClock;
    use trackly_infra::test_support::test_writer_and_readers;

    fn make_service(
        directory: Arc<dyn AdDirectory + Send + Sync>,
    ) -> (AuthService, tempfile::TempDir) {
        let (writer, readers, dir) = test_writer_and_readers();
        let clock: Arc<dyn Clock + Send + Sync> = Arc::new(SystemClock);
        let ad_client: Arc<dyn AdClient + Send + Sync> = Arc::new(MockAdClient::default_fixtures());
        let (ws_tx, _) = tokio::sync::broadcast::channel(128);
        let svc = AuthService::new(
            writer,
            readers,
            clock,
            ad_client,
            Arc::new(ws_tx),
            directory,
        );
        (svc, dir)
    }

    #[tokio::test]
    async fn sso_login_resolves_known_user_and_role_via_mock_directory() {
        let (svc, _dir) = make_service(Arc::new(MockAdDirectory::default_fixtures()));
        svc.set_ad_enabled(true, &Identity::trusted_admin())
            .await
            .expect("enable ad");
        svc.set_ad_auto_accept(true, &Identity::trusted_admin())
            .await
            .expect("enable auto-accept");

        let user = svc
            .sso_login("us100", "us100")
            .await
            .expect("sso_login should succeed");

        assert_eq!(user.full_name, "Иванов Иван Иванович");
        assert_eq!(user.role, "manager");
    }

    #[tokio::test]
    async fn sso_login_degrades_role_when_directory_unreachable() {
        let (svc, _dir) = make_service(Arc::new(MockAdDirectory::unreachable()));
        svc.set_ad_enabled(true, &Identity::trusted_admin())
            .await
            .expect("enable ad");
        svc.set_ad_auto_accept(true, &Identity::trusted_admin())
            .await
            .expect("enable auto-accept");

        let user = svc
            .sso_login("us300", "us300")
            .await
            .expect("sso_login must never fail on directory-unreachable");

        assert_eq!(user.full_name, "us300");
        assert_eq!(user.role, "employee");
    }

    // -------------------------------------------------------------------
    // normalize_login_for_admin_check / is_admin_login (Phase 32, SSO-02)
    // -------------------------------------------------------------------

    #[test]
    fn normalize_login_for_admin_check_strips_upn_and_netbios_and_lowercases() {
        assert_eq!(normalize_login_for_admin_check("us100"), "us100");
        assert_eq!(
            normalize_login_for_admin_check("US100@example.local"),
            "us100"
        );
        assert_eq!(normalize_login_for_admin_check("EXAMPLE\\us100"), "us100");
    }

    #[tokio::test]
    async fn is_admin_login_defaults_to_empty_set_when_builder_not_called() {
        let (svc, _dir) = make_service(Arc::new(MockAdDirectory::default_fixtures()));
        assert!(!svc.is_admin_login("us100"));
        assert!(!svc.is_admin_login("US100@example.local"));
    }

    #[tokio::test]
    async fn is_admin_login_matches_upn_and_netbios_forms_after_with_admin_logins() {
        let (svc, _dir) = make_service(Arc::new(MockAdDirectory::default_fixtures()));
        let svc = svc.with_admin_logins(vec!["us100".to_string()]);
        assert!(svc.is_admin_login("US100@example.local"));
        assert!(svc.is_admin_login("EXAMPLE\\us100"));
    }
}
