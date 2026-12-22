---
phase: 52-uat-windows
plan: 28
subsystem: verification
tags: [boundary-run, gates, full-suite, privacy]
requires: ["52-12", "52-14", "52-16", "52-19", "52-20", "52-21", "52-23", "52-26", "52-27", "52-37", "52-38", "52-39", "52-40"]
provides:
  - "зелёный рубеж пакета перед стендом D-20"
affects: []
key-files:
  created:
    - .planning/phases/52-uat-windows/52-BOUNDARY-RUN.md
  modified:
    - crates/trackly-app/tests/chatmod_attachments.rs
    - crates/trackly-app/tests/chatmod_author_assign.rs
    - crates/trackly-app/tests/chatmod_purge_delivery.rs
requirements-completed: []
duration: ~1 ч
completed: 2026-12-22
---

# Phase 52 Plan 28: рубеж серверной и клиентской работы

Все гейты и сплошной прогон зелёные: cargo test --workspace дал passed 4380, failed 0, ignored 9 (53 набора, 97 строк chatmod_).

## Что выполнено

- Task 1: сборка ui, ui lint (Node 24 и Node 20.11), svelte-check ui и link-ui как отдельные строки, link-ui lint и build, check-privacy, блокирующий аудит `--scope phase52`, отчётный `--report`. Красным был только аудит phase52.
- Task 2: fmt, clippy `-D warnings` и сплошной прогон, строго последовательно, прогон дождан целиком.
- Task 3: красных тестов нет; число тестов chatmod_ и im_purge/im_rooms_admin сверено по выводу. Протокол в `.planning/phases/52-uat-windows/52-BOUNDARY-RUN.md`.

## Deviations from Plan

**1. [Rule 1 - дефект теста] Аудит приватности phase52 нашёл 6 находок**
- Причина: вымышленные ФИО вне белого списка в тестах chatmod и ложный FQDN на `local_addr`.
- Исправление: имена заменены на белые (Петров П.П., Сидорова А.В.), в проверке ё=е имя без инициалов, `local_addr` вызван через путь типа. Белый список не расширялся.
- Коммит: 124da9f7

В остальном план выполнен как написан. Прогон ui lint на Node 20 добавлен для CI-паритета по плану.

## Checkpoints

Не было.

## Known Stubs

Нет.

## Self-Check: PASSED
