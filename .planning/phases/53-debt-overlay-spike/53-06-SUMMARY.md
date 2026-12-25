---
phase: 53-debt-overlay-spike
plan: 06
subsystem: testing
tags: [sqlite, transactions, gates, places]

requires:
  - phase: 53-debt-overlay-spike
    provides: "Транзакции настроек, учётных записей и Link (53-02, 53-04), частичный результат приёма принтеров (53-05)"
provides:
  - "tx_atomicity_gate в suite app_gates: R1-R4, реестр освобождений, мутации на реальном исходнике"
  - "Атомарные create, rename, set_path_variant, move_node, set_archived, delete_hard мест вместе с аудитом"
  - "SqlitePlaceRepository::*_in_tx для мутаций на чужой транзакции"
affects: [53-07, 53-11, 53-12]

tech-stack:
  added: []
  patterns:
    - "Изменение сущности и строка audit_log - одна Transaction; репозиторий даёт вариант *_in_tx(&Connection)"
    - "Освобождение в гейте закрепляет число точек записи, а не только имя функции"

key-files:
  created:
    - crates/trackly-app/tests/tx_atomicity_gate.rs
    - crates/trackly-app/tests/tx_rollback_places.rs
  modified:
    - crates/trackly-app/src/services/place_service.rs
    - crates/trackly-infra/src/repos/places_sqlite.rs
    - crates/trackly-app/tests/suites/gates.rs
    - crates/trackly-app/tests/suites/places.rs

key-decisions:
  - "Решение пользователя (вариант A): шесть методов мест исправлены в рамках 53-06, а не освобождены и не вынесены в отдельный план"
  - "Трейт PlaceRepository не менялся: добавлены inherent-методы *_in_tx, методы трейта зовут их"
  - "resolve_tauri_identity считается точкой записи (ленивая починка системного админа); каждая обёртка - отдельная строка с общей причиной"
  - "Проверка «IP занят» в build_printers_admit вне транзакции создания (TOCTOU) - принята как документированное освобождение Independent"

requirements-completed: []

duration: 21min
completed: 2026-12-25
---

# Phase 53 Plan 06: Гейт атомарности записей Summary

**Новое неатомарное место теперь валит `app_gates`; при пересъёмке инвентаря гейт нашёл шесть пропущенных операций с местами, и они исправлены.**

## Выполнено

- Гейт обходит все `src/**/*.rs`: 154 файла, 179 замыканий писателя, 145 с транзакцией.
- Реестр: 34 строк SingleWrite, 37 индивидуальных строк Exclusive/Independent, 118 обёрток Tauri-команд.
- `create`, `rename`, `set_path_variant`, `move_node`, `set_archived`, `delete_hard` мест пишут изменение и аудит одной транзакцией.

## Коммиты

1. `ece11c2f` test(53-06): красные тесты отката мест
2. `c6102bf8` fix(53-06): изменение места и аудит одной транзакцией
3. `6fd0b977` test(53-06): гейт с реестром (Task 1)
4. `8ad79838` test(53-06): мутации на реальном исходнике (Task 2)
5. `51d2d054` fix(53-06): переименование помощника `create_in_tx`

`scan.rs` не менялся. `duration` посчитана от первого до последнего коммита, без времени на первый заход и ожидание решения.

## Отклонения от плана

**1. [Расширение объёма, решение пользователя] Неатомарные операции с местами.**
План предписывал остановиться, если правка выходит за две функции; исполнение остановлено, пользователь выбрал вариант A. Изменение места коммитилось раньше транзакции с `audit_log`: при сбое аудита вызов возвращал ошибку, а изменение оставалось. Инвентарь RESEARCH пропустил это, потому что замыкания содержали `transaction(`. Семь тестов отката (шесть методов, `set_archived` проверен в обе стороны) были красными до правки, все на ассерте состояния.

