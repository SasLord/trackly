---
phase: 45-link
plan: 14
subsystem: link
tags: [link, admin, devices, channels]
requires: [45-12]
provides:
  - "LinkDeviceRowDto: channel, channelSource, targetVersion"
  - "LinkBuildService::resolve_many_info (DeviceTargetInfo), один проход без N+1"
key-files:
  created:
    - crates/trackly-app/tests/link_devices_channel.rs
  modified:
    - crates/trackly-app/src/dto/link.rs
    - crates/trackly-app/src/services/link_build_service.rs
    - crates/trackly-app/src/services/link_service.rs
    - crates/trackly-app/src/tauri_cmds/link.rs
    - crates/trackly-app/tests/suites/server.rs
decisions:
  - "Обогащение вне SELECT списка: build_link_devices_all дополняет Windows-строки данными резолвера; прочие ОС остаются с None"
  - "Новый метод resolve_many_info вместо смены сигнатуры resolve_many (её использует tests/link_build_service.rs)"
metrics:
  completed: 2026-12-02
  tasks: 2
requirements: [ADM-02]
---

# Phase 45 Plan 14: Канал и целевая версия в списке компьютеров Summary

Список компьютеров Link одним вызовом отдаёт для каждого Windows-компьютера канал (stable/test), источник назначения (device/user/пусто) и целевую версию по серверному резолверу.

## Коммиты

- a8ac3a67: DTO, resolve_many_info, обогащение в build_link_devices_all, 6 тестов link_devices_channel

## Проверки

- `app_server link_devices_channel::`: 6 зелёных (устройство в тестовом составе, дефолт, пользователь, закрепление за стабильным приоритетнее пользователя (D-14/D-24), откат к стабильной при снятой тестовой (D-15), darwin/linux = None и регистр "Windows", нет стабильной = None, 401/403).
- `app_gates` 291 зелёный, `export_bindings` зелёный; bindings.ts (в .gitignore) перегенерирован, содержит channelSource.
- clippy -D warnings, fmt, check-privacy чисты.

## Deviations from Plan

- Метод назван `resolve_many_info`, а не перегрузкой `resolve_many` (существующий тест 45-07 держит прежнюю сигнатуру); grep по `resolve_many` находит вызов.
- bindings.ts не коммитится (в .gitignore).

## Deferred Issues

`link_admin::build_helpers_gate_every_route_with_manage_users` красный с плана 45-12 (считает 19 `build_`-хелперов вместо 11). Не связан с 45-14, записан в deferred-items.md.

## Требования

ADM-02 оставлен Pending: серверная часть готова, вкладка «Компьютеры» (UI) в другом плане.

## Self-Check: PASSED

Файл link_devices_channel.rs существует, коммит a8ac3a67 в журнале.
