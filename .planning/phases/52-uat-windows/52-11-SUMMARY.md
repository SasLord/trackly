---
phase: 52-uat-windows
plan: 11
subsystem: chat-moderation
tags: [foreign-read, investigation-mode, journal, gate, read-only]
requires: [52-09]
provides:
  - "SqliteImRepository: conversations_all_on, conversation_mod_row_on, mod_participants_on, foreign_history_page_on (только чтение)"
  - "im_ops::attachment_state_on (только чтение)"
  - "ImModerationService: conversations_list, conversation_open, history, message_info"
  - "POST /api/v1/chatmod_conversations_list, chatmod_conversation_open, chatmod_history, chatmod_message_info (только Admin, только в режиме)"
  - "ui/scripts/fixtures/chat-moderation/foreign-feed.json (golden ChatModMessageDto)"
affects: [52-14, 52-15, 52-16, 52-18]
key-files:
  created:
    - crates/trackly-infra/tests/im_foreign.rs
    - crates/trackly-app/tests/chatmod_no_read_effect.rs
    - crates/trackly-app/tests/chatmod_log_counts.rs
    - ui/scripts/fixtures/chat-moderation/foreign-feed.json
  modified:
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/tests/suites/infra.rs
    - crates/trackly-app/src/services/im_moderation_service.rs
    - crates/trackly-app/src/http/chat_moderation.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/suites/server.rs
decisions:
  - "Все четыре операции принимают ModKey (как 52-07/52-09): канал via для журнала берётся из ключа"
  - "conversations_list: Touch::No (срок не продлевает), журнала нет; history и message_info: Touch::Yes, журнала нет; conversation_open: Touch::Yes и ровно одна запись conv_open в той же транзакции писателя (D-01, D-05)"
  - "Пагинация списка бесед - offset/limit (как в уже существующем ModConversationsListRequestDto), а не курсор (last_message_at, id) из текста плана"
  - "Чужая история читается через history_page_on с окном member_window(0, None): advance_read_on и mark_read в сервисе модерации отсутствуют вовсе (структурный, а не фильтрующий гарантия)"
  - "У удалённого сообщения bodyJson/bodyText = последний живой снимок, deletedBody остаётся None; стёртые навсегда исключены запросом"
  - "message_info отдаёт только прочитавших по im_members: администратор-неучастник в списке отсутствует, потому что его нет среди членов"
metrics:
  tasks: 3
  completed: 2026-12-22
---

# Phase 52 Plan 11: чтение чужих бесед Summary

Администратор в режиме расследования получает список бесед, открывает чужую беседу (одна запись в журнале), листает историю и смотрит «Информацию о сообщении», не оставляя следа в прочтениях, закрепах, черновиках, счётчиках и «Информации» автора.

## Что сделано

- **infra.** `conversations_all_on` (все комнаты и диалоги, признак foreign = администратор не действующий участник, время последнего неудалённого текстового сообщения без текста, первые три участника без системной записи и удалённых, поиск по названию и ФИО, не по текстам), `conversation_mod_row_on`, `mod_participants_on` (полный состав с признаком «состоит сейчас»), `foreign_history_page_on` (окно «всё», стёртые навсегда исключены, удалённые телом последнего живого снимка с `deleted_at_utc` и признаком «удалил не автор»). `im_ops::attachment_state_on` для признака «файла нет на диске/убрано правкой».
- **Сервис.** Четыре функции; порядок в замыкании `require_active_caller_on` -> `require_mode` -> данные. Собственный `ChatModMessageDto` через `mod_messages_on`; обычный `to_dto` мессенджера не менялся. Подписки на `ImHub` у администратора нет, живого обновления чужой ленты нет.
- **Маршруты и гейты.** Четыре тонких хендлера. `im_caller_active_gate`: TOTAL_MOD 13 / CHECKED_MOD 12. `im_changed_gate`: вердикт `conversation_open` (не публикует), PUBLISHING_MOD остаётся 2. `http_route_parity`: четыре временных вердикта (удаляет план 52-18). `role_endpoint_matrix`: 401/403/409/200 для каждого из четырёх.
- **Тесты.** infra `im_foreign` (8): метка foreign, исключение purged, тело снимка, пагинация, отсутствие записи в БД (`total_changes`), отсутствие UPDATE/INSERT/DELETE в исходнике новых запросов. app `chatmod_no_read_effect` (5): равенство снимка `im_members`/`im_read_advances`/`im_pins`/`im_drafts`/`last_seq`, счётчика непрочитанного и «Информации» автора до и после; участники не получают `im_changed`; 409 для всех четырёх без режима и без следа; список срок не продлевает, история продлевает; удалённые телом снимка и стёртых нет; golden-фикстура разбирается серверным DTO и сериализуется обратно побайтно. `chatmod_log_counts` (2): одна запись `conv_open` на открытие, догрузка/«Обновить»/список/сведения записей не добавляют, повторное открытие даёт новую запись, в журнале нет текста; своя беседа без метки foreign; несуществующий id -> 404 без записи.

