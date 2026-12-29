---
phase: 56-request-chat-im
plan: 09
subsystem: api
tags: [chat, requests, read-receipts, sync]
requires:
  - phase: 56-08
    provides: "conversation_dto_on, involved_user_ids_on, request_unread_count_on"
  - phase: 56-38
    provides: "маршрут request_chat_unread"
provides:
  - "repos::request_chat: side_on (RequestSide), other_side_user_ids_on, other_side_read_seq_on, read_by_other_on, message_readers_on, advance_request_read_on"
  - "DTO: movedFromRequestId, readByOther, legend, isDesktopAdmin; readOnlyReason = request_closed"
  - "im_sync отдаёт беседу заявки по явному id"
affects: [56-10, 56-15, 56-17, 56-21, 56-22, 56-24, 56-25]
tech-stack:
  added: []
  patterns:
    - "Строка im_message_reads важнее курсора при ответе «когда прочитано»"
key-files:
  created:
    - crates/trackly-app/tests/request_chat_reads.rs
  modified:
    - crates/trackly-infra/src/repos/request_chat.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-core/src/domain/im.rs
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_conv_access.rs
    - crates/trackly-app/tests/im_kind_matrix.rs
    - crates/trackly-app/tests/im_dto_golden.rs
    - crates/trackly-app/tests/suites/chat.rs
    - crates/trackly-infra/tests/request_chat_repo.rs
    - crates/trackly-infra/tests/im_foreign.rs
    - packages/chat/src/types.ts
    - ui/scripts/fixtures/chat-messages/dto-visibility.json
key-decisions:
  - "Строки im_message_reads ниже курсора не удаляются: иначе перенесённое прочтение получило бы время (D-27)"
  - "Отключённый специалист, успевший прочитать, по-прежнему даёт ✓✓"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 09: чтение беседы заявки Summary

**Сводка, синхронизация, галочки и «Информация» работают в беседе заявки: ✓✓ ставит другая сторона, «Ещё не прочитали» называет только участвующих, перенесённое прочтение остаётся без времени.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `6a26b09e` | «другая сторона», поля DTO, золотая фикстура, типы |
| 2 | `3ce15e36` | `sync`, сводка, `mark_read`, «Информация», тесты |

Закрыто и то, что оставил план 08: `title` («Заявка №N»), `readOnlyReason` (`request_closed`), `canPin`
(Менеджер или Администратор, пока заявка открыта).

## Проверки

| Проверка | Итог |
|---|---|
| `app_chat` целиком | 100 прошли, из них `request_chat_reads::` 11 |
| `app_server`: `im_sync`, `im_message_info`, `im_read`, `im_unread`, `im_read_only`, `im_conv_access`, `im_kind_matrix` | 73 прошли, тесты есть у каждого фильтра |
| `app_server`, остальные `im_` и `chatmod_` | прошли |
| `app_gates`, 11 гейтов плана | 191 прошёл, тесты есть у каждого гейта |
| `infra_tests`, фильтры `im_` и `request_chat` | 285 прошли, 1 пропущен (замер объёма) |
| `trackly-core`, `domain::im` | 41 прошёл |
| `export_bindings`, `check-chat-messages` с селфтестом, svelte-check `ui` и `link-ui` | чисто |
| `cargo fmt --check`, clippy `--workspace --all-targets -D warnings` | чисто |

Таблица D-08: 3 вида автора x 5 видов читателя, ожидания выписаны; каждая ячейка проверена и курсором, и
поимённым прочтением.

Разовая порча исходников, семь поломок (время поимённого прочтения берётся из курсора, прочитавшие остаются в
«Ещё не прочитали», нет `request_closed`, закреп в закрытой заявке, `readByOther` всегда `false`, обычный
счётчик вместо `request_unread_count_on`, нет подписи десктопа): каждую поймал `request_chat_reads`.

## Deviations from Plan

1. **[Rule 1] `advance_request_read_on` не удаляет строки `im_message_reads` ниже нового курсора**, хотя план
   это велит. После удаления время бралось бы из нового продвижения, и перенесённое прочтение получило бы время,
   которого не было (против D-27). Строка остаётся, её время, даже неизвестное, важнее курсора. На счётчик и
   `readByOther` оставшиеся строки не влияют.
2. **`deny_unknown_fields` в запросы `im_*` не добавлен** (T-56-09-03): отказ сломал бы клиентов, которые шлют
   лишнее поле. Подмена невозможна и так: неизвестные поля отбрасываются. Это проверено тестом
   `origin_is_served_and_cannot_be_forged`.
3. **[Rule 3] Изменён `trackly-core/src/domain/im.rs`, его нет в списке плана:** код `request_closed` добавлен в
   `ReadOnlyReason`.
4. **Правлены ожидания двух тестов прежнего поведения:** `im_kind_matrix` (sync по явному id отдаёт заявку) и
   `im_conv_access` (в «Ещё не прочитали» есть участник; раньше список был пуст по допущению фазы 55).
5. `im_ops::advance_read_on` для заявки зовёт ту же `advance_request_read_on`: второй копии правила нет.

## Для следующих планов

- **10:** `unreadMentionCount` заявки ещё считается по одному курсору и не смотрит в `im_message_reads`.
- **15:** при объединении переносить `at_utc` в `im_message_reads`: «Информация» берёт время оттуда раньше, чем из
  `im_read_advances`. Строка может быть и у сообщения ниже курсора.
- **17:** «Информация» режима расследования для заявки пока пуста (`message_readers_on` в `im_sqlite.rs`);
  готовая выборка - `request_chat::message_readers_on`.
- **21, 22:** `im_sync` отдаёт заявку, только если её id есть в `conversationIds`; одного курсора мало. Сводка
  приходит всегда. `readByOther` бывает `true` только выше `peerLastReadSeq`. `ownTick` галочек в заявке ещё не
  рисует.
- **24, 25:** `legend` есть только у своего сообщения. Имя «Администратор (десктоп)» приходит готовым в списке
  прочитавших; в «Реакциях» остаётся ФИО из базы. `ReadOnlyBar` причину `request_closed` ещё не знает.

## Не проверено

- Живое приложение и браузер: интерфейс этих полей ещё не показывает.
- Весь workspace тестов и полный `pnpm lint` (план 36).
- RCH-05 не отмечен Complete: им заняты следующие планы.

## Self-Check: PASSED

Файл `request_chat_reads.rs` и коммиты `6a26b09e`, `3ce15e36` на месте.
