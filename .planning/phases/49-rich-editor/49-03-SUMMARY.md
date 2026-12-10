---
phase: 49-rich-editor
plan: 03
subsystem: im
tags: [emoji, sqlite, axum, migration]
requires: []
provides:
  - "V066 im_emoji_recent (user_id, emoji, uses, last_used_at_utc)"
  - "im_ops::emoji_use_on / emoji_recent_list_on, EMOJI_RECENT_LIMIT = 24"
  - "ImService::emoji_recent_list / emoji_use"
  - "POST /api/v1/im_emoji_recent_list, /api/v1/im_emoji_use"
affects: [49-11, phase-50]
key-files:
  created:
    - migrations/V066__im_emoji_recent.sql
    - crates/trackly-app/tests/im_emoji_recent.rs
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/tests/im_migration.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/http/im.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/trackly-app/tests/im_http.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/suites/server.rs
    - ui/scripts/fixtures/employee-allowed-commands.json
decisions:
  - "Сигнал WS при emoji_use не публикуется (вердикт false в im_changed_gate): клиент перечитывает список при открытии окна и на resync."
  - "Набор допустимых эмодзи на сервере не сверяется; проверяются длина (<=16), HTML-символы, управляющие и spoofing-символы."
metrics:
  tasks: 3
  completed: 2026-12-10
---

# Phase 49 Plan 03: частые эмодзи на сервере Summary

Серверное хранение «Часто используемых» эмодзи по пользователю (D-18): V066, функции im_ops, два маршрута и тесты. Список ограничен 24 записями, порядок по убыванию uses, затем last_used_at_utc.

## Коммиты
- 36b5c9bf: V066 и репозиторий
- baaf2113: сервис, DTO, маршруты, паритеты и гейты
- b2568460: интеграционный тест im_emoji_recent (7 тестов в сьюте app_server)

## Проверки
- `trackly-infra --test infra_tests im_migration` зелёный (11).
- `trackly-app --test app_server im_` зелёный (171), включая im_emoji_recent и im_http.
- clippy -D warnings и cargo fmt --check чистые.
- `app_auth`: все зелёные, кроме `settings_ad::ad_test_connection_admin_succeeds_in_mock_mode` (не связан с планом).
- `app_gates`: зелёный, кроме двух мутационных тестов `attachments_changed_gate` (см. ниже).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Позиционные гейты и счётчики**
- Новые функции потребовали записей в `im_changed_gate` (вердикт, OPS_MUTATORS, OPS_CALL_SITES), `im_caller_active_gate` (инвентарь 22/21), `im_http` (NEW_ROUTES 19).
- Фикстура `ui/scripts/fixtures/employee-allowed-commands.json` пересоздана штатной командой (сотрудник вправе пользоваться эмодзи).
- Тест подключён в `tests/suites/server.rs` (autotests = false), а не как отдельный `--test`.

**2. [Rule 3] ts-rs не используется** в dto/im.rs (обычный serde), перегенерация bindings не требовалась.

## Deferred Issues (вне объёма)
- `attachments_changed_gate::mutation_broadcast_entities_turns_gate_c_red` и `mutation_reordering_send_before_the_writer_turns_gate_a_red` красные: якорь `if changed { self.notify_changed(parent).await; }` в `attachment_service::delete` больше не встречается ровно один раз после изменений плана 49-02. Файл этого плана не затрагивался.
- `settings_ad::ad_test_connection_admin_succeeds_in_mock_mode` красный (проверять с TRACKLY_AD_MOCK).

## Self-Check: PASSED
