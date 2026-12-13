---
phase: 49-rich-editor
plan: 29
subsystem: reveal
tags: [g-11, unc, explorer, security]
requires: []
provides: [trackly-reveal]
affects: [49-31, 49-32]
tech-stack:
  added: []
  patterns: [чистый план запуска + исполнитель только плана]
key-files:
  created:
    - crates/trackly-reveal/Cargo.toml
    - crates/trackly-reveal/src/lib.rs
  modified:
    - Cargo.toml
    - Cargo.lock
requirements: [RTE-03]
metrics:
  tasks: 1
  completed: 2026-12-14
---

# Phase 49 Plan 29: ядро trackly-reveal Summary

Крейт `trackly-reveal` (только std): строгий разбор `\\host\share` и `file://host/share`, чистый `plan_reveal`, исполнение только построенного плана; Windows получает `explorer.exe` с единственным аргументом `/select,"<unc>"` (файл/неизвестно) либо `"<unc>\"` (папка).

## Коммиты
- Задача 1: feat(49-29) — крейт, разбор, план, 6 юнит-тестов.

## Проверка
- `cargo test -p trackly-reveal`: 6/6; clippy -D warnings и fmt --check зелёные; `check-privacy` PASS.
- Мутации (запись): (1) форма FileOrUnknown без `/select,` — `windows_argument_shape_invariant` красный; (2) Dir без завершающей `\` — тот же тест красный; исходник восстановлен, 6/6 зелёные. Якорь FileOrUnknown уникален (grep -c = 1).
- Вид пути на Windows определяется на потоке с ожиданием 3 с; ветка `cfg(windows)` на macOS не компилируется и не запускалась (NOT observed на Windows).

## Deviations from Plan
None - plan executed exactly as written.

## Checkpoints
Нет.

## Self-Check: PASSED
