---
phase: 48-ui
plan: 08
subsystem: im-server
tags: [chat, prefs, hide, routes, gates]
requires: [48-07]
provides:
  - "POST /api/v1/link_prefs_get, /api/v1/link_prefs_set (направление A|B|V, значок 1..3; умолчание A/3)"
  - "POST /api/v1/im_hide (скрытие беседы вышедшим/исключённым)"
  - "сигналы im_state_changed scope=prefs (conversationId null) и scope=list (conversationId задан), только владельцу"
affects: [48-ui client, 51 (UI выбора оформления)]
key-files:
  created:
    - crates/trackly-app/tests/link_prefs.rs
    - crates/trackly-app/tests/im_hide.rs
  modified:
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/http/im.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/im_http.rs
    - crates/trackly-app/tests/im_ws_fanout.rs
requirements: [CHT-07, LNK-13]
duration: ~25m
completed: 2026-12-08
---

# Phase 48 Plan 08: оформление Link/чата и im_hide

Серверные маршруты `link_prefs_get/set` и `im_hide` на готовых `prefs_*_on`/`hide_on` из im_ops; сервис в `im_service.rs`, user_id только из сессии, сигналы после коммита только владельцу.

## Решения
- `link_prefs_set` без полей — 400; ответ обоих маршрутов `{direction, icon}`.
- `im_hide`: нечлен — 404, действующий участник — 400, повтор — 200 без сигнала; ответ `{}`.

## Deviations
- Задачи 1 и 3 делят файлы (dto/http/service/suites), поэтому закоммичены одним коммитом `0a0046c0`; реестры и фанаут (задача 2 и часть 3) — `e746406e`.
- [Rule 3] В реестры добавлен `im_http.rs` (NEW_ROUTES 14->17 и тела запросов): тест требует 401/403 для всех новых маршрутов.
- Счётчики гейтов: публикующих вердиктов 10, `TOTAL` 20, `CHECKED` 19 (по плану).

## Проверки
- `app_server link_prefs:: im_hide::` 11/11; `im_ws_fanout:: im_http::` 17/17 (новый кейс prefs/list).
- `app_gates` целиком 334 ок; `app_auth role_endpoint_matrix` ок.
- `cargo fmt --check`, `clippy -p trackly-app --all-targets -D warnings`, privacy-скрипт — чисто.
- Не запускались: полный app_server, ui-гейты (UI не менялся).

## Для следующего плана
`employee_ui_commands()` и фикстуру сотрудника дополняет План 26 (`im_hide`; при желании и link_prefs_*).

## Self-Check: PASSED
