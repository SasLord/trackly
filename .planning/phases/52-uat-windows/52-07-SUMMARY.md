---
phase: 52-uat-windows
plan: 07
subsystem: chat-moderation
tags: [purge, admin-delete, ws-delivery, gate, journal]
requires: [52-05]
provides:
  - "im_ops::delete_message_core_on (приватное ядро) и delete_message_as_admin_on"
  - "ImModerationService::message_purge и message_delete, хаб сигналов через with_im_hub"
  - "POST /api/v1/chatmod_message_purge и chatmod_message_delete (только Admin)"
affects: [52-08, 52-09, 52-18]
key-files:
  created:
    - crates/trackly-app/tests/chatmod_purge.rs
    - crates/trackly-app/tests/chatmod_purge_delivery.rs
    - crates/trackly-app/tests/chatmod_admin_delete.rs
    - crates/trackly-app/tests/chatmod_support/mod.rs
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/tests/im_purge.rs
    - crates/trackly-app/src/services/im_moderation_service.rs
    - crates/trackly-app/src/http/chat_moderation.rs
    - crates/trackly-app/src/dto/chat_moderation.rs
    - crates/trackly-app/src/context.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/trackly-app/tests/suites/server.rs
decisions:
  - "message_purge и message_delete принимают ModKey (как mode_set): канал via берётся из ключа, а не зашит как browser; сигнатура плана без ключа не позволила бы десктопу писать via=desktop в плане 52-18"
  - "Вход обоих маршрутов - существующий MessageRefDto {conversationId, messageId}, ответ - ModActionResponseDto {changed}; новых DTO нет"
  - "message_purge от режима не зависит (D-09) и записывает mode_id = NULL; message_delete берёт mode_id из реестра, срок режима не продлевается (Touch::No)"
  - "Повторное удаление чужого уже удалённого сообщения и повторное стирание дают Validation (4xx) без записи в журнал, а не идемпотентный успех"
  - "Хаб сигналов подключён к ImModerationService билдером with_im_hub в AppCtx::build; конструкторы new/new_with_clock не менялись, остальные места сборки сервиса работают без хаба"
metrics:
  tasks: 3
  completed: 2026-12-22
---

# Phase 52 Plan 07: стирание навсегда и удаление чужого сообщения Summary

Администратор стирает удалённое сообщение навсегда (без режима расследования) и удаляет чужое неудалённое (в режиме); участники видят исчезновение сигналом `im_changed`, файл уходит с диска после коммита и только при нуле ссылок, копии пересылки живут.

## Что сделано

- **im_ops.** Тело `delete_message_on` после проверок вынесено в `delete_message_core_on` (снимок, bump, затирание, FTS, упоминания, реакции, закреп) без изменения порядка и якорей гейта. `delete_message_on` = проверки автора и права писать + ядро. `delete_message_as_admin_on`: принадлежность беседе (чужая даёт NotFound), `kind = text`, «ещё не удалено»; автора и право писать не проверяет, `deleted_by_user_id` = администратор.
- **Сервис.** `message_purge`: `authorize ModerateChat`, `require_active_caller_on` первым, метаданные сообщения до стирания, `purge_message_on`, запись `message_purge` (`msg_created_at`, `msg_author_user_id`) в той же транзакции, после коммита `publish_effect`, затем `remove_blob` по списку хешей. `message_delete`: `require_active_caller_on`, затем `require_mode` (409 `INVESTIGATION_OFF` без режима), `delete_message_as_admin_on`, запись `message_delete` с `mode_id`, получатели - активные члены беседы, сигнал после коммита.
- **Маршруты и гейты.** Два тонких хендлера. `im_changed_gate`: оба в `OPS_MUTATORS`, `OPS_CALL_SITES`, `VERDICTS_MOD` (публикуют), `PUBLISHING_MOD` = 2; существующие проверки ядра переименованы на `delete_message_core_on`. `im_caller_active_gate`: TOTAL_MOD 7, CHECKED_MOD 6. `http_route_parity`: два временных вердикта (удаляет план 52-18). Роль-матрица: 401/403/200 для обоих, 409 без режима для удаления.
- **Тесты.** `chatmod_purge` (4): стирание при выключенном режиме (режим остаётся выключенным, в журнале нет mode_on/mode_off), все носители (тело, версии, FTS, строки вложений, файл), общий blob с копией пересылки и его удаление при последней ссылке, цитата на стёртое, отказы (живое, чужая беседа, не Admin). `chatmod_purge_delivery` (2, настоящий WS): онлайн-участник получает сигнал, офлайн-курсор получает надгробие `purged:true` без текста, история надгробия не содержит, неучастник и вышедший сигнала не получают. `chatmod_admin_delete` (4): 409 без режима, `deleted_by` = администратор, сигнал участнику, журнал без текста, архивная комната, диалог с отключённым собеседником, IDOR по беседе. Подключены в `suites/server.rs`.

