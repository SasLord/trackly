---
phase: 49-rich-editor
plan: 19
subsystem: chat-editor
tags: [gap-closure, G-2, enter-mode, composer-hint]
requires: []
provides: [режим Enter по панели «Aa», акцентная подсказка, гейт S16]
affects: [packages/chat, ui/scripts/check-chat-send.mjs]
key-files:
  modified:
    - packages/chat/src/policies/composerKeys.ts
    - packages/chat/src/editor/Editor.svelte
    - packages/chat/src/components/Composer.svelte
    - ui/scripts/check-chat-send.mjs
decisions:
  - "Режим Enter определяет только панель «Aa» (решение пользователя G-2); положение курсора влияет лишь на Shift+Enter"
metrics:
  completed: 2026-12-11
  tasks: 3
requirements: [RTE-02]
---

# Phase 49 Plan 19: режим Enter привязан к панели «Aa» (G-2)

Панель «Aa» открыта: Enter = новая строка, Ctrl/⌘+Enter = отправка. Панель закрыта: Enter отправляет везде (абзац, список, код); Shift+Enter даёт новый пункт в списке и перевод строки в коде. Подсказка под полем акцентная только при открытой панели без списка подсказок.

## Что сделано

1. `composerKeys.ts`: контекст получил `toolbarOpen`; добавлены действия `newlineInCode` и `splitItem`; `composerHint` и новая `hintAccent` зависят от панели, а не от курсора. Гейт `check-chat-send` получил таблицу истинности (2 режима x 3 блока x 4 клавиши, плюс IME и подсказки) и 4 новых мутанта. Коммит 11d3b785.
2. `Editor.svelte`: в политику передаётся живое `toolbarOpen`; исполняются `newlineInCode` и `splitListItem('listItem')`. Коммит 84058717.
3. `Composer.svelte`: подсказка с `class:accent` и стилем `.hint.accent` (`--lk-accent-text`). В гейт добавлен текстовый S16 (проводка) и 2 мутанта. Коммит 1f6fcbe4.

## Проверки

`check-chat-send` (обычный и `--selftest`, 42 мутанта красные), `pnpm --dir ui lint`, `svelte-check` (0 ошибок), `build`, privacy `--hashes` прошли.

## Deviations from Plan

- [Rule 3] Prettier переписал `class:accent={accent}` в короткую форму; регэксп S16 и мутант приняли обе формы.
- [Rule 3] S16 читает исходники с учётом `overrides` гейта, иначе мутанты проводки не обнаруживались.

## Ограничения

Гейт проверяет проводку; живое поведение Enter, IME и раскладок закрывает UAT-план 49-23. Узлом `ed.commands.splitListItem` вне IME-композиции проверено только типами.

## Self-Check: PASSED
