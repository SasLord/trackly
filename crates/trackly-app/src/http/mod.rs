//! axum HTTP routes. Phase 5: auth + users + settings + session middleware +
//! security headers + rate limiting.
//!
//! `build_router(ctx, session_store)` — единая точка сборки Router со всеми
//! middleware. Используется в main.rs (server auto-start) и server_toggle команде.
//!
//! Инвариант «один DTO, два транспорта»: каждый axum handler делегирует тому же
//! `build_*` helper что и Tauri command.

pub mod acts;
pub mod attachments;
pub mod auth;
pub mod avatars;
pub mod cartridges;
pub mod chat;
pub mod chat_moderation;
pub mod dashboard;
pub mod devices;
pub mod employee_devices;
pub mod group_types;
pub mod groups;
pub mod health;
pub mod history;
pub mod im;
pub mod link;
pub mod link_builds;
pub mod link_device_ws;
pub mod number_templates;
pub mod organization;
pub mod places;
pub mod printers;
pub mod repairs;
pub mod reports;
pub mod request_chat;
pub mod requests;
pub mod settings;
pub mod settings_org;
pub mod sso;
pub mod templates;
pub mod users;
pub mod ws;

use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;
use axum::{http::HeaderValue, Router};
use std::sync::Arc;
use tower::ServiceBuilder;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_sessions::{cookie::SameSite, Expiry, Session, SessionManagerLayer};

use crate::context::AppCtx;
use crate::http::auth::SessionIdentity;
use crate::server::rusqlite_session_store::RusqliteSessionStore;
use crate::services::im_moderation_service::ModeOffReason;

/// Refresh the session's cached role from the DB on each request, so a role change (e.g.
/// an admin elevating an AD-SSO-registered user from «Сотрудник» to «Администратор»)
/// applies WITHOUT a re-login.
///
/// The session stores only a role *snapshot* taken at login (`SessionIdentity`), and every
/// `session_identity()` caller (112 of them) authorizes against that snapshot. Without this
/// middleware an elevated/demoted user keeps the old role until the cookie is reissued —
/// which surfaced as "admin UI but 403 on data" right after the first SSO login+approval.
///
/// Also revokes the session of a disabled (`is_active = 0`) or deleted user (CR-01, D-10):
/// the session is flushed and the request continues WITHOUT identity, so protected handlers
/// answer 401 via `session_identity` while public routes keep working.
///
/// Runs inside the session layer (session already loaded). One indexed read per
/// authenticated request — negligible on a LAN. On any lookup error except NotFound the session is left
/// untouched (never a spurious logout on a transient DB hiccup); role is rewritten only
/// when it actually differs, to avoid needless session-store writes.
async fn refresh_session_role(
    State(ctx): State<AppCtx>,
    session: Session,
    req: Request,
    next: Next,
) -> Response {
    if let Ok(Some(si)) = session.get::<SessionIdentity>("identity").await {
        if let Some(uid) = si.user_id {
            match ctx.auth.session_state(uid).await {
                Ok(state) => {
                    if auth::session_epoch(&session).await.ok() != Some(state.epoch) {
                        // С момента входа пользователя отключали или удаляли (T-47-11-01):
                        // повторное включение старую cookie не оживляет.
                        // D-01: режим закрывается до flush, пока id сеанса известен.
                        auth::close_session_mode(&ctx, &session, ModeOffReason::NoAdminRights)
                            .await;
                        let _ = session.flush().await;
                    } else if state.role != si.role {
                        // Потеря роли администратора закрывает режим (D-01).
                        if state.role != trackly_core::auth::Role::Admin.as_str() {
                            auth::close_session_mode(&ctx, &session, ModeOffReason::NoAdminRights)
                                .await;
                        }
                        let _ = session
                            .insert(
                                "identity",
                                SessionIdentity {
                                    user_id: Some(uid),
                                    role: state.role,
                                },
                            )
                            .await;
                    }
                }
                Err(trackly_core::error::AppError::NotFound { .. }) => {
                    // Отключён или удалён: cookie мертва, дальше запрос идёт без identity.
                    auth::close_session_mode(&ctx, &session, ModeOffReason::NoAdminRights).await;
                    let _ = session.flush().await;
                }
                // Любой иной сбой (диск, БД) сессию не трогает.
                Err(_) => {}
            }
        }
    }
    next.run(req).await
}

