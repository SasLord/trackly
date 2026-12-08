---
phase: 48-ui
plan: 04
subsystem: im-server
tags: [im, read-cursor, ws, registries]
requires: [48-03]
provides: [im_mark_read, im_state_changed]
key-files:
  modified:
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/http/im.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/services/im_hub.rs
    - crates/trackly-app/src/http/ws.rs
    - crates/trackly-app/tests/im_http.rs
    - crates/trackly-app/tests/im_ws_fanout.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/suites/server.rs
  created:
    - crates/trackly-app/tests/im_read.rs
requirements-completed: []
completed: 2026-12-08
---

# Phase 48 Plan 04: im_mark_read и сигнал im_state_changed

Маршрут `POST /api/v1/im_mark_read {conversationId, upToSeq}` двигает курсор прочтения монотонно (не дальше last_seq), возвращает `ImConversationDto`; сигнал `im_state_changed {conversationId, scope:"read"}` без тела уходит после коммита себе (все места) и собеседнику диалога, только при реальном продвижении.

## Commits
- ba7d9f16 feat: маршрут, DTO, сервис, сигнал ImSignal::StateChanged, тесты im_read (7)
- следующий test-коммит: реестры и фанаут

## Deviations
- Сигнал и `ImSignal::StateChanged` реализованы уже в коммите Task 1 (одно изменение сервиса), Task 2 — только реестры и фанаут-тест.
- [Rule 3] Реестры `NEW_ROUTES` в im_http.rs расширены (10->11) и добавлено тело для im_mark_read: иначе тест «без сессии / без user_id» не покрывал бы маршрут.
- Edition 2021: let-chains не использованы.

## Gates
- app_gates целиком: 334 passed; app_server im_*: 137 passed; role_endpoint_matrix 35 passed; lib signal_serializes_exact_json ok; clippy -D warnings (trackly-app all-targets) и fmt --check чисто; privacy PASS.
- Не запускались: полный workspace, ui-гейты (UI не менялся).

## Notes for next plans
- Для Plan 17 (клиент): кадр `{"type":"im_state_changed","conversationId":N|null,"scope":"read"}`; scope строка, сейчас только "read". Ответ im_mark_read — свежая сводка беседы.
- im_mark_read на вышедшем участнике — no-op 200 со сводкой (unreadCount 0).

## Self-Check: PASSED
