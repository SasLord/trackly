//! `AppCtx` — composition-root, который держит вместе writer worker, reader pool,
//! paths, config, clock, shutdown token и tracing WorkerGuard.
//!
//! Все Tauri commands и axum handlers в Phases 2-8 будут принимать `AppCtx`
//! (Clone-able через `Arc`), маршрутить чтения через `readers.acquire()`,
//! а записи — через `writer.execute(closure)`.
//!
//! Lifecycle `AppCtx::build` (Steps 6-10 из RESEARCH §Code Example 1):
//! 1. Resolve `db_path`: config override (если непустой), иначе `paths.db_path()`.
//! 2. **PROBE-READ** `user_version` через **`SQLITE_OPEN_READ_ONLY | SQLITE_OPEN_URI`**
//!    connection, ЕСЛИ файл существует. Если `on_disk > max_known_version()`
//!    → `AppError::DatabaseFromNewerVersion` (файл побайтово не тронут — это
//!    locks ROADMAP success criterion #4).
//! 3. Open WRITER connection (создаст файл если нужно), apply writer pragmas,
//!    run миграции.
//! 4. Hand writer conn в `WriterHandle::spawn` (mpsc 256 + spawn_blocking worker).
//! 5. Open `ReaderPool::new(_, 8)`.
//! 6. Собрать `AppCtx`.

use std::path::PathBuf;
use std::sync::Arc;

use rusqlite::{Connection, OpenFlags};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;
use tracing_appender::non_blocking::WorkerGuard;

use trackly_core::error::AppError;
use trackly_core::primitives::clock::Clock;
use trackly_infra::clock_impl::SystemClock;
use trackly_infra::db::{migrations, pools::ReaderPool, pragmas, writer_worker::WriterHandle};
use trackly_infra::error_conversions::map_rusqlite;
use trackly_infra::repos::request_chat_backfill::{self, BackfillReport};
use trackly_infra::{AppConfig, Paths};

use crate::dto::printer::WsEvent;
use crate::pdf::PdfRenderer;
use crate::server::{ServerHandle, TlsInfo};
use crate::services::attachment_store::AttachmentStore;
use crate::services::avatar_service::AvatarService;
use crate::services::avatar_store::AvatarStore;
use crate::services::{
    run_poll_task, seed_supervisor_tasks, ActService, AttachmentService, AuthService,
    BackupService, CartridgeService, ChatService, DashboardService, DeviceService, GroupService,
    GroupTypeService, HistoryService, NumberTemplateService, OrgDbService, OrganizationService,
    PlaceMovementService, PlaceService, PrinterService, RepairActRenderer, RepairService,
    ReportService, RequestService, TemplateService,
};
use trackly_infra::ad::{
    directory::RealAdDirectory, directory_mock::MockAdDirectory, mock::MockAdClient,
    real::RealAdClient,
};
use trackly_infra::snmp::{mock::MockSnmpClient, real::RealSnmpClient};

/// Разовый перенос переписки заявок (Phase 56, RCH-03, D-26). Всё или ничего: при ошибке
/// транзакция откатывается целиком, программа работает, вкладка «Чат» заявок отвечает «не
/// перенесена», а следующий запуск пробует снова. Каналов событий здесь нет намеренно:
/// перенос никого не извещает. В журнал идут только числа, коды и id.
async fn migrate_request_chat(writer: &WriterHandle, now: i64) {
    let started = std::time::Instant::now();
    let result = writer
        .execute(move |conn| {
            let tx = conn.transaction().map_err(map_rusqlite)?;
            // Паника уронила бы писателя, а с ним и всю программу.
            let run = std::panic::AssertUnwindSafe(|| request_chat_backfill::run_on(&tx, now));
            let report = std::panic::catch_unwind(run).unwrap_or_else(|_| {
                Err(AppError::Internal {
                    source_chain: "перенос чата заявок: паника".into(),
                })
            })?;
            tx.commit().map_err(map_rusqlite)?;
            Ok(report)
        })
        .await;
    let elapsed_ms = started.elapsed().as_millis() as u64;
    match result {
        Ok(BackfillReport::AlreadyDone) => {}
        Ok(BackfillReport::Done(s)) => tracing::info!(
            messages = s.messages,
            parts = s.parts,
            conversations = s.conversations,
            attachments = s.attachments,
            reads = s.reads,
            mutes = s.mutes,
            drafts_deleted = s.drafts_deleted,
            missing_authors = s.missing_authors,
            dropped_client_ids = s.dropped_client_ids,
            orphan_messages = s.orphan_messages,
            ad_register_messages = s.ad_register_messages,
            elapsed_ms,
            "переписка заявок перенесена"
        ),
        Err(e) => tracing::error!(
            elapsed_ms,
            "переписка заявок не перенесена, повтор при следующем запуске: {e}"
        ),
    }
}

