---
phase: 56-request-chat-im
plan: 31
subsystem: api
tags: [chat, requests, cleanup, gates]
requires:
  - phase: 56-29
    provides: "интерфейс без вызовов chat_*"
  - phase: 56-30
    provides: "перенос при запуске, маршрутов chat_* нет"
  - phase: 56-18
    provides: "purge_message_on стирает и строку chat_messages (D-31)"
provides:
  - "в Rust нет сервиса, репозитория, DTO и событий старого чата"
  - "legacy_chat_write_gate: в chat_* пишут ровно два места"
  - "инвентарь сигналов видит записи журнала заявки и из репозитория"
affects: [56-33, 56-34, 56-35, 56-36, 56-37]
tech-stack:
  added: []
  patterns:
    - "Запись журнала в trackly-infra прослеживается по вызывающим до сервиса, сигналить обязан сервис"
key-files:
  created:
    - crates/trackly-app/tests/legacy_chat_write_gate.rs
  modified:
    - crates/trackly-app/src/context.rs
    - crates/trackly-app/src/dto/printer.rs
    - crates/trackly-app/src/services/attachment_service.rs
    - crates/trackly-core/src/domain/attachments.rs
    - crates/trackly-infra/src/repos/request_chat_merge.rs
    - crates/trackly-app/tests/chat_audit_signal_inventory.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/attachments_draft.rs
    - packages/transport/src/ws.ts
key-decisions:
  - "Объединение заявок до переноса переставляет строки chat_messages одной функцией legacy_move_messages_on, вторым и последним исключением гейта (D-33)"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 31: остатки старого чата в Rust Summary

**Сервиса, репозитория, DTO и событий старого чата больше нет. Таблицы `chat_*` остались источником переноса, писать в них могут ровно два места, и это держит гейт.**

## Коммиты

- `bf380ad1` feat - прежний сервис чата удалён (Task 1)
- `242d5410` feat - старых событий нет, запись в `chat_*` под гейтом (Task 2)
- `cb882543` test - права записи в чат и роли загрузки под проверкой

## Что сделано

- Удалены `chat_service.rs`, `dto/chat.rs`, `chat_sqlite.rs`, `ParentKind::MessageDraft`, фоновая `purge_stale_drafts`, варианты `ChatMessage` и `ChatReadChanged` на сервере и в двух файлах типов клиента. Миграции и таблицы не тронуты.
- Загрузка в `message_draft` отвечает 400. Оставшаяся от старой базы строка чтение вложений не ломает (T-56-31-02).
- **`legacy_chat_write_gate`** обходит все `crates/*/src`. Разрешено: `im_ops.rs::purge_message_on` (D-31) и `request_chat_merge.rs::legacy_move_messages_on` (D-33), по одному `UPDATE chat_messages`. Имя таблицы, подставленное в SQL, тоже краснит.
- **«Приложен файл» (da66e876)** сохранён вместе с тестами в `request_chat_files.rs`. Инвентарь `chat_audit_signal_inventory` раньше видел только `trackly-app`; теперь он находит запись в репозитории, доходит по вызовам до `im_service.rs::send_request` и `edit` и требует от обоих сигнала. Сырые `INSERT INTO audit_log … 'request'` в `auth.rs` тоже попали под проверку, все четыре места сигналят.

## Кто чистит черновики

- `message_draft`: новых нет. Строки удаляет успешный перенос, файлы - проверка целостности (при запуске и раз в сутки). Если перенос не прошёл, строки лежат до удачного.
- `im_draft`: срока давности нет намеренно, файл живёт вместе с черновиком. Убранный из черновика файл исчезает сразу, закрытие и удаление заявки черновики стирают.

## Тест -> преемник

Жирным - дописано в этом плане. `backfill`, `repo`, `open`, `ops`, `media` = `request_chat_*.rs`.

**`chat_repo.rs`, 12 тестов**

| О чём был тест | Где проверяется теперь |
|---|---|
| сообщения туда и обратно | `backfill::messages_keep_author_time_source_and_order`, `backfill::authors_and_client_ids` |
| отбор событий | `repo::events_lists_filter_order_and_split_attachments` |
| файлы сообщения вместе с удалёнными | **`attachments_repo::message_attachments_listed_with_deleted_and_unbound_one_by_one`**, `backfill::soft_deleted_and_erased_files` |
| отметки прочтения | `repo::events_cursor_is_monotonic_and_capped`, `im_message_ops::advance_read_records_time_only_on_progress` |
| наибольшие id | `repo::max_audit_id_without_events_is_zero`, `repo::events_cursor_is_monotonic_and_capped` |
| свои и чужие непрочитанные | `repo::unread_null_author_counts_and_own_does_not`, `repo::legacy_summary_counts_old_tables_only` |
| сообщение с файлом считается раз | `repo::events_own_and_message_marker_do_not_count` |
| точка отсчёта без отметки | `repo::events_cursor_null_means_baseline` |
| видимость счётчика | `repo::unread_visibility_staff_employee_participant` |
| привязка черновиков к сообщению | `im_attachments`: `foreign_draft_file_is_rejected_and_untouched`, `file_from_other_conversation_is_rejected`, `missing_and_deleted_ids_are_rejected`, `repeated_foreign_file_is_still_rejected` |
| список и удаление черновиков | `im_draft_attachments`: `im_draft_list_returns_only_own_files`, `removed_draft_file_leaves_the_disk_at_once` |
| заглушение | `open::mute_is_personal_and_listed_without_unread`, `repo::muted_ids_respect_visibility_and_live_requests` |

**`chat_changed_gate.rs`**

