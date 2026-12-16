---
phase: 51-link
plan: 08
subsystem: im-server
tags: [mentions, attention, unread, im_sync, rust]
requires: ["51-01", "51-05"]
provides:
  - ImMessageDto.attention / attentionRev
  - ImConversationDto.unreadMentionCount / lastRev
affects: [im_service, im_ops, im_sqlite, packages/chat types]
key-files:
  created:
    - crates/trackly-app/tests/im_mentions.rs
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/tests/im_unread.rs
    - crates/trackly-app/tests/im_dto_golden.rs
    - crates/trackly-app/tests/suites/server.rs
    - packages/chat/src/types.ts
    - ui/scripts/fixtures/chat-messages/dto-visibility.json
decisions:
  - "Приоритет attention: mention > reply > all; added только у системной строки с меткой читателя."
  - "added_notice_insert_on вызывается внутри create_room_on/add_members_on (im_ops), а не в сервисе: та же транзакция, один путь для всех вызывающих."
  - "mentions_clear_on вызывается внутри delete_message_on (im_ops)."
  - "У вышедшего участника lastRev = left_seq, unreadMentionCount = 0."
metrics:
  tasks: 3
  completed: 2026-12-17
---

# Phase 51 Plan 08: Серверные признаки внимания Summary

Сервер считает «упоминает меня / ответ мне / @все / меня добавили», счётчик непрочитанных обращений и стартовый курсор lastRev; клиент ничего не вычисляет.

## Что сделано
- Репозиторий: `mentions_replace_on` (диф желаемого набора, новым строкам rev правки), `mentions_clear_on`, `added_notice_insert_on`, `unread_mention_count_on`, `last_rev_on`, `attention_for_page_on` (3 запроса на страницу сообщений).
- Сервис: запись упоминаний в send (в транзакции вставки), в edit (только при реальном изменении), очистка в delete, метки «добавили» в room_create/members_add; attention/attentionRev в history/sync/send/edit/delete через единый `build_dtos_on`; unreadMentionCount и lastRev в list/sync через `conv_extras_on`. Заглушение счётчик не меняет (D-04). Новых сигналов нет.
- types.ts и golden-фикстура дополнены новыми полями (гейт M4 check-chat-messages зелёный).
- Тесты: `im_mentions.rs` T1..T11 (в suite app_server), дополнен im_unread.

## Гейты
- `cargo test -p trackly-app --test app_server -- im_` 298 ok; `--test app_gates -- im_` 58 ok (включая im_changed_gate); `cargo test -p trackly-infra --lib` 179 ok.
- fmt, clippy -D warnings (app+infra), `node ui/scripts/check-chat-messages.mjs`, check-privacy зелёные.

## Deviations from Plan
- [Rule 3] Тесты im_* собраны в suite-бинарники (`app_server`, `app_gates`), поэтому verify-команды плана `--test im_mentions` заменены на `--test app_server -- im_...`; `im_mentions` добавлен в `tests/suites/server.rs`.
- [Rule 2] Обновлены `packages/chat/src/types.ts` (иначе упал бы гейт M4 по golden-фикстуре).
- Метки added и очистка упоминаний размещены в im_ops, а не в im_service (см. decisions).

## Known Stubs
Нет.

## Self-Check: PASSED