**2. Правила гейта строже плана.**
- В освобождениях закреплены число точек записи и признак цикла.
- R4: в замыкании с транзакцией любое обращение к соединению, кроме открытия транзакции и чтений из списка `READ_CALLS`/`READ_METHODS`, - нарушение. Это покрывает запись до транзакции, после `commit()` и между двумя транзакциями. Список `READ_CALLS` проверяется отдельным тестом.
- Вторая транзакция в одном замыкании считается второй точкой записи.
- SingleWrite считает все SQL-вызовы (включая `query_row`, `prepare`), а не только `.execute(`.
- Мутации M7 (прежняя форма `create`), M8 (лишняя запись в освобождённой функции), M9 (две транзакции) сверх M1-M6.

**3. [Rule 1] Совпадение имён с чужими гейтами.**
Помощник `create_in_tx` совпал с писателем устройств: 5 тестов `history_write_sites_gate` и `group_write_sites` покраснели. Помощник переименован в `create_place_in_tx`. Коммит `8ad79838` из-за этого по отдельности имеет красный `app_gates` (как и `c6102bf8`, `6fd0b977`): код возврата тестов в цепочке команд был скрыт `grep`. Исправлено коммитом `51d2d054`.

## Мутации на диске

- `set_config` без транзакции: гейт красный (`SingleMissing`, `set_config`). Первая попытка убрала только `transaction()` и не скомпилировалась из-за `tx.commit()`.
- `place_service.rs` из версии до исправления (`c6102bf8~1`): `OutsideTx` ровно на шести методах.
- После обеих проверок `git diff` по `src` пуст.

## Прогнанные проверки (финальный код, `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1`)

| Команда | Результат |
|---|---|
| `cargo test -p trackly-app --test app_gates` | 380 passed, 1 ignored |
| `cargo test -p trackly-app --test app_places` | 99 passed |
| `cargo test -p trackly-app --test app_server` | 630 passed |
| `cargo test -p trackly-app --lib` | 507 passed |
| `cargo test -p trackly-infra` | 179 + 464 passed, 2 ignored |
| `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings` | exit 0 |
| `cargo fmt --all -- --check` | exit 0 |
| check-privacy (pre-commit) | PASS |

## Не проверено

- Остальные цели `trackly-app` (acts, attachments, auth, cartridges, chat, devices, groups, repairs, reports, отдельные бинарники) и полный прогон workspace не запускались.
- Живая проверка в приложении не выполнялась; UI и тексты ошибок не менялись.

## Слепые зоны гейта

Записаны в шапке файла: несколько записей внутри репозиторного помощника без транзакции ловятся только числом `conn_calls`; вызов сервиса через переменную с другим именем или трейт-объект не виден; `query_row` с `RETURNING` числится чтением; одноимённые функции файла суммируются.

## Реестр

