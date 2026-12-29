---
phase: 56-request-chat-im
plan: 08
subsystem: api
tags: [chat, requests, events, unread, mentions, gate]
requires:
  - phase: 56-04
    provides: "перенос и признак request_chat_im_migrated"
  - phase: 56-07
    provides: "ImPublisher, request_audience_on"
provides:
  - "RequestChatService (ctx.request_chat): open, events, events_read, unread, people, mute"
  - "dto::request_chat; requestId и canPin в ImConversationDto; specta::Type у сводки беседы и черновика"
  - "repos::request_chat: request_viewer_on, conversation_id_on, people_with_access_on, involved_user_ids_on, muted_request_ids_on, last_resolution_index, bare_action"
  - "StateScope::Events; events_dto_on и conversation_dto_on (pub(crate))"
affects: [56-09, 56-11, 56-13, 56-17, 56-20, 56-26, 56-38]
tech-stack:
  added: []
  patterns:
    - "Операции по номеру заявки: require_active_caller_on, затем request_viewer_on, затем признак переноса"
key-files:
  created:
    - crates/trackly-app/src/dto/request_chat.rs
    - crates/trackly-app/src/services/request_chat_service.rs
    - crates/trackly-app/tests/request_chat_open.rs
  modified:
    - crates/trackly-infra/src/repos/request_chat.rs
    - crates/trackly-infra/src/repos/im_access.rs
    - crates/trackly-app/src/services/im_publish.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/context.rs
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - packages/chat/src/types.ts
key-decisions:
  - "Событие файла сообщения без маркера message_id не показывается и не считается"
  - "placePath берётся из notes у repair_accept, repair_move, repair_send; notes у них тогда пуст"
  - "До переноса readAuditId равен последнему событию: непрочитанного нет"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 08: RequestChatService Summary

**Шесть операций чата заявки за одним сервисом: доступ проверяется по БД раньше признака переноса, поэтому постороннему любое состояние отвечает одним и тем же 404.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `7f7fda4d` | DTO, запросы людей, событий, заглушения; `requestId` и `canPin` |
| 2 | `de47de37` | `RequestChatService`, `ctx.request_chat`, `StateScope::Events`, гейты |

## Проверки

| Проверка | Итог |
|---|---|
| `infra_tests`, фильтр `request_chat` | 68 прошли, 1 пропущен (замер объёма) |
| `infra_tests`, фильтр `im_access` | 26 прошли |
| `app_chat` целиком | 89 прошли, из них `request_chat_open::` 13 |
| `app_gates`, 11 гейтов плана | 191 прошёл, у каждого гейта есть тесты в выводе |
| `app_server`: `im_conv_access`, `im_kind_matrix`, `im_mute`, `im_dto_golden` | 27 прошли |
| `--lib`: `services::im_`, `health` | 27 и 5 прошли |
| `load_20k` в `--release` (перенос со сверкой) | 1,99 с, до фильтра было 1,98 с |
| `check-chat-messages`, svelte-check `ui` и `link-ui` | чисто |
| `cargo fmt --check`, clippy `--workspace --all-targets -D warnings` | чисто |

Мутанты гейтов: публикация до `.await` в `events_read` и `mute` каждым методом издателя, писатель без вердикта,
проверка вызывающего убрана или стоит после доступа во всех шести функциях.

Разовая порча исходников, шесть поломок (признак раньше доступа, `events` без владельца, `mute` мимо заявки,
роль из сеанса, курсор без предела, результат без снятия `custom:`): каждую поймал `request_chat_open`.

## Deviations from Plan

1. **[Rule 1] Счётчик мог не погаснуть.** Удаление файла сообщения из «Вложений» пишется в аудит без
   `message_id`. Старая лента такое событие прятала, а счётчик считал; раньше его гасило открытие вкладки, а
   при чтении «когда увидели» погасить нечем. Теперь лента, счётчик и предел курсора берут одно множество.
   Тот же фильтр добавлен в `legacy_unread_summary_on`, иначе сверка INV-5 откатила бы перенос. Следствие:
   у таких заявок счётчик после обновления меньше прежнего на число невидимых событий.
2. **[Rule 3] Изменён `im_access.rs`, его нет в списке плана:** доступ по номеру заявки вынесен в
   `request_parent_for_on`, чтобы правило не повторялось.
3. **[Rule 3] Изменён `im_publish.rs`:** добавлен `StateScope::Events`. В `ImHub` он не уходит никогда.
4. **У сервиса нет `clock`:** ни одна из шести операций не пишет время.
5. **События вложений читаются прямо из `audit_log`, а не через `AttachmentService::history`:** источник тот же,
   но `auditId` известен всегда. `null` в контракте остался, сейчас его не бывает.
6. **`tx_atomicity_gate` не менялся:** обе записи идут в транзакции, строк реестра не требуется.
7. Тест «`showNotes` ровно у одного» на полном ответе стоит в `request_chat_open` (задача 2); в задаче 1
   проверена функция выбора.

## Для следующих планов

- **38:** методы принимают `(&Identity, request_id, …)`; тела запросов - `RequestChatRefDto`,
  `RequestChatEventsReadRequestDto`, `RequestChatMuteRequestDto`. У `unread` тела нет.
- **09:** `can_pin` в `build_conversation_dto` пока всегда `false`; `title` и `readOnlyReason` заявки ещё пусты.
- **13:** аудит файлов сообщений писать с `message_id`. Для стёртого файла это обязательно: строки `attachments`
  уже нет, и фильтр по ней не сработает.
- **17:** `events_dto_on(conn, request_id)` доступ не проверяет и отдаёт события удалённой заявки.
- **20, 26:** `action` приходит как в аудите, с `custom:` или без; место - в `placePath`, у этих событий `notes`
  пуст. У стёртого файла `mime` пустой, `available = false`.
- `events_read` и `mute` до переноса отвечают 404 и своей заявке: клиенту в `not_migrated` их не звать.
- `people` содержит и самого вызывающего.

## Не проверено

- Маршрутов и команд ещё нет (план 38): HTTP, десктоп и живое приложение не проверялись.
- Весь workspace тестов и полный `pnpm lint` (план 36).
- Скорость `unread` на большом журнале событий с новым фильтром отдельно не измерялась.
- RCH-01, RCH-05, RCH-08 не отмечены Complete: их закрывают следующие планы.

## Self-Check: PASSED

Созданные файлы и коммиты `7f7fda4d`, `de47de37` на месте.
