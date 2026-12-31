---
phase: 57-link-requests
plan: 14
subsystem: packages
tags: [requests, chat, unread, gates]
requires: ["57-13"]
provides:
  - "@trackly/requests/chat/requestThreadStore.svelte: стор открытого чата заявки"
  - "@trackly/requests/chat/unreadStore.svelte: непрочитанное, заглушение, requestBadges, unreadRequestCount"
affects: [57-16, 57-18, 57-22, 57-24, 57-29, 57-30]
tech-stack:
  added: []
  patterns:
    - "Тост из пакета заявок - только getRequestsHost().toast"
key-files:
  created:
    - packages/requests/src/chat/requestThreadStore.svelte.ts
    - packages/requests/src/chat/unreadStore.svelte.ts
  modified:
    - ui/scripts/check-unread-store-behavior.mjs
    - ui/scripts/check-user-scoped-reset.mjs
key-decisions:
  - "unreadRequestCount вызывает unreadConvCount пакета чата, а не повторяет правило"
  - "byRequest хранит и строки с count 0; числа значков Trackly считаются только по count"
  - "request_removed убирает запись сразу, не дожидаясь ответа сервера"
requirements-completed: []
completed: 2026-12-31
---

# Phase 57 Plan 14: Сторы чата заявки и непрочитанного Summary

**Стор открытого чата и стор непрочитанного лежат в `@trackly/requests` и не зависят от Trackly; счёт заявок идёт по тому же правилу, что счёт бесед.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `e4430e70` | переезд двух сторов, тост через хост, `requestBadges`, `unreadRequestCount` |
| 2 | `466dbf88` | гейты читают пакет, новые случаи и мутанты |

## Результаты проверок

- `pnpm --dir ui lint:pool`: 306 из 306, 588 с.
- `pnpm --dir link-ui lint` зелёный.
- `svelte-check`: `ui` (1665 файлов) и `link-ui` (611) - 0 ошибок, 0 предупреждений.
- `vite build` в `ui` и `link-ui` проходит.
- `check-unread-store-behavior`: 30 мутантов, все пойманы.
- `rg "stores/toast" packages/requests/src` пусто, копий сторов в `ui/src` нет.

## Новые случаи `check-unread-store-behavior`

| Случай | Что держит |
|---|---|
| U4 | реакция перечитывает сводку, черновик нет (прежнее ожидание по реакции заменено) |
| U6 | отложенное перечитывание прежнего пользователя снято |
| U11-U15 | заглушённая, заглушённая с упоминанием, открытая, одна реакция, одна реакция у заглушённой |
| U16 | 16 сочетаний полей при каждой открытой заявке: итог равен `unreadConvCount` |
| U17 | `requestBadges` |
| U18 | удалённая заявка уходит сразу, поздний ответ её не возвращает |

Откат заглушения при ошибке (U5) и поздний ответ после смены пользователя (U6) гейт держал и раньше.

## Ручная порча

Гейт запускался без `--selftest`, после каждой порчи файл возвращён.

| Гейт | Файл | Порча | Красное |
|---|---|---|---|
| `check-unread-store-behavior` | `unreadStore` | сообщения не считаются | U16 |
| `check-request-access` | `unreadStore` | нет `access_changed`; нет `request_removed` | G; G |
| `check-request-chat-frames` | `requestThreadStore` | чужие кадры приняты; поздний ответ прежней заявки принят | S1; S2 |
| `check-request-chat-frames` | `requestsHost.ts` | тост не доходит до kit | S6 |
| `check-request-chat-tab` | `unreadStore` | `unreadFor` отдаёт другое поле | падение: нет кнопки «Чат, непрочитанных: 5» |
| `check-chat-ui` | `unreadStore` | `mutedRequestIds` не читается | C6 |
| `check-request-notify` | `unreadStore` | ресинк показывает тост | E2, R1 |
| `check-employee-api` | `requestThreadStore` | неизвестный метод `requestChat` | 1 нарушение |
| `check-chat-moderation` | `ForeignFeed.svelte` | импорт `requestThreadStore` | M29 |
| `check-user-scoped-reset` | `unreadStore`; `requestThreadStore` | нет регистрации сброса | A; A |
| `check-gate-coverage` | `unreadStore` | файл убран | C1, C2, C5, C7 |
| `check-avatar-ui`, `check-employee-status-toast` | `EmployeeLayout.svelte` | несуществующий модуль | падение |
| `check-my-requests-compact` | `RequestListRow.svelte` | несуществующий модуль | падение |

Последние три гейта стор не исполняют: у них заглушка, порча показывает только, что она стоит на нужном пути.

## Изменения, заметные Trackly

Числа значков прежние. Отличий два:

- событие реакции вызывает перечитывание сводки (требование плана), то есть чуть больше запросов;
- у удалённой заявки счётчик пропадает сразу, а не после ответа сервера.

## Deviations from Plan

- **`check-user-scoped-reset`** не считал `requestChatApi` обращением к API, поэтому сторы чата заявки не проверял и до переезда. Правило расширено на обёртки пакета заявок, добавлены 3 фикстуры.
- **`check-request-chat-frames` и `check-request-notify`** ставят настоящий адаптер `requestsHost.ts`.
- **U1:** проверка «строки с нулём нет в `byRequest`» заменена на «счётчик заявки 0»: строки с упоминанием или реакцией теперь хранятся.
- Не потребовали правок, прогнаны, зелёные: `check-request-investigation`, `check-request-flow`, `check-employee-tabs`, `check-employee-api`.
- `pinned.chat-ui` в baseline и `snapshot-gate-coverage.mjs`: путь стора заменён, число файлов прежнее.
- На коммите 1 типы зелёные, но гейты со старыми путями красные; исправлено во втором.
- `lint:pool` запущен отдельным процессом: он дольше предела одной команды. Конца дождались.

## Не проверено

- Живой запуск Trackly и Link; одновременная работа заглушения в двух приложениях.
- `check-user-scoped-reset` видит обёртки API только в `$lib/api`, файлах `api` и пакете заявок. Разовый поиск нашёл модули с состоянием и вызовами сервера без `registerUserScopedReset`: `foreignFeedStore` и `modeStore` в `chatmod`, `chatHost`, `chatNotify`, `sessionAccess` в `ui`, `chatHost` и `notifyBridge` в `link-ui`. Есть ли у них свой сброс, не разбирал.

## Для следующих планов

- `unreadRequestCount(openRequestId)` - число для вкладки и значка Link; `requestsWithUnread` - прежний счётчик меню Trackly, он считает и заглушённые.
- `requestBadges(id)`: `{ count, mention, reaction, muted }`. Полная строка с `lastSeq`, `lastAuditId`, `requestType`, `involved` - в `unreadStore.byRequest[id]`, `maxAuditId` - в сторе.
- `isMuted` берётся из `mutedIds`, а не из `byRequest`: заглушённая заявка без непрочитанного строки может не иметь.
- До первого тоста нужен `setRequestsHost`, иначе `getRequestsHost()` бросит ошибку. Подписку `startUnreadRealtime()` Link должен запустить сам.
- LRQ-01, LRQ-05 и RCH-07 остаются Pending: экранов в Link ещё нет.

## Self-Check: PASSED

Файлы и два коммита из этого документа на месте.
