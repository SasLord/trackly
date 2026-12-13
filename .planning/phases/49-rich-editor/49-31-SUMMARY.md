---
phase: 49-rich-editor
plan: 31
subsystem: desktop-commands
tags: [g-11, reveal, tauri, parity-gate]
requires: [49-29]
provides: [reveal_share_path]
affects: [49-34]
key-files:
  created:
    - crates/trackly-app/src/tauri_cmds/reveal_path.rs
  modified:
    - crates/trackly-app/Cargo.toml
    - Cargo.lock
    - crates/trackly-app/src/tauri_cmds/mod.rs
    - crates/trackly-app/src/specta_export.rs
    - crates/trackly-app/tests/http_route_parity.rs
requirements: [RTE-03]
metrics:
  tasks: 2
  completed: 2026-12-14
---

# Phase 49 Plan 31: команда reveal_share_path Summary

Десктопная команда Tauri `reveal_share_path(path)`: тонкий адаптер над `trackly-reveal` в `spawn_blocking`, ошибки отображаются в `AppError` без адреса (Validation для Invalid/Unsupported/NotMounted, Internal для Failed), в журнал уходит только вид ошибки. HTTP-маршрута нет, это закреплено вердиктом в `CMD_WITHOUT_ROUTE`.

## Коммиты
- f3c7ebb6: feat(49-31) команда, регистрация в `collect_commands!`, зависимость.
- d7d67e2e: test(49-31) вердикт в гейте паритета (186 команд).

## Проверка
- `cargo test -p trackly-app --lib reveal_path`: 1/1 (таблица отображения, нет `\` в текстах).
- `cargo test -p trackly-app --test export_bindings`: зелёный; `revealSharePath` появился в `ui/src/bindings.ts`.
- `cargo test -p trackly-app --test app_gates http_route_parity`: 7/7.
- Мутация: переименование вердикта в `reveal_share_path_X` красит 2 теста с упоминанием `reveal_share_path`; восстановлено, зелёный.
- `cargo fmt --check`, `cargo clippy -p trackly-app --all-targets -- -D warnings`, `pnpm --dir ui svelte-check` (0 ошибок) зелёные; `pnpm --dir ui lint` отработал дольше 180 с и ушёл в фон, вывод без ошибок (изменений в ui нет, только Rust).

## Deviations from Plan
- `ui/src/bindings.ts` в `.gitignore` (не отслеживается): регенерирован локально, в коммит не входит; критерий «diff bindings.ts» неприменим.
- Зависимость в Cargo.toml записана как `{ workspace = true }` после `trackly-infra`.

## Checkpoints
Нет. Ветки Windows/macOS реального показа в Проводнике/Finder не наблюдались вживую (NOT observed); проверяется в UAT вместе с планом 49-34.

## Self-Check: PASSED
