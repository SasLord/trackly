---
phase: 56-request-chat-im
plan: 15
subsystem: api
tags: [chat, requests, repairs, merge, unread]
requires:
  - phase: 56-02
    provides: "split_read, im_message_reads, признак переноса"
  - phase: 56-14
    provides: "закрытие заявки стирает черновики и возвращает их владельцев"
provides:
  - "request_chat_merge::merge_request_conversations_on: слияние бесед двух заявок"
  - "merge_into_open выбирает путь по признаку переноса в своей транзакции"
  - "RENUMBER_EXEMPT в im_changed_gate"
affects: [56-26, 56-27, 56-36]
tech-stack:
  added: []
  patterns:
    - "Прочтения снимаются до перенумерации и пишутся заново вместе со временем каждого сообщения"
key-files:
  created:
    - crates/trackly-infra/src/repos/request_chat_merge.rs
    - crates/trackly-infra/tests/request_chat_merge.rs
  modified:
    - crates/trackly-infra/src/repos/mod.rs
    - crates/trackly-infra/tests/suites/infra.rs
    - crates/trackly-app/src/services/repair_service.rs
    - crates/trackly-app/tests/repair_chat_merge.rs
    - crates/trackly-app/tests/im_changed_gate.rs
key-decisions:
  - "Черновики источника стирает закрытие заявки, а не слияние: иначе пропал бы сигнал владельцам"
  - "last_seq источника растёт на 1, чтобы открытая у кого-то лента заметила изменение"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 15: объединение заявок и их чатов Summary

**При объединении переписка источника вливается в беседу цели по времени, с реакциями, ответами, ревизиями и прочтениями; пока перенос не прошёл, работает прежний путь по `chat_messages`.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `b36117fa` | `merge_request_conversations_on`, 15 тестов, `RENUMBER_EXEMPT` с тремя мутантами |
| 2 | `899fd688` | ветка в `merge_into_open`, сигналы, 5 новых тестов объединения |

## Таблицы с `conversation_id`

| Таблица | Что делает слияние |
|---|---|
| `im_messages` | новые `conversation_id`, `seq = rev`; пометка источника |
| `im_mentions`, `im_reaction_unread` | новые `conversation_id` и `seq` |
| `im_mention_unread`, `im_mention_absent` | новый `conversation_id` |
| `im_reader_state` | курсор цели пересчитан; заглушение цели важнее; строки источника остаются |
| `im_read_advances` | у обеих удалены, у цели собраны заново |
| `im_drafts` | источника стирает закрытие заявки, цели не меняются |
| `im_moderation_log` | не меняется |
| `im_members`, `im_pins`, `im_added_notice` | у заявок строк нет |

По `message_id` держатся сами: `im_reactions`, `im_message_revisions`, `im_message_reads` (строки добавляются), файлы, поиск, ответы.
Список сверяет со схемой тест `every_table_with_a_conversation_has_a_verdict`: новая таблица без решения его уронит.

## Проверки

| Проверка | Итог |
|---|---|
| `infra_tests`: `request_chat_merge::` | 15 прошли |
| `infra_tests`: `request_chat` (все) | 87 прошли, 1 пропущен (`ignored`) |
| `app_repairs` целиком (в нём `repair_chat_merge::`, `repair_merge::`) | 147 прошли |
| `app_chat`: `request_chat` | 115 прошли |
| `app_gates`: гейты плана и `request_status_write_gate` | 190 прошли, у каждого фильтра есть `ok` |
| `tx_atomicity_gate` (в 4 потока) | 13 прошли |
| `history_write_sites_gate`, `chat_changed_gate` | прошли |
| clippy всего workspace `-D warnings`, `cargo fmt --check` | чисто |
| `check-request-statebar.mjs` | OK |

Прочтения сверены перебором на 40 случайных парах бесед: множество прочитанного, время каждого прочтения и счётчики у всех прежние.
Разовая проверка порчей: 11 поломок в модуле слияния, каждую поймал хотя бы один тест.

## Deviations from Plan

**1. `clear_drafts_on` в слиянии не вызывается.** Черновики источника с файлами в той же транзакции стирает
`set_request_status_in_tx` (план 14) и возвращает владельцев для сигнала. Стёртые раньше, они в этот список не
попали бы, и владельцы не узнали бы. Держит тест `merging_clears_drafts_of_the_source_only`.

**2. `last_seq` источника увеличивается на 1.** В плане названа только цель; иначе `rev` в сигнале источника не
отличался бы от уже известного клиенту.

**3. Лишний `AttachmentsChanged` по источнику**, если вместе с сообщениями ушли файлы: его «Вложения» изменились.
По цели он уходит и тогда, когда обычных файлов не было.

**4. Цепочка в тестах двух видов.** Заявка-цель всегда с устройством, а источник - без него, поэтому через сервис
можно лишь влить две заявки в одну. Настоящая цепочка А -> Б -> В проверена на уровне репозитория.

**5. `tx_atomicity_gate.rs` не менялся:** зелёный без правок.

## Для следующих планов

- План 26: после объединения у всех сообщений цели новые `seq` и `rev`; открытую ленту цели проще открыть заново.
  В источнике `im_sync` вернёт пустую дельту без `reload`: ушедшие сообщения клиент убирает сам (перечитать ленту
  по `RequestChatChanged` или по `mergedIntoRequestId`).
- План 27: у ответа `attentionRev` равен `seq`, после объединения он вырастет. Уведомление по нему показало бы
  старый ответ как новый.
- Беседы нет у одной из заявок после переноса - объединение отвечает ошибкой, а не теряет переписку.

## Не проверено

- Живое приложение: лента при объединении у открывших чат (клиентская часть - планы 26 и 27).
- Весь workspace тестов (план 36).
- Скорость слияния на больших беседах не измерялась.
- RCH-01 и RCH-03 не отмечены Complete: ими заняты следующие планы.

## Self-Check: PASSED

Созданные файлы и оба коммита на месте.
