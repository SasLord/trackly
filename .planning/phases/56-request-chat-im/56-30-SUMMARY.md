---
phase: 56-request-chat-im
plan: 30
subsystem: api
tags: [chat, requests, migration, startup, cleanup]
requires:
  - phase: 56-04
    provides: "request_chat_backfill::run_on со сверкой INV-1..8"
  - phase: 56-29
    provides: "интерфейс без единого вызова chat_*"
provides:
  - "переписка заявок переносится в im_* при первом запуске, целиком или никак"
  - "маршрутов и команд chat_* нет, запрос к ним отвечает 404 JSON"
  - "соответствие прежних проверок новым"
affects: [56-31, 56-32, 56-35, 56-36, 56-37]
tech-stack:
  added: []
  patterns:
    - "Тест состояния «до переноса» снимает признак сам (unmigrate), старая переписка поверх запуска - migrate_seeded"
key-files:
  created:
    - crates/trackly-app/tests/request_chat_migration_state.rs
  modified:
    - crates/trackly-app/src/context.rs
    - crates/trackly-app/src/http/mod.rs
    - crates/trackly-app/src/tauri_cmds/mod.rs
    - crates/trackly-app/src/specta_export.rs
    - crates/trackly-app/tests/request_chat_support/mod.rs
    - ui/scripts/fixtures/employee-allowed-commands.json
key-decisions:
  - "Паника внутри переноса ловится: иначе она уронила бы писателя базы и весь запуск"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 30: перенос при запуске Summary

**Старая переписка заявок переезжает в новый чат при первом запуске, одной транзакцией. Не вышло - база прежняя, программа работает, вкладка «Чат» говорит «не перенесена», следующий запуск пробует снова.**

## Коммиты

- `5d12b4d4` test - недостающие проверки дописаны в преемников до удаления
- `0be24059` feat - маршруты и команды `chat_*` удалены (Task 1)
- `5f333ca2` feat - перенос подключён к запуску (Task 2)

## Что доказано тестами

На временных базах, в том числе на старой базе со всеми ловушками плана 03 (23 сообщения, 8 заявок).

- **Сохранность.** После запуска порядок и тексты перенесённых сообщений те же, непрочитанное у всех пяти человек равно прежнему счётчику, таблицы `chat_*` не изменились. Полную сверку авторов, времени, файлов, прочтений и заглушений делает сам перенос (INV-1..8, план 04); без неё он не фиксируется.
- **Сбой.** Две причины: сообщение, которое новая модель не принимает, и расхождение на сверке (INV-6). В обоих случаях запуск проходит, `chat_*`, `im_*` и вложения прежние, заявки читаются и создаются, чат отвечает `not_migrated`, счётчики, поиск и список расследования пусты.
- **Повтор.** После устранения причины второй запуск переносит всё; заявка, созданная между запусками, получает рабочий чат.
- **Второй запуск** ничего не меняет, **пустая база** готова сразу.
- **Журнал.** На настоящих строках журнала видны только числа, коды и id (`INV-6: расхождений 1 (…5:4)`, `сообщение 900: too_long`).

Разовые порчи кода, все замечены и возвращены: вызов убран - красные 5 тестов из 5; ошибка фиксируется вместо отката - 2; ошибка роняет запуск - 2. Паника внутри переноса запуск не роняет (проверено разово, постоянного теста нет).

Время: 20 021 сообщение в 2007 заявках - 1,5 с в отладочной сборке на Mac.

## Тест -> преемник

Файлы новых тестов: `open`, `ops`, `files`, `media`, `drafts`, `lifecycle`, `reads`, `ws` = `request_chat_*.rs`. Жирным - дописано в этом плане.