| Место (`src/`) | Категория (SQL/conn_calls или число точек) |
|---|---|
| `main.rs::main` | SingleWrite (2/0) |
| `server/rusqlite_session_store.rs::background_cleanup` | SingleWrite (1/0) |
| `server/rusqlite_session_store.rs::create` | SingleWrite (1/0) |
| `server/rusqlite_session_store.rs::delete` | SingleWrite (1/0) |
| `server/rusqlite_session_store.rs::save` | SingleWrite (1/0) |
| `services/attachment_admin.rs::remove_orphan_candidates` | SingleWrite (0/1) |
| `services/attachment_admin.rs::run_integrity_scan` | SingleWrite (0/1) |
| `services/attachment_admin.rs::set_max_bytes` | SingleWrite (0/1) |
| `services/auth.rs::change_password` | SingleWrite (1/0) |
| `services/auth.rs::reset_password` | SingleWrite (1/0) |
| `services/auth.rs::set_ad_auto_accept` | SingleWrite (1/0) |
| `services/auth.rs::set_ad_enabled` | SingleWrite (1/0) |
| `services/auth.rs::set_ad_sso_enabled` | SingleWrite (1/0) |
| `services/auth.rs::set_desktop_lock_enabled` | SingleWrite (1/0) |
| `services/auth.rs::sync_active_user_name` | SingleWrite (0/1) |
| `services/chat_service.rs::mark_read` | SingleWrite (0/2) |
| `services/chat_service.rs::set_muted` | SingleWrite (0/1) |
| `services/link_build_service.rs::clear_update_now` | SingleWrite (1/0) |
| `services/link_build_service.rs::record_client_state` | SingleWrite (1/0) |
| `services/link_service.rs::allow_device` | SingleWrite (1/0) |
| `services/link_service.rs::create_invite` | SingleWrite (1/0) |
| `services/link_service.rs::device_channel_opened` | SingleWrite (2/0) |
| `services/link_service.rs::logout` | SingleWrite (2/0) |
| `services/link_service.rs::resume_by_token` | SingleWrite (3/1) |
| `services/link_service.rs::revoke_invite` | SingleWrite (2/0) |
| `services/link_service.rs::verify_device_from` | SingleWrite (1/0) |
| `services/org_db_service.rs::remove_logo` | SingleWrite (1/0) |
| `services/org_db_service.rs::save_fields` | SingleWrite (1/0) |
| `services/org_db_service.rs::save_logo` | SingleWrite (1/0) |
| `services/repair_service.rs::create` | SingleWrite (1/4) |
| `services/supervisor.rs::claim_task` | SingleWrite (1/0) |
| `services/supervisor.rs::mark_task_status` | SingleWrite (1/0) |
| `tauri_cmds/settings_org.rs::build_settings_set_low_stock_basis` | SingleWrite (1/0) |
| `tauri_cmds/settings_org.rs::build_settings_set_low_stock_threshold` | SingleWrite (1/0) |
| `context.rs::build` | Independent (7) |
| `http/auth.rs::build_auth_login` | Independent (2) |
| `http/link.rs::complete_sso_login` | Independent (3) |
| `http/link.rs::handler_login` | Independent (4) |
| `http/link.rs::handler_logout` | Independent (2) |
| `http/link.rs::handler_resume` | Independent (3) |
| `http/link.rs::handler_sso` | Independent (2) |
| `http/link.rs::handler_update_check` | Independent (2) |
| `http/link.rs::open_link_session` | Independent (2) |
| `http/link_device_ws.rs::device_ws_loop` | Independent (4, цикл) |
| `http/link_device_ws.rs::handler_device_ws` | Independent (2) |
| `http/mod.rs::refresh_session_role` | Exclusive (3) |
| `http/sso.rs::issue_sso_session` | Independent (2) |
| `main.rs::main` | Independent (4, цикл) |
| `services/attachment_admin.rs::run_integrity_scan` | Independent (2) |
| `services/auth.rs::ensure_open_restore_request` | Exclusive (2) |
| `services/auth.rs::force_admin_provisioning` | Exclusive (5) |
| `services/auth.rs::on_ad_bind_success` | Exclusive (5) |
| `services/auth.rs::reuse_or_create_pending_registration` | Exclusive (2) |
| `services/chat_service.rs::send` | Exclusive (2) |
| `services/device_service.rs::import_csv_commit` | Independent (1, цикл) |
| `services/im_moderation_service.rs::mode_set` | Exclusive (2) |
| `services/im_service.rs::forward` | Independent (2) |
| `services/link_build_service.rs::add_build` | Exclusive (2) |
| `services/printer_service.rs::poll_all` | Independent (1, цикл) |
| `services/printer_service.rs::poll_single` | Exclusive (2) |
| `services/printer_service.rs::run_poll_task` | Independent (3, цикл) |
| `services/request_service.rs::transition` | Exclusive (2) |
| `services/supervisor.rs::dispatch_task` | Exclusive (3) |
| `services/supervisor.rs::run_db_backup` | Exclusive (6) |
| `services/supervisor.rs::run_log_retention` | Exclusive (3) |
| `services/supervisor.rs::run_supervisor` | Independent (2, цикл) |
| `services/supervisor.rs::tick` | Independent (2, цикл) |
| `tauri_cmds/link.rs::build_link_builds_device_pin` | Exclusive (2) |
| `tauri_cmds/printers.rs::admit_one` | Exclusive (2) |
| `tauri_cmds/printers.rs::build_printers_admit` | Independent (1, цикл) |
| `tauri_cmds/users.rs::resolve_tauri_identity` | Exclusive (2) |

### Обёртки Tauri-команд (Independent, 2 точки: личность и одно действие)