/// Ёмкость общего канала `WsEvent`. Отставший больше чем на столько событий
/// получает ресинк. 512, а не 128: по каналу идёт и набор текста в чатах
/// заявок (Phase 56), он не должен вытеснять остальные события.
pub const WS_BROADCAST_CAPACITY: usize = 512;

/// Composition-root. Cloneable; делится между Tauri commands и axum handlers.
#[derive(Clone)]
pub struct AppCtx {
    /// Single-writer handle. Все писать-запросы через `.execute(closure)`.
    pub writer: Arc<WriterHandle>,
    /// Read-only пул из 4 connections. `.acquire()` → RAII guard.
    pub readers: Arc<ReaderPool>,
    /// Portable-mode paths (exe_dir, db_path, logs_dir, …).
    pub paths: Arc<Paths>,
    /// Распарсенный `trackly.config.toml` (или дефолты).
    pub config: Arc<AppConfig>,
    /// Источник времени. В проде — `SystemClock`.
    pub clock: Arc<dyn Clock + Send + Sync>,
    /// Cooperative shutdown token. Phase 5+ слушает в axum-серверах и
    /// background tasks.
    pub shutdown: CancellationToken,
    /// Задачи соединений и запросов всех инстансов HTTPS-сервера; выход из
    /// приложения дожидается их (D-15).
    pub request_tracker: TaskTracker,
    /// Удерживает background writer-thread tracing-appender'а живым на
    /// всё время жизни AppCtx. Drop → flush + join thread.
    pub log_guard: Arc<WorkerGuard>,
    /// `PRAGMA user_version` после миграций. Совпадает с `max_known_version()`
    /// если миграции прошли успешно.
    pub schema_version: u32,
    /// Device service — CRUD, search, autocomplete, grouping, CSV import/export.
    /// Added in Phase 2 Plan 01 (D-AppCtx-Extension-01).
    pub devices: Arc<DeviceService>,
    /// Act service — handover create + list + counts + peek next number.
    /// Added in Phase 3 Plan 02 (D-AppCtx-Extension-03). Return lifecycle +
    /// undo land in plan 03; organization/templates/pdf services land in plan 04.
    pub acts: Arc<ActService>,
    /// Organization service — read org.json + logo path-traversal mitigation.
    /// Added in Phase 3 Plan 04.
    pub organization: Arc<OrganizationService>,
    /// Template service — seed defaults + get_active body for MiniJinja render.
    /// Added in Phase 3 Plan 04.
    pub templates: Arc<TemplateService>,
    /// PDF renderer — krilla 0.7 wrapper + embedded fonts + MiniJinja env.
    /// Added in Phase 3 Plan 04.
    pub pdf: Arc<PdfRenderer>,
    /// Cartridge service — lifecycle, models CRUD, low-stock, history.
    /// Added in Phase 4 Plan 03.
    pub cartridges: Arc<CartridgeService>,
    /// Repair service — ремонтные заявки: чтение и создание/присоединение (Phase 41.4).
    pub repairs: Arc<RepairService>,
    /// Phase 41.6: раздел «Устройства» сотрудника (только чтение).
    pub employee_devices: Arc<crate::services::EmployeeDeviceService>,
    /// Phase 41.4: HTML акта передачи в ремонт (D-27/D-28).
    pub repair_acts: Arc<RepairActRenderer>,
    /// Auth service — login/logout, user CRUD, argon2id hashing, RBAC authorize().
    /// Added in Phase 5 Plan 02.
    pub auth: Arc<AuthService>,
    /// Server lifecycle controller — child CancellationToken + JoinHandle.
    /// `None` = сервер не запущен. Guarded by Mutex для hot start/stop (D-Server-01).
    /// Added in Phase 5 Plan 02.
    pub server_ctl: Arc<tokio::sync::Mutex<Option<ServerHandle>>>,
    /// Причина последнего неудачного старта сервера (G-1, фаза 44).
    /// `None` — не пытались или последний старт удался. Показывается в
    /// «Настройки → Сеть»; PEM и ключи сюда не попадают.
    pub server_last_error: Arc<tokio::sync::Mutex<Option<String>>>,
    /// Printer service — SNMP polling, discovery, alert detection.
    /// Added in Phase 6 Plan 03.
    pub printers: Arc<PrinterService>,
    /// Request service — lifecycle, CART-07 link, WS push.
    /// Added in Phase 6 Plan 03.
    pub requests: Arc<RequestService>,
    /// WebSocket broadcast sender — fan-out to all connected WS clients.
    /// Capacity 128 (D-Notify-01). Added in Phase 6 Plan 03.
    pub ws_broadcast: Arc<tokio::sync::broadcast::Sender<WsEvent>>,
    /// Organisation DB service — read/write org_settings table (V026).
    /// Replaces OrganizationService (org.json) in Phase 7 Plan 02.
    /// Added in Phase 7 Plan 02 (D-15).
    pub org_db: Arc<OrgDbService>,
    /// Report service — 8 tabular queries + CSV/PDF export. Phase 7 Plan 03.
    pub reports: Arc<ReportService>,
    /// Dashboard service — 5 widget aggregates + consumption chart. Phase 7 Plan 03.
    pub dashboard: Arc<DashboardService>,
    /// Backup service — rusqlite::backup::Backup + config. Phase 7 Plan 02.
    pub backup: Arc<BackupService>,
    /// Place service — place-tree mutations (create/rename/move/archive/unarchive/
    /// delete_hard), Admin-gated (D-20). Added in Phase 39 Plan 05.
    pub places: Arc<PlaceService>,
    /// Group-type service — types and their properties, `ManageGroupTypes`
    /// (Admin-only) / `ReadGroups`; seeds the three built-in types at startup.
    /// Added in Phase 41 Plan 07.
    pub group_types: Arc<GroupTypeService>,
    /// Group service — groups: reads and CRUD (Phase 41 Plan 08), `ReadGroups`/`MutateGroups`.
    pub groups: Arc<GroupService>,
    /// Place-movement timeline read service — HST-02, `ReadPlaces`-gated
    /// (Admin|Manager per D-12). Added in Phase 40 Plan 10.
    pub place_movements: Arc<PlaceMovementService>,
    /// Лента истории (склейка перемещений и событий) — фаза 41.10, `ReadPlaces`.
    pub history: Arc<HistoryService>,
    /// Numbering-template service — CRUD (`Action::ManageSettings`, Admin-only)
    /// and per-context usage (`Action::Mutate{Devices,Acts,Cartridges}`, gated
    /// by the popup that calls it — Plan 05's `action_for_context`). Added in
    /// Phase 40.2 Plan 05 (the service itself was built in Plan 04 but not
    /// yet wired into the composition root).
    pub number_templates: Arc<NumberTemplateService>,
    /// Attachment service - read side (list/open/authorize). Phase 41.3 Plan 05.
    pub attachments: Arc<AttachmentService>,
    /// Аватарки пользователей (Phase 55.3).
    pub avatars: Arc<AvatarService>,
    /// Request chat service (Phase 41.5): feed, read marks, unread summary.
    pub chat: Arc<ChatService>,
    /// Каналы сигналов мессенджера по пользователям (Phase 43, D-04).
    pub im_hub: Arc<crate::services::im_hub::ImHub>,
    /// Присутствие пользователей по живым WS-соединениям (Phase 55.2, D-01), в памяти.
    pub presence_hub: Arc<crate::services::presence_hub::PresenceHub>,
    /// Phase 44: разрыв WS Link по устройству/пользователю (D-14).
    pub link_hub: Arc<crate::server::link_hub::LinkHub>,
    /// Phase 44: коды-приглашения, устройства, входы, отзыв Link.
    pub link: Arc<crate::services::link_service::LinkService>,
    /// Сборки Link, каналы обновления и резолвер (Phase 45, UPD-02..UPD-06).
    pub link_builds: Arc<crate::services::link_build_service::LinkBuildService>,
    /// Ядро мессенджера: send/sync/состав беседы (Phase 43).
    pub im: Arc<crate::services::im_service::ImService>,
    /// Модерация чата: режим расследования и журнал (Phase 52, ADM-04).
    pub chatmod: Arc<crate::services::im_moderation_service::ImModerationService>,
    /// Чат заявки: открытие, события, непрочитанное, люди для «@» (Phase 56).
    pub request_chat: Arc<crate::services::RequestChatService>,
}

