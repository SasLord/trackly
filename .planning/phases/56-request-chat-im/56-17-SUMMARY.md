---
phase: 56-request-chat-im
plan: 17
subsystem: api
tags: [chat, requests, moderation, investigation, audit]
requires:
  - phase: 56-05
    provides: "беседа заявки открывается расследованием по id"
  - phase: 56-08
    provides: "events_dto_on: события заявки без проверки доступа"
  - phase: 56-09
    provides: "request_chat::message_readers_on"
provides:
  - "ImModerationService::requests_list: заявки расследования, поиск по номеру и участвующим"
  - "conversation_open: поля request и events, в том числе у удалённой заявки"
  - "requestId и requestDeleted в строках «Удалённых» и журнала"
  - "fileDeleted: файл удалён из «Вложений», а не убран правкой"
affects: [56-18, 56-33, 56-34, 56-35, 56-36, 56-39]
tech-stack:
  added: []
  patterns:
    - "Участвующие в заявке (D-07) определены в одном месте: request_chat::acted_sql"
key-files:
  created: []
  modified:
    - crates/trackly-infra/src/repos/request_chat.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/src/repos/im_moderation_sqlite.rs
    - crates/trackly-app/src/dto/chat_moderation.rs
    - crates/trackly-app/src/services/im_moderation_service.rs
    - crates/trackly-infra/tests/im_access.rs
    - crates/trackly-app/tests/request_chat_files.rs
key-decisions:
  - "Поиск и показ участников берут один состав D-07, включая тех, кто только выполнял действия"
  - "Файл с отметкой удаления, на который ссылается последний документ сообщения заявки, считается удалённым из «Вложений»"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 17: расследование заявок, запросы и сервис Summary

**Сервис модерации отдаёт список переписок по заявкам и открывает чат любой заявки, в том числе удалённой, только в режиме расследования; «Удалённые» и журнал подписывают беседу «Заявка №N».**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `0d392aac` | запросы репозитория, 5 тестов |
| 2 | `cf00bead` | сервис, DTO, инвентарь гейта, 2 теста |
| 2 | `15da81aa` | тест мест ремонтной заявки |

## Что отдаёт сервер

- `requests_list {query, offset, limit}` -> `{migrated, total, rows}`. В `participantNames` первые три человека, автор
  заявки первым; `participantTotal` - всего. До переноса `migrated: false`, список пуст.
- Поиск: начало номера («12», «№12», «Заявка №12») или ФИО участвующего. По текстам не ищет.
- `conversation_open`: `request` (у других бесед `null`) и `events`. `placePath` заполнен только у ремонта,
  `servicePlacePath` - место открытого захода в сервис.
- «Удалённые» и журнал: `requestId`, `requestDeleted`; их поиск понимает номер и участвующих.
- Участники заявки: роль у всех `member`, `active: false` у того, кто потерял доступ. Удаление заявки на `active` не влияет.
- «Информация о сообщении»: прочитавшие с поимённым временем, системная запись подписана «Администратор (десктоп)».
- Вложения: новый признак `fileDeleted`. С `removedByEdit` вместе не бывает.

## Проверки

| Проверка | Итог |
|---|---|
| `infra_tests`: `im_access`, `im_deleted`, `im_foreign`, `im_moderation_repo`, `request_chat*` | 139 прошли, 1 помечен ignored (замер объёма) |
| `export_bindings` | прошёл |
| `app_server`: `chatmod_`, `im_kind_matrix` | 80 прошли |
| `app_gates`: 11 гейтов плана | 196 прошли, у каждого фильтра есть тесты |
| `app_chat`: `request_chat` | 117 прошли |
| clippy всего workspace с `-D warnings`, `cargo fmt --check` | чисто |
| `check-chat-moderation` и его selftest, `svelte-check` в `ui` | зелёные |

Разовая проверка порчей: 5 поломок (признак файла в ленте, признак в истории правок, флаг переноса, начало номера,
порядок участвующих), каждую поймал тест.

## Deviations from Plan

**1. [Rule 1 - ошибка из плана 13] Файл, удалённый из «Вложений», выдавался за убранный правкой.** Исправлено на
сервере в ленте, истории правок и «Показать». Комнаты и диалоги отвечают как раньше.

**2. Поиск по участвующим шире плана.** План называл автора, участников и авторов сообщений; добавлены те, кто
выполнял действия по заявке. Они видны в списке участников, и поиск по показанному ФИО должен находить заявку.

**3. Файлы вне списка плана.** Общие запросы заявки лежат в `request_chat.rs`, `merged_into` в
`request_chat_service.rs` открыта для модуля. Поле заявки для журнала берёт `request_refs_on`, а не `ModLogRow`:
тесты репозитория журнала работают на схеме V072, где колонки `request_id` ещё нет.

**4. Обновлены ожидания прежних тестов.** `im_kind_matrix` и `chatmod_mode` ждали, что заявок в «Удалённых» нет;
теперь требуют обратного (D-25). В образец `foreign-feed.json` добавлено поле `fileDeleted`.

**5. Два теста сервиса сверх плана** в `request_chat_files.rs`: различие файлов, список и открытие удалённой заявки.

`im_changed_gate.rs` не менялся: писатели остались у прежних функций. `ui/src/bindings.ts` в git не хранится,
файл пересоздан локально.

## Для следующих планов

- **39:** в репозитории есть `ModRequestsListRequestDto` и `ModRequestsListResponseDto`; в `bindings.ts` они появятся
  вместе с командой. Проверка четырёх маршрутов вне режима и матрица ролей - там же.
- **33:** клиентская часть подписи файла за ним. Сейчас `modApi.ts` поля `fileDeleted` не знает, и `RevisionsModal`
  просто не показывает у такого файла подпись. Нужны поле и текст «Файл удалён».
- **33:** полоса состояния ждёт `repair`: собрать его из `placePath` и `servicePlacePath`.
- **33, 34:** заявки уже приходят в «Удалённые» и журнал, в том числе в Link, со старыми текстами экранов.

## Не проверено

- Живое приложение и вид новых строк на экране.
- `mergedIntoRequestId` в ответе открытия тестом не покрыт: берётся той же функцией, что в `request_chat_open`.
- Скорость поиска по ФИО на большой базе не измерялась.
- Весь workspace тестов и полный `pnpm lint` (план 36). `svelte-check` в `link-ui` не запускался: его файлы не менялись.
- RCH-06 не отмечен Complete: им заняты планы 18, 33-37, 39.

## Self-Check: PASSED

Коммиты `0d392aac`, `cf00bead`, `15da81aa` и изменённые файлы на месте.