| Файл | Функции |
|---|---|
| `tauri_cmds/acts.rs` | `acts_create`, `acts_delete`, `acts_return`, `acts_update`, `acts_update_return`, `acts_update_return_group_split_preview` |
| `tauri_cmds/attachments.rs` | `attachments_delete`, `attachments_purge`, `attachments_restore`, `attachments_set_limit`, `attachments_upload` |
| `tauri_cmds/auth.rs` | `build_desktop_set_lock_tauri`, `build_settings_set_ad_tauri`, `build_settings_set_network_tauri` |
| `tauri_cmds/cartridges.rs` | `cartridge_models_create`, `cartridge_models_delete`, `cartridge_models_update`, `cartridges_create`, `cartridges_delete`, `cartridges_transition`, `cartridges_update` |
| `tauri_cmds/chat.rs` | `chat_discard_drafts`, `chat_mark_read`, `chat_send`, `chat_set_muted` |
| `tauri_cmds/chat_moderation.rs` | `chatmod_author_assign`, `chatmod_conversation_open`, `chatmod_deleted_show`, `chatmod_file_download_log`, `chatmod_message_delete`, `chatmod_message_purge`, `chatmod_mode_set`, `chatmod_revisions`, `chatmod_room_archive`, `chatmod_room_unarchive` |
| `tauri_cmds/devices.rs` | `devices_bulk_create`, `devices_create`, `devices_create_single_with_number_check`, `devices_delete`, `devices_import_csv_commit`, `devices_update` |
| `tauri_cmds/group_types.rs` | `group_type_properties_create`, `group_type_properties_delete`, `group_type_properties_reorder`, `group_type_properties_unarchive`, `group_type_properties_update`, `group_types_create`, `group_types_delete`, `group_types_update` |
| `tauri_cmds/groups.rs` | `groups_add_devices`, `groups_create`, `groups_delete`, `groups_move`, `groups_move_devices`, `groups_remove_devices`, `groups_set_parent`, `groups_set_values`, `groups_update`, `groups_write_off_device`, `groups_write_off_group` |
| `tauri_cmds/link.rs` | `link_builds_assign`, `link_builds_device_pin`, `link_builds_member_add`, `link_builds_member_remove`, `link_builds_upload`, `link_devices_allow`, `link_devices_ban`, `link_devices_delete`, `link_devices_hide`, `link_devices_show`, `link_devices_update_lagging`, `link_devices_update_now`, `link_invites_create`, `link_invites_revoke`, `link_logins_revoke`, `users_revoke_link` |
| `tauri_cmds/number_templates.rs` | `number_template_contexts_set`, `number_templates_create`, `number_templates_delete`, `number_templates_update_mask` |
| `tauri_cmds/places.rs` | `places_archive`, `places_create`, `places_delete`, `places_move`, `places_move_subtree_contents`, `places_rename`, `places_set_path_variant`, `places_unarchive` |
| `tauri_cmds/printers.rs` | `printers_acknowledge_alert`, `printers_admit` |
| `tauri_cmds/repairs.rs` | `repairs_accept`, `repairs_assign_device`, `repairs_cancel_by_author`, `repairs_cancel_repair`, `repairs_complete`, `repairs_create`, `repairs_link_scans`, `repairs_merge_into_open`, `repairs_move_to_storage`, `repairs_receive`, `repairs_reject`, `repairs_send` |
| `tauri_cmds/requests.rs` | `requests_approve_ad_register`, `requests_cancel`, `requests_create`, `requests_delete`, `requests_transition` |
| `tauri_cmds/settings_org.rs` | `settings_remove_org_logo`, `settings_save_backup_config`, `settings_save_org_fields`, `settings_save_org_logo`, `settings_set_low_stock_basis`, `settings_set_low_stock_threshold`, `settings_set_place_path_defaults` |
| `tauri_cmds/users.rs` | `build_users_change_password_tauri`, `build_users_create_tauri`, `build_users_delete_tauri`, `build_users_update_tauri` |

## Threat Flags

Нет: новых эндпоинтов, путей доступа и изменений схемы нет. T-53-17, T-53-18, T-53-19 закрыты гейтом.

## Self-Check: PASSED

Файлы `tx_atomicity_gate.rs` и `tx_rollback_places.rs`, коммиты `ece11c2f`, `c6102bf8`, `6fd0b977`, `8ad79838`, `51d2d054` есть в репозитории.