impl AppCtx {
    /// Подменяет сервис модерации после сборки (управляемые часы и срок в тестах и на стенде).
    #[doc(hidden)]
    pub fn with_chatmod(
        mut self,
        svc: Arc<crate::services::im_moderation_service::ImModerationService>,
    ) -> Self {
        self.chatmod = svc;
        self
    }

    /// TLS-сведения запущенного сервера (`None`, если сервер остановлен).
    ///
    /// Читатель для выпуска кода-приглашения Link: без повторного чтения TLS с диска.
    pub async fn server_tls_info(&self) -> Option<TlsInfo> {
        self.server_ctl.lock().await.as_ref().map(|h| h.tls.clone())
    }

    /// Полный lifecycle: probe-read downgrade check → writer open → migrations
    /// → writer worker spawn → reader pool → assemble.
    ///
    /// **Probe-read pattern (W4):** перед открытием writer-connection (которая
    /// может легитимно мутировать файл через WAL-init) открываем
    /// `SQLITE_OPEN_READ_ONLY | SQLITE_OPEN_URI` connection и читаем
    /// `PRAGMA user_version`. Read-only open НЕ касается WAL и не мутирует
    /// main file — поэтому отказ из-за downgrade оставляет файл побайтово
    /// идентичным. Это и есть ROADMAP success criterion #4.
    ///
    /// **First-run case:** если DB файл ещё не существует, probe пропускаем
    /// (file-not-found ≠ downgrade), сразу идём в writer-open который
    /// создаст файл.
    pub async fn build(
        paths: Paths,
        config: AppConfig,
        log_guard: WorkerGuard,
    ) -> anyhow::Result<Self> {
        // Step 6a: resolve db_path (config override или paths default).
        let db_path: PathBuf = if !config.paths.db_path.is_empty() {
            PathBuf::from(&config.paths.db_path)
        } else {
            paths.db_path().to_path_buf()
        };

        // Step 6b: PROBE-READ user_version (read-only — НЕ мутирует файл).
        if db_path.exists() {
            let known = migrations::max_known_version();
            let probe = Connection::open_with_flags(
                &db_path,
                OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
            )
            .map_err(|e| AppError::Internal {
                source_chain: format!("probe-read open: {e}"),
            })?;
            let on_disk_i64: i64 = probe
                .pragma_query_value(None, "user_version", |row| row.get(0))
                .map_err(|e| AppError::Internal {
                    source_chain: format!("probe-read user_version: {e}"),
                })?;
            // Explicit drop — релизим read-only handle ДО открытия writer.
            drop(probe);
            let on_disk: u32 = u32::try_from(on_disk_i64).map_err(|_| AppError::Internal {
                source_chain: format!("user_version negative or too large: {on_disk_i64}"),
            })?;
            if on_disk > known {
                return Err(AppError::DatabaseFromNewerVersion {
                    binary: known,
                    file: on_disk,
                }
                .into());
            }
        }

        // Step 7: open WRITER conn (создаст файл если нужно; WAL-init легитимно
        // мутирует файл — приемлемо после прохождения downgrade-check выше).
        let mut writer_conn = Connection::open(&db_path).map_err(|e| AppError::Internal {
            source_chain: format!("writer open {}: {e}", db_path.display()),
        })?;
        pragmas::apply_writer_pragmas(&writer_conn)?;

        // Step 8: run migrations.
        let report = migrations::run(&mut writer_conn)?;
        let schema_version = report.schema_version;

        // Step 9: hand writer conn в spawn_blocking worker.
        let writer = Arc::new(WriterHandle::spawn(writer_conn));

        // Step 10: open reader pool. Size 8 (bumped from 4): a single page load
        // can fire several concurrent reads (e.g. CartridgesPage loadAll →
        // Promise.all([list, counts, lowStock]) + model_list); 4 was too tight.
        // acquire() now also queues-on-exhaust instead of panicking, so 8 is
        // headroom, not a hard ceiling.
        let readers = Arc::new(ReaderPool::new(&db_path, 8)?);

        // Step 11: build clock and Phase 2 services (D-AppCtx-Extension-01).
        let clock: Arc<dyn Clock + Send + Sync> = Arc::new(SystemClock);

        // Phase 6 Plan 03: WS broadcast channel (`WS_BROADCAST_CAPACITY` — D-Notify-01).
        // Hoisted here (was originally created right before AuthService,
        // then further hoisted by Phase 40.2 Plan 06 for ActService) so
        // `DeviceService` (Phase 40.2 Plan 08, D-14) can ALSO be wired with
        // it via `.with_ws_tx(...)` — nothing between here and its original
        // spot depends on it, this is purely a hoist.
        let (ws_tx, _) = tokio::sync::broadcast::channel::<WsEvent>(WS_BROADCAST_CAPACITY);
        let ws_broadcast = Arc::new(ws_tx);
        let im_hub = Arc::new(crate::services::im_hub::ImHub::new());
        // Phase 56: канал сигналов чата (`ImHub` или `WsEvent`) выбирает издатель.
        let im_publisher =
            crate::services::im_publish::ImPublisher::new(im_hub.clone(), ws_broadcast.clone());
        let link_hub = Arc::new(crate::server::link_hub::LinkHub::new());
        let link = Arc::new(
            crate::services::link_service::LinkService::new(
                writer.clone(),
                readers.clone(),
                clock.clone(),
                link_hub.clone(),
            )
            .with_ws_tx(ws_broadcast.clone()),
        );
        // Phase 45 (D-11): сборки Link лежат в `<каталог БД>/link-builds`, отдельно
        // от каталога вложений (attachments_path на них не влияет).
        let link_builds_dir = db_path
            .parent()
            .map(|p| p.join("link-builds"))
            .unwrap_or_else(|| PathBuf::from("link-builds"));
        let link_builds = Arc::new(
            crate::services::link_build_service::LinkBuildService::for_dir(
                writer.clone(),
                readers.clone(),
                clock.clone(),
                link_builds_dir,
            )
            .with_ws_tx(ws_broadcast.clone()),
        );

        // Phase 40.2 Plan 08 (D-14): `with_ws_tx` wires the SAME shared
        // broadcast sender every other service below uses, so
        // `WsEvent::NumberSpaceChanged` (device_create/printer_create
        // contexts) reaches subscribed clients.
        let devices = Arc::new(
            DeviceService::new(writer.clone(), readers.clone(), clock.clone())
                .with_ws_tx(ws_broadcast.clone()),
        );

        // Step 12: Phase 3 Plan 04 PDF pipeline services.
        let paths_arc = Arc::new(paths);
        let organization = Arc::new(OrganizationService::new(paths_arc.clone()));
        // Phase 17: with_organization wires Paths for templates/*.html
        // file-first resolution (mirrors ActService::with_pdf_pipeline /
        // ReportService::with_organization).
        let templates = Arc::new(
            TemplateService::new(writer.clone(), readers.clone(), clock.clone())
                .with_organization(organization.clone()),
        );
        let pdf = Arc::new(PdfRenderer::new());

        // Seed default templates on first run (idempotent).
        templates.seed_defaults_on_startup().await?;

        // Phase 16: materialize embedded HTML defaults into templates/ (D-05),
        // idempotent — separate from the frozen DB-template seed above.
        let html_templates_dir = crate::pdf::html_templates::resolve_templates_dir(&paths_arc);
        crate::pdf::html_templates::materialize_defaults_on_startup(&html_templates_dir)?;
        // Phase 20 (D-12): auto-upgrade on-disk templates that are still byte-
        // identical to a known prior bundled default. materialize handles
        // MISSING files (insert-only); this handles EXISTING-but-untouched files
        // so bundle changes (header parity, address_line2) reach existing
        // installs — never overwriting user-customized templates.
        crate::pdf::html_templates::upgrade_untouched_defaults_on_startup(&html_templates_dir)?;

        // Phase 7 Plan 02: OrgDbService (replaces OrganizationService for settings write layer).
        let org_db = Arc::new(OrgDbService::new(
            writer.clone(),
            readers.clone(),
            clock.clone(),
            paths_arc.clone(),
        ));

        // Phase 7 Plan 03: ReportService + DashboardService.
        // Phase 17: with_organization wires Paths for templates/report.html
        // file-first resolution (mirrors ActService::with_pdf_pipeline).
        let reports = Arc::new(
            ReportService::new(
                writer.clone(),
                readers.clone(),
                clock.clone(),
                Arc::new(config.clone()),
                pdf.clone(),
            )
            .with_organization(organization.clone()),
        );
        let dashboard = Arc::new(DashboardService::new(
            writer.clone(),
            readers.clone(),
            clock.clone(),
            Arc::new(config.clone()),
        ));

        // Phase 7 Plan 02: BackupService.
        // Phase 41.3: attachments dir (config override or `<db dir>/attachments`).
        let attachments_dir =
            trackly_infra::paths::resolve_attachments_dir(&db_path, &config.paths.attachments_path);
        let attachment_store = Arc::new(AttachmentStore::new(attachments_dir.clone()));
        // D-28 allows a UNC share / removable disk here. If it is unreachable at
        // startup the app still starts: only attachments degrade (the integrity
        // report says "unavailable", uploads fail with a message). Every write
        // path creates its directories on demand, so nothing else depends on
        // this call succeeding.
        if let Err(e) = attachment_store.ensure_dirs() {
            tracing::warn!(
                path = %attachments_dir.display(),
                "attachments directory unavailable at startup: {e}"
            );
        }
        let request_chat = Arc::new(
            crate::services::RequestChatService::new(writer.clone(), readers.clone())
                .with_publisher(im_publisher.clone()),
        );
        let chatmod = Arc::new(
            crate::services::im_moderation_service::ImModerationService::new(
                writer.clone(),
                readers.clone(),
                attachment_store.clone(),
                clock.clone(),
            )
            .with_publisher(im_publisher.clone()),
        );
        let attachments = Arc::new(
            AttachmentService::new(
                writer.clone(),
                readers.clone(),
                clock.clone(),
                attachment_store,
            )
            .with_ws_tx(ws_broadcast.clone())
            .with_publisher(im_publisher.clone()),
        );
        // Phase 55.3: фото лежат в `<каталог БД>/avatars` и от attachments_path не
        // зависят. Недоступный каталог запуску не мешает: видны инициалы, а новая
        // запись попробует создать его сама.
        let avatars_dir = db_path
            .parent()
            .map(|p| p.join("avatars"))
            .unwrap_or_else(|| PathBuf::from("avatars"));
        let avatar_store = Arc::new(AvatarStore::new(avatars_dir));
        if let Err(e) = avatar_store.ensure_dirs() {
            tracing::warn!(
                path = %avatar_store.root().display(),
                "avatars directory unavailable at startup: {e}"
            );
        }
        let avatars = Arc::new(AvatarService::new(
            writer.clone(),
            readers.clone(),
            clock.clone(),
            avatar_store.clone(),
            ws_broadcast.clone(),
        ));
        // Phase 55.3: незавершённые загрузки и фото, которые не удалось стереть сразу.
        {
            let avatars = avatars.clone();
            tokio::spawn(async move {
                match avatars.sweep_orphans().await {
                    Ok(0) => {}
                    Ok(n) => tracing::info!(removed = n, "avatars: убраны лишние файлы"),
                    Err(e) => tracing::warn!("avatars sweep failed: {e}"),
                }
            });
        }
        let chat = Arc::new(
            ChatService::new(
                writer.clone(),
                readers.clone(),
                clock.clone(),
                attachments.clone(),
            )
            .with_ws_tx(ws_broadcast.clone()),
        );
        let presence_hub = Arc::new(crate::services::presence_hub::PresenceHub::new());
        let im = Arc::new(
            crate::services::im_service::ImService::new(
                writer.clone(),
                readers.clone(),
                clock.clone(),
            )
            .with_publisher(im_publisher.clone())
            .with_presence_hub(presence_hub.clone()),
        );
        // Phase 41.5 D-14: stale message drafts are cleaned in the background.
        {
            let chat_svc = chat.clone();
            tokio::spawn(async move {
                if let Err(e) = chat_svc.purge_stale_drafts(24 * 3600).await {
                    tracing::warn!("chat stale drafts purge failed: {e}");
                }
            });
        }
        let backup = Arc::new(
            BackupService::new(
                writer.clone(),
                readers.clone(),
                clock.clone(),
                db_path.clone(),
            )
            .with_attachments_dir(attachments_dir)
            .with_avatars_dir(avatar_store.root().to_path_buf()),
        );

        // Phase 7 Plan 02: migrate legacy org.json → org_settings table (one-time hook).
        org_db.migrate_from_org_json().await;

        // Seed supervisor tasks (INSERT OR IGNORE — idempotent).
        let now_ts = clock.unix_seconds();
        seed_supervisor_tasks(&writer, now_ts)
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))?;

        // ActService с подключённым PDF pipeline.
        // D-05 (Phase 14 plan 03): org_db прокинут отдельным builder-методом
        // (`with_org_db`) — источник org-реквизитов act-рендера (org_settings),
        // единый с тем, что пишет Settings UI. org_db уже создан выше (до acts).
        // Phase 40.2 Plan 06 (D-14): `with_ws_tx` wires the SAME shared
        // broadcast sender every other service below uses, so
        // `WsEvent::NumberSpaceChanged` actually reaches subscribed WS
        // clients (LAN browsers + the desktop bridge in `main.rs`).
        let acts = Arc::new(
            ActService::new(writer.clone(), readers.clone(), clock.clone())
                .with_pdf_pipeline(templates.clone(), organization.clone(), pdf.clone())
                .with_org_db(org_db.clone())
                .with_ws_tx(ws_broadcast.clone()),
        );

        // Phase 4 Plan 03: cartridge service.
        // Phase 40.2 Plan 07 (D-14): `with_ws_tx` wires the SAME shared
        // broadcast sender `acts` uses above, so `WsEvent::NumberSpaceChanged`
        // (cartridge_create/drum_create contexts) reaches subscribed clients.
        let cartridges = Arc::new(
            CartridgeService::new(writer.clone(), readers.clone(), clock.clone())
                .with_ws_tx(ws_broadcast.clone()),
        );

        // Phase 41.4: ремонтные заявки; тот же общий WS-отправитель.
        let repairs = Arc::new(
            RepairService::new(writer.clone(), readers.clone(), clock.clone())
                .with_ws_tx(ws_broadcast.clone())
                .with_publisher(im_publisher.clone()),
        );

        let employee_devices = Arc::new(crate::services::EmployeeDeviceService::new(
            readers.clone(),
            Arc::new(trackly_infra::repos::repairs_sqlite::SqliteRepairRepository),
        ));

        let repair_acts = Arc::new(RepairActRenderer::new(
            readers.clone(),
            organization.clone(),
            org_db.clone(),
        ));

        // Phase 39 Plan 05: place-tree service. No cross-entity dependencies
        // (unlike DeviceService's printer_repo), so no ordering constraint
        // beyond writer/readers/clock being available.
        // Phase 41.7 (D-04): `with_ws_tx` wires the shared broadcast sender so
        // `WsEvent::EntitiesChanged` can reach subscribed clients.
        let places = Arc::new(
            PlaceService::new(writer.clone(), readers.clone(), clock.clone())
                .with_ws_tx(ws_broadcast.clone()),
        );

        // Phase 41 Plan 07: group-type service. No cross-entity dependencies.
        let group_types = Arc::new(GroupTypeService::new(
            writer.clone(),
            readers.clone(),
            clock.clone(),
        ));
        group_types
            .seed_builtin_types_on_startup()
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))?;

        // Phase 41 Plan 08: group service (reads + CRUD). Needs only writer/readers/clock.
        // Phase 41.7 (D-04): shared broadcast sender for `EntitiesChanged`.
        let groups = Arc::new(
            GroupService::new(writer.clone(), readers.clone(), clock.clone())
                .with_ws_tx(ws_broadcast.clone()),
        );

        // Phase 40 Plan 10: place-movement timeline read service. Read-only, no
        // writer dependency — mirrors PlaceService's ordering-independence note.
        let place_movements = Arc::new(PlaceMovementService::new(readers.clone()));
        let history = Arc::new(HistoryService::new(readers.clone()));

        // Phase 40.2 Plan 05: numbering-template service (built in Plan 04,
        // wired into the composition root here). No cross-entity dependencies,
        // same ordering-independence as PlaceService/PlaceMovementService.
        // BE-CR-04: template CRUD / context memory broadcast D-14 too.
        let number_templates = Arc::new(
            NumberTemplateService::new(writer.clone(), readers.clone(), clock.clone())
                .with_ws_tx(ws_broadcast.clone()),
        );

        // Runtime AD mock switch (D-Mock-01, Phase 9 Plan 02):
        // config.ad.use_mock || TRACKLY_AD_MOCK env var → MockAdClient;
        // otherwise → RealAdClient (real LDAP bind, used on Windows/AD).
        let use_ad_mock = config.ad.use_mock || std::env::var("TRACKLY_AD_MOCK").is_ok();
        tracing::info!(
            ad_mode = if use_ad_mock { "mock" } else { "real" },
            "AD client selected"
        );
        let ad_client: Arc<dyn trackly_core::ports::ad::AdClient + Send + Sync> = if use_ad_mock {
            Arc::new(MockAdClient::default_fixtures())
        } else {
            Arc::new(RealAdClient::new(config.ad.clone()))
        };

        // Phase 31 Plan 03: AdDirectory selection mirrors the SAME use_ad_mock
        // switch above (no new env var) — service-account bind for
        // displayName/role SSO enrichment (SSO-01/SSO-03).
        tracing::info!(
            ad_directory_mode = if use_ad_mock { "mock" } else { "real" },
            "AD directory selected"
        );
        let directory: Arc<dyn trackly_core::ports::ad_directory::AdDirectory + Send + Sync> =
            if use_ad_mock {
                Arc::new(MockAdDirectory::default_fixtures())
            } else {
                Arc::new(RealAdDirectory::new(config.ad.clone()))
            };

        // Phase 6 Plan 03: WS broadcast channel — created earlier now (see
        // above, right before `acts`), still available here unchanged for
        // AuthService's ad_register NewRequest broadcast (REQ-04 reuse).
        // Phase 5 Plan 02: auth service + server_ctl.
        // Phase 9 Plan 02: + ad_client (local→AD login fallback, USR-08).
        // Phase 9 Plan 03: + ws_tx (ad_register NewRequest broadcast).
        // Phase 32 Plan 02: + with_admin_logins (SSO-02 forced-admin
        // provisioning, deployment-time TOML list, D-01).
        let auth = Arc::new(
            AuthService::new(
                writer.clone(),
                readers.clone(),
                clock.clone(),
                ad_client,
                ws_broadcast.clone(),
                directory,
            )
            .with_admin_logins(config.ad.admin_logins.clone())
            // Phase 44 D-12: блокировка/удаление пользователя отзывает его входы Link.
            .with_link(link.clone())
            .with_publisher(im_publisher.clone()),
        );
        // Системный пользователь «Администратор» (quick 261117-w2q): от его
        // имени действует десктоп без входа. Идемпотентно; ошибку не глотаем.
        auth.ensure_system_admin().await?;

        // Phase 56 (D-26): переписка заявок chat_* -> im_*, один раз. До приёма запросов и
        // до сервисов, читающих признак. Неудача не мешает запуску.
        migrate_request_chat(&writer, clock.unix_seconds()).await;

        // Phase 6 Plan 03: SNMP client + PrinterService + RequestService +
        // background poll task.

        // On-demand poll channel (capacity 64 — D-Poll-01).
        let (poll_tx, poll_rx) = tokio::sync::mpsc::channel::<i64>(64);

        // Runtime SNMP mock switch (D-Mock-01):
        // TRACKLY_SNMP_MOCK env var → MockSnmpClient; otherwise → RealSnmpClient.
        let use_mock = std::env::var("TRACKLY_SNMP_MOCK").is_ok();
        tracing::info!(
            snmp_mode = if use_mock { "mock" } else { "real" },
            "SNMP client selected"
        );
        let snmp_client: Arc<dyn trackly_core::ports::snmp::SnmpClient + Send + Sync> = if use_mock
        {
            Arc::new(MockSnmpClient::default_fixtures())
        } else {
            Arc::new(RealSnmpClient)
        };

        let printers = Arc::new(PrinterService::new(
            writer.clone(),
            readers.clone(),
            clock.clone(),
            snmp_client,
            poll_tx,
            ws_broadcast.clone(),
        ));

        let requests = Arc::new(
            RequestService::new(
                writer.clone(),
                readers.clone(),
                clock.clone(),
                ws_broadcast.clone(),
            )
            // Phase 44 D-12: отклонение принятой регистрации отзывает входы Link.
            .with_link(link.clone())
            .with_publisher(im_publisher.clone()),
        );

        // Spawn poll task with child CancellationToken (D-Arch-01, D-Poll-01).
        let poll_token = CancellationToken::new();
        let printers_for_poll = printers.clone();
        tokio::spawn(run_poll_task(printers_for_poll, poll_rx, poll_token));

        let shutdown = CancellationToken::new();

        // Phase 41.3 D-20: integrity scan in the background, never blocks startup.
        {
            // Раз в сутки (55.4): сервер работает месяцами, а файлы брошенных черновиков
            // чата снимает именно эта проверка. `Weak` не держит сервис при остановке.
            let scan_svc = Arc::downgrade(&attachments);
            tokio::spawn(async move {
                while let Some(svc) = scan_svc.upgrade() {
                    if let Err(e) = svc.run_integrity_scan().await {
                        tracing::warn!("attachments integrity scan failed: {e}");
                    }
                    drop(svc);
                    tokio::time::sleep(std::time::Duration::from_secs(24 * 60 * 60)).await;
                }
            });
        }

        // D-06: режимы, оставшиеся от прежнего процесса, получают mode_off(restart) ДО приёма
        // запросов; сбой журнала не валит запуск.
        match chatmod.restore_unpaired().await {
            Ok(0) => {}
            Ok(n) => tracing::info!(
                count = n,
                "chatmod: закрыто непарных режимов после перезапуска"
            ),
            Err(e) => tracing::warn!("chatmod: restore_unpaired не выполнен: {e}"),
        }

        Ok(Self {
            writer,
            readers,
            paths: paths_arc,
            config: Arc::new(config),
            clock,
            shutdown,
            request_tracker: TaskTracker::new(),
            log_guard: Arc::new(log_guard),
            schema_version,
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
            org_db,
            reports,
            dashboard,
            backup,
            places,
            group_types,
            groups,
            place_movements,
            history,
            number_templates,
            attachments,
            avatars,
            chat,
            im_hub,
            presence_hub,
            link_hub,
            link,
            link_builds,
            im,
            chatmod,
            request_chat,
        })
    }
}
