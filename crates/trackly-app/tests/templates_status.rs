//! Phase 34 Plan 05 — D-17 integration test: `build_templates_status`
//! reports `Current` for untouched materialized defaults and `Customized`
//! for a hand-edited file, per-file (unaffected siblings stay `Current`).
//!
//! WR-10: these tests WRITE template files, so they must never resolve the
//! directory through `resolve_templates_dir`, which honours the
//! `TRACKLY_TEMPLATES_DIR` env override — a documented, supported dev/test
//! variable. A developer with it exported (or any future in-process test that
//! leaks it) would otherwise have their real `templates/act_handover.html`
//! overwritten with the fixture's junk and the other three files
//! force-materialized. `build_templates_status` itself resolves via the env
//! var, so each test pins the variable to its OWN tempdir under `ENV_GUARD`
//! instead — hermetic in both directions.

use std::path::Path;
use std::sync::Arc;

use tempfile::TempDir;
use tokio::sync::{Mutex, MutexGuard};
use tokio_util::sync::CancellationToken;

use trackly_app::context::AppCtx;
use trackly_app::dto::reports::TemplateFileStatus;
use trackly_app::pdf::html_templates::{materialize_defaults_on_startup, DEFAULT_HTML_TEMPLATES};
use trackly_app::tauri_cmds::settings_org::build_templates_status;
use trackly_core::primitives::clock::Clock;
use trackly_infra::clock_impl::SystemClock;
use trackly_infra::test_support::test_app_ctx::test_writer_and_readers;

/// Serializes tests that set `TRACKLY_TEMPLATES_DIR` — `std::env` is
/// process-global and Rust test threads run in parallel by default.
///
/// `tokio::sync::Mutex` (not `std::sync::Mutex`), mirroring the same choice in
/// `template_service.rs`'s test module: the guard is deliberately held across
/// the `build_templates_status(..).await` below, which `std::sync::MutexGuard`
/// would make a `clippy::await_holding_lock` violation (`-D warnings` in CI).
static ENV_GUARD: Mutex<()> = Mutex::const_new(());

/// Pins `TRACKLY_TEMPLATES_DIR` to this test's own tempdir and returns the
/// guard the caller must hold for the whole test. Never resolves — always
/// binds — so nothing outside the fixture can be written to.
async fn pin_templates_dir(dir: &Path) -> MutexGuard<'static, ()> {
    let guard = ENV_GUARD.lock().await;
    // SAFETY: guarded by ENV_GUARD for the duration of the calling test.
    unsafe {
        std::env::set_var("TRACKLY_TEMPLATES_DIR", dir);
    }
    guard
}

