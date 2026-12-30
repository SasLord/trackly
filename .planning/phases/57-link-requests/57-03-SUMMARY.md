---
phase: 57-link-requests
plan: 03
subsystem: requests
tags: [sqlite, requests, feed, access, link]
requires: ["57-01"]
provides:
  - "request_feed::feed_page_on: страница заявок по ключу (активность, id)"
  - "request_feed::feed_rows_by_ids_on: те же строки по списку id"
  - "request_chat::last_event_on и unread_of_on для других выборок репозитория"
affects: [57-04, 57-05, 57-06]
tech-stack:
  added: []
  patterns:
    - "Сначала ключи страницы, затем поля только её строк"
    - "Отбор событий, видимость и непрочитанное берутся из request_chat, не копируются"
key-files:
  created:
    - crates/trackly-infra/src/repos/request_feed.rs
    - crates/trackly-infra/tests/request_feed_sql.rs
  modified:
    - crates/trackly-infra/src/repos/request_chat.rs
    - crates/trackly-infra/src/repos/mod.rs
    - crates/trackly-infra/tests/suites/infra.rs
key-decisions:
  - "Стёртое навсегда сообщение последним не считается: его не показывает и лента чата"
  - "До признака переноса беседы не читаются вовсе, даже если их строки есть"
requirements-completed: []
completed: 2026-12-31
---

# Phase 57 Plan 03: SQL ленты заявок Summary

**Заявки выбираются по последнему сообщению или событию, страницами по ключу `(активность, id)`, с предпросмотром, счётчиками и доступом внутри SQL.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `bce963f4` | `request_feed.rs`, общие запросы в `request_chat.rs` |
| 2 | `e0529007` | 16 тестов выборки |

## Как устроено

- Активность: максимум из создания заявки, последнего сообщения и последнего видимого события. При равном времени последним считается сообщение.
- Удалённое сообщение остаётся последним и держит место строки, но текст и файлы для него не выбираются.
- `ad_register` и удалённые заявки исключены безусловно, чужие отсекает `visibility_sql` в обеих функциях.
- `list_events_on`, `list_attachment_audit_on` и `unread_summary_on` в `request_chat.rs` разделены на общий запрос и обёртку. Их результат прежний, лента пользуется теми же запросами.

## Результаты проверок

- `infra_tests`, фильтры `request_feed_sql::` и `request_chat`: 103 прошли, 1 пропущен (`ignored`), из них 16 новых.
- `clippy -D warnings` для `trackly-infra` и `cargo fmt --check` без замечаний, `cargo check -p trackly-app` собирается.
- `OFFSET` в `request_feed.rs` нет, файл 365 строк.
- Порча условия курсора (`<` на `<=`) красит `equal_activity_on_page_border_comes_once` и `request_raised_between_pages_loses_nobody`.
- Всего 14 мутаций, все красные: курсор (2), `ad_register`, видимость, удалённая заявка, текст и файлы удалённого, равенство времени, стёртое сообщение, черновик закрытой, признак переноса, `has_more`, состав группы, порядок последнего события. Все возвращены.

## Deviations from Plan

- `FeedLast::Event` несёт готовую запись `LastEvent` (`Request` или `File`), а не отдельные поля: автор, имя и время лежат в ней. Так план 04 сможет вызвать существующие `request_event_dto` и `file_event_dto`.
- `UNREAD_MESSAGES_SQL` остался закрытым: лента берёт непрочитанное через `unread_of_on`.
- Черновик закрытой заявки не отдаётся, как и при открытии её чата.

## Не проверено

- Скорость на большой базе не измерялась. Замер 47 мс из исследования сделан на похожем запросе, не на этом коде.
- Весь набор тестов workspace и сборка под Windows не запускались.

## Для следующих планов

- Обе функции звать в одной читающей транзакции; `staff` брать по роли из базы.
- `feed_page_on` предел размера страницы не проверяет, `feed_rows_by_ids_on` не ограничивает число id: пределы ставит план 04.
- Если последнее событие - результат заявки (`last_resolution_index` от него не `None`), это и есть последний результат: `show_notes` ставить `true`, текст брать из `request.resolution_notes`.
- `FeedMessage.text` уже прошёл `preview_text` (таблица сведена к тексту). В `files` только живые файлы: сообщение без текста, у которого все файлы удалены, придёт с пустыми `text` и `files`.
- При стирании сообщения навсегда активность заявки может уменьшиться, и строка опустится.
- LRQ-01 и LRQ-06 остаются Pending: маршрута и экранов ещё нет.

## Self-Check: PASSED

Файлы и коммиты из этого документа на месте.
