---
phase: 48-ui
plan: 07
subsystem: im-server
tags: [im, drafts, ws]
requires: [48-06]
provides: [im_draft_put, im_draft_list]
key-files:
  modified:
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/http/im.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/im_ws_fanout.rs
    - crates/trackly-app/tests/im_http.rs
  created:
    - crates/trackly-app/tests/im_drafts.rs
requirements-completed: []
completed: 2026-12-08
---

# Phase 48 Plan 07: серверные черновики

Маршруты `im_draft_put` (пустое тело удаляет; format только `text`; лимит IM_MAX_TEXT_CHARS; членство и can_post как в send) и `im_draft_list` (только черновики владельца, беседы без права писать скрыты). `updated_at_utc` строго растёт (MAX(now, прежний+1) в SQL). Успешный `send_request` (не replay) стирает черновик в той же транзакции и сигналит автору `im_state_changed scope=draft`; `draft_put` сигналит самому пользователю. Кадр без текста.

## Commits
- 9c59bebd: маршруты, сервис, DTO, 8 тестов im_drafts
- 9335330f: реестры (route_parity, im_changed_gate, im_caller_active_gate, im_http NEW_ROUTES) и тест фанаута

## Deviations
- В `OPS_CALL_SITES` место `draft_put` записано дважды: гейт считает вхождения (upsert и delete), а длину списка сверяет с числом вхождений.
- Добавлен `im_draft_put` в `route_body` и `NEW_ROUTES` im_http.rs (по правилам проекта, в плане не указано).

## Gates
- `app_server im_drafts` 8/8, `im_idempotent_send`, `im_ws_fanout`, `im_http` зелёные
- весь `app_gates` 334 passed; cargo fmt --check, clippy -D warnings (trackly-app) чисто; privacy PASS
- UI-гейты не запускались (UI не менялся)
