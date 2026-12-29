---
phase: 56-request-chat-im
plan: 10
subsystem: api
tags: [chat, requests, mentions, reactions, drafts, access]
requires:
  - phase: 56-09
    provides: "im_sync по явному id, сводка, прочтение поимённо"
provides:
  - "Упоминание, ответ и реакция в заявке - личные обращения адресата, и при заглушении"
  - "im_ops::draft_on - черновик одной беседы; im_draft_list заявок не отдаёт"
  - "Тест доступа на каждый маршрут im_*, сверяемый с роутером"
affects: [56-12, 56-14, 56-15, 56-21, 56-22, 56-23, 56-26]
tech-stack:
  added: []
  patterns:
    - "personal_allowed_on: личные поводы заводятся только тем, кому доставляются события"
key-files:
  created:
    - crates/trackly-app/tests/request_chat_drafts.rs
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/services/request_chat_service.rs
    - crates/trackly-app/tests/request_chat_ops.rs
    - crates/trackly-app/tests/im_kind_matrix.rs
    - crates/trackly-app/tests/im_conv_access.rs
    - crates/trackly-app/tests/suites/chat.rs
key-decisions:
  - "im_mention_unread пишется уже прочитавшим, а не тем, у кого сообщение впереди курсора"
  - "im_reactions_unread по недоступной заявке отвечает пустым списком, а не 404"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 10: операции в беседе заявки Summary

**Обращения, реакции и черновики заявки работают по доступу без строк `im_members`; закрытая заявка, чужие и перенесённые сообщения проверены по HTTP на каждом маршруте.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `1697d27a` | обращения, реакции, черновики; 7 тестов |
| 2 | `a03963f3` | операции, доступ, закрытая заявка, перенесённые; 13 новых тестов |

Во второй задаче отказов в сервисе не нашлось: правила записи и авторства уже действовали, добавлены только
тесты.

## Как теперь

- `unreadMentionCount` заявки смотрит и на курсор, и на `im_message_reads`: прочитанное поимённо обращением не
  считается, а добавленное в него правкой считается один раз.
- `im_reactions_unread` отдаёт заявку только по `conversationId`. Без него и в `im_list` её нет: значок без беседы
  в Link не появится.
- Потерявшему доступ новые реакции и упоминания не заводятся, прежние не отдаются.
- `im_draft_list` заявки исключает в SQL, черновик заявки отдаёт только `request_chat_open` и только владельцу.
- `mentions_seen_on`, `reactions_seen_on`, `reaction_unread_count_on` и `im_mention_notices` от `im_members` не
  зависели: доступ проверяет сервис, код не менялся.

## Проверки

| Проверка | Итог |
|---|---|
| `app_chat`, фильтры `request_chat` и `chat_` | 118 прошли: `request_chat_ops::` 23, `request_chat_drafts::` 7 |
| `app_server`: фильтры плана, `im_conv_access`, `im_everyone`, `im_forward`, `im_message_info`, `im_sync`, `im_read`, `chatmod_` | 270 прошли, тесты есть у каждого фильтра |
| `infra_tests`, фильтры `im_` и `request_chat` | 285 прошли, 1 пропущен (замер объёма) |
| `app_gates`, 11 гейтов плана | 191 прошёл, тесты есть у каждого гейта |
| `cargo fmt --check`, clippy `--workspace --all-targets -D warnings` | чисто |

Разовая порча исходников, восемь поломок (фильтр черновиков, учёт поимённого прочтения при счёте и при записи,
обращения потерявшему доступ, реакции без проверки доступа, запись в закрытую заявку, авторство, поисковый
индекс): каждую поймали новые тесты.

## Deviations from Plan

1. **[Rule 1] `mention_unread_record_on` пишет тем, кто сообщение уже прочитал**, а план велит наоборот: тем, у
   кого `seq` выше курсора. Непрочитанные и так считаются по `seq`; лишняя строка оставила бы счётчик после
   чтения. Прочитавший - это курсор или строка `im_message_reads`.
2. **[Rule 3] Изменён `im_sqlite.rs`, его нет в списке плана:** там считается `unreadMentionCount`.
3. **404 на каждом маршруте, кроме двух списков с фильтром:** `im_sync` и `im_reactions_unread` отвечают
   постороннему пустым списком, как и по несуществующей беседе. Отказ отличал бы одну от другой.
4. **Правлены ожидания двух тестов прежнего поведения:** `im_kind_matrix` (черновиков заявки в общем списке нет,
   реакции по id есть) и `im_conv_access` (черновик заявки сохранён, но в `im_draft_list` не виден).
5. Реакции заявки потерявшему доступ больше не записываются (`personal_allowed_on`); в плане этого не было.

## Для следующих планов

- **12:** ожидания по операциям и ролям готовы в `request_chat_ops` (`addressed_routes`, `six_writes`).
- **14:** закрытие заявки черновик пока не стирает: он лежит в базе, но не отдаётся.
- **15:** при объединении `im_mention_unread` и `im_reaction_unread` надо переносить вместе с сообщениями: у них
  свой `conversation_id`.
- **21, 22:** после просмотра вызывать `im_mentions_seen`: чтение не гасит обращение, добавленное правкой.
- Новый маршрут `im_*` в `http/im.rs` требует строки в `request_chat_ops` и в `im_kind_matrix`.
- `im_typing`: повтор с того же места ограничитель отбрасывает с ответом 200 раньше проверки доступа. Сигнал не
  уходит, поэтому не менялось.

## Не проверено

- Живое приложение и браузер: интерфейс новую модель заявок ещё не показывает.
- Файлы сообщений заявки (план 13) и вызовы через Tauri (план 12).
- Весь workspace тестов и `pnpm lint` (план 36); файлы UI не менялись.
- Старые `chat_access`, `chat_send`, `chat_idempotent_send`, `chat_http` не удалены, их смысл перенесён, кроме
  файлов и прежнего предела 4000 знаков.
- RCH-01, RCH-04, RCH-13 не отмечены Complete: ими заняты следующие планы.

## Self-Check: PASSED

Файл `request_chat_drafts.rs` и коммиты `1697d27a`, `a03963f3` на месте.
