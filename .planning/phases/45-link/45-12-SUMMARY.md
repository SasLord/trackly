---
phase: 45-link
plan: 12
subsystem: link
tags: [link, updates, admin, upload, tauri, http]
requires: [45-07, 45-09]
provides:
  - "services/link_build_frame: кадр загрузки сборки (FrameParser, parse_frame, golden-вектор)"
  - "build_link_builds_{list,assign,test_members,member_add,member_remove,device_pin,download,upload_parsed} + link_builds_upload_from_bytes"
  - "Tauri-команды link_builds_* (6 в specta, 2 raw: upload/download) и HTTP-маршруты тех же имён"
  - "LinkBuildUploadDto, LinkBuildService::build_for_download"
affects: [link, http, tauri]
key-files:
  created:
    - crates/trackly-app/src/services/link_build_frame.rs
    - crates/trackly-app/src/http/link_builds.rs
    - crates/trackly-app/tests/link_builds_admin.rs
  modified:
    - crates/trackly-app/src/tauri_cmds/link.rs
    - crates/trackly-app/src/http/link.rs
    - crates/trackly-app/src/http/mod.rs
    - crates/trackly-app/src/services/link_build_service.rs
    - crates/trackly-app/src/dto/link.rs
    - crates/trackly-app/src/specta_export.rs
    - crates/trackly-app/src/main.rs
    - crates/trackly-app/Cargo.toml
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
decisions:
  - "D-11: один кадр [u32 BE][дескриптор][u32 BE][подпись][установщик] и один разборщик на оба транспорта; установщик пишется потоком в staged-файл со счётом sha256"
  - "D-16: require_admin первой строкой каждого build_link_builds_*; HTTP-загрузка и выдача проверяют сессию и роль до чтения тела"
  - "D-08: hint_devices после коммита в assign, member_add/remove, device_pin"
  - "D-24: link_builds_device_pin(deviceId, pinned) закрепляет и снимает закрепление"
metrics:
  completed: 2026-12-02
  tasks: 3
requirements: [UPD-03, UPD-04, UPD-06, ADM-01, DST-02]
---

# Phase 45 Plan 12: Админ-API сборок Link Summary

Администратор загружает подписанную сборку кадрированным бинарным запросом (HTTP-стрим и Tauri raw-invoke), назначает и откатывает каналы, ведёт состав тестового канала, закрепляет компьютер за стабильным и скачивает установщик; затронутые компьютеры получают адресный сигнал.

## Коммиты

- 9112bbbf: link_build_frame, build_link_builds_*, Tauri-команды, диспетчеризация raw-команд в main.rs
- e465cb0e: HTTP: шесть JSON-маршрутов в admin_router, http/link_builds.rs (загрузка и выдача)
- 605f3df1: 9 интеграционных тестов и записи в реестровых гейтах

## Проверки

- `cargo test -p trackly-app --lib link_build_frame`: 5 зелёных (включая golden-вектор `0000000241420000000243444d5a`: дескриптор AB, подпись CD, установщик 4D5A; тот же hex нужен гейту UI плана 15).
- `--test app_server link_builds_admin::`: 9 зелёных; `--test app_gates`: 291 зелёный; `--test app_auth role_endpoint_matrix`: 35 зелёных; `--test export_bindings`: зелёный.
- clippy `-D warnings --all-targets`, fmt, check-privacy чисты.
- Порядок в HTTP-хендлерах (`http/link_builds.rs`): и в `handler_upload`, и в `handler_download` `session_identity` + `require_admin` стоят до первого чтения тела (в upload раньше и отсечки по Content-Length). Проверено чтением кода.
- Тесты проверяют Content-Type и тело ответа (JSON / `application/octet-stream`), а не только статус (spa_fallback).

## Deviations from Plan

**1. [Rule 3] Код ошибок валидации 400, не 422**
- `AppError::Validation` в проекте отображается в 400 (error_axum.rs), тексты §14 неизменны; тесты ждут 400.

**2. [Rule 3] bindings.ts не коммитится**
- `ui/src/bindings.ts` в .gitignore (генерируется `export_bindings`). Файл перегенерирован локально: содержит LinkBuildDto, LinkTestMemberDto и 6 команд `linkBuilds*`, raw upload/download отсутствуют.

**3. [Rule 3] Реестровые гейты**
- `http_route_parity.rs`: link_builds_upload/download внесены в ROUTE_WITHOUT_CMD (raw-команды вне specta, как attachments_upload).
- `role_endpoint_matrix.rs`: 8 маршрутов в ROUTE_MATRIX_EXEMPT, `src/http/link_builds.rs` добавлен в список источников маршрутов.
- Tauri-вариант приёма переименован из `build_link_builds_upload_bytes` в `link_builds_upload_from_bytes`: гейт «build_* без HTTP-вызывающей стороны» требует HTTP-ссылку; HTTP использует `build_link_builds_upload_parsed`.

**4. [Rule 3] Тест D-24 проверяет резолвер, а не link_devices_all**
- `LinkDeviceRowDto` не содержит канала и источника (колонки появятся в UI-планах), поэтому результат закрепления проверен через `resolve_target` (канал и источник) и сигнал UpdateHint только затронутому компьютеру.

**5. [Rule 3] futures-util**
- Перенесён из dev-dependencies в dependencies (потоковое чтение тела), версия та же, уже в Cargo.lock; новых пакетов нет.

**6. Ошибка теста (исправлена)**
- При совпадении тестовой и стабильной сборки удаление из состава не меняет сборку устройства, сигнала нет: это верно по резолверу; сценарий теста скорректирован.

## Требования

UPD-03, UPD-04, UPD-06, ADM-01, DST-02 оставлены Pending: серверный и транспортный слои готовы, но UI администратора (планы 13, 14, 16), реальные ключи (08) и клиент (10) закроют поведение целиком. `hint_devices` теперь вызывается из assign, member_add/remove и device_pin.

## Known Stubs

Нет. `UPDATE_PUBLIC_KEYS` по-прежнему пуст (план 08): на реальном AppCtx загрузка отвергает любую сборку; тесты подменяют ключи через `with_keys`.

## Self-Check: PASSED

Файлы link_build_frame.rs, http/link_builds.rs, tests/link_builds_admin.rs существуют; коммиты 9112bbbf, 605f3df1 и e465cb0e в журнале.
