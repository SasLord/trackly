//! Suite `app_chat`: чат заявок (доступ, лента, непрочитанное, отправка, черновики, HTTP).
//!
//! Корень бинарника; сами тесты лежат в `tests/*.rs` и подключены через `#[path]`.
//! Порядок строк — алфавитный; новый файл добавлять сюда же.

#![allow(clippy::duplicate_mod)]

#[path = "../chat_access.rs"]
mod chat_access;
#[path = "../chat_desktop_bridge.rs"]
mod chat_desktop_bridge;
#[path = "../chat_drafts.rs"]
mod chat_drafts;
#[path = "../chat_feed.rs"]
mod chat_feed;
#[path = "../chat_http.rs"]
mod chat_http;
#[path = "../chat_idempotent_send.rs"]
mod chat_idempotent_send;
#[path = "../chat_mute.rs"]
mod chat_mute;
#[path = "../chat_send.rs"]
mod chat_send;
#[path = "../chat_thumbs.rs"]
mod chat_thumbs;
#[path = "../chat_unread.rs"]
mod chat_unread;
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
#[path = "../request_chat_open.rs"]
mod request_chat_open;
#[path = "../request_chat_ops.rs"]
mod request_chat_ops;
#[path = "../request_chat_reads.rs"]
mod request_chat_reads;
#[path = "../request_chat_ws.rs"]
mod request_chat_ws;
