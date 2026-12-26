---
phase: 54-editor-tables
plan: 07
subsystem: ui
tags: [chat, rich-text, tables, keyboard, css]

requires:
  - phase: 54-editor-tables (план 03)
    provides: таблица в схеме редактора и Tab по ячейкам
  - phase: 54-editor-tables (план 04)
    provides: пределы таблиц и тексты причин под полем
provides:
  - признак inTable в EditorState и в ComposerKeyContext
  - в таблице Enter и Shift+Enter обрабатывает редактор, отправка только по Ctrl/Cmd+Enter
  - подсказка «Tab — следующая ячейка, Ctrl+Enter — отправить» под полем
  - стили таблицы в поле ввода с правым жёлобом 36px под кнопку «⋯»
affects: [54-editor-tables: кнопка «⋯» и меню таблицы]

key-files:
  modified:
    - packages/chat/src/policies/composerKeys.ts
    - packages/chat/src/editor/Editor.svelte
    - packages/chat/src/components/Composer.svelte
    - ui/scripts/check-chat-send.mjs

key-decisions:
  - "Подсказка таблицы важнее подсказки правки: в таблице Enter не сохраняет, и «Enter — сохранить» было бы неверно"
  - "Выделенная ячейка закрашивается фоном самой ячейки: --lk-accent-soft непрозрачный, слой поверх закрыл бы текст"
  - "Ширину 80–320px держит содержимое ячейки (как в TableView): min/max-width на самой ячейке в автораскладке не соблюдается"

requirements-completed: []

completed: 2026-12-26
---

# Phase 54 Plan 07: Клавиши и вид таблицы в поле ввода Summary

**Из таблицы сообщение уходит только по Ctrl/Cmd+Enter, под полем стоит своя подсказка, а таблица в поле оформлена теми же размерами, что в сообщении.**

## Коммиты

| Задача | Коммит | Что сделано |
|--------|--------|-------------|
| 1 (RED) | 2a862fcd | кейсы и мутанты гейта check-chat-send |
| 1 (GREEN) | 3c111b67 | ветка inTable в политике, проводка в Editor и Composer, подсказка |
| 2 | 3ffd0a4f | стили таблицы в поле ввода |

## Gates

Прогнаны после последней правки кода, все зелёные:

- `pnpm --dir ui lint`, `pnpm --dir ui exec svelte-check --threshold error` (0/0)
- `pnpm --dir link-ui lint`, `pnpm --dir link-ui svelte-check` (0/0)
- `pnpm --dir ui build`, `pnpm --dir link-ui build`; в `ui/dist` есть правило с `.selectedCell`
- `check-chat-send.mjs --selftest` и обычный прогон под Node 20.11.0

Rust не менялся, cargo-гейты не запускались.

## Deviations from Plan

**1. [Rule 1] Гейт S16 не переживал перенос строки в вызове composerHint.** Регулярное выражение в check-chat-send.mjs теперь допускает пробелы перед `{` (коммит 3c111b67).

**2. Composer.svelte: подсказка таблицы и в режиме правки.** План этого не оговаривал; UI-SPEC §2.3 ставит её сразу после подсказки списка. В режиме правки текст говорит «отправить», хотя Ctrl+Enter сохраняет правку.

## Проверить живьём (НЕ наблюдалось)

Чекпоинтов в плане нет, автоодобрений не было. Приложение не запускалось: поведение редактора и вид проверены только гейтами и сборкой. Проверить в браузерном Trackly и в Link:

1. Курсор в ячейке, панель «Aa» закрыта и открыта: Enter даёт новый абзац в ячейке, сообщение не уходит.
2. Ctrl+Enter (на macOS ⌘+Enter) из ячейки отправляет сообщение.
3. Shift+Enter в ячейке даёт перенос строки; в списке внутри ячейки Enter даёт новый пункт.
4. Под полем подсказка про Tab и Ctrl+Enter; после выхода из таблицы — прежняя.
5. Таблица из 8–10 столбцов прокручивается вбок внутри поля, ячейки не уже 80px, справа жёлоб 36px.
6. Заголовок на подложке, выделение нескольких ячеек видно (светлая и тёмная темы), длинный текст переносится, ячейка не шире 320px.

## Self-Check

PASSED: четыре изменённых файла на месте, коммиты 2a862fcd, 3c111b67, 3ffd0a4f есть в истории.
