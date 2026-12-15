---
phase: 50-message-operations
plan: 14
subsystem: chat-app
tags: [im, message-info, read-receipts, gate]
requires: [50-01, 50-02, 50-08, 50-12]
provides:
  - "POST /api/v1/im_message_info: ImService::message_info, im_sqlite::read_times_on"
  - "прочитавшие со временем, непрочитавшие, реакции с ФИО, данные прочтения для 1:1"
affects: [50-17]
key-files:
  created:
    - crates/trackly-app/tests/im_message_info.rs
  modified:
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/http/im.rs
    - crates/trackly-app/tests/im_read.rs
    - crates/trackly-app/tests/im_visibility.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/im_http.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - ui/scripts/fixtures/employee-allowed-commands.json
key-decisions:
  - "Время прочтения - at_utc строки im_read_advances с наименьшим up_to_seq >= seq сообщения; NULL или отсутствие строки = неизвестно (D-24, D-31)"
  - "Читающий метод: проверка активного вызывающего внутри spawn_blocking, writer.execute нет, VERDICTS im_changed_gate не расширялся"
  - "Диалог: если автор сообщения - собеседник, peer_* не заполняются (прочтение собеседником своего же сообщения не несёт смысла)"
  - "Прочитавшие: сначала с известным временем по возрастанию, затем без времени; ФИО - порядок внутри равных"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 14: Информация о сообщении Summary

Серверная «Информация о сообщении»: прочитавшие со временем (включая вышедших, успевших прочитать), действующие непрочитавшие, реакции с ФИО и время прочтения собеседником в диалоге. Время не выдумывается: для данных бэкфилла возвращается `timeUnknown`.

## Задачи и коммиты

| Задача | Коммит |
|---|---|
| 1. read_times_on, message_info, маршрут im_message_info | 0e48d0df |
| 2. Интеграционные тесты (im_message_info, im_read, im_visibility) | 83d39b60 |
| 3. Реестры маршрута | ee75dd61 |

## Проверки

- `cargo test -p trackly-app --test app_server -- im_message_info im_read im_visibility` - 31/31 (im_message_info: 9, im_read: +1, im_visibility: +1)
- `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate http_route_parity suite_wiring` - 53/53
- `cargo test -p trackly-app --test app_server -- im_http` - 10/10
- `cargo test -p trackly-app --test app_auth -- role_endpoint_matrix` - 35/35
- `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings`, `cargo fmt --check` - зелёные

Тесты покрывают D-24 (время = момент продвижения курсора, самое раннее продвижение, а не отправка), D-25 (автор не в списках; вышедший после прочтения остаётся в «Прочитали»; вышедший без прочтения нигде; видят все участники), D-26 (диалог: время или «ещё не прочитано»), D-31 (строка с at_utc NULL и курсор без строки дают null и timeUnknown), NotFound для нечлена, чужой беседы, сообщения вне окна и удалённого, потолок строк с readersMore/unreadMore, реакции по эмодзи с ФИО.

## Deviations from Plan

**1. [Rule 3 - Blocking] Размеры реестров.** TOTAL/CHECKED в im_caller_active_gate (27->28, 26->27), `NEW_ROUTES` в im_http (24->25); сортировка EMPLOYEE_UI_COMMANDS (im_message_info перед im_message_pin). Все файлы входят в `files_modified`.

**2. Вердикт im_changed_gate не расширялся**, как и предписано: метод без `writer.execute`.

## Known Stubs

Нет. Клиент (модальное окно, подписи) - план 17.

## Pending human verification

Нет: в плане нет human-verify чекпоинтов.

## Threat Flags

Нет новой поверхности сверх threat_model (T-50-42..44 закрыты кодом и тестами).

## Self-Check: PASSED

Коммиты 0e48d0df, 83d39b60, ee75dd61 и файл im_message_info.rs существуют.
