---
phase: 50-message-operations
plan: 16
subsystem: chat-app
tags: [im, search, fts5, visibility]
requires: [50-01, 50-02, 50-14]
provides:
  - "POST /api/v1/im_search: ImService::search, im_sqlite::search_messages_on"
  - "FTS5-фраза от 3 знаков, tr_fold LIKE для 2 знаков, keyset-пагинация по SEARCH_PAGE"
key-files:
  created:
    - crates/trackly-infra/tests/im_search.rs
    - crates/trackly-app/tests/im_search.rs
  modified:
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/http/im.rs
    - crates/trackly-app/tests/im_visibility.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/im_http.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - ui/scripts/fixtures/employee-allowed-commands.json
key-decisions:
  - "Членство и окно (visible_from_seq, left_seq и rev<=left_seq, hidden, deleted) - в самом SQL через JOIN im_members"
  - "Запрос всегда параметр; от 3 знаков - фраза в кавычках с удвоением; 2 знака - LIKE с экранированием и потолком SEARCH_SHORT_SCAN_MAX; 1 знак - пусто"
  - "Длина запроса не более 200 знаков, иначе validation (400)"
  - "Сниппет ~120 знаков по оригинальному тексту; matchStart/matchLen в знаках сниппета (с учётом многоточия)"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 16: Поиск по сообщениям Summary

Серверный поиск `im_search` (MOP-08): новые сначала, страница 20, keyset через `beforeId`, `hasMore` по лишней строке. Читающий метод: проверка активного вызывающего внутри `spawn_blocking`, записи нет.

## Коммиты

| Задача | Коммит |
|---|---|
| 1. search_messages_on + репозиторные тесты | ab8c2de3 |
| 2. сервис, маршрут, сниппет, тесты приложения, реестры | 7b399baf |

## Проверки

- `cargo test -p trackly-infra --test infra_tests -- im_search` - 11/11
- `cargo test -p trackly-app --test app_server -- im_search im_visibility` - 17/17 (im_search_: 10)
- `cargo test -p trackly-app --test app_server -- http_route_parity im_http suite_wiring` - 10/10
- `cargo test -p trackly-app --test app_auth -- role_endpoint_matrix` - 35/35
- `cargo test -p trackly-app --test app_gates -- im_changed_gate im_caller_active_gate http_route_parity suite_wiring` - 53/53
- `cargo test -p trackly-app --lib search_snippet` - 3/3
- `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings`, `cargo fmt --check` - зелёные

## Deviations from Plan

**1. [Rule 3 - Blocking] Размеры реестров:** `TOTAL/CHECKED` в im_caller_active_gate (28->29, 27->28), `NEW_ROUTES` im_http (25->26); вердикт im_search в http_route_parity (без команды Tauri). Все файлы входят в `files_modified`.

Иных отклонений нет. Вердикт im_changed_gate не расширялся (метод без `writer.execute`).

## Known Stubs

Нет. Клиент (секция «Сообщения», переход) - план 18.

## Pending human verification

Нет: human-verify чекпоинтов в плане нет.

## Threat Flags

Нет новой поверхности сверх threat_model (T-50-47..50 закрыты кодом и тестами).

## Self-Check: PASSED
