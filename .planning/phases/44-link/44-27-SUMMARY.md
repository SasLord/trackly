---
phase: 44-link
plan: 27
subsystem: link-app
tags: [link, enrollment, reset, gap-closure, G-4]
requires: [44-23, 44-26]
provides:
  - Runtime::reset_enrollment и команда link_reset_enrollment
  - LinkEvent.reset_available
  - CmdErrorCode device_exists и reset_forbidden
  - регенерация device_id и один автоповтор регистрации
affects: [44-28, 44-31]
key-files:
  modified:
    - crates/link-app/src/config.rs
    - crates/link-app/src/enroll.rs
    - crates/link-app/src/state.rs
    - crates/link-app/src/connection.rs
    - crates/link-app/src/runtime.rs
    - crates/link-app/src/commands.rs
    - crates/link-app/src/main.rs
    - crates/link-app/tests/enroll_flow.rs
    - crates/link-app/tests/state_contract.rs
    - crates/link-app/tests/connection_loop.rs
    - crates/link-app/tests/fixtures/link_commands.json
    - crates/link-app/tests/fixtures/link_state.json
requirements: [LNK-07, LNK-08]
decisions:
  - "Логика сброса и повтора вынесена в enroll.rs (reset_local_enrollment, setup_with_retry, machine_config_present), Runtime — тонкая обёртка: так она проверяется без Tauri AppHandle"
  - "После Logout+Stop Runtime ждёт завершения задачи автомата (до 5 с, SupervisorHandle::wait_finished), чтобы поздний NeedsLogin старой сессии не перекрыл NeedsSetup"
metrics:
  tasks: 2
  completed: 2026-12-01
---

# Phase 44 Plan 27: сброс подключения и device_exists (G-4, ядро) Summary

Link умеет полностью сбросить подключение (выход, токен, секрет устройства, link.toml, новый device_id) без ручного удаления файлов, а повторная регистрация с занятым device_id даёт понятный код `device_exists` и один автоповтор с новым идентификатором.

## Что сделано

- Task 1 (f16c63b0): `LocalState::regenerate_device_id`, `remove_user_config` (идемпотентно, state.toml не трогает), `EnrollError::DeviceExists` -> `CmdErrorCode::DeviceExists` с русским текстом, `CmdErrorCode::ResetForbidden`, `LinkEvent.reset_available`, `setup_with_retry`, `reset_local_enrollment`.
- Task 2 (fc691072): `Runtime::reset_enrollment` (отказ `reset_forbidden` при машинном конфиге до любых изменений; best-effort Logout, Stop, ожидание остановки; стирание; публикация NeedsSetup), `Runtime::enroll` через `setup_with_retry`, команда `link_reset_enrollment` (COMMAND_NAMES, generate_handler!, фикстура на 10 имён), `reset_available` вычисляется в `Runtime::start`.

## Проверки

- `cargo test -p link-app` целиком зелёный (в т.ч. connection_loop 27/27 из 44-26), `cargo clippy -p link-app --all-targets -D warnings`, `cargo fmt --all --check` чисто, privacy-гейт пройден.
- Мутация: `if false && machine_config_present(..)` в reset_local_enrollment краснит `g4_reset_forbidden_with_machine_config_and_erases_nothing`; код восстановлен.
- Не проверено: сама обёртка `Runtime::reset_enrollment` (нужен Tauri AppHandle, юнит-теста нет; её логика покрыта через `reset_local_enrollment`); живой сценарий на Windows (план 44-31). UI-гейты не запускались (UI не менялся).
- Для 44-28: `device_exists` и `reset_forbidden` нужно добавить в `KNOWN` (`link-ui/src/lib/linkApi.ts`) и `CmdErrorCode` link-ui.

## Deviations from Plan

**1. [Rule 3 - Blocking] Коммит Task 1 включает поле `reset_available` в LinkEvent/EventMeta**
- Поле в `LinkEvent` ломает сборку без правок конструкторов в connection.rs и тестах, поэтому эти правки пошли в коммит Task 1. Отдельно коммит f16c63b0 не собирается: `runtime.rs` (инициализатор EventMeta) попал во второй коммит. Итоговое дерево собирается.
- Добавлен `SupervisorHandle::wait_finished` (connection.rs) против гонки событий; тестов на него отдельно нет.

## Known Stubs

None.

## Self-Check: PASSED