/// Отзыв на лету для Link-сессий (Phase 44, D-14): вход, устройство и пользователь
/// проверяются на КАЖДОМ запросе, а не только при выдаче сессии.
///
/// Браузерная сессия (без `link_login_id`) выходит рано, не трогая link-таблицы.
/// Публичные маршруты Link (`link::PUBLIC_ROUTES`) не проверяются; админ-маршруты
/// `link_*`/`users_*link*` идут под guard как обычные: устаревшая cookie не
/// должна ломать повторный вход. Ошибка чтения БД сессию НЕ сбрасывает (как в
/// `refresh_session_role`): сбой диска не должен выкидывать всех сотрудников.
async fn link_guard(
    State(ctx): State<AppCtx>,
    session: Session,
    req: Request,
    next: Next,
) -> Response {
    if req
        .uri()
        .path()
        .strip_prefix("/api/v1/")
        .is_some_and(|name| link::PUBLIC_ROUTES.contains(&name))
    {
        return next.run(req).await;
    }
    if let Ok(Some(login_id)) = session.get::<i64>(link::SESSION_LOGIN_KEY).await {
        match ctx.link.is_login_valid(login_id).await {
            Ok(valid) => {
                if !valid {
                    // Отозванный вход Link: режим этого запуска закрывается до сброса сессии.
                    auth::close_session_mode(&ctx, &session, ModeOffReason::NoAdminRights).await;
                    let _ = session.flush().await;
                    return link::link_err(
                        axum::http::StatusCode::UNAUTHORIZED,
                        link_proto::dto::LINK_REVOKED,
                        "Доступ отозван",
                    );
                }
            }
            Err(e) => {
                tracing::warn!("link_guard: чтение состояния входа не удалось: {e}");
            }
        }
    }
    next.run(req).await
}

