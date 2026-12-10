---
phase: 49-rich-editor
plan: 11
subsystem: chat-editor
tags: [svelte5, emoji, chat, rte-07]
requires: [49-03, 49-08]
provides:
  - "chatEmojiRecent / loadEmojiRecent / useEmoji (серверный список «Часто используемых»)"
  - "bumpRecent / RECENT_MAX (чистая политика)"
  - "EmojiPicker.svelte (окно эмодзи 352x384)"
affects: [49-14]
tech-stack:
  added: []
  patterns: ["серверный источник истины + оптимистичный bump", "registerUserScopedReset + поколение против гонок смены пользователя"]
key-files:
  created:
    - packages/chat/src/policies/emojiRecent.ts
    - packages/chat/src/stores/emojiRecent.svelte.ts
    - packages/chat/src/editor/EmojiPicker.svelte
  modified:
    - packages/chat/src/types.ts
    - ui/scripts/check-chat-emoji.mjs
key-decisions:
  - "Иконки вкладок-категорий — картинки Twemoji из набора (эмодзи-представители), а не иконки link-design"
  - "Вкладка по умолчанию: «Часто используемые», если список непуст, иначе «Смайлики и люди» (derived, без записи состояния из $effect)"
requirements-completed: [RTE-07]
duration: 25min
completed: 2026-12-10
---

# Phase 49 Plan 11: окно эмодзи и серверный список «Часто используемых» Summary

Окно эмодзи с русским поиском по набору Twemoji и списком «Часто используемых», который живёт на сервере (im_emoji_recent_list / im_emoji_use) и сбрасывается при смене пользователя.

## Что сделано

- Task 1 (9d3f55d9): `bumpRecent` (поднятие, без дубля, предел 24), стор `emojiRecent.svelte.ts` без localStorage, оптимистичный bump с заменой списка ответом сервера, сброс по `registerUserScopedReset`, токен поколения против запоздавших ответов, подписка на ресинк. Гейт `check-chat-emoji`: кейсы R1 и три мутанта (дубль, обрезка, перестановка обрезки до вставки); итого 14 мутантов красные.
- Task 2: `EmojiPicker.svelte` по UI-SPEC §9.6: поиск «Найти эмодзи», 7 вкладок 32px, сетка 8 колонок по 36px, эмодзи 28px, подпись названия, стрелки/Enter/Esc, «Таких эмодзи нет», фокус в поиск при открытии и возврат вызывающему при закрытии. Оттенков кожи нет (D-15), только токены `--lk-*`, без `{@html}`.

## Deviations from Plan

None по существу. Размер бандла: ленивая загрузка набора эмодзи (замечание плана 49-08, +135 КБ) не делалась: окно подключает статический `emojiSet`, который уже нужен редактору (конверсия, подсказка «:»), поэтому отложенный импорт здесь не даёт выигрыша; решать при монтировании в Composer (план 14).

## Known Stubs

Нет. Окно не смонтировано в Composer намеренно (план 14); проверка в живом приложении — UAT плана 17.

## Self-Check: PASSED
