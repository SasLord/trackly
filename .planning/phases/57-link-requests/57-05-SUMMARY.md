---
phase: 57-link-requests
plan: 05
subsystem: requests
tags: [axum, tauri, requests, search, access, link]
requires: ["57-04"]
provides:
  - "POST /api/v1/requests_search и команда requests_search: поиск заявок по данным"
  - "Команда Tauri request_chat_search: поиск по сообщениям заявок в десктопе"
  - "request_feed::search_requests_on, RequestChatService::search_requests"
  - "DTO RequestsSearchRequestDto, RequestsSearchDto, RequestSearchHitDto, RequestSearchField"
affects: [57-06, 57-07, 57-12, 57-17, 57-27, 57-33, 57-34]
tech-stack:
  added: []
  patterns:
    - "Список полей поиска один: из него собраны и отбор, и название поля с совпадением"
key-files:
  created:
    - crates/trackly-app/tests/requests_search.rs
  modified:
    - crates/trackly-infra/src/repos/request_feed.rs
    - crates/trackly-infra/src/repos/request_chat.rs
    - crates/trackly-app/src/dto/request_chat.rs
    - crates/trackly-app/src/services/request_chat_service.rs
    - crates/trackly-app/src/http/request_chat.rs
    - crates/trackly-app/src/tauri_cmds/request_chat.rs
    - crates/trackly-app/src/specta_export.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/im_kind_matrix.rs
    - crates/trackly-app/tests/request_chat_desktop.rs
    - crates/trackly-app/tests/suites/server.rs
    - ui/scripts/fixtures/employee-allowed-commands.json
key-decisions:
  - "У запроса-номера во всех полях ищутся только цифры: «118», «№118» и «Заявка №118» дают один ответ"
  - "Номер ищется подстрокой: «118» находит и №1185, и №2118; точный - первым"
requirements-completed: []
completed: 2026-12-31
---

# Phase 57 Plan 05: Поиск заявок Summary

**Заявки ищутся по семи полям с доступом в SQL; оба поиска, по данным и по сообщениям, работают по HTTP и командами Tauri.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `e68fd0e2` | выборка `search_requests_on`, DTO, сервис |
| 2 | `575657e3` | маршрут, две команды Tauri, матрица ролей, инвентари |
| 3 | `3f02e221` | 14 HTTP-тестов поиска и сверка десктопа с HTTP |

## Как устроено

- Поля по порядку: номер, устройство или принтер, описание, инвентарный номер, автор, категория, итог. При нескольких совпадениях называется первое.
- Точный номер стоит первым на первой странице и дальше исключён. Остальные идут по `(активность, id)`.
- При `limit: 1` точный номер занимает всю страницу. Тогда `nextCursor` указывает место перед первой непоказанной заявкой, а не последнюю строку: клиенту передавать его как есть.
- Если до совпадения больше 10 знаков, фрагмент начинается с «…» и слова с совпадением. `matchStart` и `matchLen` считаются в знаках Unicode, не в единицах UTF-16.
- `ad_register` находится только у Администратора по роли из БД и только с `includeAdRegister: true`.
- Пустой запрос, запрос длиннее 200 знаков и `limit` вне 1..20 - ошибка проверки. В журнал идут только длина запроса и число находок.

## Результаты проверок

- `app_server`: `requests_search::` - 14, `request_chat_search::` - 8; `requests_feed::`, `chatmod_requests::` и `im_kind_matrix::` вместе - 28.
- `app_chat request_chat_desktop::` - 13; `app_auth role_endpoint_matrix::` - 63; `app_gates` целиком - 437, 1 пропущен (`ignored`); `export_bindings` - 1; `infra_tests request_feed_sql::` - 16.
- `clippy -D warnings` для `trackly-infra` и `trackly-app` с `--all-targets`, `cargo fmt --check` - без замечаний.
- `check-employee-api` с самопроверкой зелёный; `lint:pool` в `ui` - 304 из 304; `svelte-check` в `ui` и `link-ui` - 0 ошибок.
- 17 мутаций поиска, все красные: видимость, `ad_register` (2), роль из сеанса, экранирование LIKE, свёртка регистра, точный номер (2), «№», курсор (2), порядок полей (2), фрагмент (3), пустой запрос. Без мутации тот же бинарник зелёный, исходники возвращены.
- `im_caller_active_gate` покраснел на новой функции вне инвентаря; она внесена, гейт зелёный.

## Deviations from Plan

- `im_service.rs` не менялся: `build_snippet` уже виден соседним сервисам. Обрезка до слова сделана в `request_chat_service.rs`.
- Из `number_pattern` в `request_chat.rs` вынесена `number_digits`, чтобы не копировать разбор номера. Файла нет в списке плана.
- `tauri_flat_args_gate.rs` править не пришлось: команды он находит сам.
- `ui/src/bindings.ts` перегенерирован и содержит `requestsSearch` и `requestChatSearch`, но в коммит не вошёл: файл в `.gitignore`.
- `app_gates` прогнан четырьмя шардами готового бинарника (около 100 с вместо 315 с), набор тестов тот же.

## Не проверено

- Скорость на большой базе не измерялась: поиск просматривает все доступные заявки, индекса по подстроке нет.
- Команды Tauri в запущенном десктопе не вызывались: проверены `build_*`, форма аргументов и регистрация.
- Весь набор тестов workspace, гейты `link-ui` (кроме `svelte-check`) и сборка под Windows не запускались.

## Для следующих планов

- Прокси Link `requests_search` и `request_chat_search` ещё не пропускает: список делает план 07.
- `includeAdRegister` слать только из Trackly у Администратора; Link это поле не шлёт (D-26).
- Подсветку в TypeScript резать через `Array.from(snippet)`: `slice` собьётся на эмодзи.
- LRQ-07 и LRQ-06 остаются Pending: экранов ещё нет.

## Self-Check: PASSED

Файлы и коммиты из этого документа на месте.
