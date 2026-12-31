---
phase: 57-link-requests
plan: 13
subsystem: packages
tags: [requests, refactor, gates]
requires: ["57-12"]
provides:
  - "@trackly/requests/api: requests, repairs, requestsFeed, requestsSearch"
  - "@trackly/requests: requestsAccess, requestTarget (ссылка и разбор), labels, shape"
  - "@trackly/requests/chat: stateBar, threadEvent, requestChatApi"
  - "гейт check-requests-api"
affects: [57-14, 57-15, 57-16, 57-17, 57-28]
tech-stack:
  added: []
  patterns:
    - "Проверка формы ответа - expectShape из shape.ts; имя команды остаётся литералом у вызова"
key-files:
  created:
    - packages/requests/src/requestTarget.ts
    - packages/requests/src/labels.ts
    - packages/requests/src/shape.ts
    - ui/scripts/check-requests-api.mjs
  modified:
    - packages/requests/src/api.ts
    - packages/requests/src/chat/requestChatApi.ts
    - ui/scripts/check-employee-api.mjs
    - ui/scripts/check-chat-moderation.mjs
key-decisions:
  - "Битая строка ленты делает ошибкой весь ответ, а не пропускается"
  - "Модерация не берёт из пакета заявок ничего, кроме stateBar и threadEvent, даже типы"
requirements-completed: []
completed: 2026-12-31
---

# Phase 57 Plan 13: Переезд вызовов и правил Summary

**Вызовы заявок, правила доступа, полоса состояния и события чата лежат в `@trackly/requests` и не зависят от Trackly; переход роутером и ремонтные блокировки остались в приложении.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `dcdce0a5` | импорты отвязаны от приложения, `requestTarget` и `repairLocks` разделены |
| 2 | `e6044e50` | переезд пяти файлов, лента, поиск, поля непрочитанного |
| 3 | `e81fa953` | гейты и новый `check-requests-api` |

## Результаты проверок

- `pnpm --dir ui lint:pool`: 306 из 306, 588 с. До задачи 3 было 18 красных из 304: 17 из-за старых путей и заглушек, один prettier.
- `pnpm --dir link-ui lint` зелёный.
- `svelte-check`: `ui` (1665 файлов) и `link-ui` (611) - 0 ошибок, 0 предупреждений.
- Оба поиска из критериев приёмки (старые импорты в `ui/src`, `bindings`, `$lib` и роутер в пакете) пусты.
- `check-employee-api`: 96 файлов и 90 вызовов (до плана вызовов тоже 90), пороги прежние.

## Ручная порча

Гейт запускался без `--selftest`, после каждой порчи файл возвращён.

| Гейт | Файл | Порча | Красное |
|---|---|---|---|
| `check-request-access` | `requestsAccess.ts` | нет выхода при роли null | A |
| `check-request-flow` | `requestsAccess.ts` | другой текст «Заявка не найдена» | E |
| `check-request-statebar` | `chat/stateBar.ts` | «В ремонте» названо «В работе» | B1, B4, B6 |
| `check-request-statebar` | `chat/threadEvent.ts` | «своё» при неизвестном пользователе; другой ключ | E2; B3, B4, E2 |
| `check-request-chat-frames` | `chat/requestChatApi.ts` | готовый чат без беседы принят | S3 |
| `check-requests-api` | `shape.ts` | форма не проверяется | F2, Q1, U2 |
| `check-requests-api` | `api.ts` | `muted` не проверяется | F2, Q1 |
| `check-request-chat-tab` | `requestTarget.ts` пакета | другое имя `seq` | L1, J1 |
| `check-request-chat-tab` | `requestTarget.ts` Trackly | `seq` не передан | J1 |
| `check-chat-ui` | `requestTarget.ts` пакета | ссылка не уникальна | C11 |
| `check-chat-moderation` | `ForeignFeed.svelte` | импорт `requestChatApi` | M29 |
| `check-device-status-labels` | `historyLabels.ts` | подпись статуса устройства | A |
| `check-device-status-labels` | `labels.ts` | файл убран | E |
| `check-employee-api` | `chat/requestChatApi.ts`, `api.ts` | команда персонала | найдена у вызывающего |
| `check-gate-coverage` | `requestTarget.ts`, `api.ts` | файл убран | C5, C7; C1, C2 |
| `check-avatar-ui` | `EmployeeLayout.svelte` | несуществующий модуль | падение |
| `check-employee-status-toast`, `check-my-requests-compact` | `RequestsPage.svelte` | `requests` не из `api` | падение |

Последние три гейта переехавшие файлы не исполняют, у них заглушки. Порча показывает только, что заглушка стоит на нужном пути. `check-request-flow` из `requestsAccess.ts` читает один текст: три другие порчи этого файла он пропустил, поведение держит `check-request-access`.

## Deviations from Plan

- **[Rule 2] Новый гейт `check-requests-api`** (8 мутантов): ленту, поиск и нули старого сервера иначе ничто не исполняло (T-57-13-01).
- **`shape.ts`** сверх списка: общие проверки формы для `api.ts` и `requestChatApi.ts`.
- **`check-employee-api`** не видел отдельных функций в файле обёрток, то есть `requestsFeed` и `requestsSearch`. Теперь видит, есть мутант.
- **M29 строже:** прежде гейт замечал только `requests/chat/*`, теперь любой импорт из заявок, есть мутант.
- **`check-my-requests-compact`** не был в списке плана: сменился путь заглушки.
- `RequestHistoryEntry` убран: вместо него `RequestHistoryEntryDto` пакета, там `relatedRequestId` необязателен.
- Не потребовали правок, прогнаны, зелёные: `check-device-status-menu`, `check-place-path-short`, `check-user-scoped-reset`, `check-request-prefill`. Их текст остался в `repairLocks.ts` и экранах.
- Baseline правлен руками: в `pinned.chat-ui` добавлен путь пакета, прежний остался.
- Коммиты 1 и 2 собираются (типы зелёные), но часть гейтов на них красная, а во втором не отформатирован импорт в `RequestsPage.svelte`; исправлено в третьем.
- `lint:pool` дольше предела команды, среда уводила его в фон; конца дождались.

## Не проверено

- Живой запуск Trackly и Link, сборка Vite.
- `requestsFeed` и `requestsSearch` против настоящего сервера: формы сверены с DTO и типами, ответы в гейте вымышленные.

## Для следующих планов

- `requestsFeed({ group, cursor?, limit?, requestIds? })` отдаёт `role` уже типом `RequestsRole`. Имя совпадает с состоянием ленты из плана 16: при импорте переименовать.
- У старого сервера `requestType` в непрочитанном - пустая строка, `involved` - false, остальное 0.
- `requestStatusVariant` в `labels.ts` отдаёт тона Badge Trackly; тон для Link добавляет план 15.
- `check-device-status-labels` освобождает в пакете только `labels.ts` и `chat/stateBar.ts`.
- LRQ-01 и LRQ-06 остаются Pending: экранов в Link ещё нет.

## Self-Check: PASSED

Файлы и три коммита из этого документа на месте.