## Мутационные доказательства

- Снят `require_mode` из `history`: красные `chatmod_read_without_mode_is_409_for_all_four_and_leaves_no_trace` и `chatmod_list_does_not_extend_mode_but_history_does`.
- `Touch::No` -> `Touch::Yes` в `conversations_list`: красный `chatmod_list_does_not_extend_mode_but_history_does`.
- Откат обеих мутаций подтверждён `git checkout` файла сервиса; `git status` чист.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Offset вместо курсора в списке бесед**
- **Issue:** план описывает курсор `(last_message_at, id)` и параметр `kind`; контракт `ModConversationsListRequestDto` (план 52-02, уже зеркалится в `modApi.ts`) содержит `query/offset/limit` и `total`.
- **Fix:** реализован offset/limit по существующему DTO; фильтра по виду нет (в DTO его нет). Порядок: по последнему сообщению, затем по id.

**2. [Rule 3 - Blocking] Сигнатуры принимают ModKey**
- Как в 52-07 и 52-09: канал `via` для журнала берётся из ключа режима.

**3. Дополнительные файлы вне списка плана**
- `crates/trackly-infra/src/repos/im_ops.rs`: `attachment_state_on` (только чтение). Не мутатор: гейты `im_changed_gate` не затронуты.

### Ограничение фикстуры

План упоминает кейсы «с цитатой» и «с закрепом» в `foreign-feed.json`, но `ChatModMessageDto` (контракт 52-02) не содержит полей цитаты и закрепа. Фикстура покрывает: обычное, изменённое, удалённое автором, удалённое администратором, системную строку, вложение. Поля цитаты/закрепа добавит план, который расширит DTO вместе с клиентом.

## Deferred Issues

- `pnpm --dir ui lint` целиком не запускался (правило фазы). `check-gate-coverage.mjs` [C5] краснеет из-за `check-focus-outline.mjs`: `packages/chat/src/components/Feed.svelte:537` (bare `outline: none` без пары `box-shadow`) - пришло с планом 52-10, к этому плану отношения не имеет и не исправлялось.
- Команды Tauri для четырёх маршрутов появятся в плане 52-18; до тех пор вердикты паритета временные.

## Auto-approved checkpoints

Нет.

## Known Stubs

Нет. `deletedBody` в `ChatModMessageDto` всегда `None` намеренно: тело удалённого лежит в `bodyJson/bodyText` (D-04).

## Threat Flags

Нет новой поверхности сверх плана: T-52-11-01..05 закрыты (режим серверно на всех четырёх с тестом 409; список без текстов; запись в той же транзакции; нет `advance_read_on`; IDOR - 404 на несуществующую беседу и сообщение другой беседы).

## Verification

- `infra_tests -- im_foreign` (8), `app_server -- chatmod_` (43), `app_gates -- im_changed_gate im_caller_active_gate http_route_parity suite_wiring` (71), `app_auth -- chatmod_` (11).
- `cargo fmt --all -- --check`, `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings`, privacy-хук на каждом коммите. `--list`: im_foreign 8, chatmod_log_counts + chatmod_no_read_effect 7.

## Self-Check: PASSED

- 9ec04f3d feat(52-11): запросы списка бесед и чужой истории без побочных эффектов
- 11ef8538 feat(52-11): чтение чужих бесед: список, открытие, история, информация
- 3d4e288a test(52-11): просмотр чужого не двигает прочтения, одно нажатие - одна запись