/// Minimal fully-wired `AppCtx` fixture (mirrors `specta_roundtrip.rs`'s
/// `minimal_ctx`) — `build_templates_status` only reads `ctx.paths`, but the
/// function's signature (per this plan's interface) is `&AppCtx`.
fn minimal_ctx() -> (AppCtx, TempDir) {
    let (writer, readers, dir) = test_writer_and_readers();
    let paths =
        trackly_infra::Paths::resolve_for_exe_dir(dir.path().to_path_buf()).expect("resolve paths");
    let config = trackly_infra::AppConfig::default();
    let (_nb, log_guard) = tracing_appender::non_blocking(std::io::sink());
    let clock: Arc<dyn Clock + Send + Sync> = Arc::new(SystemClock);
    let devices = Arc::new(trackly_app::services::DeviceService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
    ));
    let paths_arc = Arc::new(paths);
    let organization = Arc::new(trackly_app::services::OrganizationService::new(
        paths_arc.clone(),
    ));
    let templates = Arc::new(trackly_app::services::TemplateService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
    ));
    let pdf = Arc::new(trackly_app::pdf::PdfRenderer::new());
    let acts = Arc::new(
        trackly_app::services::ActService::new(writer.clone(), readers.clone(), clock.clone())
            .with_pdf_pipeline(templates.clone(), organization.clone(), pdf.clone()),
    );
    let cartridges = Arc::new(trackly_app::services::CartridgeService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
    ));
    let ad_client: Arc<dyn trackly_core::ports::ad::AdClient + Send + Sync> =
        Arc::new(trackly_infra::ad::mock::MockAdClient::default_fixtures());
    let (ws_tx, _) = tokio::sync::broadcast::channel::<trackly_app::dto::printer::WsEvent>(128);
    let ws_broadcast = Arc::new(ws_tx);
    let auth = Arc::new(trackly_app::services::AuthService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
        ad_client,
        ws_broadcast.clone(),
        Arc::new(trackly_infra::ad::directory_mock::MockAdDirectory::default_fixtures()),
    ));
    let (poll_tx, _poll_rx) = tokio::sync::mpsc::channel::<i64>(64);
    let snmp_client: Arc<dyn trackly_core::ports::snmp::SnmpClient + Send + Sync> =
        Arc::new(trackly_infra::snmp::mock::MockSnmpClient::default_fixtures());
    let printers = Arc::new(trackly_app::services::PrinterService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
        snmp_client,
        poll_tx,
        ws_broadcast.clone(),
    ));
    let requests = Arc::new(trackly_app::services::RequestService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
        ws_broadcast.clone(),
    ));
    let org_db = Arc::new(trackly_app::services::OrgDbService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
        paths_arc.clone(),
    ));
    let reports = Arc::new(trackly_app::services::ReportService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
        Arc::new(config.clone()),
        pdf.clone(),
    ));
    let dashboard = Arc::new(trackly_app::services::DashboardService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
        Arc::new(config.clone()),
    ));
    let backup = Arc::new(trackly_app::services::BackupService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
        dir.path().join("trackly.db"),
    ));
    let places = Arc::new(trackly_app::services::PlaceService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
    ));
    let group_types = Arc::new(trackly_app::services::GroupTypeService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
    ));
    let groups = Arc::new(trackly_app::services::GroupService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
    ));
    let place_movements = Arc::new(trackly_app::services::PlaceMovementService::new(
        readers.clone(),
    ));
    let history = Arc::new(trackly_app::services::HistoryService::new(readers.clone()));
    let number_templates = Arc::new(trackly_app::services::NumberTemplateService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
    ));
    let attachments = Arc::new(trackly_app::services::AttachmentService::with_root(
        writer.clone(),
        readers.clone(),
        clock.clone(),
        dir.path().join("attachments"),
    ));
    let avatars = Arc::new(trackly_app::services::avatar_service::AvatarService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
        Arc::new(trackly_app::services::avatar_store::AvatarStore::new(
            dir.path().join("avatars"),
        )),
        ws_broadcast.clone(),
    ));
    let chat = Arc::new(trackly_app::services::ChatService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
        attachments.clone(),
    ));
    let repairs = Arc::new(trackly_app::services::RepairService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
    ));
    let employee_devices = Arc::new(trackly_app::services::EmployeeDeviceService::new(
        readers.clone(),
        Arc::new(trackly_infra::repos::repairs_sqlite::SqliteRepairRepository),
    ));
    let repair_acts = Arc::new(trackly_app::services::RepairActRenderer::new(
        readers.clone(),
        organization.clone(),
        org_db.clone(),
    ));
    let im = std::sync::Arc::new(trackly_app::services::im_service::ImService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
    ));
    let link_hub = std::sync::Arc::new(trackly_app::server::link_hub::LinkHub::new());
    let link = std::sync::Arc::new(trackly_app::services::link_service::LinkService::new(
        writer.clone(),
        readers.clone(),
        clock.clone(),
        link_hub.clone(),
    ));
    let link_builds = std::sync::Arc::new(
        trackly_app::services::link_build_service::LinkBuildService::for_dir(
            writer.clone(),
            readers.clone(),
            clock.clone(),
            std::env::temp_dir().join("trackly-link-builds-unused"),
        ),
    );
    let request_chat = std::sync::Arc::new(trackly_app::services::RequestChatService::new(
        writer.clone(),
        readers.clone(),
    ));
    let chatmod = std::sync::Arc::new(
        trackly_app::services::im_moderation_service::ImModerationService::new(
            writer.clone(),
            readers.clone(),
            std::sync::Arc::new(
                trackly_app::services::attachment_store::AttachmentStore::new(
                    std::env::temp_dir().join("trackly-chatmod-unused"),
                ),
            ),
            clock.clone(),
        ),
    );
    let ctx = AppCtx {
        writer,
        readers,
        places,
        group_types,
        groups,
        place_movements,
        history,
        number_templates,
        attachments,
        avatars,
        chat,
        im_hub: std::sync::Arc::new(trackly_app::services::im_hub::ImHub::new()),
        presence_hub: std::sync::Arc::new(trackly_app::services::presence_hub::PresenceHub::new()),
        link_hub,
        link,
        link_builds,
        im,
        chatmod,
        request_chat,
        paths: paths_arc,
        org_db,
        reports,
        dashboard,
        backup,
        config: Arc::new(config),
        clock,
        shutdown: CancellationToken::new(),
        request_tracker: Default::default(),
        log_guard: Arc::new(log_guard),
        schema_version: 15,
        devices,
        acts,
        organization,
        templates,
        pdf,
        cartridges,
        repairs,
        employee_devices,
        repair_acts,
        auth,
        server_ctl: Arc::new(tokio::sync::Mutex::new(None)),
        server_last_error: Arc::new(tokio::sync::Mutex::new(None)),
        printers,
        requests,
        ws_broadcast,
    };
    (ctx, dir)
}

