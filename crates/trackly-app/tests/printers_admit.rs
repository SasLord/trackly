//! Quick 261105-s6s (INT-26): приёмка SNMP-принтера `build_printers_admit`.
//!
//! До фикса шаг «создать устройство» уже создавал строку `printers` (через
//! `sync_printer_row_in_tx`), а следующий шаг `create_from_device` вставлял её
//! повторно и падал на `printers.device_id UNIQUE`, оставляя принтер без IP.
//!
//! Закрепляет:
//!   * a1 — admit проходит, строка `printers` ровно одна и несёт IP + community;
//!   * a2 — повторный admit того же IP отсекается стражем дубликата;
//!   * a3 — невалидный адрес (с портом) не оставляет ни устройства, ни строки
//!     `printers` (IP пишется в той же транзакции, что и устройство).
//!
//! Приватность (CLAUDE.md): адреса — фикстуры `MockSnmpClient` и
//! документационный диапазон 192.0.2.0/24, community вымышленная.

use std::sync::Arc;
use std::time::Duration;

use tempfile::TempDir;
use tokio_util::sync::CancellationToken;

use trackly_app::context::AppCtx;
use trackly_app::tauri_cmds::printers::build_printers_admit;
use trackly_core::auth::Identity;
use trackly_core::primitives::clock::Clock;
use trackly_infra::clock_impl::SystemClock;
use trackly_infra::test_support::test_app_ctx::test_writer_and_readers;

/// IP из `MockSnmpClient::default_fixtures()` — probe отвечает.
const KNOWN_IP: &str = "192.168.1.100";
const COMMUNITY: &str = "comm-alpha";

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

fn count(ctx: &AppCtx, sql: &str) -> i64 {
    let conn = ctx.readers.acquire();
    conn.query_row(sql, [], |r| r.get(0)).expect("count")
}

fn printer_net_by_ip(ctx: &AppCtx, ip: &str) -> Vec<(Option<String>, String)> {
    let conn = ctx.readers.acquire();
    let mut stmt = conn
        .prepare("SELECT ip_address, community FROM printers WHERE ip_address = ?1")
        .expect("prepare");
    stmt.query_map([ip], |r| Ok((r.get(0)?, r.get(1)?)))
        .expect("query")
        .map(|r| r.expect("row"))
        .collect()
}

#[tokio::test]
async fn a1_admit_creates_single_printer_row_with_network() {
    tokio::time::timeout(Duration::from_secs(30), async {
        let (ctx, _dir) = minimal_ctx();
        let admitted = build_printers_admit(
            &ctx,
            &Identity::trusted_admin(),
            vec![KNOWN_IP.to_string()],
            COMMUNITY.to_string(),
        )
        .await
        .expect("admit must succeed (INT-26: no UNIQUE violation)");

        assert!(admitted.failed.is_empty(), "{:?}", admitted.failed);
        assert_eq!(admitted.created.len(), 1);
        assert_eq!(admitted.created[0].ip_address.as_deref(), Some(KNOWN_IP));
        assert!(admitted.created[0].community_configured);

        assert_eq!(
            count(&ctx, "SELECT COUNT(*) FROM devices WHERE type_id = 2"),
            1
        );
        assert_eq!(count(&ctx, "SELECT COUNT(*) FROM printers"), 1);
        assert_eq!(
            printer_net_by_ip(&ctx, KNOWN_IP),
            vec![(Some(KNOWN_IP.to_string()), COMMUNITY.to_string())]
        );
    })
    .await
    .expect("timeout");
}

#[tokio::test]
async fn a2_repeat_admit_is_skipped_as_duplicate() {
    tokio::time::timeout(Duration::from_secs(30), async {
        let (ctx, _dir) = minimal_ctx();
        let caller = Identity::trusted_admin();
        let first = build_printers_admit(
            &ctx,
            &caller,
            vec![KNOWN_IP.to_string()],
            COMMUNITY.to_string(),
        )
        .await
        .expect("first admit");
        assert_eq!(first.created.len(), 1);

        let second = build_printers_admit(
            &ctx,
            &caller,
            vec![KNOWN_IP.to_string()],
            COMMUNITY.to_string(),
        )
        .await
        .expect("second admit");
        assert!(
            second.created.is_empty(),
            "duplicate IP must not be created"
        );
        assert_eq!(second.failed.len(), 1);
        assert_eq!(second.failed[0].ip, KNOWN_IP);
        assert_eq!(second.failed[0].error_code, "Duplicate");
        assert_eq!(
            second.failed[0].error_message,
            "Принтер с этим адресом уже существует"
        );
        assert_eq!(
            count(&ctx, "SELECT COUNT(*) FROM devices WHERE type_id = 2"),
            1
        );
        assert_eq!(count(&ctx, "SELECT COUNT(*) FROM printers"), 1);
    })
    .await
    .expect("timeout");
}

