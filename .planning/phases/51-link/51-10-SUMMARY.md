---
phase: 51-link
plan: 10
subsystem: im-server
tags: [reactions, unread, ws-signal, registry-gates]
requires: [51-01, 51-08]
provides:
  - im_reactions_unread
  - im_reactions_seen
  - ImConversationDto.unreadReactionCount
affects: [51-link клиент (трей, значок реакции, уведомление о реакции)]
tech-stack:
  patterns: [учёт в транзакции react_on, адресный сигнал после .await писателя]
key-files:
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/http/im.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-app/tests/im_caller_active_gate.rs
    - crates/trackly-app/tests/http_route_parity.rs
    - crates/trackly-app/tests/im_http.rs
    - crates/trackly-app/tests/im_ws_fanout.rs
    - crates/trackly-app/tests/im_dto_golden.rs
    - crates/trackly-app/tests/suites/server.rs
    - ui/scripts/fixtures/chat-messages/dto-visibility.json
    - packages/chat/src/types.ts
  created:
    - crates/trackly-app/tests/im_reaction_unread.rs
decisions:
  - "im_reactions_seen отвергает (404) любой messageId, который не сообщение вызывающего в этой беседе; повтор идемпотентен и тих"
  - "Снятие реакции сверх лимита D-14 уносит и свою строку im_reaction_unread"
  - "Учёт не знает про заглушение и notifReactions: решение о трее и тосте - за клиентской политикой (D-09, D-31)"
metrics:
  tasks: 3
  completed: 2026-12-17
---

# Phase 51 Plan 10: непрочитанные реакции на сервере Summary

Серверный учёт «автору пришла реакция, он её не видел»: строки `im_reaction_unread` ведутся в той же транзакции, что и реакция/удаление; маршруты `im_reactions_unread` и `im_reactions_seen`; счётчик `unreadReactionCount` в list и sync; адресный сигнал `scope=reaction`.

## Что сделано

- `im_ops.rs`: `react_on` вставляет строку владельцу (реакция чужого, сообщение не удалено), стирает её при снятии и при вытеснении лимитом D-14; `delete_message_on` вызывает `reactions_unread_clear_message_on`; новые `reactions_seen_on` (потолок 200 id, проверка принадлежности), `reactions_unread_list_on` (окно видимости, активный участник, превью 120 символов неудалённого сообщения), `reaction_unread_count_on` (различные message_id).
- Сервис: `reactions_unread` (чтение, `require_active_caller_on`), `reactions_seen` (писатель, членство в беседе, сигнал только себе и только при реально стёртых строках); `react` после коммита публикует владельцу `StateChanged scope=reaction`.
- Маршруты `/api/v1/im_reactions_unread`, `/api/v1/im_reactions_seen`; DTO, золотая фикстура, TS-тип `unreadReactionCount`.
- Тесты U1..U9 в `im_reaction_unread.rs`, кадр WS только владельцу (`im_ws_fanout`), реестры: VERDICTS (`reactions_seen`, обновлён `react`), OPS_MUTATORS/OPS_CALL_SITES, паритет маршрутов, `NEW_ROUTES` (29).

## Мутационная проверка (T-51-10-04)

На реальном исходнике `im_service.rs`: в замыкание писателя `reactions_seen` вставлена строка с маркером `hub.publish(` (уникальный якорь `let n = im_ops::reactions_seen_on(...)`). Результат: `gate_changed_is_published_after_the_writer_await_on_real_source` КРАСНЫЙ. После возврата исходника гейт зелёный (35/35).

## Deviations from Plan

**1. [Rule 2 - Missing critical] `require_active_caller_on` в `reactions_unread`**
- Найдено: `im_caller_active_gate` покраснел на новых функциях с `caller`.
- Исправлено: проверка первым действием в замыкании читателя; в гейте инвентарь 30 -> 32 функций, проверяющих 29 -> 31.
- Коммит: 2eabec67.

**2. [Rule 3] Счётчик `NEW_ROUTES` в `im_http.rs` 27 -> 29; `suites/server.rs` - подключён новый файл; в `packages/chat/src/types.ts` добавлено поле `unreadReactionCount` (вне files_modified, нужно для паритета DTO).**

**3. Prettier переформатировал массив `memberNames` в `dto-visibility.json` (дрейф форматирования, не смысл).**

## Verification

- `cargo test -p trackly-app --test app_server -- im_` : 308 passed.
- `cargo test -p trackly-app --test app_gates -- im_ http_route_parity` : 65 passed.
- `cargo test -p trackly-infra --lib` : 179 passed; `cargo fmt --all -- --check`, `cargo clippy -p trackly-app --all-targets -- -D warnings` зелёные; `pnpm --dir ui lint` дошёл до конца с OK по хвосту гейтов.

## Known Stubs

Нет.

## Threat Flags

Нет новой поверхности вне threat_model плана.

## Commits

- 674a6949 feat(51-10): учёт непрочитанных реакций в react_on, delete и im_ops
- 8e55ed82 feat(51-10): маршруты im_reactions_unread/seen, unreadReactionCount, сигнал reaction
- 2eabec67 test(51-10): тесты, реестры гейтов и паритет маршрутов

## Self-Check: PASSED
