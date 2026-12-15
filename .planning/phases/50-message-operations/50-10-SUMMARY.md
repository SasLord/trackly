---
phase: 50-message-operations
plan: 10
subsystem: chat-app
tags: [im, pin, summary, visibility, gate]
requires: [50-06, 50-08]
provides:
  - "POST /api/v1/im_message_pin: ImService::message_pin, im_ops::pin_message_on"
  - "SqliteImRepository::pinned_of_on: закреплённое сообщение беседы (id, кем, когда)"
  - "ImConversationDto.pinnedMessage наполняется в im_list, im_sync и ответах мутаторов (pinned_message_on)"
affects: [50-13]
key-files:
  created:
    - crates/trackly-app/tests/im_message_pin.rs
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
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
  - "Плашка собирается в conv_extras_on (ConvExtras.pinned_message), поэтому все три места сборки сводки (list, sync, conversation_dto_on) получают её без правки сигнатуры build_conversation_dto"
  - "Видимость D-32: сообщение должно быть в окне зрителя (seq >= visible_from_seq; у вышедшего seq <= left_seq и содержимое через left_effective_on), удалённое и нетекстовое плашку не дают"
  - "Открепление без закрепа - no-op без бампа seq; закрепление того же - no-op без второй системной строки"
  - "Права D-16: диалог - любой участник; комната - role creator или администратор-участник; проверка членства идёт раньше, поэтому администратор вне беседы получает 404, а не 403"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 10: Закрепление сообщения im_message_pin Summary

Одно закреплённое сообщение на беседу: закрепление заменяет прежнее и порождает системную строку «Закреплено сообщение: {ФИО}», открепление бампит last_seq без строки, а плашка `pinnedMessage` отдаётся только тому, у кого сообщение входит в окно видимости.

## Задачи и коммиты

| Задача | Коммит |
|---|---|
| 1. pin_message_on, ImService::message_pin, маршрут, pinnedMessage в сводке | ef6d4b37 |
| 2. Интеграционные тесты закрепа (13) и проверка плашки в im_visibility | ddb70bca |
| 3. Гейт и реестры маршрута im_message_pin | 7534cbc2 |

## Проверки

- `cargo test -p trackly-app --test app_server -- im_message_pin im_visibility im_pins` - 24/24 (im_message_pin: 13)
- `cargo test -p trackly-app --test app_server -- im_http` - 10/10
- `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate http_route_parity suite_wiring` - 53/53
- `cargo test -p trackly-app --test app_auth -- role_endpoint_matrix` - 35/35
- `pnpm --dir ui lint` сплошным прогоном дошёл до конца, последние гейты зелёные
- `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings`, `cargo fmt --check` - зелёные
- Тесты покрывают: права комнаты (creator, админ-участник, обычный 403, админ вне беседы 404), диалог (оба), замена (D-15), идемпотентность без второй строки, текст строки с ФИО закрепившего (D-17), открепление (нет строки, last_seq вырос, im_sync отдаёт сводку без плашки), удаление снимает закреп (D-09), правка меняет текст плашки, вступивший позже и вышедший раньше плашки не видят (D-32), read-only 403 (D-11), удалённое 404, системное 403, чужая беседа 404. В im_visibility добавлен контроль: плашка с маркером видна до удаления и пропадает после.

## Deviations from Plan

**1. [Rule 3 - Blocking] Размеры реестров гейтов.** TOTAL/CHECKED в im_caller_active_gate (25->26, 24->25), число публикующих вердиктов в `gate_changed_inventory_is_not_vacuous` (13->14), `NEW_ROUTES` в im_http (22->23); `pin_message_on` добавлен в OPS_MUTATORS, `message_pin` - в OPS_CALL_SITES. Все файлы входят в `files_modified`.

**2. Мутационные доказательства не добавлялись.** Гейт `im_changed_gate` принял новый маршрут существующими правилами (публикация после await писателя); отдельных новых правил порядка для `pin_message_on` не вводилось: функция не меняет контент сообщения, снимок ревизии ей не нужен.

## Known Stubs

Нет. Клиентская плашка и пункты меню - план 13.

## Pending human verification

Нет: в плане нет human-verify чекпоинтов.

## Threat Flags

Нет новой поверхности сверх threat_model (T-50-30..32 закрыты кодом и тестами).

## Self-Check: PASSED

Коммиты ef6d4b37, ddb70bca, 7534cbc2 и файл im_message_pin.rs существуют.