#[tokio::test]
async fn a3_invalid_ip_leaves_no_orphan_device() {
    tokio::time::timeout(Duration::from_secs(30), async {
        let (ctx, _dir) = minimal_ctx();
        let res = build_printers_admit(
            &ctx,
            &Identity::trusted_admin(),
            vec!["192.0.2.10:161".to_string()],
            COMMUNITY.to_string(),
        )
        .await
        .expect("per-address failure is reported, not returned as Err");
        assert!(res.created.is_empty(), "address with port must be rejected");
        assert_eq!(res.failed.len(), 1);
        assert_eq!(res.failed[0].ip, "192.0.2.10:161");
        assert!(res.failed[0].error_code.starts_with("Validation"));
        assert_eq!(count(&ctx, "SELECT COUNT(*) FROM devices"), 0);
        assert_eq!(count(&ctx, "SELECT COUNT(*) FROM printers"), 0);
    })
    .await
    .expect("timeout");
}

// ---------------------------------------------------------------------------
// quick-261121-hef (INT-13): приёмка нумерует принтер по запомненному шаблону
// контекста «Новый принтер» — как окно создания принтера.
// ---------------------------------------------------------------------------

/// Второй адрес из `MockSnmpClient::default_fixtures()`.
const KNOWN_IP_2: &str = "192.168.1.101";

fn printer_numbers(ctx: &AppCtx) -> Vec<Option<String>> {
    let conn = ctx.readers.acquire();
    let mut stmt = conn
        .prepare("SELECT inventory_number FROM devices WHERE type_id = 2 ORDER BY id")
        .expect("prepare");
    stmt.query_map([], |r| r.get(0))
        .expect("query")
        .map(|r| r.expect("row"))
        .collect()
}

#[tokio::test]
async fn a4_admit_numbers_by_remembered_printer_template() {
    use trackly_app::dto::number_template::{TemplateContextDto, TemplateTypeDto};
    tokio::time::timeout(Duration::from_secs(30), async {
        let (ctx, _dir) = minimal_ctx();
        let template = ctx
            .number_templates
            .create(TemplateTypeDto::DeviceInventory, "ПР-[XXXX]".to_string())
            .await
            .expect("create template");
        ctx.number_templates
            .remember_context(TemplateContextDto::PrinterCreate, Some(template.id))
            .await
            .expect("remember");
        let expected_first = ctx
            .number_templates
            .peek_next_for_context(template.id, TemplateContextDto::PrinterCreate)
            .await
            .expect("peek")
            .rendered;

        let admitted = build_printers_admit(
            &ctx,
            &Identity::trusted_admin(),
            vec![KNOWN_IP.to_string(), KNOWN_IP_2.to_string()],
            COMMUNITY.to_string(),
        )
        .await
        .expect("admit");
        assert_eq!(admitted.created.len(), 2);

        let numbers = printer_numbers(&ctx);
        assert_eq!(numbers.len(), 2);
        assert_eq!(numbers[0].as_deref(), Some(expected_first.as_str()));
        let second = numbers[1].as_deref().expect("второй принтер с номером");
        assert!(second.starts_with("ПР-"), "{second}");
        assert_ne!(
            Some(second),
            numbers[0].as_deref(),
            "номера последовательны"
        );
        // После обоих — шаблон предлагает уже третий, отличный от обоих номеров.
        let next = ctx
            .number_templates
            .peek_next_for_context(template.id, TemplateContextDto::PrinterCreate)
            .await
            .expect("peek after")
            .rendered;
        assert!(!numbers.iter().any(|n| n.as_deref() == Some(next.as_str())));
        // Контекстную память приёмка не меняет.
        assert_eq!(
            ctx.number_templates
                .get_context(TemplateContextDto::PrinterCreate)
                .await
                .expect("ctx"),
            Some(template.id)
        );
    })
    .await
    .expect("timeout");
}

#[tokio::test]
async fn a5_admit_without_remembered_template_leaves_number_empty() {
    tokio::time::timeout(Duration::from_secs(30), async {
        let (ctx, _dir) = minimal_ctx();
        build_printers_admit(
            &ctx,
            &Identity::trusted_admin(),
            vec![KNOWN_IP.to_string()],
            COMMUNITY.to_string(),
        )
        .await
        .expect("admit");
        assert_eq!(printer_numbers(&ctx), vec![None]);
    })
    .await
    .expect("timeout");
}