/// Построить полный axum Router со всеми middleware.
///
/// Топология:
/// 1. Все маршруты используют `SessionManagerLayer` — Session extractor работает везде.
/// 2. Публичные маршруты (auth_login, request_ad_restore, auth_bootstrap,
///    auth_status) — не требуют наличия identity, но session layer необходима
///    для Session extractor.
/// 3. Защищённые маршруты делают проверку identity в handlers (session_identity()).
/// 4. auth_login и request_ad_restore дополнительно обёрнуты в GovernorLayer
///    (rate limit) — оба несут пользовательские AD credentials. auth_bootstrap
///    (INT-03, создание первого админа) — тоже, со СВОИМ конфигом: маршрут
///    публичный, открыт только пока нет активного администратора (D-12/D-13).
/// 5. Security headers применяются ко всем ответам.
/// 6. Fallback: статические файлы Svelte SPA.
pub fn build_router(ctx: &AppCtx, session_store: RusqliteSessionStore) -> Router {
    // --- Session layer (применяется ко всему router) ---
    // Session extractor требует наличия SessionManagerLayer выше по стеку.
    // Публичные маршруты (login/status) имеют доступ к session но не требуют identity.
    let session_layer = SessionManagerLayer::new(session_store)
        .with_secure(true)
        .with_http_only(true)
        .with_same_site(SameSite::Strict)
        .with_expiry(Expiry::OnInactivity(time::Duration::days(30)));

    // --- Rate limit config для /api/v1/auth_login ---
    // burst=5, per_second=1 (строго 1 запрос в секунду, burst до 5) — D-Auth-02.
    let governor_conf = Arc::new(
        tower_governor::governor::GovernorConfigBuilder::default()
            .per_second(1)
            .burst_size(5)
            .finish()
            .expect("governor config build failed"),
    );

    // --- auth_login route с rate limit (применяется только к этому маршруту) ---
    // GovernorLayer применяется через .route_layer() — только к /api/v1/auth_login.
    let login_route = axum::routing::Router::new()
        .route(
            "/api/v1/auth_login",
            axum::routing::post(auth::handler_login),
        )
        .route_layer(tower_governor::GovernorLayer::new(governor_conf));

    // --- /api/v1/request_ad_restore — отдельный governor (та же burst/rate
    // конфигурация, что и auth_login): этот endpoint ТАКЖЕ выполняет AD bind
    // с пользовательскими credentials (09-AD-GAPS restoration-flow UX), и
    // заслуживает той же brute-force защиты.
    let restore_governor_conf = Arc::new(
        tower_governor::governor::GovernorConfigBuilder::default()
            .per_second(1)
            .burst_size(5)
            .finish()
            .expect("governor config build failed"),
    );
    let restore_route = axum::routing::Router::new()
        .route(
            "/api/v1/request_ad_restore",
            axum::routing::post(auth::handler_request_ad_restore),
        )
        .route_layer(tower_governor::GovernorLayer::new(restore_governor_conf));

    // --- /api/v1/auth_bootstrap (INT-03) — ПУБЛИЧНЫЙ маршрут создания первого
    // администратора. Собственный governor (не делим корзины с login/restore):
    // per-peer-IP 1/с, burst 5 (D-13). Привязка к частным IP отвергнута.
    let bootstrap_governor_conf = Arc::new(
        tower_governor::governor::GovernorConfigBuilder::default()
            .per_second(1)
            .burst_size(5)
            .finish()
            .expect("governor config build failed"),
    );
    let bootstrap_route = axum::routing::Router::new()
        .route(
            "/api/v1/auth_bootstrap",
            axum::routing::post(auth::handler_auth_bootstrap),
        )
        .route_layer(tower_governor::GovernorLayer::new(bootstrap_governor_conf));

    // --- auth_status без rate limit ---
    let status_route = axum::routing::Router::new().route(
        "/api/v1/auth_status",
        axum::routing::post(auth::handler_status),
    );

    // --- Весь API Router (public + protected routes) ---
    // Защита маршрутов реализована на уровне handlers через session_identity().
    // Session layer применяется ко всем маршрутам (Session extractor требует этого).
    let api_router = Router::new()
        .merge(login_route)
        .merge(restore_route)
        .merge(bootstrap_route)
        .merge(status_route)
        .merge(auth::protected_router())
        .merge(users::router())
        .merge(settings::router())
        .merge(health::router())
        .merge(devices::router())
        .merge(places::router())
        .merge(group_types::router())
        .merge(groups::router())
        .merge(history::router())
        .merge(acts::router())
        .merge(repairs::router())
        .merge(employee_devices::router())
        .merge(attachments::router())
        .merge(avatars::router())
        .merge(chat::router())
        .merge(im::router())
        .merge(chat_moderation::router())
        .merge(request_chat::router())
        .merge(cartridges::router())
        .merge(number_templates::router())
        .merge(organization::router())
        .merge(templates::router())
        .merge(printers::router())
        .merge(requests::router())
        .merge(ws::router())
        .merge(reports::router())
        .merge(dashboard::router())
        .merge(settings_org::router())
        .merge(sso::router())
        // Link: публичные маршруты входа/enrollment (вне защиты сессией, проверка устройства).
        .merge(link::router())
        // Link: админ-загрузка и выдача установщика (потоковая, вне корзин устройств).
        .merge(link_builds::router())
        // Role-refresh middleware — INNER to the session layer (session must be loaded
        // first). Rewrites the session's cached role from the DB so role changes apply
        // without a re-login (see `refresh_session_role`).
        .layer(axum::middleware::from_fn_with_state(
            ctx.clone(),
            refresh_session_role,
        ))
        // Отзыв Link на лету: ВНУТРИ session-слоя; выполняется раньше role-refresh
        // (последний добавленный слой — внешний).
        .layer(axum::middleware::from_fn_with_state(
            ctx.clone(),
            link_guard,
        ))
        // Session layer применяется ко всем маршрутам
        .layer(session_layer);

    // --- Security headers (T-05-14, глобально) ---
    let security_headers = ServiceBuilder::new()
        // if_not_present: the attachment FILE route sets SAMEORIGIN itself so an
        // inline PDF can load in the viewer iframe (Phase 41.3, T-41.3-48); every
        // other response still gets DENY.
        .layer(SetResponseHeaderLayer::if_not_present(
            axum::http::header::HeaderName::from_static("x-frame-options"),
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            axum::http::header::HeaderName::from_static("x-content-type-options"),
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            axum::http::header::HeaderName::from_static("content-security-policy"),
            // WR-07: drop 'unsafe-inline' from script-src — Vite emits external
            // bundles, so inline scripts are not required and 'unsafe-inline'
            // would neutralize CSP's XSS protection. Kept on style-src for
            // Svelte scoped styles.
            // T-06-12-I: connect-src includes wss: for same-origin WebSocket upgrade.
            // PDF-CSP: frame-src/object-src allow blob: so PdfPreviewModal and
            // TemplateEditor can render their `blob:` PDF URLs in <iframe>. Without
            // this, default-src 'self' blocks blob: framing and the preview is blank
            // (browser: "Refused to load blob:... neither frame-src nor default-src").
            // GAP-16-01: img-src 'self' data: — the act HTML embeds the org logo as a
            // data:image URI (act_handover.html). Without an explicit img-src it falls
            // back to default-src 'self', which does NOT permit data:, so the logo is
            // blocked in the LAN-browser preview and print (desktop opens file:// in the
            // system browser outside this CSP, so it was unaffected — LAN-only symptom).
            // data: images cannot execute scripts, so this does not weaken XSS defense.
            // Plan 41.5-21: img-src also lists blob: — chat composer chips preview pasted/
            // dropped images via URL.createObjectURL (object URL made by the page itself).
            // Desktop has csp: null, so the blocked preview was a LAN-browser-only symptom.
            // blob: images run no scripts; script-src is untouched.
            // PRV-CSP (Phase 33, D-14): sha256 hash-source for the Paged.js preview
            // bootstrap <script> inlined into PdfPreviewModal's srcdoc (see
            // ui/src/lib/pdfPreview/pagedPreviewBootstrap.ts, PAGED_PREVIEW_INLINE_SCRIPT).
            // srcdoc iframes inherit the creator document's CSP regardless of the sandbox
            // attribute, so without this the inline script is silently blocked in
            // LAN/server mode (works in Tauri desktop only, where csp: null). Hash MUST be
            // regenerated (node ui/scripts/check-pagedjs-csp-hash.mjs --print) and this
            // constant updated whenever bootstrapScript.js or the pinned pagedjs version
            // changes — drift is caught by `pnpm lint` (check-pagedjs-csp-hash.mjs) and by
            // tests/security_headers.rs. This is a hash source, not 'unsafe-inline' — an
            // attacker-supplied inline script (e.g. via a maliciously edited act/report
            // HTML template) produces a different hash and stays blocked.
            HeaderValue::from_static(
                "default-src 'self'; script-src 'self' 'sha256-2WBKqXn9BQt4HliN5ezMUIIMYox6TflARDnofeTnjHQ='; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; connect-src 'self' wss:; frame-src 'self' blob:; object-src 'self' blob:",
            ),
        ));

    // --- Svelte SPA fallback (embedded via rust-embed) ---
    // Assets are baked into the binary in release builds (portable: nothing to
    // ship beside the .exe) and read from ui/dist on disk in debug builds.
    api_router
        .fallback(spa_fallback)
        .layer(security_headers)
        .with_state(ctx.clone())
}