| Прежний тест | Где проверяется теперь |
|---|---|
| `chat_access_roles_matrix` | `open::open_is_ok_for_everyone_with_access`, `ops::outsider_404_every_route` |
| `chat_access_ad_register_has_no_chat` | `ops::ad_register_has_no_chat` (ответ теперь 404, раньше 403) |
| `chat_access_missing_deleted_and_no_identity` | `open::missing_foreign_deleted_and_ad_register_are_the_same_404`, **`open::caller_without_a_user_is_forbidden_everywhere`** |
| `chat_send_in_open_statuses` | `ops::open_statuses_accept_the_same_writes` |
| `chat_send_closed_statuses_and_race` | `ops::closed_*_is_read_only`, `media::upload_closed_403` |
| `chat_send_text_limits` | **`ops::text_is_trimmed_limited_and_not_empty`** (предел теперь 20 000 знаков вместо 4000), `files::deleted_file_is_not_forwarded_and_not_quoted` (один файл без текста) |
| `chat_send_no_chat_and_forbidden` | `ops::outsider_404_every_route`, `ops::ad_register_has_no_chat` |
| `chat_send_files_promoted_with_audit` | `files::live_file_is_everywhere`; запись о добавлении файла больше не пишется, см. «Открытый вопрос» |
| `chat_send_forged_draft_ids` | `im_attachments`: `foreign_draft_file_is_rejected_and_untouched`, `file_from_other_conversation_is_rejected`, `missing_and_deleted_ids_are_rejected` |
| `chat_send_ws_after_commit_without_text` | `ws::send_signals_everyone_with_access` |
| `chat_feed_merge` | `open::events_carry_place_link_file_and_order`; «событие раньше сообщения» - `check-thread-events` |
| `chat_feed_message_file_in_bubble_only` | `files::live_file_is_everywhere`, `request_chat_repo::events_lists_filter_order_and_split_attachments` |
| `chat_not_in_audit` | **`open::messages_and_audit_do_not_mix`** |
| `chat_feed_resolution_block` | `open::specialist_comment_is_on_the_last_result_only` |
| `chat_feed_can_post_by_status` | `ops::open_statuses_accept_the_same_writes`, `ops::closed_*_is_read_only` |
| `chat_feed_author_roles_and_flags` | `request_chat_backfill::authors_and_client_ids`, `reads::origin_is_served_and_cannot_be_forged`; подпись роли у сообщения снята вместе с пузырями (D-01) |
| `chat_feed_max_size_matches_attachments` | `im_draft_attachments::im_draft_respects_size_limit_setting`, `media::video_limit_and_type_are_enforced` |
| `chat_feed_first_unread` | `check-chat-messages` S1, S2 (открытие от `lastReadSeq`) |
| `feed_exposes_client_msg_id_to_author_only` | **`ops::repeated_client_id_is_the_same_message`** (дописаны чужие глаза) |
| `chat_unread_counts_and_mark_read` | `reads::moved_message_with_eleven_files_counts_once`, `open::events_read_is_capped_monotonic_and_personal` |
| `chat_unread_scope_by_role` | `open::unread_shows_all_requests_to_staff_and_own_to_employees` |
| `chat_unread_message_file_not_double_counted` | `request_chat_repo::events_own_and_message_marker_do_not_count` |
| `chat_unread_baseline_watermark` | `request_chat_repo::events_cursor_null_means_baseline` |
| `chat_unread_mark_read_ws_after_commit_to_owner` | `ws::read_signals_everyone_once_per_advance` (прочтение теперь видят все с доступом, D-07) |
| `chat_unread_mark_read_forbidden_cases_and_no_identity` | `ops::outsider_404_every_route`, **`open::caller_without_a_user_is_forbidden_everywhere`** |
| `chat_mute_allowed_roles_idempotent_and_closed_request` | **`open::mute_is_personal_and_listed_without_unread`** (дописаны повтор и три закрытых статуса) |
| `chat_mute_forbidden_cases` | `open::missing_foreign_deleted_and_ad_register_are_the_same_404` |
| `chat_mute_isolated_and_counters_keep_growing` | `open::mute_is_personal_and_listed_without_unread` |
| `chat_mute_ws_once_to_owner_after_commit` | `ws::draft_and_mute_reach_only_their_owner` |
| `chat_http_access_by_role`, `chat_role_matrix_http` | `role_endpoint_matrix::request_chat_role_matrix_http` |
| `chat_http_send_and_closed` | `ops::closed_*_is_read_only` (через маршруты) |
| `chat_http_routes_are_json_not_spa` | `im_support::http::post` требует JSON в каждом тесте; **`http_route_parity::unknown_api_path_answers_json_404_not_spa`** проверяет шесть снятых путей |
| `chat_http_unread_summary_only_own_requests` | `open::unread_shows_all_requests_to_staff_and_own_to_employees` |
| `chat_http_set_muted_roundtrip` | `open::mute_is_personal_and_listed_without_unread` |
| `chat_drafts_discard_scoped_to_caller_and_request` | `drafts::drafts_of_two_requests_are_separate_and_seen_by_another_session`, `im_attachments::leaving_room_discards_only_own_draft_files` |
| `chat_drafts_blob_kept_while_referenced` | `im_draft_attachments::removed_draft_file_leaves_the_disk_at_once` |
| `chat_drafts_discard_access_rules` | `drafts::foreign_draft_is_served_to_nobody`; при закрытии заявки черновики стирает сервер (`lifecycle`) |
| `chat_drafts_purge_stale_only_old_drafts` | **`attachments_draft::attachments_draft_purge_stale_only_old_drafts`** (перенесён) |
| `chat_drafts_purged_on_startup` | **`attachments_draft::attachments_draft_purged_on_startup`** (перенесён) |
| `idempotent_send_replays_without_duplicate_or_event` | `ops::repeated_client_id_is_the_same_message`, `im_idempotent_send::replay_returns_original_without_row_or_signal` |
| `replay_after_request_closed_…`, `key_includes_…`, `invalid_client_id_…`, `replay_returns_client_msg_id` | `ops::repeated_client_id_is_the_same_message` |
| `send_without_client_id_unchanged` | снят: в `im_send` id обязателен |
| `chat_message_reaches_author_participant_staff_not_stranger`, `chat_read_changed_only_to_marker_owner` | `ws::socket_frames_reach_insiders_and_not_the_outsider` |
| `desktop_bridge_*` (три теста) | `ws::desktop_window_follows_its_identity`, `ws::desktop_bridge_emit_is_gated` |

