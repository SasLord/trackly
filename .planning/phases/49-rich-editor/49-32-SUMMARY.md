---
phase: 49-rich-editor
plan: 32
subsystem: link-app-commands
tags: [g-11, reveal, tauri, link]
requires: [49-29, 49-31]
provides: [link_reveal_path, revealPath]
affects: [phase-51]
key-files:
  modified:
    - crates/link-app/Cargo.toml
    - Cargo.lock
    - crates/link-app/src/commands.rs
    - crates/link-app/src/main.rs
    - crates/link-app/tests/fixtures/link_commands.json
    - crates/link-app/tests/commands_contract.rs
    - link-ui/src/lib/linkApi.ts
    - .planning/phases/49-rich-editor/49-HUMAN-UAT.md
requirements: [RTE-03]
metrics:
  tasks: 2
  completed: 2026-12-14
---

# Phase 49 Plan 32: link_reveal_path (Link-половина G-11) Summary

Команда `link_reveal_path(path)` в link-app: `reveal_precheck` (разбор через `trackly_reveal::parse_share_path`, отсекает локальные, `file:///C:` и loopback-пути до запуска), затем `spawn_blocking(reveal_share_path)`. Любая ошибка отображается существующим `CmdErrorCode::Internal` без адреса. В link-ui добавлена обёртка `revealPath`. Кнопка в чате Link придёт в Фазе 51.

## Коммиты
- fbc04dd0: feat(49-32) команда, контракт, обёртка, тест precheck.
- docs-коммит: строка R-26 в 49-HUMAN-UAT.md и этот SUMMARY.

## Проверка
- `cargo test -p link-app --test commands_contract`: 10/10.
- Мутация: убрано имя из `generate_handler!` — тест красный (9/1), восстановлено, 10/10.
- `cargo fmt --check`, `cargo clippy -p link-app --all-targets -- -D warnings`, `pnpm --dir link-ui lint`, `pnpm --dir link-ui svelte-check` (0 ошибок/0 предупреждений): зелёные. Privacy-гейт в pre-commit: PASS.
- `state.rs`, `link_state.json`, `linkState.ts`, KNOWN не менялись: новых CmdErrorCode нет.

## Deviations from Plan

**1. [Rule 1 - конфликт с существующим гейтом] Журнал в команде не ведётся**
- Найдено в Задаче 1: план требовал `tracing` с видом ошибки, но тест `commands_do_not_return_secrets` запрещает `tracing::` в commands.rs, и он покраснел.
- Исправление: логирования в команде нет (адрес так и так не попадает никуда); гейт не ослаблялся. Угроза T-49-32-02 закрыта отсутствием адреса в тексте ошибки и журнале.
- Коммит: fbc04dd0.

## Checkpoints
Задача 2 (human-verify): auto-approved, NOT observed live. Шаг R-26 записан в 49-HUMAN-UAT.md с результатом `[pending]`; не пройден. Ветка Windows (Проводник, выделение файла, отсутствие запуска marker.cmd) на macOS не проверялась. Живая проверка кнопки «Открыть в Проводнике» в чате Link перенесена в Фазу 51 (D-12).

## Known Stubs
Нет. Обёртка `revealPath` пока не вызывается из UI намеренно (хост чата Фазы 51).

## Self-Check: PASSED
