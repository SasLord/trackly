//! Suite `app_server`: сервер, WebSocket, TLS, заявки.
//!
//! Корень бинарника; сами тесты лежат в `tests/*.rs` и подключены через `#[path]`.
//! Порядок строк — алфавитный; новый файл добавлять сюда же.

// Файлы тестов исторически сами объявляют `mod entities_support;` /
// `mod repair_support;` и т.п. — внутри одного бинарника такой модуль-помощник
// компилируется копией на каждый подключивший его файл. Это намеренно: файлы
// тестов остаются самодостаточными и не правились при сборке в suite.
#![allow(clippy::duplicate_mod)]

#[path = "../chatmod_admin_delete.rs"]
mod chatmod_admin_delete;
#[path = "../chatmod_author_assign.rs"]
mod chatmod_author_assign;
#[path = "../chatmod_deleted_show.rs"]
mod chatmod_deleted_show;
#[path = "../chatmod_desktop.rs"]
mod chatmod_desktop;
#[path = "../chatmod_link.rs"]
mod chatmod_link;
#[path = "../chatmod_log_counts.rs"]
mod chatmod_log_counts;
#[path = "../chatmod_mode.rs"]
mod chatmod_mode;
#[path = "../chatmod_mode_pairing.rs"]
mod chatmod_mode_pairing;
#[path = "../chatmod_no_read_effect.rs"]
mod chatmod_no_read_effect;
#[path = "../chatmod_purge.rs"]
mod chatmod_purge;
#[path = "../chatmod_purge_delivery.rs"]
mod chatmod_purge_delivery;
#[path = "../chatmod_requests.rs"]
mod chatmod_requests;
#[path = "../chatmod_requests_purge.rs"]
mod chatmod_requests_purge;
#[path = "../chatmod_revisions.rs"]
mod chatmod_revisions;
#[path = "../chatmod_room_archive.rs"]
mod chatmod_room_archive;
#[path = "../graceful_shutdown_drain.rs"]
mod graceful_shutdown_drain;
#[path = "../im_author_role.rs"]
mod im_author_role;
#[path = "../im_caller_active.rs"]
mod im_caller_active;
#[path = "../im_conv_access.rs"]
mod im_conv_access;
#[path = "../im_delete.rs"]
mod im_delete;
#[path = "../im_doc_xss.rs"]
mod im_doc_xss;
#[path = "../im_drafts.rs"]
mod im_drafts;
#[path = "../im_dto_golden.rs"]
mod im_dto_golden;
#[path = "../im_edit.rs"]
mod im_edit;
#[path = "../im_emoji_recent.rs"]
mod im_emoji_recent;
#[path = "../im_everyone.rs"]
mod im_everyone;
#[path = "../im_forward.rs"]
mod im_forward;
#[path = "../im_hide.rs"]
mod im_hide;
#[path = "../im_history.rs"]
mod im_history;
#[path = "../im_http.rs"]
mod im_http;
#[path = "../im_idempotent_send.rs"]
mod im_idempotent_send;
#[path = "../im_info_frozen.rs"]
mod im_info_frozen;
#[path = "../im_kind_matrix.rs"]
mod im_kind_matrix;
#[path = "../im_membership.rs"]
mod im_membership;
#[path = "../im_mentions.rs"]
mod im_mentions;
#[path = "../im_mentions_edit.rs"]
mod im_mentions_edit;
#[path = "../im_message_info.rs"]
mod im_message_info;
#[path = "../im_message_pin.rs"]
mod im_message_pin;
#[path = "../im_mute.rs"]
mod im_mute;
#[path = "../im_people.rs"]
mod im_people;
#[path = "../im_pins.rs"]
mod im_pins;
#[path = "../im_presence.rs"]
mod im_presence;
#[path = "../im_react.rs"]
mod im_react;
#[path = "../im_reaction_unread.rs"]
mod im_reaction_unread;
#[path = "../im_read.rs"]
mod im_read;
#[path = "../im_read_only.rs"]
mod im_read_only;
#[path = "../im_reply.rs"]
mod im_reply;
#[path = "../im_rooms.rs"]
mod im_rooms;
#[path = "../im_search.rs"]
mod im_search;
#[path = "../im_search_has_more.rs"]
mod im_search_has_more;
#[path = "../im_session_revocation.rs"]
mod im_session_revocation;
#[path = "../im_sync.rs"]
mod im_sync;
#[path = "../im_system_admin_dialog.rs"]
mod im_system_admin_dialog;
#[path = "../im_system_messages.rs"]
mod im_system_messages;
#[path = "../im_text_hygiene.rs"]
mod im_text_hygiene;
#[path = "../im_typing.rs"]
mod im_typing;
#[path = "../im_unread.rs"]
mod im_unread;
#[path = "../im_user_disable.rs"]
mod im_user_disable;
#[path = "../im_visibility.rs"]
mod im_visibility;
#[path = "../im_ws_fanout.rs"]
mod im_ws_fanout;
#[path = "../link_admin.rs"]
mod link_admin;
#[path = "../link_auth.rs"]
mod link_auth;
#[path = "../link_build_service.rs"]
mod link_build_service;
#[path = "../link_builds_admin.rs"]
mod link_builds_admin;
#[path = "../link_contract_paths.rs"]
mod link_contract_paths;
#[path = "../link_device_state.rs"]
mod link_device_state;
#[path = "../link_device_status.rs"]
mod link_device_status;
#[path = "../link_device_status_owner.rs"]
mod link_device_status_owner;
#[path = "../link_device_ws.rs"]
mod link_device_ws;
#[path = "../link_devices_channel.rs"]
mod link_devices_channel;
#[path = "../link_devices_manage.rs"]
mod link_devices_manage;
#[path = "../link_enroll.rs"]
mod link_enroll;
#[path = "../link_prefs.rs"]
mod link_prefs;
#[path = "../link_revoke.rs"]
mod link_revoke;
#[path = "../link_revoked_device.rs"]
mod link_revoked_device;
#[path = "../link_service.rs"]
mod link_service;
#[path = "../link_update_isolation.rs"]
mod link_update_isolation;
#[path = "../request_accept_assignee.rs"]
mod request_accept_assignee;
#[path = "../request_access_ws.rs"]
mod request_access_ws;
#[path = "../request_chat_search.rs"]
mod request_chat_search;
#[path = "../request_idempotent_create.rs"]
mod request_idempotent_create;
#[path = "../request_lifecycle.rs"]
mod request_lifecycle;
#[path = "../request_printer_options.rs"]
mod request_printer_options;
#[path = "../request_printer_scope.rs"]
mod request_printer_scope;
#[path = "../requests_feed.rs"]
mod requests_feed;
#[path = "../requests_search.rs"]
mod requests_search;
#[path = "../restore_request_visibility_http.rs"]
mod restore_request_visibility_http;
#[path = "../server_bind_effective_host.rs"]
mod server_bind_effective_host;
#[path = "../server_drain_on_stop.rs"]
mod server_drain_on_stop;
#[path = "../server_hot_toggle.rs"]
mod server_hot_toggle;
#[path = "../server_start_resilience.rs"]
mod server_start_resilience;
#[path = "../session_flush_sites.rs"]
mod session_flush_sites;
#[path = "../supervisor.rs"]
mod supervisor;
#[path = "../tls_server_smoke.rs"]
mod tls_server_smoke;
#[path = "../tx_rollback_requests.rs"]
mod tx_rollback_requests;
#[path = "../tx_rollback_settings.rs"]
mod tx_rollback_settings;
#[path = "../ws_broadcast_fanout.rs"]
mod ws_broadcast_fanout;
#[path = "../ws_close_on_server_stop.rs"]
mod ws_close_on_server_stop;
#[path = "../ws_heartbeat.rs"]
mod ws_heartbeat;
#[path = "../ws_http_single_broadcast.rs"]
mod ws_http_single_broadcast;
#[path = "../ws_resync_required.rs"]
mod ws_resync_required;
#[path = "../ws_upgrade_serve_connection.rs"]
mod ws_upgrade_serve_connection;
