---
phase: 52-uat-windows
plan: 04
subsystem: chat-moderation
tags: [http, journal, investigation-mode, role-matrix]
requires: [52-03]
provides:
  - "POST /api/v1/chatmod_mode_get, chatmod_mode_set, chatmod_log_list (только Admin)"
  - "ImModerationService: mode_get, mode_set, log_list"
  - "репозиторий: conversation_titles_on, conversation_ids_matching_on, user_names_on, at_of_on; ModLogFilter.conversation_ids"
affects: [52-05, 52-18, 52-07]
key-files:
  created:
    - crates/trackly-app/tests/chatmod_mode.rs
  modified:
    - crates/trackly-app/src/http/chat_moderation.rs
    - crates/trackly-app/src/services/im_moderation_service.rs
    - crates/trackly-app/src/dto/chat_moderation.rs
    - crates/trackly-infra/src/repos/im_moderation_sqlite.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
decisions:
  - "Ключ режима в HTTP = идентификатор сеанса (session.id()); другой сеанс того же администратора режима не видит"
  - "mode_get только читает: срок last_seen + 3600 отдаётся как expiresAtUtc и не продлевается"
  - "ModeSetRequestDto получил deny_unknown_fields: лишнее поле reason отклоняется (D-03); axum отвечает text/plain 4xx"
  - "Подписи и вторые строки журнала собираются на сервере; время сообщения форматируется по UTC+3 (приложение однопоясное)"
  - "Ключи detail_json для вторых строк: reason, msg_created_at, msg_author_user_id, target_user_id (ФИО берутся по id на момент чтения)"
  - "mode_set сам вызывает authorize до делегирования в mode_enable/mode_disable: иначе роль отсекал бы только итоговый mode_get после побочного эффекта"
metrics:
  tasks: 3
  completed: 2026-12-22
---

# Phase 52 Plan 04: маршруты режима и журнала Summary

Администратор включает и выключает режим расследования по HTTP и читает журнал модерации с фильтрами «Действие», «Кто», «Беседа»; роли закрыты матрицей 401/403/200.

## Что сделано

- **Сервис.** `mode_get` (без продления срока, `expiresAtUtc = last_seen + 3600`), `mode_set` (делегирует в `mode_enable`/`mode_disable` с причиной `button`, возвращает свежее состояние), `log_list` (новые сверху, страница 50 по умолчанию, потолок 200, курсор по id, группы mode/views/deletions/rooms, подпись «Администратор (десктоп)» для канала desktop, название беседы на момент чтения: комната - название, диалог - «A — B», вторая строка по таблице UI-SPEC §6).
- **Репозиторий.** Названия бесед, ФИО, поиск бесед по названию и ФИО участников (`tr_fold`, без текстов сообщений), время записи для курсора.
- **Маршруты.** Три тонких хендлера в `http/chat_moderation.rs`; маршрутов записи, удаления и экспорта журнала нет (тест: 404).
- **Гейты.** `CALLER_FNS_MOD` = mode_enable, mode_disable, mode_get, log_list; `mode_set` в `EXEMPT_MOD` с делегатом `mode_enable(`; TOTAL_MOD 5, CHECKED_MOD 4. `VERDICTS_MOD` не менялся: новые функции не владеют `writer.execute`. В `ROUTE_WITHOUT_CMD` добавлены три временных вердикта (удаляет план 52-18).
- **Тесты.** 11 тестов `chatmod_mode_*` (срок, привязка к сеансу, reason отклоняется, роли без следа в журнале, группы и фильтры, подпись десктопа, вторые строки, отсутствие ключей текста и имён файлов, неизменяемость UPDATE/DELETE, пагинация 120 как 50/50/20) и три кейса в `role_endpoint_matrix`.
- **Мутация.** Снятие `authorize` в `mode_set` и `mode_enable` краснит `chatmod_mode_set_by_non_admin_is_forbidden_and_leaves_no_trace` (employee успевал включить режим); откат подтверждён. Одна матрица такую мутацию не ловит: `mode_get` в конце цепочки всё равно отдаёт 403 уже после записи в журнал.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Missing critical] authorize в mode_set**
- **Found during:** Task 2, мутационная проверка
- **Issue:** `mode_set` целиком опирался на проверки в делегатах; при снятии `authorize` в `mode_enable` матрица оставалась зелёной (403 отдавал итоговый `mode_get`), хотя режим уже был включён и записан.
- **Fix:** явный `authorize` первой строкой `mode_set`; поведенческий тест «без следа в журнале».
- **Commit:** 0bfdc94b

**2. [Rule 3 - Blocking] сигнатура mode_set**
- Вместо `mode_set(caller, key, via, enabled)` из плана — `mode_set(caller, key, enabled)`: канал уже несёт `ModKey` (решение плана 03).

**3. Инвентарь гейта**
- `assert_eq!(CALLER_FNS_MOD.len(), TOTAL_MOD)` заменён на `len + EXEMPT_MOD.len()`, так как `mode_set` освобождён по делегату.

## Auto-approved checkpoints

Нет.

## Known Stubs

Нет. Команд Tauri для трёх маршрутов ещё нет (план 52-18), вердикты паритета помечены как временные.

## Threat Flags

Нет: новые маршруты закрыты ролью Admin, журнал только читается (T-52-04-01..04 закрыты тестами).

## Self-Check: PASSED

- 33a5134b feat(52-04): mode_get, mode_set и log_list в сервисе модерации
- 0bfdc94b feat(52-04): маршруты chatmod_mode_get/set и chatmod_log_list с ролевой матрицей
- 881fa848 test(52-04): состав, неизменяемость и пагинация журнала модерации
- Прогнаны: `app_server -- chatmod_mode` (11), `app_auth -- chatmod` (3), `app_gates -- im_changed_gate im_caller_active_gate http_route_parity suite_wiring` (62), `cargo fmt --check`, `cargo clippy -p trackly-app -p trackly-infra --all-targets -D warnings`, `trackly-infra im_moderation` (9).
