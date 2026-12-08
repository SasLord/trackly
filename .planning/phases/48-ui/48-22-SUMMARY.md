---
phase: 48-ui
plan: 22
subsystem: chat-ui
tags: [chat, feed, scroll, message-group, gate]
requires: [48-21]
provides:
  - "policies/scroll.ts: anchorScrollTop({prevScrollHeight, prevScrollTop, newScrollHeight}), isNearBottom(metrics, tolerancePx = NEAR_BOTTOM_PX), NEAR_BOTTOM_PX = 40"
  - "policies/dates.ts: fullDateTitle(tsSec) -> «3 декабря 2026, 14:32»"
  - "components: MessageGroup, DayDivider, NewDivider, SystemRow, PendingMessage, JumpButtons, Feed"
key-files:
  created:
    - packages/chat/src/policies/scroll.ts
    - packages/chat/src/components/MessageGroup.svelte
    - packages/chat/src/components/DayDivider.svelte
    - packages/chat/src/components/NewDivider.svelte
    - packages/chat/src/components/SystemRow.svelte
    - packages/chat/src/components/PendingMessage.svelte
    - packages/chat/src/components/JumpButtons.svelte
    - packages/chat/src/components/Feed.svelte
  modified:
    - packages/chat/src/policies/dates.ts
    - ui/scripts/check-chat-feed.mjs
    - ui/scripts/check-chat-preview.mjs
    - ui/scripts/fixtures/chat-feed/cases.json
    - ui/scripts/fixtures/chat-preview/cases.json
requirements: [CHT-08, CHT-09]
metrics:
  completed: 2026-12-08
---

# Phase 48 Plan 22: Лента беседы Summary

Компоненты ленты по §7.1-§7.5 и §7.12 и контейнер `Feed` с прокруткой, ручным якорением при подгрузке вверх, переходами и наблюдателем прочтения.

## Что сделано

- `scroll.ts`: чистые `anchorScrollTop` (прежняя позиция плюс прирост высоты) и `isNearBottom` (допуск 40 px). `fullDateTitle` лежит в `dates.ts` и идёт в `title` времени.
- `MessageGroup`: аватар и ФИО один раз на группу (ФИО только в комнате у чужих, `showAuthor`), мета со временем на каждом сообщении, ✓ и ✓✓ через `ownTick`, `data-seq` у всех сообщений. Текст выводится текстовым узлом в `white-space: pre-wrap`. «Свои»: черта `--lk-own-bar` в направлении А, подложка `--lk-own` в Б и В (по `.lk-root[data-dir]`).
- `DayDivider` (sticky), `NewDivider` (id `lk-chat-new-divider`), `SystemRow` (по центру, `data-seq`, время в `title`), `PendingMessage` («Отправляется…» с часами, «Не отправлено» с «Повторить» и «Удалить» через стор `pending`), `JumpButtons` («К непрочитанным» и «↓» со счётчиком).
- `Feed`: `overflow-anchor: none`, разделитель по `chatRead.dividerSeq` (`placeNewDivider(base, dividerSeq - 1)`), открытие на разделителе в верхней трети или внизу, подгрузка вверх при `scrollTop < 120` с якорением, дочитывание вниз у низа, автопрокрутка вниз только если лента была у низа (иначе растёт счётчик на «↓»; своё и только что отправленное прокручивает всегда), состояния §7.12, `attachReadObserver(listEl, readTrackerApi)` в `onMount`. Записи в `$state` из `$effect` стоят внутри `untrack`.
- Гейты: `check-chat-feed` получил кейсы S1 и S2 по настоящему `scroll.ts` и 3 мутанта (знак якоря, допуск 40 -> 4, строгое сравнение), всего 11; `check-chat-preview` получил D4 (`fullDateTitle`) и мутант «без года», всего 9. Оба зелёные и под Node 20.11.0 с TZ=UTC.

## Deviations from Plan

- Иконки «часы» в наборе ДС нет, поэтому в `PendingMessage` часы нарисованы встроенным `<svg>` (12 px, штрих 1.5). Набор `icons.ts` не менялся.
- `JumpButtons.svelte` попал в коммит Задачи 1 вместе с остальными элементами (по файлам плана он относился к Задаче 2).
- Для «Написать» в состоянии «Нет выбранной беседы» у `Feed` есть необязательный `oncompose`; «Повторить» первой загрузки идёт через `onretry`.

## Не проверено (UNVERIFIED)

Рендер, прокрутка, якорение, наблюдатель и IntersectionObserver в настоящем webview не запускались: svelte-check, lint, build и гейты не видят рантайм-ошибок рун. Живая проверка в Плане 33.

## Для следующих планов

- `Feed` props: `conversation: ImConversation | null`, `onretry?`, `oncompose?`. Открытие беседы (`await openConversation(id)`, затем `startTracking(id, chatMessages.readSeqAtOpen)`) делает ChatShell (48-23) до показа ленты; при смене беседы лучше пересоздавать `Feed` по `{#key conversation.id}` либо полагаться на его сброс по `conversation.id`.
- ChatShell должен остановить отслеживание (`stopTracking()`, `closeConversation()`) при закрытии. Лента отдаёт высоту `100%`: родитель обязан дать `min-height: 0` и ограниченную высоту.
- Лента сама не рисует шапку, плашку закреплённого и редактор.

## Self-Check: PASSED

- коммиты 3a8d36a7, d5adeaeb на месте; `pnpm --dir ui lint`, svelte-check, `pnpm --dir ui build`, check-workspace-boundaries, check-gate-coverage, check-lint-selftest-wiring, check-privacy зелёные.
- `grep "{@html\|var(--tr-"` по `packages/chat/src/components` пусто.
