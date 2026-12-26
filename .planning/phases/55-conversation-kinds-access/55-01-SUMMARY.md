---
phase: 55-conversation-kinds-access
plan: 01
subsystem: core-domain
tags: [rust, im, chat, access-control, exhaustive-match]

requires: []
provides:
  - "trackly_core::domain::im::ConversationKind (ALL, as_str, parse, 6 политик вида)"
  - "trackly_core::domain::chat::request_chat_can_access (правило D-01)"
affects: [55-02..55-10, 56, 59]

tech-stack:
  added: []
  patterns:
    - "Политики вида беседы - match self без `_`; PartialEq не выводится"

key-files:
  created: []
  modified:
    - crates/trackly-core/src/domain/im.rs
    - crates/trackly-core/src/domain/chat.rs

key-decisions:
  - "ConversationKind без PartialEq: сравнение через == не компилируется (D-09)"
  - "Для Request все шесть политик false (допущение A1, подтверждается на UAT); Announcement закрыт (D-07)"
  - "request_chat_can_access не проверяет активность и удалённость учётной записи - это делает вызывающий слой"

requirements-completed: []  # RCH-02 остаётся Pending: в этом плане только контракты, требование закрывают планы 02-10

duration: 3min
completed: 2026-12-26
---

# Phase 55 Plan 01: Виды бесед и правило доступа к переписке заявки Summary

**Исчерпывающий enum `ConversationKind` с шестью политиками вида и чистая функция `request_chat_can_access` в `trackly-core`, покрытые unit-тестами; внешнее поведение не изменено.**

## Performance

- **Duration:** около 3 мин
- **Completed:** 2026-12-26
- **Tasks:** 2
- **Files modified:** 2

## Accomplishments

- `ConversationKind` (Dialog, Room, Request, Announcement): `ALL`, `as_str`, `parse`, `is_listed`, `is_moderated`, `has_members`, `allows_forward`, `allows_personal_pin`, `allows_mentions`. Все политики - `match self` без `_`.
- `request_chat_can_access(&Role, Option<i64>, Option<i64>, &[i64]) -> bool`: Администратор и Менеджер всегда, сотрудник только как автор или участник, без `user_id` отказ.
- Таблица истинности роль x id x автор x участники; отдельный тест на D-03.

## Task Commits

1. **Task 1: ConversationKind и политики вида** - `5c3067b7` (test, RED), `d010a699` (feat, GREEN)
2. **Task 2: Правило доступа к переписке заявки** - `a3e2d580` (test, RED), `8c1d9e0a` (feat, GREEN)

## Verification

- `cargo test -p trackly-core`: 238 + 1 (`no_io_deps`) + 3 passed, 0 failed
- `cargo clippy -p trackly-core --all-targets -- -D warnings`: чисто
- `cargo fmt --all -- --check`: чисто
- Гейт приватности (`.githooks/pre-commit`, `core.hooksPath=.githooks`): PASS на каждом коммите

## Decisions Made

См. `key-decisions` во frontmatter.

## Deviations from Plan

Код - без отклонений от плана.

Учёт: RCH-02 не отмечен выполненным, хотя указан в `requirements` этого плана: он указан во всех десяти планах фазы, а здесь введены только контракты.

## Issues Encountered

Нет.

## Known Stubs

Нет. Функции пока никем не вызываются: подключение - планы 02-10.

## User Setup Required

None.

## Next Phase Readiness

Контракты доступны для плана 55-02 и далее.

## Self-Check: PASSED

- Файлы `crates/trackly-core/src/domain/im.rs`, `crates/trackly-core/src/domain/chat.rs` на месте
- Коммиты `5c3067b7`, `d010a699`, `a3e2d580`, `8c1d9e0a` есть в истории
