---
phase: 44-link
plan: 25
subsystem: link
tags: [link, admin, ban, G-3]
requires: [44-21, 44-23]
provides:
  - "LinkService::ban_device, list_device_dtos"
  - "маршруты и команды link_devices_all, link_devices_ban"
  - "InviteRowDto.used_by_device_id"
affects: [44-26]
key-files:
  modified:
    - crates/trackly-app/src/services/link_service.rs
    - crates/trackly-app/src/dto/link.rs
    - crates/trackly-app/src/http/link.rs
    - crates/trackly-app/src/tauri_cmds/link.rs
    - crates/trackly-app/src/specta_export.rs
    - crates/trackly-app/tests/link_service.rs
    - crates/trackly-app/tests/link_admin.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
decisions:
  - "ban_device идемпотентен: UPDATE только при revoked_at_utc IS NULL, дата первого запрета сохраняется"
  - "revoke_login не менялся; общий SQL не выносился"
  - "LinkDeviceRowDto без secret_hash и last_ip (T-44-G3-02)"
metrics:
  tasks: 2
  completed: 2026-12-01
requirements: [LNK-07]
---

# Phase 44 Plan 25: G-3 сервер — реестр и запрет компьютеров Summary

Администратор может запретить любой компьютер Link (без входа, офлайн, из использованного кода) через `ban_device`, видит реестр всех компьютеров через `link_devices_all`, а строка использованного кода несёт `used_by_device_id`.

## Что сделано

- **Задача 1** (22fefa9e): `ban_device` в одной транзакции пишет `revoked_at_utc/revoked_by_user_id` в `link_devices` и отзывает все активные входы устройства; после коммита `hub.revoke_device` и `LinkChanged`. Неизвестный id возвращает `NotFound`. `list_device_dtos` отдаёт все устройства (запрещённые ниже активных, затем по last_seen убыв.). `InviteRowDto.used_by_device_id`. 5 новых тестов в `tests/link_service.rs`.
- **Задача 2** (ed35f8f1): `build_link_devices_all/ban` за `require_admin`, HTTP-маршруты и Tauri-команды, регистрация в specta, вердикты в `role_endpoint_matrix.rs`, таблица ролей `link_admin.rs` расширена до 11 маршрутов (счётчики 9 -> 11), сценарий «запрет без входа, LinkChanged, разрешить» и 404 на неизвестный id.

## Проверки

- `cargo test -p trackly-app --test app_server link_service::` 17/17; `link_admin::` 20/20.
- `--test app_gates` 291 passed (1 ignored, прежний); `--test app_auth` 138 passed; `--test export_bindings` ok (bindings.ts содержит оба имени, не коммитится).
- Мутация: замена `hub.revoke_device` в `ban_device` на no-op краснит `ban_device_tears_down_hub_and_idempotent`; откачено.
- `cargo clippy -p trackly-app --all-targets -D warnings` и `cargo fmt --check` чисто; privacy-гейт pre-commit пройден.

## Deviations from Plan

- Тест 3 из плана (WS-разрыв и `LinkChanged`) разнесён: разрыв хаба проверен в `link_service.rs`, `LinkChanged` — в `link_admin.rs` через `drain_link_changed`.
- Тесты запускаются как `--test app_server link_service::` / `link_admin::` (suite-бинарники), а не `--test link_service`.
- Отдельного бинаря `entities_changed_gate` нет; реестр покрыт `app_gates` (зелёный).

## Known Stubs

Нет.

## Self-Check: PASSED
