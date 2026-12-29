//! Application services — composition layer between Tauri commands / axum handlers
//! and the repository adapters in trackly-infra.
//!
//! Services own the single-writer discipline: all writes go through
//! `WriterHandle::execute(closure)`, all reads through `ReaderPool::acquire()`.
//! Business validation (required fields, optimistic-lock checks) also lives here.

pub(crate) mod access_broadcast;
pub(crate) mod act_kit;
pub mod act_number_display;
pub mod act_service;
// pub only so the integration test attachments_heic can reach it.
#[doc(hidden)]
pub(crate) mod attachment_admin;
pub mod attachment_media;
pub mod attachment_service;
pub mod attachment_store;
pub mod auth;
pub mod avatar_media;
pub mod avatar_service;
pub mod avatar_store;
pub mod backup_service;
pub mod cartridge_service;
pub mod chat_service;
pub mod dashboard_service;
pub mod device_service;
pub(crate) mod disk_space;
pub mod employee_device_service;
pub(crate) mod entities_broadcast;
pub(crate) mod group_act_plan;
pub(crate) mod group_membership;
pub(crate) mod group_place;
pub mod group_service;
pub mod group_type_service;
pub(crate) mod history_events;
pub mod history_service;
pub mod im_hub;
pub mod im_moderation_service;
pub mod im_publish;
pub mod im_service;
pub mod link_build_frame;
pub mod link_build_service;
pub mod link_service;
pub mod number_template_service;
pub mod org_db_service;
pub mod organization_service;
pub mod place_movement_service;
pub mod place_path_display;
pub mod place_service;
pub mod plural;
pub mod presence_hub;
pub mod printer_service;
pub mod repair_act;
pub mod repair_service;
pub mod report_service;
pub mod request_chat_service;
pub mod request_service;
pub mod supervisor;
pub mod template_service;
pub(crate) mod typing_limiter;

pub use act_service::ActService;
pub use attachment_service::AttachmentService;
pub use auth::AuthService;
pub use backup_service::{BackupConfigDto, BackupResult, BackupService};
pub use cartridge_service::CartridgeService;
pub use chat_service::ChatService;
pub use dashboard_service::DashboardService;
pub use device_service::DeviceService;
pub use employee_device_service::EmployeeDeviceService;
pub use group_service::GroupService;
pub use group_type_service::GroupTypeService;
pub use history_service::HistoryService;
pub use number_template_service::{issue_repair_act_number_in_tx, NumberTemplateService};
pub use org_db_service::OrgDbService;
pub use organization_service::{OrgData, OrganizationService};
pub use place_movement_service::PlaceMovementService;
pub use place_service::PlaceService;
pub use printer_service::{run_poll_task, PrinterService};
pub use repair_act::RepairActRenderer;
pub use repair_service::RepairService;
pub use report_service::ReportService;
pub use request_chat_service::RequestChatService;
pub use request_service::RequestService;
pub use supervisor::{run_supervisor, seed_supervisor_tasks};
pub use template_service::{TemplateService, DEFAULT_TEMPLATES};
