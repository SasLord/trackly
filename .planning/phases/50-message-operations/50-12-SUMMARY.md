---
phase: 50-message-operations
plan: 12
subsystem: chat-app
tags: [im, forward, attachments, gate]
requires: [50-01, 50-10]
provides:
  - "POST /api/v1/im_forward: ImService::forward, im_ops::forward_copy_on"
  - "пересылка в до 10 бесед за вызов, SAVEPOINT на цель, ответ по элементам"
affects: [50-15]
key-files:
  created:
    - crates/trackly-app/tests/im_forward.rs
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/http/im.rs
    - crates/trackly-app/tests/im_visibility.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/im_http.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - ui/scripts/fixtures/employee-allowed-commands.json
key-decisions:
  - "Источник читается через visible_original (окно + снимок на left_seq для вышедшего); право записи в источнике не требуется (D-23)"
  - "Replay проверяется раньше права записи в цель, как в send_request (D-11)"
  - "Признак инертности упоминаний копии - fwd_author_name IS NOT NULL (fwd_author_user_id может быть NULL, если автор удалён)"
  - "Вложение источника, которого нет среди живых (снято правкой), делает пересылку этой цели ошибкой 'вложение недоступно', а не молчаливой потерей"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 12: Пересылка im_forward Summary

Пересылка сообщения в несколько бесед одним вызовом: независимая копия с автором-переславшим и исходным автором в `fwd_author_*`, новые строки `attachments` с тем же `content_hash`, инертные упоминания, отказ одной цели не откатывает остальные.

## Задачи и коммиты

| Задача | Коммит |
|---|---|
| 1. forward_copy_on, ImService::forward, маршрут im_forward | ade4cd5b |
| 2. Интеграционные тесты im_forward (13) и сканер im_visibility | 72412dd9 |
| 3. Гейт и реестры маршрута | 812db286 |

## Проверки

- `cargo test -p trackly-app --test app_server -- im_http im_forward im_visibility` - 28/28 (im_forward: 13, im_visibility: +1)
- `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate http_route_parity suite_wiring` - 53/53
- `cargo test -p trackly-app --test app_auth -- role_endpoint_matrix` - 35/35
- `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings`, `cargo fmt --check` - зелёные
- `pnpm --dir ui lint` сплошным прогоном, exit 0

Тесты покрывают D-18 (до 10 целей, 11 - отказ без записи, дубликаты схлопнуты, архивная и чужая цель дают ok=false при ok=true у соседа), D-20 (автор копии, исходный автор, пересылка копии сохраняет первоисточник, правка оригинала копию не меняет), D-21 (новый id вложения, тот же content_hash, файл копии доступен после im_delete оригинала), D-22 (@все от Автора пересылается обычным участником без отказа), D-23 (источник из архива можно, удалённое 404, системное не пересылается, вышедший пересылает текст на момент выхода), идемпотентность (replay без записи и сигнала), сигнал по каждой успешной цели, не участник источника 404.

## Deviations from Plan

**1. [Rule 3 - Blocking] Размеры реестров гейтов.** TOTAL/CHECKED в im_caller_active_gate (26->27, 25->26), число публикующих вердиктов (14->15), `NEW_ROUTES` в im_http (23->24); `forward_copy_on` добавлен в OPS_MUTATORS, `forward` - в OPS_CALL_SITES. Все файлы входят в `files_modified`.

**2. Статусы валидации.** Ошибки валидации запроса отдаются как 400 (не 422): тесты приведены к фактическому поведению маршрутизатора.

**3. Нет мутационных проб.** Гейт `im_changed_gate` принял `forward` существующими правилами (публикация после await писателя, по сигналу на цель); новых правил порядка не вводилось.

## Known Stubs

Нет. Клиент (мультивыбор бесед) - план 15.

## Pending human verification

Нет: в плане нет human-verify чекпоинтов.

## Threat Flags

Нет новой поверхности сверх threat_model (T-50-35..38 закрыты кодом и тестами; T-50-39 принят, признак инертности - `fwd_author_name` для Фазы 51).

## Self-Check: PASSED

Коммиты ade4cd5b, 72412dd9, 812db286 и файл im_forward.rs существуют.
