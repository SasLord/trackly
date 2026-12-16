---
phase: 51-link
plan: 13
subsystem: link-app
tags: [tauri, windows-toast, aumid, system-notify]
requires:
  - phase: 51-link
    provides: план 12 (оверлей панели задач), runtime::show_and_focus
provides:
  - system_notify.rs (classify_run, aumid_for, probe_decision, truncate, sanitize_key, show_toast)
  - команда link_system_notify и обёртка systemNotify в linkApi.ts
  - событие link-system-notify-click с ключом карточки
affects: [51-20, 51-22]
tech-stack:
  added: [tauri-winrt-notification и windows как зависимости link-app под cfg(windows); новых пакетов в Cargo.lock нет]
  patterns: [выбор AUMID по виду запуска, проба Setting(), исход suppressed без сообщения]
key-files:
  created: [crates/link-app/src/system_notify.rs]
  modified: [crates/link-app/src/lib.rs, crates/link-app/src/commands.rs, crates/link-app/src/main.rs, crates/link-app/Cargo.toml, crates/link-app/tests/fixtures/link_commands.json, link-ui/src/lib/linkApi.ts]
key-decisions:
  - "Ключ карточки вне белого списка [A-Za-z0-9:_-]{0,64} превращается в пустую строку, событие клика уходит только окну main"
requirements-completed: []
duration: 15min
completed: 2026-12-17
---

# Phase 51 Plan 13: системное уведомление Windows Summary

Link получил показ системного тоста Windows (AUMID по виду запуска, проба Setting(), исход suppressed) с кликом, который фокусирует главное окно и шлёт `link-system-notify-click` с ключом карточки.

## Задачи
1. system_notify.rs: чистые решения и показ тоста - b6b50577
2. команда link_system_notify, фикстура, обёртка linkApi - fde08d18

## Проверки
- `cargo test -p link-app --lib system_notify` (6 тестов), `--test commands_contract` зелёные.
- `cargo fmt --check`, `cargo clippy -p link-app --all-targets -D warnings`, `pnpm --dir link-ui lint`, svelte-check зелёные.
- Windows-ветка (`#[cfg(windows)]`) на macOS не компилировалась: проверка AUMID и клика - план 22.

## Deviations from Plan
None - plan executed exactly as written. Журнал содержит только константные строки (shown/suppressed/failed), без текста и путей.

## Known Stubs
Нет. На не-Windows команда возвращает `unsupported`.

## Self-Check: PASSED
