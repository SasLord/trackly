---
phase: 57-link-requests
plan: 06
subsystem: requests
tags: [axum, tauri, requests, chat, unread, link]
requires: ["57-05"]
provides:
  - "request_chat_unread: requestType, involved, mentions, reactions, lastSeq, lastAuditId по заявке и maxAuditId"
  - "request_chat::unread_items_on, request_chat::journal_max_id_on"
affects: [57-07, 57-16, 57-28, 57-29, 57-30]
tech-stack:
  added: []
  patterns:
    - "Граница непрочитанных сообщений строится из того же SQL-условия, что и их число"
key-files:
  created: []
  modified:
    - crates/trackly-infra/src/repos/request_chat.rs
    - crates/trackly-app/src/dto/request_chat.rs
    - crates/trackly-app/src/services/request_chat_service.rs
    - crates/trackly-app/tests/request_chat_reads.rs
    - crates/trackly-app/tests/request_chat_open.rs
    - crates/trackly-app/tests/requests_feed.rs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
    - crates/trackly-app/tests/chatmod_requests_purge.rs
    - ui/scripts/check-unread-store-behavior.mjs
key-decisions:
  - "maxAuditId - последняя запись всего журнала, а не только событий заявок"
  - "Строка с count 0 приходит, только если есть упоминания или реакции"
requirements-completed: []
completed: 2026-12-31
---

# Phase 57 Plan 06: Непрочитанное заявок Summary

**`request_chat_unread` одним ответом отдаёт по каждой заявке число, упоминания, реакции и границы, а также последнюю запись журнала.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `4ace4879` | выборка, DTO, сервис; тесты с прежним полным ответом |
| 2 | `74763107` | семь тестов, случай и два мутанта в гейте стора |
| 2 | `4051ec34` | случаи, которые пропустили мутации |

## Как устроено

- `count` берётся из прежнего `unread_summary_on`, его SQL не менялся. Упоминания и реакции считают `unread_mention_count_on` и `reaction_unread_count_on`, как в ленте.
- В ответ входят видимые заявки с непрочитанным и те, где есть только метка упоминания (правка прочитанного) или реакции. `ad_register` не входит ни у кого.
- `lastSeq` и `lastAuditId` - наибольшие среди непрочитанных чужих; 0 - таких нет.
- `maxAuditId` читается в той же транзакции. До переноса переписки он настоящий, а `items` пуст.

## Результаты проверок

- `app_chat` целиком - 145, из них `request_chat_reads::` - 18 (новых 7). Сверка с `requests_feed` - отдельный тест `unread_agrees_with_the_feed` на шести людях.
- `app_server` по фильтрам `requests_feed`, `requests_search`, `chatmod_requests`, `im_kind_matrix`, `request_chat_search`, `http_route_parity` - 67; `app_auth role_endpoint_matrix::` - 63; `infra_tests request_` - 123, 1 пропущен (`ignored`); `app_gates` - 437, 1 пропущен; `export_bindings` - 1.
- `clippy -D warnings` и `cargo fmt --check` - без замечаний.
- Гейт стора зелёный, 18 мутантов красные; `lint:pool` в `ui` - 304 из 304; `svelte-check` в `ui` и `link-ui` - 0 ошибок.
- 14 мутаций выборки, все красные; без мутации тот же бинарник зелёный, исходник возвращён. С первого раза выжили четыре, под них дописаны случаи в `request_chat_reads.rs`.

## Deviations from Plan

- Четыре тестовых файла вне списка плана сверяли полный прежний ответ и обновлены под новые поля: `request_chat_open`, `requests_feed`, `role_endpoint_matrix`, `chatmod_requests_purge`. Последний сравнивает ответ до и после стирания без `maxAuditId`: стирание само пишет в журнал.
- `unreadStore.svelte.ts` менять не пришлось: нули он уже отбрасывал. Гейт теперь держит это и для строк с упоминаниями и реакциями.
- `ui/src/bindings.ts` перегенерирован, но в коммит не вошёл: файл в `.gitignore`.
- `lint:pool` шёл 588 с и дольше трёх минут вызова, поэтому среда увела его в фон; его конца дождались, код 0.

## Не проверено

- Скорость на большой базе не измерялась: к прежнему подсчёту добавился второй запрос и по два коротких на каждую заявку ответа.
- После последнего коммита (только `request_chat_reads.rs`) заново прогнаны `clippy`, `fmt` и `app_chat`; остальные наборы - до него.
- Весь набор тестов workspace, гейты `link-ui` (кроме `svelte-check`) и сборка под Windows не запускались.

## Для следующих планов

- Число заявок с непрочитанным считать по `count > 0`, а не по длине `items`.
- `maxAuditId` растёт от любой записи журнала, не только по заявкам: годится как граница «старое/новое», но не как признак новых событий заявок.
- Заглушённые заявки остаются в `items`; их номера - в `mutedRequestIds`, правило применяет клиент.
- Старый сервер новых полей не шлёт: клиенту Link читать отсутствие как 0 и не считать ответ битым.
- LRQ-05 остаётся Pending: уведомлений и значков ещё нет.

## Self-Check: PASSED

Файлы и коммиты из этого документа на месте.