/// Svelte SPA build, embedded into the binary (release) or read from
/// `crates/trackly-app/../../ui/dist` on disk (debug). Built by the
/// `beforeBuildCommand` (`pnpm --dir ../ui build`) before `tauri build`.
#[derive(rust_embed::RustEmbed)]
#[folder = "../../ui/dist"]
struct SpaAssets;

/// Fallback handler that serves the embedded SPA. Serves the requested asset by
/// path; unknown paths fall back to `index.html` (the SPA uses a hash router, so
/// every client route is reachable from `/`).
///
/// Exception (F17, Phase 41.7, D-14): a path that is `api` or starts with `api/`
/// is never an SPA route — an unregistered API endpoint answers `404` with the
/// standard JSON `AppError` body (`code: NOT_FOUND`). Before this, such a path
/// got `index.html` with HTTP 200 and a missing route looked like a success
/// (report counters silently did not work over LAN from phase 28). The prefix
/// is matched on a segment boundary, so `/apiary` stays an SPA path.
async fn spa_fallback(uri: axum::http::Uri) -> axum::response::Response {
    use axum::http::{header, StatusCode};
    use axum::response::IntoResponse;

    let path = uri.path().trim_start_matches('/');
    if path == "api" || path.starts_with("api/") {
        return crate::error_axum::AppErrorResponse(trackly_core::error::AppError::NotFound {
            entity: "api_route",
            id: 0,
        })
        .into_response();
    }
    let lookup = if path.is_empty() { "index.html" } else { path };

    if let Some(file) = SpaAssets::get(lookup) {
        let mime = file.metadata.mimetype().to_string();
        return ([(header::CONTENT_TYPE, mime)], file.data.into_owned()).into_response();
    }

    match SpaAssets::get("index.html") {
        Some(file) => (
            [(header::CONTENT_TYPE, "text/html; charset=utf-8".to_string())],
            file.data.into_owned(),
        )
            .into_response(),
        None => (
            StatusCode::NOT_FOUND,
            "UI assets are not bundled (ui/dist was missing at build time)",
        )
            .into_response(),
    }
}
