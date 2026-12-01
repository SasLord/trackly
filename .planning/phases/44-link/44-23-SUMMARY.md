---
phase: 44-link
plan: 23
subsystem: link-server
tags: [link, device-status, gap-closure, G-2]
requires: []
provides:
  - "POST /api/v1/link_device_status (публичный, по device_id + device_secret)"
  - "link_proto::DeviceStatusResponse, link_proto::LINK_DEVICE_EXISTS"
affects: [44-26, 44-27]
key-files:
  created:
    - crates/trackly-app/tests/link_device_status.rs
  modified:
    - crates/link-proto/src/dto.rs
    - crates/trackly-app/src/http/link.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
requirements: [LNK-07, LNK-08]
metrics:
  completed: 2026-12-01
---

# Phase 44 Plan 23: link_device_status Summary

Публичный маршрут `link_device_status`: по паре device_id/secret (проверка `verify_device_from`, постоянное время) отдаёт `{"banned": bool}`; неизвестное устройство и неверный секрет дают одинаковый 401 `LINK_DEVICE_UNKNOWN`.

## Commits
- Task 1: маршрут, DTO, общая константа `LINK_DEVICE_EXISTS` в link-proto, собственная корзина `own_governor!`, `PUBLIC_ROUTES` расширен до 6, тесты (5 шт.).
- Task 2: вердикты в `http_route_parity` (ROUTE_WITHOUT_CMD) и `role_endpoint_matrix`.

## Verification
- `cargo test -p link-proto`: зелёный.
- `cargo test -p trackly-app --test app_server link_device_status`: 5/5.
- `--test app_gates`: 291 passed; `--test app_auth`: 138 passed.
- clippy `-D warnings` (link-proto, trackly-app) и `cargo fmt --check`: чисто. Privacy-гейт пре-коммита: PASS.
- Мутация: возврат 403 для Banned валит тест `banned_device_reports_banned_then_allowed`; исходник восстановлен.

## Deviations from Plan
- [Rule 3 - Blocking] Тесты в trackly-app собираются suite-бинарниками (`autotests = false`): новый файл `link_device_status.rs` подключён в `tests/suites/server.rs`, а не запускается как `--test link_device_status` (команда из плана не работает). Шесть тестов плана сведены к пяти: тест 1 и «сразу после allow» объединены с тестом 3 по сценарию, лимит (тест 6) отдельно.

## Known Stubs
Нет.

## Threat Flags
Нет новой поверхности сверх threat_model плана.

## Self-Check: PASSED
