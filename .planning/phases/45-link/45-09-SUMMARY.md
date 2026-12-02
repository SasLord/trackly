---
phase: 45-link
plan: 09
subsystem: link
tags: [link, updates, ws, isolation]
requires: [45-07]
provides:
  - "LinkHub: LinkSignal::UpdateHint, LinkRegistration, hint_devices"
  - "WS-кадр update_hint (адресный)"
  - "POST link_update_check, GET link_update_download (аутентификация заголовками устройства)"
affects: [link, http, ws]
key-files:
  created:
    - crates/trackly-app/tests/link_update_isolation.rs
  modified:
    - crates/trackly-app/src/server/link_hub.rs
    - crates/trackly-app/src/http/ws.rs
    - crates/trackly-app/src/http/link.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/link_service.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
decisions:
  - "D-08: hint_devices шлёт сигнал только живым соединениям перечисленных устройств, ws_broadcast не используется"
  - "D-12: сервер сравнивает версии только на равенство; после отката устройство получает более старую сборку"
  - "D-14: скачивание только если sha256 равен результату резолвера, иначе одинаковый 404"
metrics:
  completed: 2026-12-02
  tasks: 3
requirements: [UPD-01, UPD-02, UPD-05, UPD-06]
---

# Phase 45 Plan 09: Серверная сторона обновления для устройств Summary

Адресный WS-сигнал update_hint и два device-маршрута обновления: устройство видит и скачивает только «свою» сборку, без упоминаний канала.

## Коммиты

- 18f76de7: LinkHub и ws.rs (сигналы, кадр update_hint)
- 9baf3b7a: маршруты link_update_check / link_update_download, записи в реестрах
- ad35efbc: интеграционные тесты изоляции (6)

## Проверки

- `cargo test -p trackly-app --lib link_hub`: 7 зелёных (2 новых hint_*).
- WS-тесты suite server (24) и link_service (17) зелёные после смены сигнатуры `register`.
- `--test app_server link_update_isolation::`: 6 зелёных; `--test app_gates`: 291 зелёный; `--test app_auth role_endpoint_matrix`: 35 зелёных.
- clippy `-D warnings --all-targets`, fmt, check-privacy чисты.
- Мутационная проверка: якорь сравнения sha256 в download-хендлере встречается ровно 1 раз; замена на безусловное разрешение покрасила 1 из 6 тестов (download_only_own_build, чужая сборка), 5 остались зелёными; исходник восстановлен, не коммитился.

## Deviations from Plan

**1. [Rule 2 - Реестры] PUBLIC_ROUTES, паритет маршрутов, ролевая матрица**
- Оба маршрута добавлены в `PUBLIC_ROUTES` (6 -> 8, иначе link_guard трогает их сессией), в `http_route_parity.rs` (только HTTP) и `role_endpoint_matrix.rs` (публичный маршрут, защита проверкой устройства).

**2. [Rule 3] Шов для ключей в тестах**
- Нового шва не потребовалось: `LinkBuildService::for_dir(...).with_keys(...)` из плана 07 подставляется в `ctx.link_builds` (поле pub) до `build_router`.

**3. Permit семафора скачиваний**
- Разрешение держится до формирования ответа, а не до конца передачи тела: обёртка потокового тела потребовала бы нового пакета (futures-util только dev-зависимость). Пропускную способность ограничивает корзина rate-limit (burst 20 для скачивания, 60 для проверки с запасом на RDS/NAT). Для строгого удержания до конца передачи нужен тонкий body-wrapper: возможное улучшение.

**4. Тесты ws.rs**
- Отдельного WS-теста кадра update_hint нет: покрыт unit-тестами хаба (доставка адресату, не-адресат, закрытый приёмник); сквозной тест будет с вызовом `hint_devices` из плана 12.

## Требования

UPD-01, UPD-02, UPD-05, UPD-06 оставлены Pending: серверная часть готова, но клиент (план 10), загрузка/назначение через HTTP (12), реальные ключи (08) и UI (13, 14) закроют поведение целиком. `hint_devices` пока никем не вызывается (вызов при assign_channel в плане 12).

## Known Stubs

Нет.

## Self-Check: PASSED

Файл tests/link_update_isolation.rs существует; коммиты 18f76de7, 9baf3b7a, ad35efbc в журнале.
