---
phase: 56-request-chat-im
plan: 22
subsystem: ui
tags: [chat, requests, feed, read-tracking, events, gate]
requires:
  - phase: 56-40
    provides: "сторы чата находят беседу вне списка"
  - phase: 56-20
    provides: "toThreadEvents, ThreadEvent.key"
provides:
  - "mergeEvents, inWindow, isUnreadEvent, firstUnreadAuditId (policies/threadEvents.ts)"
  - "stores/threadEvents.svelte.ts: setThreadEvents, clearThreadEvents, eventsOf, jumpToEvent"
  - "startTracking(id, seq, { onreadevents })"
  - "Feed: events, dividerLabel, emptyState, ariaLabel, onfile, onrequest"
  - "extendToTime (messages.svelte.ts), isOutsideList (openContext.svelte.ts)"
  - "гейт check-thread-events"
affects: [56-25, 56-26, 56-28, 56-33]
tech-stack:
  added: []
  patterns:
    - "Номера событий и сообщений ведутся раздельно: свой атрибут, своя Map, свой пакетировщик"
key-files:
  created:
    - packages/chat/src/policies/threadEvents.ts
    - packages/chat/src/stores/threadEvents.svelte.ts
    - ui/scripts/check-thread-events.mjs
  modified:
    - packages/chat/src/policies/feed.ts
    - packages/chat/src/readObserver.ts
    - packages/chat/src/stores/readTracker.svelte.ts
    - packages/chat/src/stores/messages.svelte.ts
    - packages/chat/src/stores/openContext.svelte.ts
    - packages/chat/src/stores/reactionSeen.svelte.ts
    - packages/chat/src/stores/mentionSeen.svelte.ts
    - packages/chat/src/components/Feed.svelte
    - packages/chat/src/components/NewDivider.svelte
    - packages/chat/src/components/JumpButtons.svelte
    - ui/scripts/check-chat-read-policy.mjs
    - ui/scripts/check-chat-read-tracker.mjs
    - ui/scripts/check-chat-open-context.mjs
    - ui/package.json
key-decisions:
  - "onreadevents передаётся в startTracking и живёт вместе с отслеживанием: просмотренное при уходе получает обработчик своей заявки"
  - "Догрузка к событию копит страницы в стороне и вливает их разом: при сбое лента не меняется"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 22: события в ленте Summary

**События заявки стоят в ленте среди сообщений по времени, читаются по видимости отдельным от сообщений курсором, попадают под разделитель «Новое» и открываются переходом с догрузкой.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `39bb914a` | `mergeEvents`, разделитель по событиям, гейт `check-thread-events` |
| 2 | `2dee4492` | наблюдатель, трекер, стор событий, `Feed`, `jumpToEvent` |
| 2 | `ed0880a2` | порядок строк в сбросе ленты: на него опирается мутант `check-chat-search` |
| доп. | `2c9118e9` | просмотр в заявке не перечитывает `im_list` |

## Проверки

- `check-thread-events`: зелёный, 9 мутантов пойманы (E1-E8 из плана и ещё один на разделитель).
- `check-chat-read-policy`: зелёный, 25 мутантов (14 новых, [R5]-[R8]). Оба кейса плана есть: событие 500 не двигает курсор сообщений; при неактивном окне `onreadevents` не вызван, после возврата вызван один раз с максимумом.
- `check-chat-open-context`: 23 мутанта (4 новых, [O16]).
- `check-chat-feed`: ожидания не менялись, 28 мутантов.
- Все `check-chat-*`, кроме `editor-schema` и `table`, и ещё 10 гейтов (всего 54), в обеих формах, где есть `--selftest`: 53 зелёные сразу, `check-chat-search` - после `ed0880a2`.
- Под Node 20.11.0 с `--selftest`: `check-thread-events`, `check-chat-read-policy`, `check-chat-read-tracker`, `check-chat-open-context`.
- `svelte-check` `ui` и `link-ui`: 0 ошибок и предупреждений. eslint, prettier, `link-ui lint`, сборка обоих приложений: чисто.

## Deviations from Plan

1. **Решение оркестратора, вне плана:** `reactionSeen` и `mentionSeen` после просмотра звали `scheduleRefresh` -> `im_list`. В десктопе этой команды нет, вызов ставил `chatConversations.error`. Для беседы, открытой вне списка, вызова больше нет, в том числе при уходе из ленты. Обычные беседы работают по-прежнему. Закреплено в `check-chat-open-context` [O16].
2. **`messages.svelte.ts` не в списке плана:** там появилась `extendToTime`. Запроса истории по времени у сервера нет, поэтому страницы берутся подряд от края окна.
3. **`Feed` получил `onfile` и `onrequest`:** без них имя файла и номер заявки в событии были бы простым текстом.
4. **[Rule 1] `readObserver`:** переставленная в DOM строка больше не считается ушедшей с экрана: IntersectionObserver не сообщил бы о ней снова, и она осталась бы непрочитанной. Гейта на это нет.
5. **`check-chat-read-tracker`:** у трёх мутантов обновлены якоря, потому что решение «прочитано» вынесено в функцию `ripe`. Проверки и ожидания прежние.
6. **`gate-coverage.baseline.json` не менялся:** новый гейт работает на `_rune-harness.mjs`, строка в baseline ему не нужна.
7. **Пустая лента заявки:** вместо «Это начало вашего диалога» под событиями стоит «Сообщений пока нет». Вторую строку («Напишите, если нужно…») показывает `emptyState`: она зависит от того, открыта ли заявка.

## Для следующих планов

- **25:** порядок открытия: `setOpenContext` -> `setThreadEvents(id, events, readAuditId)` -> `openConversation` -> `startTracking(id, seq, { onreadevents })`. Без `setThreadEvents` до `startTracking` событие не попадёт под «Новое». При закрытии сначала `stopTracking`, затем `clearThreadEvents` и `clearOpenContext`.
- **25:** в `Feed` передавать `events` тем же списком, `dividerLabel="Новое"`, `ariaLabel`, `emptyState` с обеими строками. `jumpToEvent(key)` импортируется из стора; `false` - повод для тоста. Тексты загрузки и ошибки в `Feed` пока чатовые («Не удалось загрузить сообщения.»), по UI-SPEC §8 в заявке они другие.
- **26:** `onreadevents` обязан помнить номер своей заявки: последний вызов приходит уже при уходе из неё. Если вернуть промис, сетевая ошибка повторится сама. На новые события звать `setThreadEvents` снова: курсор назад не пойдёт.
- **26:** после просмотра реакции или упоминания сводка заявки сама не обновляется, её перечитывает `requestThreadStore` по кадру.
- **33:** `mergeEvents(buildFeed(...), events, { hasOlder, hasNewer })` сторов не читает, для ленты расследования годится как есть.
- Вызов `noteMentionConfirmed` в `Feed` сохранён.

## Не проверено

- Живое приложение и Link: ленту с событиями ещё никто не открывает (план 25). Вид, прокрутка к событию, подсветка, фокус и счётчик «↓» проверены только типами и сборкой.
- Полный `pnpm lint` (план 36). Rust не менялся, cargo не запускался.
- RCH-01, RCH-05 и RCH-08 не отмечены Complete: ими заняты следующие планы.

## Self-Check: PASSED

Три созданных файла и четыре коммита на месте.
