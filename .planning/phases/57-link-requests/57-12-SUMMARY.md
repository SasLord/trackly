---
phase: 57-link-requests
plan: 12
subsystem: packages
tags: [requests, types, host-adapter]
requires: ["57-11"]
provides:
  - "@trackly/requests/types: структурные типы заявок, ремонта, чата заявки, ленты и поиска"
  - "@trackly/requests/host: RequestsHost, setRequestsHost, getRequestsHost"
  - "адаптер Trackly requestsHost.ts, установлен в main.ts"
affects: [57-13, 57-18]
tech-stack:
  added: []
  patterns:
    - "Mutual в packages-compat.ts сверяет и имена полей: лишнее необязательное поле красное"
key-files:
  created:
    - packages/requests/src/types.ts
    - packages/requests/src/host.ts
    - ui/src/features/requests/requestsHost.ts
  modified:
    - ui/src/packages-compat.ts
    - ui/src/main.ts
    - ui/src/features/chat/chatHost.ts
key-decisions:
  - "adSubtype в пакете - 'register' | 'restore' | null, как в bindings-phase6; у сервера это строка"
  - "openRequest без вкладки открывает последнюю открытую (tabStore)"
requirements-completed: []
completed: 2026-12-31
---

# Phase 57 Plan 12: Адаптер приложения и типы пакета заявок Summary

**У `@trackly/requests` есть свои типы, сверенные с типами сервера, и хост с ролью, id, тостом и переходом; Trackly его устанавливает до монтирования.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `d80be367` | `types.ts`, сверка в `packages-compat.ts` |
| 2 | `c11957d0` | `host.ts`, адаптер Trackly, фоновые `requests_feed` и `requests_search` |

## Результаты проверок

- `svelte-check`: `ui` (1662 файла) и `link-ui` (611) - 0 ошибок, 0 предупреждений.
- `check-workspace-boundaries` зелёный.
- `pnpm --dir ui lint:pool`: 304 из 304, 588 с (команда ушла в фон по пределу времени, конца дождались).
- `pnpm --dir link-ui lint` зелёный.

## Порча типов

Правки временные, файл возвращён, итоговая проверка зелёная.

| Порча в `types.ts` | Итог |
|---|---|
| `zz?: number` во всех интерфейсах и лишний вариант во всех union | красная сверка каждого из 53 экспортов |
| обязательное `extra: string` в `RequestFeedFileDto` | 6 ошибок: сам тип и вложенные в него |

## Deviations from Plan

- **[Rule 2] `Mutual` усилен.** Прежняя взаимная присваиваемость не видела лишнего необязательного поля. Теперь сверяются и имена полей, для всех пакетов сразу; старые проверки остались зелёными.
- **`adSubtype` сверяется через `FromServer`.** Сервер объявляет строку, экраны Trackly ждут два значения. Со строкой в пакете план 13 сломал бы типы экранов. Новое значение на сервере эта сверка не поймает; прежде было так же.
- **`conversation` в `RequestChatOpenDto` - тип `ImConversation` чата**: часть полей там обязательна, у сервера они с умолчанием. Сверяются имена и типы полей, обязательность - нет.
- **`setRequestsHost` вызывает `installRequestsHost()`**, а `main.ts` зовёт её один раз до `mount`, как у чата.

## Не проверено

- Живой запуск Trackly. Хост ещё никто не читает (`getRequestsHost` не вызывается), поведение не менялось.

## Для следующих планов

- До входа `role()` отдаёт `employee`: наименьшие права на показ.
- `RequestsFeedDto.role` - строка, как у сервера; к `RequestsRole` приводить при проверке ответа.
- `RequestHistoryEntryDto` в пакете есть, но `relatedRequestId` у него необязателен, а в `RequestHistoryEntry` из `api.ts` обязателен. При переезде `api.ts` свести к одному типу.
- `WsEvent` в `types.ts` нет: он в `@trackly/transport/ws`.
- LRQ-01 остаётся Pending.

## Self-Check: PASSED

Файлы и оба коммита из этого документа на месте.
