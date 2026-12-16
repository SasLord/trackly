---
phase: 51-link
plan: 09
subsystem: link-app
tags: [notify, tauri, window, geometry, capability]
requires: ["51-06"]
provides: [link_notify_window, link_notify_commands, proxy_main_only_guard]
affects: [link-ui notify window (планы 20, 22, 25)]
tech-stack:
  patterns: [чистые решения + тонкая нативная обёртка, ленивое окно с прогревом]
key-files:
  created:
    - crates/link-app/src/notify.rs
    - crates/link-app/capabilities/notify.json
  modified:
    - crates/link-app/src/lib.rs
    - crates/link-app/src/commands.rs
    - crates/link-app/src/main.rs
    - crates/link-app/tauri.conf.json
    - crates/link-app/tests/fixtures/link_commands.json
    - link-ui/src/lib/linkApi.ts
decisions:
  - "Свои additionalBrowserArgs заменяют штатные wry, поэтому штатные msWebOOUI,msPdfOOUI,msSmartScreenProtection повторены явно"
metrics:
  tasks: 3
  completed: 2026-12-17
---

# Phase 51 Plan 09: окно уведомления Link (Rust) Summary

Rust-сторона собственного уведомления Link: окно notify без рамки, поверх всех, без кнопки на панели задач, без фокуса ввода; чистая геометрия `place()` по рабочей области монитора трея; команды обмена с главным окном; прокси `link_api`/`link_upload` закрыты для всех окон, кроме `main`.

## Что сделано

- `notify.rs`: `place`, `window_height`, `should_show`, `valid_action_kind` (4 теста, 8 строк таблицы `place`: панель снизу/сверху/слева/справа, DPI 1.0/1.5/2.0, отрицательный x, нулевая высота; ввод NaN/0/отрицательный не паникует). Нативная часть: `ensure_window` (focusable(false), focused(false), skip_taskbar, always_on_top, без set_focus), `apply_state`, `resize`, `hide`, `forward_action`.
- Команды `link_notify_state/resize/action/hide` в `commands.rs`, `main.rs`, фикстуре и `COMMAND_NAMES`; обёртки `notifyState/Resize/Action/Hide` в `linkApi.ts`.
- `is_main_window` + параметр `window` в `link_api` и `link_upload`, отказ `FORBIDDEN`.
- `capabilities/notify.json` (только `core:default`); `additionalBrowserArgs` в `tauri.conf.json` и билдере окна (автовоспроизведение, без IntensiveWakeUpThrottling).

## Deviations from Plan

Нативная часть окна (задача 2) написана в том же файле, что и геометрия, и закоммитена вместе с задачей 1 (5071b518); задача 2 в отдельный коммит не выделялась, а команды вошли в коммит задачи 3.

## Verification

`cargo test -p link-app --lib` (74), `--test commands_contract` (10), `cargo clippy -p link-app --all-targets -- -D warnings`, `cargo fmt --all -- --check`, `pnpm --dir link-ui lint`: зелёные. Живая проверка отсутствия захвата фокуса и угла на Windows отложена на план 22; `notify.html` и UI окна создаются позднее (план 20).

## Known Stubs

`notify.html` отсутствует до плана 20: окно создаётся лениво и до этого пустое.

## Commits

- 5071b518: notify.rs геометрия и окно
- см. `git log` — команды, прокси-гард, capability, контракт

## Self-Check: PASSED