## Мутационные доказательства

- Снят `publish_effect` из `message_purge`: `im_changed_gate::gate_changed_moderation_service_is_covered` красный («по вердикту публикует, но не публикует»).
- `require_mode` добавлен в `message_purge`: 6 тестов стирания красные (D-09 держит `chatmod_purge_works_with_mode_off_and_erases_every_carrier`).
- `require_mode` снят из `message_delete` (подставлен литерал состояния): красный `chatmod_admin_delete_requires_mode_then_soft_deletes_foreign_message`.
- Откат каждой мутации подтверждён пустым `git diff` по сервису.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Сигнатуры принимают ключ режима**
- **Found during:** Task 2
- **Issue:** план описывал `message_purge(caller, conv, mid)`, но журналу нужен канал (`via`), а десктоп появится в 52-18.
- **Fix:** параметр `key: ModKey`, `via` берётся из него; для HTTP это `Browser`, как в плане.
- **Commit:** 84a6ca8b

**2. [Rule 3 - Blocking] Хаб сигналов у сервиса модерации**
- **Issue:** `ImModerationService` не имел хаба, публиковать сигнал было нечем.
- **Fix:** поле `hub`, билдер `with_im_hub`, подключение в `AppCtx::build`.
- **Commit:** 84a6ca8b

**3. Дополнительные файлы вне списка плана**
- `crates/trackly-app/src/context.rs`, `crates/trackly-app/src/dto/chat_moderation.rs` (устаревший комментарий у `ModActionResponseDto`), `crates/trackly-infra/tests/im_purge.rs` (тест админского удаления на уровне infra), `crates/trackly-app/tests/chatmod_support/mod.rs` (общий мир трёх файлов, `super::im_support` работает и в suite, и отдельно).

## Deferred Issues

- Полный `pnpm --dir ui lint` не запускался: план не трогает фронтенд.
- Команды Tauri для двух маршрутов появятся в плане 52-18; до тех пор вердикты паритета временные.

## Auto-approved checkpoints

Нет.

## Known Stubs

Нет. Клиентская обработка надгробия и кнопки в UI - планы 52-08 и 52-09.

## Threat Flags

Нет новой поверхности сверх плана: T-52-07-01..04 закрыты (роль, режим, тесты носителей, проверка беседы, журнал в транзакции).

## Verification

- `infra_tests -- im_` (127), `app_server -- im_ attachment chatmod` (336), `app_gates -- im_changed_gate im_caller_active_gate moderation http_route_parity suite_wiring`, `app_auth -- chatmod`.
- `cargo fmt --all -- --check`, `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings`, privacy-хук на каждом коммите.

## Self-Check: PASSED

- 6f71fb6b feat(52-07): ядро удаления и удаление сообщения администратором в im_ops
- 84a6ca8b feat(52-07): message_purge и message_delete в сервисе модерации, маршруты, гейты, матрица ролей
- 9a873f82 test(52-07): стирание навсегда, доставка по WS и дельте, удаление чужого сообщения