| Гейт | Где проверяется теперь |
|---|---|
| A, B: сигнал после писателя, вердикт у каждой записи | `im_changed_gate` |
| C: чат не перечитывает дерево мест | **`im_changed_gate::gate_chat_never_reloads_the_tree`** |
| D: статус решается внутри писателя | **`im_changed_gate::gate_write_permission_is_decided_in_the_transaction`** (семь операций), **`mutation_write_permission_outside_the_transaction_is_red`** |

**`attachments_draft.rs`, 9 тестов**

| Прежний тест | Где проверяется теперь |
|---|---|
| `upload_roles_and_status` | **тот же тест на `im_draft`**: 4 роли с доступом, посторонний, 6 статусов, `ad_register` |
| `no_audit_and_no_event`, `from_message_flag`, `rejects_forbidden_type_in_batch` | те же тесты, переведены на `im_draft` |
| `hidden_from_public_paths` | `im_draft_attachments::im_draft_files_private_to_author_even_for_admin` |
| `stranger_not_found_by_id` | `im_attachments::request_attachments_equal_missing_for_outsider` |
| `http_stranger_not_found` | `media::upload_outsider_404` |
| `purge_stale_only_old_drafts`, `purged_on_startup` | сняты вместе с функцией, см. «Кто чистит черновики» |

**`dto/printer.rs`**, три теста старых событий: `request_chat_visibility_table`, `request_chat_personal_state_visible_only_to_owner`, `request_chat_events_serialize_without_message_text`.

**`chat_thumbs`** переведён на `im_*`: прежние проверки сохранены (их 17, было 16), файл сверяется ещё и в списке вложений заявки. Посторонний теперь получает 404 вместо 403.

## Проверки

- `export_bindings` (`bindings.ts` не изменился), `cargo fmt`, clippy всего workspace `-D warnings`.
- `trackly-app`: `app_chat` 132, `app_server` 770, `app_auth` 176, `app_gates` 424 и отдельно `tx_atomicity_gate` 13, `app_attachments` 218, `app_repairs` 147, `app_reports` 179, `app_cartridges` 93, `app_acts` 346, `app_devices` 292, `app_places` 99, `app_groups` 201, внутренние 561.
- `trackly-infra`: `infra_tests` 606, внутренние 181. `trackly-core`: 240. Красных нет.
- После `tx_atomicity_gate` и наборов, где правок уже не было, менялись только `im_changed_gate.rs`, `attachments_draft.rs`, комментарий в `attachments_repo.rs` и формат одной фикстуры. `app_gates` (без `tx_atomicity_gate`), `app_attachments` и тесты `attachments_repo` после этого повторены.
- `svelte-check` в `ui` и `link-ui`, все 290 шагов `ui lint`. Один был красным, `prettier` на `cases.json`; файл отформатирован, повтор `prettier` и трёх затронутых гейтов с самопроверками зелёный.
- Мутанты новых гейтов красные, они живут постоянными тестами: лишняя запись в девяти видах SQL и трёх местах, подставленное имя таблицы, пропавшее исключение, пропавший сигнал, новый писатель журнала, проверка права до писателя и после коммита.
- `grep -w` по `ChatService`, `SqliteChatRepository`, `MessageDraft` в `crates` пуст. Без `-w` находится `RequestChatService`: это новый сервис. `chat_message"` и `chat_read_changed` в `packages`, `ui/src`, `link-ui/src` не встречаются.

## Deviations from Plan

**1. [Rule 3] `chat_changed_gate.rs` удалён в Task 1**, а не в Task 2: он читает удалённый `chat_service.rs` и без него падает.

**2. [Rule 2] Дописаны три проверки** (`cb882543`): право писать внутри транзакции, дерево мест, матрица загрузки. Первые две после удаления `chat_changed_gate` не держал никто.

**3. [Rule 2] Инвентарь сигналов расширен на `trackly-infra` и сырые `INSERT`.** Имена файлов в нём теперь с каталогом: `http/auth.rs` и `services/auth.rs` раньше сливались.

**4. `ws_heartbeat.rs` и `ws_resync_required.rs` не менялись**: старых событий в них уже нет.

## Открытый вопрос

После удаления остался код без потребителей, план о нём молчит, поэтому он не тронут:

- `trackly-core/src/domain/chat.rs`: `ChatRejectCode`, `exceeds_limit`, `MAX_TEXT_CHARS`, `author_role_label` используют только собственные тесты;
- `SqliteAttachmentRepository::list_message_attachments_on` оставлен по плану, вызывает его только тест.

Удалить их или оставить?

## Не проверено

- Живая база, Windows и экран: программа и сервер не запускались (планы 35, 37).
- `link-app` не прогонялся: его код не менялся, clippy workspace его собирает.

## Для следующих планов

- **33:** серверных изменений для расследования здесь нет. Событий `chat_message` и `chat_read_changed` в типах нет, живые - `request_chat_changed` и `request_chat_state`.
- **34:** `packages/transport/src/ws.ts` общий с Link, оттуда ушли два типа; `svelte-check` в `link-ui` зелёный.
- **35, 37:** вживую посмотреть строку «Приложен файл» в «Истории» заявки после отправки файла в чате.
- **36:** «в `chat_*` не пишем» уже держит `legacy_chat_write_gate`, второй такой не нужен. Новая запись журнала заявки из `trackly-infra` требует строки в `INFRA` файла `chat_audit_signal_inventory.rs`.

## Self-Check: PASSED

Новый гейт и три коммита на месте, пять названных файлов удалены, миграции не тронуты, все тесты-преемники из таблиц существуют.
