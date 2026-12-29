---
phase: 56-request-chat-im
plan: 16
subsystem: api
tags: [chat, requests, search, fts, access]
requires:
  - phase: 56-02
    provides: "модуль request_chat, признак переноса, visibility_sql"
  - phase: 56-38
    provides: "RequestChatService, маршруты request_chat_*, матрица ролей"
provides:
  - "маршрут POST /api/v1/request_chat_search {query, beforeId, limit}"
  - "request_chat::search_on: поиск по сообщениям доступных заявок"
affects: [56-32, 56-35, 56-36]
tech-stack:
  added: []
  patterns:
    - "Поиск по заявкам: доступ в SQL, роль из БД в том же снимке"
key-files:
  created:
    - crates/trackly-app/tests/request_chat_search.rs
  modified:
    - crates/trackly-infra/src/repos/request_chat.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-app/src/services/request_chat_service.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/dto/request_chat.rs
    - crates/trackly-app/src/tauri_cmds/request_chat.rs
    - crates/trackly-app/src/http/request_chat.rs
key-decisions:
  - "Запрос из одного знака даёт пустой ответ, а не ошибку: так отвечает im_search"
  - "limit ограничен страницей im_search (20) и не бывает меньше 1"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 16: поиск по сообщениям заявок Summary

**`request_chat_search` ищет по сообщениям доступных заявок: персоналу по всем, сотруднику по своим и тем, где он участник; роль читается из БД, `im_search` заявок не возвращает.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `23cc6443` | запрос, сервис, маршрут, вердикты и инвентари гейтов, матрица ролей |
| 2 | `ecd0edb2` | 8 тестов поиска |

## Ответ

`{ items: [{ messageId, requestId, requestType, seq, authorName, createdAtUtc, snippet, matchStart, matchLen }], hasMore }`,
сначала новые. `beforeId` - `messageId` последнего показанного. `hasMore` при пустой странице возможен: запрос из двух
знаков просматривает последние 5000 доступных сообщений.

## Проверки

| Проверка | Итог |
|---|---|
| `app_server`: `request_chat_search::`, `im_search::` | 20 прошли (8 и 12) |
| `app_server`: `im_kind_matrix::` | 6 прошли |
| `app_gates`: 11 гейтов плана | 196 прошли, у каждого фильтра есть тесты |
| `app_auth`: `role_endpoint_matrix::request_chat` | 1 прошёл |
| `app_chat`: `request_chat` | 115 прошли |
| clippy `trackly-infra`, `trackly-app` с `-D warnings`, `cargo fmt --check` | чисто |

Разовая проверка порчей: 9 поломок (условия доступа и удаления, граница страницы, экранирование, признак переноса,
предел просмотра), каждую поймал хотя бы один тест. Роль из сеанса вместо БД порчей не проверялась, её держит
`demoted_role_applies_immediately`.

## Deviations from Plan

**1. Один знак - пустой ответ, а не ошибка проверки.** План просил «ошибку, как в `im_search`», но `im_search`
отвечает пустым списком. Сделано как в `im_search`; тест сверяет оба маршрута. Ошибка есть у запроса длиннее 200 знаков.

**2. `im_sqlite.rs` изменён двумя строками.** `fts_phrase` и `escape_like` стали `pub(super)`: без этого их нельзя
сделать общими. Сами функции `search_*` не тронуты, но условие «`git diff` файла пуст» буквально не выполнено. По той же
причине в `im_service.rs` открыты `build_snippet` и `SEARCH_QUERY_MAX_CHARS`.

**3. Параметры SQL нумерованные, а не именованные:** так переиспользуется `visibility_sql` модуля. Ввод в текст запроса не попадает.

**4. Два cargo одновременно.** Среда увела прогон гейтов в фон на третьей минуте, и clippy с соседними наборами пошёл
параллельно. Дерево в это время не менялось, оба прогона зелёные.

## Для следующих планов

- План 32: типов поиска нет в `bindings.ts` (команды Tauri нет), описать их в клиенте руками. Лишние поля в запросе
  сервер отвергает.
- Доступ мог пропасть между поиском и щелчком: открытие заявки ответит 404 («Сообщение недоступно»).

## Не проверено

- Живое приложение: секции «Заявки» ещё нет (план 32).
- Скорость на большой базе не измерялась.
- Весь workspace тестов (план 36). RCH-12 не отмечено Complete: им заняты планы 32, 35-37.

## Self-Check: PASSED

Созданный файл и оба коммита на месте.