## Проверки

- `export_bindings`, clippy всего workspace `-D warnings`, `cargo fmt`.
- `app_chat` 128, `app_server` 770, `app_gates` 441 (с `tx_atomicity_gate`, 1 пропущен заранее), `app_auth` 176, `app_repairs` 147, `app_attachments` 222, остальные наборы `trackly-app` и четыре набора `link-app`.
- `svelte-check` в `ui` и `link-ui`, `check-employee-api`, все 288 шагов `ui lint` (пул из 4 процессов, пишущие в дерево - по одному).
- `grep '"/api/v1/chat_'` по `crates/trackly-app/src` пуст. Стенд `stand_chat_access` запущен на временной базе и поднялся.

## Deviations from Plan

**1. [Rule 2] Паника ловится** (`catch_unwind` в `migrate_request_chat`): писатель базы один, паника в нём остановила бы запуск.

**2. Перенос вынесен в функцию `migrate_request_chat`** в `context.rs`. Она получает только писателя и время.

**3. Проверка 404 снятых путей** стоит в `http_route_parity`, где уже была такая же для неизвестных путей.

**4. ADR 0003** называл `chat_send` и удалённый тест, обе строки исправлены.

## Открытый вопрос

Прежний чат писал в журнал заявки «файл добавлен» при отправке файла в сообщении. Новый чат этого не делает с плана 28, поэтому в «Истории» заявки такой строки у новых файлов нет: видны только удаление, восстановление и стирание. Старые записи на месте. План об этом молчит.

**Решено 2026-12-29: пользователь попросил вернуть.** Запись делает `claim_draft_attachment_on` в транзакции отправки и правки, только у чата заявки; тесты в `request_chat_files.rs`. В ленте чата и счётчике строка не появляется. Файл, убранный правкой, отдельной строки «удалён» не даёт.

## Не проверено

- Настоящая база: перенос шёл только на вымышленных данных. **При первом запуске на рабочей dev-базе он сработает сам.**
- Windows: время переноса и сам запуск.
- Экран вкладки вживую: ответы сервера проверены по HTTP, в браузере и окне вкладку не открывали (планы 35, 37).
- Отсутствие событий во время запуска прямо не наблюдалось: каналы рождаются внутри запуска. Видно по коду (каналов у переноса нет) и по пустым таблицам упоминаний.

## Для следующих планов

- **31:** живы `ChatService`, `chat_sqlite.rs`, `dto/chat.rs`, `ParentKind::MessageDraft`, фоновая `purge_stale_drafts` и два её теста в `attachments_draft.rs` (удалить вместе с ней); `ChatMessage` и `ChatReadChanged` в `packages/transport/src/ws.ts` и `ui/src/bindings-phase6.ts`; строки U4 в `check-unread-store-behavior`. Загрузка файла в `message_draft` через `attachments_upload` ещё принимается: после переноса такой черновик чистит только `purge_stale_drafts`.
- **31, 36:** в тестах состояние «до переноса» давать через `unmigrate`, старую переписку - через `migrate_seeded`.
- **35:** на стенде беседа заявки заводится сама при создании заявки.

## Self-Check: PASSED

Новый файл и три коммита на месте, названные планом файлы удалены, все тесты-преемники из таблицы существуют.
