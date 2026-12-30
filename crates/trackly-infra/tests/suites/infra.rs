//! Suite `infra_tests`: все интеграционные тесты trackly-infra.
//!
//! Корень бинарника; сами тесты лежат в `tests/*.rs` и подключены через `#[path]`.
//! Порядок строк — алфавитный; новый файл добавлять сюда же.

// Файлы тестов исторически сами объявляют `mod entities_support;` /
// `mod repair_support;` и т.п. — внутри одного бинарника такой модуль-помощник
// компилируется копией на каждый подключивший его файл. Это намеренно: файлы
// тестов остаются самодостаточными и не правились при сборке в suite.
#![allow(clippy::duplicate_mod)]

#[path = "../act_group_effects_migration.rs"]
mod act_group_effects_migration;
#[path = "../act_group_effects_repo.rs"]
mod act_group_effects_repo;
#[path = "../acts_number_text_migration.rs"]
mod acts_number_text_migration;
#[path = "../attachments_migration.rs"]
mod attachments_migration;
#[path = "../attachments_paths.rs"]
mod attachments_paths;
#[path = "../attachments_repo.rs"]
mod attachments_repo;
#[path = "../audit_log_schema.rs"]
mod audit_log_schema;
#[path = "../cartridges_code_unique_migration.rs"]
mod cartridges_code_unique_migration;
#[path = "../cartridges_place_path_short.rs"]
mod cartridges_place_path_short;
#[path = "../cartridges_place_search.rs"]
mod cartridges_place_search;
#[path = "../chat_migration.rs"]
mod chat_migration;
#[path = "../config_example_test.rs"]
mod config_example_test;
#[path = "../config_test.rs"]
mod config_test;
#[path = "../device_statuses_migration.rs"]
mod device_statuses_migration;
#[path = "../devices_anchor_flags.rs"]
mod devices_anchor_flags;
#[path = "../devices_container_entries.rs"]
mod devices_container_entries;
#[path = "../devices_inventory_dedup_migration.rs"]
mod devices_inventory_dedup_migration;
#[path = "../devices_list_all.rs"]
mod devices_list_all;
#[path = "../devices_list_filters.rs"]
mod devices_list_filters;
#[path = "../devices_place_path_short.rs"]
mod devices_place_path_short;
#[path = "../devices_place_search.rs"]
mod devices_place_search;
#[path = "../devices_restore_snapshot.rs"]
mod devices_restore_snapshot;
#[path = "../devices_status_origin.rs"]
mod devices_status_origin;
#[path = "../group_types_repo.rs"]
mod group_types_repo;
#[path = "../groups_anchor_migration.rs"]
mod groups_anchor_migration;
#[path = "../groups_anchor_repo.rs"]
mod groups_anchor_repo;
#[path = "../groups_migration.rs"]
mod groups_migration;
#[path = "../groups_repo.rs"]
mod groups_repo;
#[path = "../history_events_repo.rs"]
mod history_events_repo;
#[path = "../im_access.rs"]
mod im_access;
#[path = "../im_client_state.rs"]
mod im_client_state;
#[path = "../im_deleted.rs"]
mod im_deleted;
#[path = "../im_everyone_migration.rs"]
mod im_everyone_migration;
#[path = "../im_foreign.rs"]
mod im_foreign;
#[path = "../im_history.rs"]
mod im_history;
#[path = "../im_kinds_migration.rs"]
mod im_kinds_migration;
#[path = "../im_mention_absent_migration.rs"]
mod im_mention_absent_migration;
#[path = "../im_mention_unread_migration.rs"]
mod im_mention_unread_migration;
#[path = "../im_message_ops.rs"]
mod im_message_ops;
#[path = "../im_migration.rs"]
mod im_migration;
#[path = "../im_moderation_migration.rs"]
mod im_moderation_migration;
#[path = "../im_moderation_repo.rs"]
mod im_moderation_repo;
#[path = "../im_moderation_via_link_migration.rs"]
mod im_moderation_via_link_migration;
#[path = "../im_notify_migration.rs"]
mod im_notify_migration;
#[path = "../im_ops.rs"]
mod im_ops;
#[path = "../im_purge.rs"]
mod im_purge;
#[path = "../im_repo.rs"]
mod im_repo;
#[path = "../im_revisions.rs"]
mod im_revisions;
#[path = "../im_rooms_admin.rs"]
mod im_rooms_admin;
#[path = "../im_search.rs"]
mod im_search;
#[path = "../link_migration.rs"]
mod link_migration;
#[path = "../link_updates_migration.rs"]
mod link_updates_migration;
#[path = "../migration_idempotency.rs"]
mod migration_idempotency;
#[path = "../number_templates_migration.rs"]
mod number_templates_migration;
#[path = "../number_templates_repo.rs"]
mod number_templates_repo;
#[path = "../paths_test.rs"]
mod paths_test;
#[path = "../per_record_invariants.rs"]
mod per_record_invariants;
#[path = "../phase06_stubs.rs"]
mod phase06_stubs;
#[path = "../place_effective_variant.rs"]
mod place_effective_variant;
#[path = "../place_movements_batch_repo.rs"]
mod place_movements_batch_repo;
#[path = "../place_movements_migration.rs"]
mod place_movements_migration;
#[path = "../place_movements_repo.rs"]
mod place_movements_repo;
#[path = "../place_path_settings.rs"]
mod place_path_settings;
#[path = "../places_crud.rs"]
mod places_crud;
#[path = "../places_group_members.rs"]
mod places_group_members;
#[path = "../repair_act_number_unique_migration.rs"]
mod repair_act_number_unique_migration;
#[path = "../repairs_migration.rs"]
mod repairs_migration;
#[path = "../repairs_repo.rs"]
mod repairs_repo;
#[path = "../request_chat_backfill.rs"]
mod request_chat_backfill;
#[path = "../request_chat_backfill_verify.rs"]
mod request_chat_backfill_verify;
#[path = "../request_chat_merge.rs"]
mod request_chat_merge;
#[path = "../request_chat_migration.rs"]
mod request_chat_migration;
#[path = "../request_chat_repo.rs"]
mod request_chat_repo;
#[path = "../request_feed_sql.rs"]
mod request_feed_sql;
#[path = "../request_notify_prefs_migration.rs"]
mod request_notify_prefs_migration;
#[path = "../seed_data.rs"]
mod seed_data;
#[path = "../user_avatars_migration.rs"]
mod user_avatars_migration;
