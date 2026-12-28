//! Suite `app_attachments`: вложения, резервные копии, реквизиты организации.
//!
//! Корень бинарника; сами тесты лежат в `tests/*.rs` и подключены через `#[path]`.
//! Порядок строк — алфавитный; новый файл добавлять сюда же.

// Файлы тестов исторически сами объявляют `mod entities_support;` /
// `mod repair_support;` и т.п. — внутри одного бинарника такой модуль-помощник
// компилируется копией на каждый подключивший его файл. Это намеренно: файлы
// тестов остаются самодостаточными и не правились при сборке в suite.
#![allow(clippy::duplicate_mod)]

#[path = "../attachments_access.rs"]
mod attachments_access;
#[path = "../attachments_draft.rs"]
mod attachments_draft;
#[path = "../attachments_http.rs"]
mod attachments_http;
#[path = "../attachments_integrity.rs"]
mod attachments_integrity;
#[path = "../attachments_lifecycle.rs"]
mod attachments_lifecycle;
#[path = "../attachments_move_db.rs"]
mod attachments_move_db;
#[path = "../attachments_service.rs"]
mod attachments_service;
#[path = "../attachments_unavailable_root.rs"]
mod attachments_unavailable_root;
#[path = "../avatar_http.rs"]
mod avatar_http;
#[path = "../avatar_media.rs"]
mod avatar_media;
#[path = "../avatar_notice.rs"]
mod avatar_notice;
#[path = "../avatar_policy.rs"]
mod avatar_policy;
#[path = "../avatar_service.rs"]
mod avatar_service;
#[path = "../avatar_store.rs"]
mod avatar_store;
#[path = "../backup_service.rs"]
mod backup_service;
#[path = "../chat_media_range.rs"]
mod chat_media_range;
#[path = "../chatmod_attachments.rs"]
mod chatmod_attachments;
#[path = "../im_attachments.rs"]
mod im_attachments;
#[path = "../im_draft_attachments.rs"]
mod im_draft_attachments;
#[path = "../org_settings.rs"]
mod org_settings;
#[path = "../organization_io.rs"]
mod organization_io;
