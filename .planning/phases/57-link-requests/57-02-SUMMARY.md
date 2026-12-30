---
phase: 57-link-requests
plan: 02
subsystem: notifications
tags: [websocket, events, requests, link]
requires: []
provides:
  - "requestedByUserId в событии new_request: подавший заявку"
  - "actorUserId в событии request_status_changed: сделавший действие"
affects: [57-28]
tech-stack:
  added: []
  patterns:
    - "Автора действия ставит сервис из проверенного вызывающего; is_visible_to поле не читает"
key-files:
  created: []
  modified:
    - crates/trackly-app/src/dto/printer.rs
    - crates/trackly-app/src/services/request_service.rs
    - crates/trackly-app/src/services/repair_service.rs
    - crates/trackly-app/src/services/auth.rs
    - crates/trackly-app/tests/ws_broadcast_fanout.rs
    - crates/trackly-app/tests/repair_ws_signals.rs
    - crates/trackly-app/tests/request_access_ws.rs
    - crates/trackly-app/tests/entities_changed_ws.rs
    - packages/transport/src/ws.ts
    - ui/src/bindings-phase6.ts
key-decisions:
  - "В заявках на доступ (ad_register) подавший - сам новый или заблокированный пользователь"
  - "При объединении ремонтов оба события называют того, кто объединил"
requirements-completed: []
duration: 22min
completed: 2026-12-31
---

# Phase 57 Plan 02: Автор действия в событиях заявок Summary

**Событие о новой заявке называет подавшего, событие о статусе - сделавшего. Видимость событий и номер протокола WS прежние.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `4516c218` | поля события, 13 мест отправки, тесты |
| 2 | `4ff20cd6` | те же поля в `ws.ts` и `bindings-phase6.ts` |

## Что приходит в событии

| Действие | Поле | Чей id |
|---|---|---|
| Новая заявка, в том числе ремонт | `requestedByUserId` | подавший |
| Заявка на доступ (4 места в `auth.rs`) | `requestedByUserId` | пользователь, который просит доступ |
| Принятие, отказ, завершение, отмена, решение по доступу | `actorUserId` | вызывающий |
| Шаги ремонта, привязка сканов | `actorUserId` | вызывающий |
| Присоединение к ремонту | `actorUserId` | присоединившийся (`statusChanged: false`) |
| Объединение ремонтов, обе заявки | `actorUserId` | объединивший |

## Где автор может быть null

- Явного `None` в `services` нет. `actor_user_id: None` в `src` встречается только в модульных тестах `dto/printer.rs`.
- `actorUserId` равен `caller.user_id`, поэтому null возможен, только если у вызывающего нет id (`Identity::trusted_admin()`; так вызывают сервисы многие тесты).
- Старый сервер полей не шлёт. Клиент должен читать отсутствие как null.

## Результаты проверок

- `--lib dto::printer`: 31 из 31.
- `app_server`, `ws_broadcast_fanout::` и `request_access_ws::`: 16 из 16. Соседние `request_`, `ws_`, `tx_rollback_requests::`: 135 из 135.
- `app_gates`, `entities_changed_ws::`, `request_access_signal_gate::`, `chat_audit_signal_inventory::`: 15 из 15.
- `app_repairs` целиком: 152 из 152. `app_auth`, фильтр `ad_register`: 25 из 25.
- `clippy -D warnings` и `cargo build --tests` для `trackly-app` без замечаний.
- `svelte-check` в `ui` и `link-ui`: 0 ошибок. `lint:pool` в `ui`: 300 из 300. `pnpm lint` в `link-ui` зелёный.
- Мутации Rust, 13 из 13 красные: `None` у 12 мест отправки и ослабленная видимость `new_request`. Мутация типа (поле убрано из `ws.ts`): `svelte-check` красный. Все возвращены.

## Deviations from Plan

- Не менялись `request_idempotent_create.rs`, `phase06_stubs.rs`, `ws_http_single_broadcast.rs`, `chat_audit_signal_inventory.rs`: конструкторов события в них нет, план велит такие тесты не трогать.
- Сверх плана: сквозные тесты заявок на доступ (`ws_broadcast_fanout.rs`) и ремонта (`repair_ws_signals.rs`).

## Не проверено

- Тринадцатое место отправки, запасная ветка `reuse_or_create_pending_registration` в `auth.rs`, тестом не покрыто. Она срабатывает, только если заявка исчезла между чтением и записью. Id там ставится так же.
- Прежняя версия Link не запускалась. По коду `ws_client.rs` разбирает кадр как произвольный JSON и лишние поля не отвергает; разбор старых событий новым сервером проверен тестом.
- Живой Trackly, Link и весь набор тестов workspace не запускались.

## Для следующих планов

- Поля пока никто не читает: исключать свои действия должна политика уведомлений (план 28).
- Сравнивать надо так: `(ev.actorUserId ?? null) === myId`, и только если `myId` известен. Иначе null совпадёт с null.
- В событиях только id. Имени сделавшего нет, есть лишь `requesterName` подавшего.
- LRQ-05 остаётся Pending.

## Self-Check: PASSED

Файлы и коммиты из этого документа на месте.
