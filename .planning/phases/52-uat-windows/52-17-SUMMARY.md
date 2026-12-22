---
phase: 52-uat-windows
plan: 17
subsystem: im-rooms-api
tags: [rust, axum, im, rooms, author, archive, gate]
requires: [52-15]
provides:
  - "ImModerationService::rooms_list / people_search / author_assign / room_archive / room_unarchive"
  - "Маршруты chatmod_rooms_list, chatmod_people_search, chatmod_author_assign, chatmod_room_archive, chatmod_room_unarchive"
  - "SqliteImRepository::rooms_all_on и active_author_id_on; ModRoomRow"
  - "ModRoomsListRequestDto.state: active | archived | все"
affects: [52-18]
key-files:
  created:
    - crates/trackly-app/tests/chatmod_author_assign.rs
    - crates/trackly-app/tests/chatmod_room_archive.rs
  modified:
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-app/src/services/im_moderation_service.rs
    - crates/trackly-app/src/http/chat_moderation.rs
    - crates/trackly-app/src/dto/chat_moderation.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/http_route_parity.rs
decisions:
  - "Ключи detail_json журнала: target_user_id (как в плане 04, second_line уже читает именно его) для author_assign и для room_unarchive с Автором; room_archive без detail"
  - "Канал (via) журнала берётся из ModKey сеанса, хотя режим для этих операций не нужен (D-17): десктоп потом передаст ModKey::Desktop"
  - "people_search использует общую active_users_on (id исключения 0), поэтому сам администратор в выдаче есть; текущий Автор отфильтрован, isMember считается по действующим членам"
  - "OPS_CALL_SITES: подстрока archive_room_on( совпадает внутри unarchive_room_on(, поэтому у room_unarchive две записи (как у draft_put)"
  - "Режим не требуется ни у одной из пяти операций; require_active_caller_on стоит первым, require_mode в телах нет"
metrics:
  tasks: 3
  completed: 2026-12-22
---

# Phase 52 Plan 17: сервис и маршруты управления комнатами Summary

Серверный контракт вкладки «Комнаты» полон: список с фильтрами, поиск людей, назначение Автора, архив и возврат с обязательным Автором; гейты видят новые мутации.

## Что сделано

- **Репозиторий**: `rooms_all_on` (только комнаты; активные, затем архив, внутри по названию; поиск по названию с `ё = е`; фильтр состояния; число действующих участников без системного; ФИО действующего Автора) и `active_author_id_on`.
- **Сервис**: `rooms_list` и `people_search` (чтения под `authorize`, без режима); `author_assign`, `room_archive`, `room_unarchive` (tx, `require_active_caller_on` первым, операция `im_ops`, журнал в той же транзакции, `publish_effect` после коммита). Получатели сигнала - активные члены после изменения, администратор-неучастник сигнала не получает.
- **Маршруты** и DTO: к `ModRoomsListRequestDto` добавлено необязательное поле `state`.
- **Гейты**: `VERDICTS_MOD` +3 (публикуют, `PUBLISHING_MOD` 5), `CALLER_FNS_MOD` +5 (20/19), `OPS_CALL_SITES` +4 записи, временные вердикты паритета `ROUTE_WITHOUT_CMD` для пяти маршрутов (удаляет план 52-18), пять матриц ролей (401/403/403/200).
- **Тесты** (10 в app_server): неучастник получает две системные строки, участник одну, прежний Автор остаётся участником; системный и отключённый отвергнуты без изменений; журнал `author_assign`; доставка членам и отсутствие сигнала у администратора; поиск людей (Автор исключён, `isMember`, `ё = е`); повторный архив 409; возврат без выбора; AUTHOR_REQUIRED без изменений состояния; гонка (Автор вышел после показа) даёт тот же код; порядок и фильтры списка.

## Проверка

- `app_gates -- im_changed_gate im_caller_active_gate http_route_parity`: 66 прошли; `suite_wiring`: 5 прошли.
- `app_auth -- chatmod_`: 18 прошли (5 новых матриц).
- `app_server -- chatmod_author_assign chatmod_room_archive`: 10 прошли.
- Мутация: убран `publish_effect` из `room_archive` - `im_changed_gate` покраснел («`room_archive` по вердикту публикует, но не публикует»); исходник возвращён из копии, diff совпал с рабочей версией. В трёх новых функциях нет `require_mode`.
- `cargo fmt --all -- --check` и `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings`: чисто; check-privacy пройден в обоих коммитах.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Двойной счёт места вызова room_unarchive в OPS_CALL_SITES**
- **Found during:** задача 2
- **Issue:** поиск `archive_room_on(` находит и подстроку внутри `unarchive_room_on(`, число мест вызова стало 29 против 28.
- **Fix:** вторая запись room_unarchive с комментарием (прецедент draft_put).
- **Files modified:** crates/trackly-app/tests/im_changed_gate.rs
- **Commit:** 97b4021a

Задачи 1 и 2 затрагивают одни и те же файлы и закоммичены вместе одним feat-коммитом (как в 52-15).

## Commits

- 97b4021a: feat(52-17): список комнат, поиск людей, назначение Автора, архив и возврат (сервис, маршруты, гейты)
- 22845228: test(52-17): назначение Автора, архив, возврат и список комнат по HTTP

## Known Stubs

None. Временные вердикты паритета транспортов в `http_route_parity.rs` намеренные: команды Tauri появятся в плане 52-18, он же удалит записи.

## Checkpoints

Нет.

## Self-Check: PASSED
