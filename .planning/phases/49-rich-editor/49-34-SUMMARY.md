---
phase: 49-rich-editor
plan: 34
subsystem: chat-desktop-host
tags: [g-11, reveal, chat-host, gate]
requires: [49-29, 49-31, 49-32]
provides: [ChatHost.openPath (Tauri), openPathLabel, check-chat-reveal]
affects: [phase-51]
key-files:
  created:
    - ui/scripts/check-chat-reveal.mjs
  modified:
    - packages/chat/src/host.ts
    - packages/chat/src/render/LinkConfirm.svelte
    - ui/src/features/chat/chatHost.ts
    - ui/package.json
    - .planning/phases/49-rich-editor/49-HUMAN-UAT.md
requirements: [RTE-03]
metrics:
  tasks: 3
  completed: 2026-12-14
---

# Phase 49 Plan 34: «Открыть в Проводнике» в десктопном Trackly Summary

Хост чата Trackly получает `openPath` и `openPathLabel` только при `__TAURI_INTERNALS__`: вызов `apiCall('reveal_share_path', { path })` по строковому имени, без bindings.ts и plugin-shell. LinkConfirm берёт подпись из `host.openPathLabel` («Показать в Finder» на macOS) и не вызывает `openPath` для не-путей (`!isPath`). Ошибка показывается тостом: текст из `AppError` с кодом `VALIDATION` либо «Не удалось открыть путь»; адрес в тост и консоль не попадает. Новый гейт `check-chat-reveal.mjs` подключён к `pnpm --dir ui lint`.

## Коммиты
- Задача 1: openPath/openPathLabel в хосте, гард в LinkConfirm.
- Задача 2: гейт check-chat-reveal и подключение к lint.
- docs-коммит: строка R-27 в 49-HUMAN-UAT.md и этот SUMMARY.

## Проверка
- `pnpm --dir ui svelte-check`: 0 ошибок, 0 предупреждений. `pnpm --dir ui build`: зелёный. `pnpm --dir link-ui lint`: зелёный.
- `check-chat-reveal` и `--selftest` (5 мутантов, якорь каждого уникален): зелёные на Node 24.21.0 и Node 20.11.0.
- `check-lint-selftest-wiring` (114 гейтов) и `check-gate-coverage`: приняли новый гейт.
- Ручная мутация реальных исходников: убран `!isPath` в LinkConfirm.svelte, гейт красный [R4], восстановлено; условие isTauri заменено на `true` в chatHost.ts, гейт красный [R1], восстановлено.
- `pnpm --dir ui lint`: зелёный целиком (exit 0, 114 гейтов, включая check-chat-reveal).

## Deviations from Plan
**1. [Rule 1] eslint no-regex-spaces в гейте.** Регэксп с двумя пробелами заменён на `\n {2}\}`. Исправлено до коммита.

## Checkpoints
Задача 3 (human-verify): auto-approved, NOT observed live. Шаг R-27 записан в 49-HUMAN-UAT.md с результатом `[pending]`; не пройден. Кнопка, Проводник, Finder и запуск marker.cmd не проверялись; svelte-check, build и гейт рантайм рун не видят. G-11 этим планом не закрыт: статус меняет верификатор после R-26 и R-27.

## Known Stubs
Нет.

## Self-Check: PASSED
