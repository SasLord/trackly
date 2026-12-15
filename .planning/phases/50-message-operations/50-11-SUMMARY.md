---
phase: 50-message-operations
plan: 11
subsystem: chat-ui
tags: [reactions, popover, chips, policy, gate]
requires: [50-08, 50-09]
provides:
  - "reactionPolicy.ts: popoverEmojis, chipAction, isMine, canReact, STARTER_EMOJI"
  - "reactions.svelte.ts: react() поверх im_react"
  - "ReactionPopover, ReactionChips, кнопка «☺+» в MessageGroup, облачко над контекстным меню"
affects: [50-19]
key-files:
  created:
    - packages/chat/src/policies/reactionPolicy.ts
    - packages/chat/src/stores/reactions.svelte.ts
    - packages/chat/src/components/ReactionPopover.svelte
    - packages/chat/src/components/ReactionChips.svelte
    - ui/scripts/check-chat-reactions.mjs
    - ui/scripts/fixtures/chat-reactions/cases.json
  modified:
    - packages/chat/src/components/MessageContextMenu.svelte
    - packages/chat/src/components/MessageGroup.svelte
    - packages/chat/src/editor/EmojiPicker.svelte
    - ui/package.json
key-decisions:
  - "Выбор эмодзи в облачке переключает: своя реакция снимается, иначе ставится (чип делает то же самое)"
  - "EmojiPicker получил необязательный prop countUse (по умолчанию true); облачко передаёт false, чтобы реакция не учитывалась дважды (picker сам звал im_emoji_use, а сервер уже учитывает реакцию)"
  - "Облачко в режиме меню перехватывает mousedown в capture-фазе окна (stopPropagation + preventDefault на кнопках): иначе LkMenu закрылся бы по «клику вне» до самого щелчка"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 11: Клиентские реакции Summary

Реакции ставятся из облачка над контекстным меню и из кнопки «☺+» при наведении, чипы под сообщением присоединяют и снимают; всё идёт через идемпотентный im_react.

## Задачи и коммиты

| Задача | Коммит |
|---|---|
| 1. Политика, store, гейт check-chat-reactions | 4d88b8b6 |
| 2. Облачко, «☺+», чипы, подключение к меню | dcb812ac |

## Что сделано

- **Политика**: облачко ровно из шести эмодзи (частые первыми, добор стартовым набором 👍 ❤️ 😂 😮 😢 🙏 без повторов, ❤ и ❤️ считаются одним); `canReact` ложно в read-only, у удалённого, неотправленного и нетекстового.
- **Store**: `react()` зовёт `im_react`, ответ вливает `ingestLocal`; при `present=true` поднимает эмодзи в «частых» локально и перечитывает список, `im_emoji_use` не зовёт (D-12). Молчаливое снятие старейшей на сервере тоста не даёт (D-14); ошибка даёт один тост.
- **Гейт** `check-chat-reactions` (в `pnpm lint`): сценарии R1..R7 на настоящих политике и store, 13 мутантов, все обнаружены.
- **UI**: `ReactionPopover` (два режима: над меню и у кнопки «☺+»; «+» открывает EmojiPicker Фазы 49), `ReactionChips` (button, aria-pressed, aria-label «Реакция {эмодзи}, {n}», в read-only отключены), «☺+» левее «Ответить» по тому же hover-правилу. Без `{@html}`, эмодзи картинкой Twemoji либо текстом.

## Проверки

- `node ui/scripts/check-chat-reactions.mjs --selftest` и без аргумента: зелёные.
- `pnpm --dir ui lint`: EXIT=0 целиком (включая check-lint-selftest-wiring, check-focus-outline, check-privacy).
- `pnpm --dir ui exec svelte-check`: 0 ошибок, 0 предупреждений (отдельно).
- `pnpm --dir ui build` отдельно не прогонялся.

## Deviations from Plan

**1. [Rule 1 - Bug] Двойной учёт «Часто используемых».** EmojiPicker сам вызывает `im_emoji_use` при выборе, а сервер учитывает реакцию сам. Добавлен prop `countUse` (файл вне files_modified), облачко передаёт `false`.

**2. [Rule 3 - Blocking] Lint.** `DOMRect` не объявлен в globals eslint: якорь облачка типизирован структурно `{left, top, bottom}`; `.pop:focus` получил `box-shadow` (check-focus-outline).

**3. Критерий `grep -c "check-chat-reactions.mjs" ui/package.json` >= 2.** Скрипт lint одной строкой, счётчик строк даёт 1; оба вызова (selftest и основной) в строке есть, подключение подтверждает check-lint-selftest-wiring.

**4. Переключение вместо present=true.** План говорил `present=true` для «+»; реализован toggle по `isMine` для всех выборов в облачке (повторный выбор своей реакции снимает её).

## Known Stubs

Нет.

## Pending human verification

Живая проверка в приложении (UAT плана 19); svelte-check/eslint/build не ловят рантайм-ошибки рун:
- Правый клик по сообщению: над меню облачко из шести эмодзи, мои реакции подсвечены; щелчок по эмодзи ставит реакцию и закрывает всё; меню не закрывается до щелчка.
- «+» в облачке открывает окно эмодзи; выбор ставит реакцию; «Часто используемые» растут на единицу, не на две.
- Кнопка «☺+» при наведении слева от «Ответить» (расширение макета UI-SPEC §7.9, D-13 — показать пользователю), открывает то же облачко с фокусом на первом эмодзи, Esc закрывает и возвращает фокус.
- Чип чужой реакции присоединяет, свой снимает; четвёртая реакция молча снимает старейшую, без тоста.
- Read-only беседа и удалённое сообщение: нет облачка, нет «☺+»; чипы не реагируют.
- Расположение облачка у краёв окна и над меню у нижнего края (переворот под меню).
- Десктоп и LAN-браузер (после `pnpm --dir ui build`).

## Threat Flags

Нет новой поверхности сверх threat_model (T-50-33 закрыт: без `{@html}`, эмодзи картинкой из набора или текстом).

## Self-Check: PASSED

Коммиты 4d88b8b6, dcb812ac и созданные файлы существуют.
