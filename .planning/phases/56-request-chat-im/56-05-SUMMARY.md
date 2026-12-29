---
phase: 56-request-chat-im
plan: 05
subsystem: api
tags: [chat, requests, access, mentions, pin, forward, moderation]
requires:
  - phase: 56-03
    provides: "request_chat_backfill::run_on для основы тестов"
provides:
  - "ConversationKind: allows_forward_from, allows_forward_to, allows_mention_all"
  - "im_access::active_role_on - pub, роль из базы"
  - "tests/request_chat_support: world(), ready(), request_conv(), send/sent/react/edit/delete"
affects: [56-10, 56-17, 56-18, 56-30]
tech-stack:
  added: []
  patterns:
    - "Список расследования и открытие по id - два разных SQL-фильтра"
key-files:
  created:
    - crates/trackly-app/tests/request_chat_support/mod.rs
    - crates/trackly-app/tests/request_chat_ops.rs
  modified:
    - crates/trackly-core/src/domain/im.rs
    - crates/trackly-infra/src/repos/im_access.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/services/im_moderation_service.rs
    - crates/trackly-app/tests/im_forward.rs
    - crates/trackly-app/tests/im_kind_matrix.rs
    - crates/trackly-app/tests/im_conv_access.rs
    - crates/trackly-app/tests/chatmod_mode.rs
    - crates/trackly-app/tests/suites/chat.rs
    - crates/trackly-infra/tests/im_access.rs
key-decisions:
  - "Посторонний, системный и несуществующий адресат упоминания в заявке получают один и тот же отказ"
  - "Беседа заявки открывается расследованием по id, но в списке «Беседы» её нет"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 05: Политики беседы заявки Summary

**В беседе заявки работают упоминания имеющих доступ, закреп Менеджером и Администратором и пересылка наружу. «@все» и пересылка в заявку закрыты для всех, правила проверяет сервер в транзакции.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `f82194bb` | Предикаты вида, фильтры расследования, проверка упоминаний |
| 2 | `14d5bf6b` | Закреп, `request_chat_support`, тесты закрепа, упоминаний и пересылки |

## Проверки

| Проверка | Итог |
|---|---|
| `trackly-core im::` | 26 прошли |
| `infra_tests`, фильтр `im_` (в нём `im_access::`) | 213 прошли |
| `app_chat`: `request_chat_ops::` | 10 прошли |
| `app_server`: `im_forward`, `im_mentions`, `im_message_pin`, `im_kind_matrix`, `im_conv_access`, `chatmod_mode`, `im_attachments` | 82 прошли |
| `app_gates`, 11 гейтов из плана | 183 прошли, у каждого гейта есть `ok` |
| `cargo fmt --check`, clippy всего workspace с `-D warnings` | чисто |

Разовая проверка порчей, шесть поломок: нет запрета «@все», пропущен системный, пропущен посторонний,
роль закрепа из сессии, пересылка в заявку, заявка в списке расследования. Каждую поймал тест.

## Deviations from Plan

1. **[Rule 3] Правлены два теста вне списка файлов.** `im_conv_access.rs` и `chatmod_mode.rs` закрепляли
   прежнее поведение: заявка закрыта для пересылки и расследования. Проверка объявления сохранена
   целиком, для заявки добавлен свой тест: по id открывается с записью в журнал, в списках её нет,
   управление комнатами отвечает 404.
2. **Проверки упоминаний сделаны в задаче 1, а не 2.** Они включаются вместе с флагом: иначе между
   коммитами упоминание постороннего проходило бы.
3. **`request_chat_support` закоммичен в задаче 2** вместе с первым тестом, который его подключает:
   без него файл не компилировался бы и не был бы проверен.
4. **Сверх критериев:** `pin_uses_role_from_db`, закреп системным Администратором, `mention_insiders_ok`.

## Для следующих планов

- Правка сообщения заявки с упоминанием человека, который уже потерял доступ, отклоняется
  («упомянут неизвестный пользователь»), пока упоминание не убрано. Так требует план; в комнатах
  отсутствующий адресат отказа не даёт. Клиенту стоит показать понятный текст.
- План 10: доставка упоминания (`mention_unread_record_on`) всё ещё идёт через `im_members`: в заявке
  упоминание принимается, но счётчик и повод уведомления не появляются.
- План 17: `deleted_list_on` заявок не содержит; у открытой по id заявки пустые название и участники.
- План 18: «Удалить навсегда» для заявки уже доступно по id, но исходную строку `chat_messages` не стирает
  (D-31). Закрыть до подключения переноса (план 30).
- `request_chat_support` требует рядом `mod chat_support;` и `mod im_support;`.

## Не проверено

- Весь workspace и живое приложение: боевой код бесед заявок ещё не создаёт.
- Клиенты (`ui`, `packages`) не менялись и не проверялись.
- RCH-01, RCH-10 и RCH-11 не отмечены Complete: их ещё закрывают следующие планы.

## Self-Check: PASSED

Файлы и оба коммита на месте.