// ---------------------------------------------------------------------------
// 53-05 (D-14): частичный результат пакетной приёмки.
// ---------------------------------------------------------------------------

async fn admit(ctx: &AppCtx, ips: &[&str]) -> trackly_app::dto::printer::PrinterAdmitReport {
    build_printers_admit(
        ctx,
        &Identity::trusted_admin(),
        ips.iter().map(|s| s.to_string()).collect(),
        COMMUNITY.to_string(),
    )
    .await
    .expect("admit returns a report")
}

fn assert_counts(ctx: &AppCtx, expected: i64) {
    assert_eq!(count(ctx, "SELECT COUNT(*) FROM devices"), expected);
    assert_eq!(count(ctx, "SELECT COUNT(*) FROM printers"), expected);
}

#[tokio::test]
async fn admit_partial_occupied_second_address_is_reported_and_rest_created() {
    tokio::time::timeout(Duration::from_secs(30), async {
        let (ctx, _dir) = minimal_ctx();
        admit(&ctx, &[KNOWN_IP_2]).await;

        let report = admit(&ctx, &[KNOWN_IP, KNOWN_IP_2, "192.0.2.20"]).await;

        let created: Vec<_> = report
            .created
            .iter()
            .map(|p| p.ip_address.clone().unwrap_or_default())
            .collect();
        assert_eq!(created, vec![KNOWN_IP, "192.0.2.20"]);
        assert_eq!(report.failed.len(), 1);
        assert_eq!(report.failed[0].ip, KNOWN_IP_2);
        assert!(report.failed[0].error_message.contains("уже существует"));
        assert_eq!(printer_net_by_ip(&ctx, KNOWN_IP).len(), 1);
        assert_eq!(printer_net_by_ip(&ctx, "192.0.2.20").len(), 1);
        assert_counts(&ctx, 3);
    })
    .await
    .expect("timeout");
}

#[tokio::test]
async fn admit_partial_invalid_middle_address_leaves_no_rows() {
    tokio::time::timeout(Duration::from_secs(30), async {
        let (ctx, _dir) = minimal_ctx();
        let report = admit(&ctx, &[KNOWN_IP, "192.0.2.10:161", KNOWN_IP_2]).await;
        assert_eq!(report.created.len(), 2);
        assert_eq!(report.failed.len(), 1);
        assert_eq!(report.failed[0].ip, "192.0.2.10:161");
        assert_counts(&ctx, 2);
    })
    .await
    .expect("timeout");
}

/// T-53-13: ошибка базы по одному адресу — общий русский текст без деталей,
/// устройство этого адреса откатывается вместе со строкой printers.
#[tokio::test]
async fn admit_partial_database_error_is_generic_and_rolled_back() {
    tokio::time::timeout(Duration::from_secs(30), async {
        let (ctx, _dir) = minimal_ctx();
        ctx.writer
            .execute(|conn| {
                conn.execute_batch(
                    "CREATE TRIGGER fail_one_admit BEFORE INSERT ON printers \
                     WHEN NEW.ip_address = '192.168.1.101' \
                     BEGIN SELECT RAISE(ABORT, 'internal-detail-marker'); END;",
                )
                .map_err(trackly_infra::error_conversions::map_rusqlite)
            })
            .await
            .expect("trigger");

        let report = admit(&ctx, &[KNOWN_IP, KNOWN_IP_2, "192.0.2.20"]).await;

        assert_eq!(report.created.len(), 2);
        assert_eq!(report.failed.len(), 1);
        let failure = &report.failed[0];
        assert_eq!(failure.ip, KNOWN_IP_2);
        assert!(!failure.error_message.contains("internal-detail-marker"));
        assert!(!failure.error_message.contains(COMMUNITY));
        assert_counts(&ctx, 2);
    })
    .await
    .expect("timeout");
}

/// T-53-14: проверка прав стоит до цикла — без права отчёта нет, записей нет.
#[tokio::test]
async fn admit_partial_without_mutate_printers_right_is_rejected_entirely() {
    tokio::time::timeout(Duration::from_secs(30), async {
        let (ctx, _dir) = minimal_ctx();
        let employee = Identity {
            user_id: None,
            role: trackly_core::auth::Role::Employee,
        };
        let res = build_printers_admit(
            &ctx,
            &employee,
            vec![KNOWN_IP.to_string(), KNOWN_IP_2.to_string()],
            COMMUNITY.to_string(),
        )
        .await;
        assert!(matches!(res, Err(trackly_core::error::AppError::Forbidden)));
        assert_counts(&ctx, 0);
    })
    .await
    .expect("timeout");
}
