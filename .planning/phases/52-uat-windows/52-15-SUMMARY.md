---
phase: 52-uat-windows
plan: 15
subsystem: im-rooms-data
tags: [rust, sqlite, im, rooms, author, archive, gate]
requires: [52-01, 52-13, 52-37]
provides:
  - "add_one_member_on: добавление одного участника, вынесено из add_members_on без изменения поведения"
  - "assign_author_on: назначение Автора любому допустимому пользователю (D-15)"
  - "archive_room_on / unarchive_room_on: архив и возврат с обязательным Автором (D-16)"
  - "SqliteImRepository::unset_archived_on"
affects: [52-17]
key-files:
  created:
    - crates/trackly-infra/tests/im_rooms_admin.rs
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-app/tests/im_changed_gate.rs
    - crates/trackly-infra/tests/suites/infra.rs
decisions:
  - "Ошибки состояния (повторный архив, возврат не из архива, повторное назначение того же Автора, назначение в архивной комнате) идут как AppError::Conflict; нужен Автор — Validation(authorUserId, AUTHOR_REQUIRED)"
  - "Порядок шагов назначения: добавить цель (если не участник), понизить текущего Автора, повысить цель, системная строка; общая assign_author_core_on используется и при возврате из архива (без проверки архива)"
  - "Новые функции в OPS_MUTATORS, unset_archived_on в REPO_MUTATORS; OPS_CALL_SITES не менялся (пары появятся в плане 17)"
metrics:
  tasks: 3
  completed: 2026-12-22
---

# Phase 52 Plan 15: операции администратора над комнатами (данные) Summary

Данные комнат меняются администратором безопасно: ровно один действующий Автор, архив обратим, активной бесхозной комнаты не возникает.

## Что сделано

- **add_one_member_on** выделена из цикла add_members_on: проверка допустимости, вставка либо rejoin, MemberAdded, метка «вас добавили», курсор. Поведение прежнее, существующие тесты не правились.
- **assign_author_on**: неучастник получает две системные строки подряд («В комнату добавлен участник», затем «Администратор назначил Автора»), прежний Автор остаётся участником с ролью member, индекс uq_im_members_one_creator не нарушается. Системный, отключённый и удалённый пользователи отвергаются.
- **archive_room_on / unarchive_room_on**: повторы дают Conflict без записи. Возврат бесхозной комнаты без authorUserId даёт AUTHOR_REQUIRED, комната остаётся в архиве; с authorUserId архив снимается и Автор назначается одной операцией. Вышедший участник при назначении возвращается через rejoin_member_on, скрытие сброшено.
- **Гейт im_changed_gate**: добавлены четыре функции в OPS_MUTATORS и unset_archived_on в REPO_MUTATORS.

## Проверка

- `cargo test -p trackly-infra --test infra_tests -- im_`: 154 прошли, из них 7 новых im_rooms_admin.
- `cargo test -p trackly-app --test app_gates -- im_changed_gate`: 47 прошли.
- `cargo test -p trackly-app --test app_server -- im_members`: 6 прошли.
- `cargo clippy -p trackly-infra --all-targets -- -D warnings` и `cargo fmt --all -- --check`: чисто. check-privacy пройден в обоих коммитах.

## Deviations from Plan

None - plan executed exactly as written. Задачи 1 и 2 затрагивают один файл im_ops.rs и закоммичены вместе одним feat-коммитом, тесты (задача 3) отдельным коммитом.

## Commits

- cb169831: feat(52-15): add_one_member_on, назначение Автора, архив и возврат комнат
- 92031587: test(52-15): операции администратора над комнатами: Автор, архив, возврат

## Known Stubs

None.

## Self-Check: PASSED
