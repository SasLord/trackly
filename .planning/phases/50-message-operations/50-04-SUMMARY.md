---
phase: 50-message-operations
plan: 04
subsystem: chat-app
tags: [im, edit, fts, revisions, gate]
requires: [50-03]
provides:
  - "POST /api/v1/im_edit: ImService::edit, im_ops::edit_message_on"
  - "позиционные правила гейта im_changed_gate: D-07 (FTS после записи тела) и снимок перед любым SET rev"
affects: [50-05, 50-06, 50-07, 50-08]
key-files:
  created:
    - crates/trackly-app/tests/im_edit.rs
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/http/im.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/im_http.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/trackly-app/tests/suites/server.rs
    - ui/scripts/fixtures/employee-allowed-commands.json
key-decisions:
  - "Итоговый набор вложений берётся из документа: убранные живые вложения сообщения получают deleted_at_utc, новые берутся через claim_draft_attachment_on; чужой черновик откатывает всю правку"
  - "Побитово та же правка (тело и набор вложений) - no-op: rev не растёт, сигнал не публикуется"
  - "Сообщение другой беседы и удалённое отдают NotFound, чужое и системное - Forbidden"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 04: Правка сообщения im_edit Summary

Автор правит своё сообщение без ограничения по времени: снимок прежней версии, новый rev, обновление FTS и замена вложений идут в одной транзакции писателя, а гейт im_changed_gate позиционно держит порядок снимок, запись, FTS для всех будущих мутаторов.

## Задачи и коммиты

| Задача | Коммит |
|---|---|
| 1. edit_message_on, ImService::edit, маршрут im_edit | a9108fc7 |
| 2. Интеграционные тесты im_edit (12) | 4b57ac13 |
| 3. Гейт и реестры маршрута | daf1deca |

## Проверки

- `cargo test -p trackly-app --test app_server -- im_edit` - 12/12
- `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate` - 34/34
- `cargo test -p trackly-app --test app_gates -- http_route_parity` - 7/7; `--test app_auth -- role_endpoint_matrix` - 35/35; `--test app_server -- im_http im_session_revocation` - зелёные; `im_dto_golden` - 3/3
- `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings`, `cargo fmt --check` - зелёные
- `pnpm --dir ui lint` - зелёный целиком
- Мутационные доказательства гейта: нет FTS-вызова, FTS до записи тела, нет снимка, снимок после записи, SET rev без снимка, запись тела со снимком без FTS; зелёные контроли на реальном исходнике и на корректном SET rev.

## Deviations from Plan

**1. [Rule 1 - Bug] Гейт D принимал `DELETE FROM im_messages_fts` за удаление сообщения.** Подстрочный поиск `DELETE FROM im_messages` срабатывал на `fts_delete_on` (таблица индекса) и краснил новое правило. Совпадение теперь требует, чтобы за именем таблицы не шёл идентификатор. Файл: im_changed_gate.rs.

**2. [Rule 3 - Blocking] prettier на golden-фикстуре плана 03.** `pnpm lint` останавливался на `ui/scripts/fixtures/chat-messages/dto-visibility.json` (форматирование, не содержимое); файл переформатирован prettier, golden-тест 3/3.

**3.** Контрольная функция `CONTENT_FN_WITH_SNAPSHOT` в гейте дополнена вызовом `fts_update_on`, иначе новое правило D-07 краснило её как нарушителя.

## Known Stubs

Нет.

## Threat Flags

Нет новой поверхности сверх threat_model плана (T-50-11..15 закрыты кодом и тестами).

## Self-Check: PASSED
