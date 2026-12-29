//! Suite `app_chat`: чат заявок на модели `im_*` и миниатюры сообщений.
//!
//! Корень бинарника; сами тесты лежат в `tests/*.rs` и подключены через `#[path]`.
//! Порядок строк — алфавитный; новый файл добавлять сюда же.

#![allow(clippy::duplicate_mod)]

#[path = "../chat_thumbs.rs"]
mod chat_thumbs;
#[path = "../desktop_resync_bridge.rs"]
mod desktop_resync_bridge;
#[path = "../request_chat_desktop.rs"]
mod request_chat_desktop;
#[path = "../request_chat_drafts.rs"]
mod request_chat_drafts;
#[path = "../request_chat_files.rs"]
mod request_chat_files;
#[path = "../request_chat_lifecycle.rs"]
mod request_chat_lifecycle;
#[path = "../request_chat_media.rs"]
mod request_chat_media;
#[path = "../request_chat_migration_state.rs"]
mod request_chat_migration_state;
#[path = "../request_chat_open.rs"]
mod request_chat_open;
#[path = "../request_chat_ops.rs"]
mod request_chat_ops;
#[path = "../request_chat_reads.rs"]
mod request_chat_reads;
#[path = "../request_chat_ws.rs"]
mod request_chat_ws;