/// Given a fresh templates_dir materialized (never upgraded/edited),
/// `build_templates_status` reports `Current` for all 4 filenames.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn fresh_materialized_dir_reports_current_for_all_four() {
    let (ctx, _dir) = minimal_ctx();
    let templates_dir = ctx.paths.templates_dir().to_path_buf();
    let _env_guard = pin_templates_dir(&templates_dir).await;
    materialize_defaults_on_startup(&templates_dir).expect("materialize defaults");

    let statuses = build_templates_status(&ctx)
        .await
        .expect("build_templates_status");

    assert_eq!(statuses.len(), DEFAULT_HTML_TEMPLATES.len());
    for entry in &statuses {
        assert!(
            matches!(entry.status, TemplateFileStatus::Current),
            "expected Current for untouched file {}, got {:?}",
            entry.filename,
            entry.status
        );
        assert_eq!(entry.templates_dir, templates_dir.display().to_string());
    }
}

/// Given the same dir with `act_handover.html` hand-edited to arbitrary
/// content not matching any known default/legacy body,
/// `build_templates_status` reports `Customized` for `act_handover.html`
/// specifically, and `Current` for the other 3 (unaffected).
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn hand_edited_file_reports_customized_others_unaffected() {
    let (ctx, _dir) = minimal_ctx();
    let templates_dir = ctx.paths.templates_dir().to_path_buf();
    let _env_guard = pin_templates_dir(&templates_dir).await;
    materialize_defaults_on_startup(&templates_dir).expect("materialize defaults");

    // Fictional, non-privacy-sensitive placeholder content — matches neither
    // the current bundled default nor any KNOWN_LEGACY_DEFAULTS snapshot.
    std::fs::write(
        templates_dir.join("act_handover.html"),
        "<html><body>Custom hand-edited template — fictional content only</body></html>",
    )
    .expect("write hand-edited act_handover.html");

    let statuses = build_templates_status(&ctx)
        .await
        .expect("build_templates_status");

    for entry in &statuses {
        if entry.filename == "act_handover.html" {
            assert!(
                matches!(entry.status, TemplateFileStatus::Customized),
                "expected Customized for hand-edited act_handover.html, got {:?}",
                entry.status
            );
        } else {
            assert!(
                matches!(entry.status, TemplateFileStatus::Current),
                "expected Current (unaffected) for {}, got {:?}",
                entry.filename,
                entry.status
            );
        }
    }
}

/// WR-03: a file that EXISTS but cannot be decoded as UTF-8 must report
/// `Unreadable`, not `Current`.
///
/// The realistic trigger on the target (Windows) platform is an admin editing
/// `act_handover.html` in Notepad and saving it as ANSI/Windows-1251 —
/// Cyrillic content guarantees the bytes are not valid UTF-8. Their edits then
/// silently do nothing (the embedded default renders instead), and before this
/// fix the one endpoint meant to flag hand-edited files reported `Current`,
/// leaving the failure undiagnosable from inside the app.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn non_utf8_file_reports_unreadable_not_current() {
    let (ctx, _dir) = minimal_ctx();
    let templates_dir = ctx.paths.templates_dir().to_path_buf();
    let _env_guard = pin_templates_dir(&templates_dir).await;
    materialize_defaults_on_startup(&templates_dir).expect("materialize defaults");

    // Windows-1251 bytes for a short Cyrillic string — invalid UTF-8, exactly
    // what a Notepad "ANSI" save produces for Russian template content.
    let cp1251_bytes: &[u8] = &[
        0xD8, 0xE0, 0xE1, 0xEB, 0xEE, 0xED, // "Шаблон"
    ];
    std::fs::write(templates_dir.join("act_handover.html"), cp1251_bytes)
        .expect("write cp1251 act_handover.html");

    let statuses = build_templates_status(&ctx)
        .await
        .expect("build_templates_status");

    for entry in &statuses {
        if entry.filename == "act_handover.html" {
            assert!(
                matches!(entry.status, TemplateFileStatus::Unreadable),
                "expected Unreadable for a non-UTF-8 act_handover.html, got {:?}",
                entry.status
            );
        } else {
            assert!(
                matches!(entry.status, TemplateFileStatus::Current),
                "expected Current (unaffected) for {}, got {:?}",
                entry.filename,
                entry.status
            );
        }
    }
}
