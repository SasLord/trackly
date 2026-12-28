---
phase: 56-request-chat-im
plan: 02
subsystem: database
tags: [sqlite, migration, chat, requests, unread]
requires: []
provides:
  - "Схема V080: im_messages.moved_from_request_id, legacy_chat_id; im_reader_state.last_audit_id; im_message_reads"
  - "repos::request_chat: split_read, события, курсор событий, непрочитанное, признак переноса"
  - "legacy_unread_summary_on для сверки переноса"
affects: [56-03, 56-04, 56-08, 56-09, 56-15]
tech-stack:
  added: []
  patterns:
    - "Условие непрочитанного - одна константа SQL для сводки по заявкам и одной беседы"
key-files:
  created:
    - migrations/V080__request_chat_im.sql
    - crates/trackly-infra/src/repos/request_chat.rs
    - crates/trackly-infra/tests/request_chat_migration.rs
    - crates/trackly-infra/tests/request_chat_repo.rs
  modified:
    - crates/trackly-infra/src/repos/mod.rs
    - crates/trackly-infra/tests/suites/infra.rs
key-decisions:
  - "request_unread_count_on считает только сообщения: клиент по unreadCount ставит ленту на lastReadSeq + 1"
  - "advance_events_read_on сам проверяет доступ через access_on, как курсор сообщений"
requirements-completed: []
duration: 10min
completed: 2026-12-29
---

# Phase 56 Plan 02: Схема V080 и правила прочтения Summary

**V080 добавляет колонки переноса и таблицу `im_message_reads`, а `request_chat.rs` держит в одном месте правила прочтения, события заявки и счётчики.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `0a97c292` | Миграция V080 и её тесты |
| 2 | `c68c2cbf` | Модуль `request_chat.rs` и его тесты |

## Проверки

| Проверка | Итог |
|---|---|
| `infra_tests`: `request_chat_migration::` | 4 прошли |
| `infra_tests`: `migration_idempotency::` | 2 прошли |
| `infra_tests`: `request_chat_repo::` | 22 прошли |
| `infra_tests` целиком | 549 прошли, 0 упали |
| `trackly-infra --lib` | 181 прошёл, 0 упали |
| `app_gates`, 11 гейтов из плана | 182 прошли, 0 упали; у каждого гейта есть `ok` |
| `cargo fmt --check`, clippy `trackly-infra --all-targets -D warnings` | чисто |

Тест миграции сравнивает прежние строки и колонки **всех** таблиц, а не только `chat_*` и `im_*`.

Разовая проверка порчей: восемь поломок в `request_chat.rs` (без `DISTINCT`, без минуса у `m.id`,
`<>` вместо `IS NOT`, без предела и без монотонности курсора, чужая отметка прочтения, без
видимости для сотрудника, без водяного знака) - каждую поймал хотя бы один тест.

## Deviations from Plan

1. **[Rule 2] `advance_events_read_on` проверяет доступ.** План требовал монотонность и предел.
   Функция ещё и ничего не пишет постороннему, по удалённой заявке и по `ad_register`: так же
   устроен курсор сообщений `advance_reader_state_on`.
2. **Уточнение плана: `request_unread_count_on` считает только сообщения.** Клиент по
   `unreadCount > 0` открывает ленту на `lastReadSeq + 1`; непрочитанное событие сдвинуло бы её зря.

## Для следующих планов

- Заявке с непрочитанным событием `unread_summary_on` даёт больше, чем `request_unread_count_on`:
  сравнивать их (план 09) на заявке без непрочитанных событий.
- `split_read` принимает строки по возрастанию `seq`: `(seq, message_id, чужое, прочитано)`. Курсор 0
  значит «строку прочтения не писать».
- `AttachmentAuditRow.audit_id` из запроса всегда `Some`; `None` ставит сервис, когда событию из
  истории вложений не нашлось записи аудита.
- `advance_events_read_on` не пишет время и не публикует: сигнал шлёт сервис по `true`.
- `unread_summary_on` признак переноса не читает: до переноса она вернёт одни события, флаг проверяет
  сервис.
- База с V080 не откроется в старой сборке Trackly.

## Не проверено

- Миграция на настоящей рабочей базе: только на вымышленной. Обновление проверит живая проверка фазы.
- Скорость `unread_summary_on` на большом объёме не измерялась.
- RCH-03 и RCH-05 не отмечены Complete: их закрывают следующие планы.

## Self-Check: PASSED

Файлы и оба коммита на месте.
