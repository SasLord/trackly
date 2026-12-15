---
phase: 50-message-operations
plan: 06
subsystem: chat-app
tags: [im, delete, fts, visibility, gate]
requires: [50-04]
provides:
  - "POST /api/v1/im_delete: ImService::delete, im_ops::delete_message_on"
  - "сканер утечки im_visibility::assert_no_marker для планов 12, 14, 16"
  - "правило гейта im_changed_gate: удаление требует fts_delete_on после затирания тела"
affects: [50-07, 50-12, 50-14, 50-16]
key-files:
  created:
    - crates/trackly-app/tests/im_delete.rs
    - crates/trackly-app/tests/im_visibility.rs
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
  - "Порядок delete_message_on: проверки, снимок, bump seq/rev, затирание тела (EMPTY_DOC_JSON, body_text=''), fts_delete_on, удаление реакций, снятие закрепа; вложения не трогаются (D-08)"
  - "Повторное удаление идемпотентно: строка возвращается как есть, rev не растёт, сигнал не публикуется"
  - "Чужое и системное сообщение - Forbidden, сообщение другой беседы - NotFound; подтверждение удаления остаётся за UI (план 07)"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 06: Удаление сообщения im_delete Summary

Автор удаляет своё сообщение без ограничения по времени: в одной транзакции писателя делается снимок оригинала, затирается тело, снимается строка FTS, стираются реакции и снимается закреп, а сканер im_visibility доказывает, что текст не выходит ни в одном ответе чата и ни в кадре WS.

## Задачи и коммиты

| Задача | Коммит |
|---|---|
| 1. delete_message_on, ImService::delete, маршрут im_delete | 3d318ad7 |
| 2. Тесты im_delete (11) и сканер im_visibility (3) | a1cbcfce |
| 3. Гейт и реестры маршрута | 813dd164 |

## Проверки

- `cargo test -p trackly-app --test app_server -- im_delete im_visibility` - 14/14; вместе с `im_http im_edit` - 36/36
- `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate` - 38/38 (в выборке); `http_route_parity` - 7/7
- `cargo test -p trackly-app --test app_auth -- role_endpoint_matrix` - 35/35
- `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings`, `cargo fmt --check`, `pnpm --dir ui lint` - зелёные
- Мутационные доказательства гейта для delete: без fts_delete_on, FTS до записи, без снимка; контроль на реальном исходнике зелёный.
- Сканер не вакуумный: до удаления маркер обязан быть виден в ответах (контроль в тесте).

## Deviations from Plan

**1. [Rule 1 - Bug] Гейт D-07 требовал fts_update_on для запроса, затирающего тело при удалении.** UPDATE удаления содержит `body_text`, и гейт ждал `fts_update_on`. Правило теперь: если в SET есть `deleted_at_utc` и `body_text`, нужен `fts_delete_on`. Файл: im_changed_gate.rs.

**2. [Rule 3 - Blocking] Якорь SNAPSHOT_CALL перестал быть уникальным.** Строка снимка одинакова в edit_message_on и delete_message_on, поэтому мутационные тесты правки (`replace_once`, count==1) краснели. Якоря теперь включают уникальный хвост следующего UPDATE. Файл: im_changed_gate.rs.

**3. [Rule 3 - Blocking] Размер массива NEW_ROUTES в im_http.rs (20 -> 21) и порядок записи im_delete в role_endpoint_matrix (до im_draft_*, список обязан быть отсортирован).**

## Known Stubs

Плашка закрепа в DTO беседы (`pinned_message`) пока всегда None: закреп сообщений реализуется отдельным планом. Снятие закрепа при удалении проверено на уровне БД (pinned_* = NULL); сканер добавит проверку плашки, когда она заработает.

## Threat Flags

Нет новой поверхности сверх threat_model (T-50-18..20 закрыты кодом и тестами).

## Self-Check: PASSED
