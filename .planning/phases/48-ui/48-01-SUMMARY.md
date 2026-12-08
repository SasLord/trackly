---
phase: 48-ui
plan: 01
subsystem: chat-server
tags: [adr, im, hygiene]
requires: []
provides:
  - ADR 0003 приведён к коду (GWR-01) и содержит контракт Фазы 48
  - Отказ для названия комнаты без видимого символа (GWR-04)
  - Вычистка bidi/невидимых символов в тексте сообщения (GWR-03)
affects: [48-02]
key-files:
  created:
    - crates/trackly-app/tests/im_text_hygiene.rs
  modified:
    - docs/adr/0003-chat-model-fts-delivery.md
    - crates/trackly-core/src/domain/im.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/tests/suites/server.rs
requirements-completed: []
duration: 15min
completed: 2026-12-08
---

# Phase 48 Plan 01: ADR 0003 и гигиена текста Summary

ADR 0003 исправлен (догрузка на любой `im_changed` независимо от `rev`) и дополнен контрактом маршрутов и сигнала Фазы 48; сервер отклоняет «пустые» названия комнат и вычищает bidi-символы из текста вместо отказа.

## Commits
- 00a4243a: docs ADR
- 7d5522cc: код и тесты

## Deviations
None. Ветка `doc` не менялась (Фаза 49).

## Verification
- `cargo test -p trackly-core room_title`: 3 passed
- `app_server im_text_hygiene`: 4 passed; `im_rooms`: 12 passed; `app_gates suite_wiring`: 5 passed
- cargo fmt --check, clippy -D warnings (core, app, all-targets), privacy check: чисто
- Полный прогон и UI-гейты не запускались (UI не затронут).

## Self-Check: PASSED
