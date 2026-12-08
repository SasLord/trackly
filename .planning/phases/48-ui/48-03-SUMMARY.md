---
phase: 48-ui
plan: 03
subsystem: app/im
tags: [im, dto, unread, sync]
requires: [48-02]
provides:
  - ImConversationDto: unreadCount, peerLastReadSeq, memberNames
  - ImMessageDto / ImLastMessageDto: authorFullName
  - ImSyncRequestDto.conversationIds (необязательный фильтр)
  - скрытые беседы не попадают в im_list и im_sync
key-files:
  created:
    - crates/trackly-app/tests/im_unread.rs
  modified:
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/im_sync.rs
    - crates/trackly-app/tests/im_caller_active.rs
decisions:
  - Репозиторий получил пять read-only функций (unread_count_on, member_last_read_on, member_names_on, user_names_on, hidden_conversation_ids_on); ImMessageRow/ImMemberRow не менялись
  - Скрытие фильтруется в сервисе по множеству hidden_conversation_ids_on; conversations_of_user_on (его использует im_ops) остался прежним
  - conversationIds отсекает только беседы БЕЗ курсора; беседы с курсором идут как раньше
metrics:
  tasks: 2
  completed: 2026-12-08
---

# Phase 48 Plan 03: серверные счётчики и имена в сводках IM Summary

Сводка беседы теперь содержит серверный счётчик непрочитанного, прочитанность собеседника и имена участников; сообщения несут ФИО автора; `im_sync` умеет фильтр по `conversationIds`.

## Commits
- один коммит на обе задачи (feat(48-03)): задачи делят файлы DTO, сервиса и теста, раздельно не собираются осмысленно.

## Deviations from Plan
- Задачи 1 и 2 закоммичены вместе (см. выше).
- Литералы `ImSyncRequestDto { .. }` в `im_sync.rs` и `im_caller_active.rs` дополнены `conversation_ids: None` (новое поле) (Rule 3).
- `build_conversation_dto` получила 8-й аргумент, добавлен `#[allow(clippy::too_many_arguments)]`.

## Notes for next plans
- `authorFullName` заполняется только у `kind=text`; в ответе `im_send` — имя вызывающего.
- `memberNames` — только у комнаты и только у не вышедшего; у вышедшего пусто.
- `unreadCount` считается по `seq > lastReadSeq` и `seq >= visible_from_seq`; тип `text`, автор не я.
- Новых мутаторов нет; реестры OPS_MUTATORS/OPS_CALL_SITES не затронуты.

## Verification
- `app_server im_unread` 10 passed; регрессия im_sync 15, im_rooms 12, im_pins 7, im_caller_active 4, im_http 10, im_read_only 8, im_membership 6
- `app_gates suite_wiring` 5 passed; `app_gates im_` 43 passed
- cargo fmt --check, clippy -p trackly-app -p trackly-infra --all-targets -D warnings, check-privacy: зелёные
- Полный прогон workspace и ui-гейты не запускались (ui не менялся).

## Self-Check: PASSED
