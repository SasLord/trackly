---
phase: 57-link-requests
plan: 04
subsystem: requests
tags: [axum, tauri, requests, feed, access, link]
requires: ["57-03"]
provides:
  - "POST /api/v1/requests_feed и команда requests_feed: лента заявок по активности"
  - "RequestChatService::feed и build_requests_feed"
  - "DTO RequestsFeedRequestDto, RequestsFeedDto, RequestFeedRowDto, RequestFeedLastDto"
affects: [57-05, 57-06, 57-07, 57-16]
tech-stack:
  added: []
  patterns:
    - "Роль ответа и видимость берутся из одного чтения БД в той же транзакции, что и строки"
key-files:
  created:
    - crates/trackly-app/tests/requests_feed.rs
  modified:
    - crates/trackly-app/src/dto/request_chat.rs
    - crates/trackly-app/src/services/request_chat_service.rs
    - crates/trackly-app/src/http/request_chat.rs
    - crates/trackly-app/src/tauri_cmds/request_chat.rs
    - crates/trackly-app/src/specta_export.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/im_kind_matrix.rs
    - ui/scripts/fixtures/employee-allowed-commands.json
key-decisions:
  - "Группа и limit проверяются всегда, даже когда передан requestIds и они не действуют"
  - "Без limit страница - 50 заявок"
requirements-completed: []
completed: 2026-12-31
---

# Phase 57 Plan 04: Маршрут и команда requests_feed Summary

**Лента заявок доступна по HTTP и командой Tauri через один `build_requests_feed`; роль, активность и видимость решает база.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `61bce857` | DTO, `RequestChatService::feed`, маршрут, команда |
| 2 | `641bd0d0` | 14 HTTP-тестов ленты |
| 3 | `efee388e` | матрица ролей, инвентари, разрешённые команды Сотрудника |

## Как устроено

- Последнее событие собирают те же `request_event_dto` и `file_event_dto`, что и чат заявки. Тест сверяет его с последним событием `request_chat_events`. У события-итога есть `showNotes` и комментарий специалиста.
- `nextCursor` равен `null` на последней странице и всегда при `requestIds`.
- Недоступные, удалённые, несуществующие и `ad_register` заявки по `requestIds` молча пропускаются.
- До переноса переписки заявки отдаются с `migrated: false`; пусты только данные чата.

## Результаты проверок

- `app_server requests_feed::` - 14 прошли; `app_auth role_endpoint_matrix::` - 62; `app_gates` целиком - 437, 1 пропущен (`ignored`); `app_server im_kind_matrix::` - 6; `export_bindings` - 1.
- `clippy -D warnings` для `trackly-app --all-targets` и `cargo fmt --check` без замечаний.
- `check-employee-api` с самопроверкой зелёный; `lint:pool` - 304 из 304; `svelte-check` в `ui` - 0 ошибок.
- 10 мутаций ленты, все красные: роль из сеанса, видимость персонала всем, `ad_register`, курсор (2), комментарий итога, предел номеров, предел страницы, признак переноса, пометка удалённого. Все возвращены.
- Мутация «роль из сеанса» сначала прошла: маршрут освежает сеанс из БД. В тест добавлен вызов сервиса с устаревшей ролью, после этого она красная.
- Инвентари: без вердикта краснеет `im_kind_matrix`, без записи в списке команд Сотрудника - `employee_allowed_fixture_sound`.

## Deviations from Plan

- `ui/src/bindings.ts` перегенерирован и содержит `requestsFeed`, но в коммит не вошёл: файл в `.gitignore`, его создаёт сборка.
- `RequestsFeedRequestDto` в `bindings.ts` не попадает: команда берёт плоские аргументы.
- `http_route_parity.rs`, `tauri_flat_args_gate.rs` и `check-employee-api.mjs` править не пришлось: маршрут и команду они находят сами.
- В `im_caller_active_gate` в список обращений к данным добавлен `request_feed::`: иначе вызов ленты до проверки активности гейт бы не увидел.
- Роль читается одним `active_role_on`, а не парой с `is_staff_on`: ответ и видимость не могут разойтись.

## Не проверено

- Скорость на большой базе не измерялась.
- Команда Tauri в запущенном десктопе не вызывалась: проверены `build_requests_feed`, форма аргументов и регистрация.
- Весь набор тестов workspace, `link-ui` и сборка под Windows не запускались.

## Для следующих планов

- Прокси Link маршрут пока не пропускает: точный список делает план 07.
- Маршрут HTTP сам освежает роль сеанса из БД, поэтому тест со сменой роли через HTTP не отличает роль сеанса от роли из БД. Устаревшую роль проверять вызовом сервиса с чужим `Identity`.
- У сообщения без текста с удалёнными файлами `bodyText` и `files` пусты при `deleted: false`: клиенту нужна подпись и для этого случая.
- LRQ-01 и LRQ-06 остаются Pending: экранов ещё нет.

## Self-Check: PASSED

Файлы и коммиты из этого документа на месте.
