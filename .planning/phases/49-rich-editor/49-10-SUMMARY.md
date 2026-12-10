---
phase: 49-rich-editor
plan: 10
subsystem: chat-editor
tags: [tiptap, suggestion, mention, emoji, ime]
requires: [49-07, 49-08]
provides:
  - filterMentionItems (политика списка @)
  - mentionSuggestExtension / openMentionList
  - EmojiSuggest, EmojiAutoReplace, EmojiSystem
affects: [49-14]
tech-stack:
  added: []
  patterns: [чистая политика + тонкое расширение TipTap, мутационный гейт по реальному исходнику]
key-files:
  created:
    - packages/chat/src/policies/mentionList.ts
    - packages/chat/src/editor/extensions/mentionSuggest.ts
    - packages/chat/src/editor/extensions/emojiSuggest.ts
    - packages/chat/src/editor/extensions/emojiAutoReplace.ts
    - packages/chat/src/editor/extensions/emojiSystem.ts
  modified:
    - ui/scripts/check-chat-editor-schema.mjs
decisions:
  - "Часть C гейта check-chat-editor-schema: кейсы filterMentionItems и 6 мутантов реального mentionList.ts"
  - "Новые расширения не входят в граф импортов schema.ts: в Editor их собирает план 14"
metrics:
  tasks: 3
requirements: [RTE-05, RTE-07]
---

# Phase 49 Plan 10: быстрый ввод (@, «:», смайлики, системные эмодзи) Summary

Расширения быстрого ввода на общей политике: список @ только из активных участников комнаты, «:»-подсказка эмодзи, автозамена смайликов через InputRule и конверсия системных эмодзи в узлы Twemoji.

## Что сделано

- **mentionList.ts** (чистая политика): «@все» первой строкой только при canMentionAll и подходящем запросе; участники left/disabled исключены; поиск по подстроке без учёта регистра и ё; лимит 6 после фильтра; константа «Нет такого участника».
- **mentionSuggest.ts**: `mentionSuggestExtension({enabled, ...})` возвращает null для диалога (D-20); вставка узла mention без диалогов (D-21), подпись из текущего списка участников (D-22); `openMentionList(editor)` для кнопки «@»; keydown молчит при IME (composing, isComposing, 229).
- **emojiSuggest.ts**: «:» + 2 буквы, префикс только пробел/начало строки, правило из shouldOpenColonSuggest, поиск searchEmoji, колбэк onUse.
- **emojiAutoReplace.ts**: InputRule поверх emoticonAt (своей таблицы нет), undoable, молчит при композиции.
- **emojiSystem.ts**: appendTransaction + transformPasted через convertSystemEmoji; метка собственных транзакций против цикла; при композиции/IME-клавише конверсия откладывается, после compositionend обходится текстовый блок с курсором; код-блоки и code-метка не трогаются; эмодзи вне набора остаются текстом (D-17).
- **Гейт**: часть C в check-chat-editor-schema.mjs (кейсы + 6 мутантов); selftest 26 мутантов, зелёный под Node 24 и 20.11.0.

## Deviations from Plan

**1. [Rule 3 - Blocking] Команда проверки eslint из плана неприменима**
- Найдено: `eslint ../packages/chat/src/editor` отвечает «all files ignored» (пакеты линтуются через `pnpm --dir ui lint`).
- Исправление: проверка выполнена полным `pnpm --dir ui lint` и `svelte-check` (он включает packages/chat, проверено пробным файлом с ошибкой типа).

**2. allowedPrefixes без null**
- TipTap принимает `string[]`; начало строки уже разрешено самой библиотекой (`\0` в регулярном выражении), поэтому указаны `[' ', '\n']`.

Поведение в DOM/IME (окно, Ctrl+Z, Win+.) не проверялось: по плану это UAT (план 14+).

## Known Stubs

Нет. Расширения не подключены к Editor: сборка в плане 14.

## Self-Check: PASSED
