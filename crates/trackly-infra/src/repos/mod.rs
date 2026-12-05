//! Repository adapters — concrete implementations of port traits from trackly-core.

pub mod acts_sqlite;
pub mod attachments_sqlite;
pub mod audit_log_sqlite;
pub mod cartridges_sqlite;
pub mod chat_sqlite;
pub mod devices_sqlite;
pub mod group_types_sqlite;
pub mod groups_sqlite;
pub mod history_events_sqlite;
pub mod im_ops;
pub mod im_sqlite;
pub mod number_templates_sqlite;
pub mod place_movements_sqlite;
pub mod place_path_settings;
pub mod places_sqlite;
pub mod printers_sqlite;
pub mod repairs_sqlite;
pub mod requests_sqlite;

pub use acts_sqlite::SqliteActRepository;
pub use attachments_sqlite::SqliteAttachmentRepository;
pub use audit_log_sqlite::SqliteAuditLogRepository;
pub use cartridges_sqlite::SqliteCartridgeRepository;
pub use chat_sqlite::SqliteChatRepository;
pub use devices_sqlite::SqliteDeviceRepository;
pub use group_types_sqlite::SqliteGroupTypeRepository;
pub use groups_sqlite::SqliteGroupRepository;
pub use history_events_sqlite::SqliteHistoryEventsRepository;
pub use im_sqlite::SqliteImRepository;
pub use number_templates_sqlite::SqliteNumberTemplateRepository;
pub use place_movements_sqlite::SqlitePlaceMovementsRepository;
pub use places_sqlite::SqlitePlaceRepository;
pub use printers_sqlite::SqlitePrinterRepository;
pub use repairs_sqlite::SqliteRepairRepository;
pub use requests_sqlite::SqliteRequestRepository;
