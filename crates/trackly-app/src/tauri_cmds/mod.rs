//! `#[tauri::command]`-функции, регистрируемые в `tauri_specta::Builder`
//! через `collect_commands![...]` (см. `specta_export.rs`).
//!
//! Plan 05: только `health`. Каждая команда — тонкий адаптер над
//! `build_*` хелпером, который не зависит от `tauri::State<'_, _>` (lifetime
//! gymnastics ломает unit-тесты). axum-handler из `http/*` вызывает тот же
//! хелпер — это и есть «один DTO, два транспорта».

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
pub mod fs_helpers;
pub mod group_types;
pub mod groups;
pub mod health;
pub mod history;
pub mod im;
pub mod link;
pub mod number_templates;
pub mod organization;
pub mod places;
pub mod printers;
pub mod repairs;
pub mod reports;
pub mod request_chat;
pub mod requests;
pub mod reveal_path;
pub mod settings_org;
pub mod system_notify;
pub mod templates;
pub mod users;
