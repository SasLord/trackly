---
phase: 55-conversation-kinds-access
plan: 02
subsystem: database
tags: [sqlite, migration, im, chat, refinery]

requires:
  - phase: 55-01
    provides: "ConversationKind с строковыми значениями dialog/room/request/announcement"
provides:
  - "схема V075: im_conversations с видами request/announcement и колонкой request_id"
  - "uq_im_conversations_request (не более одной беседы на заявку)"
  - "таблица im_reader_state (conversation_id, user_id, last_read_seq, last_read_at_utc, muted)"
affects: [55-03..55-10, 56, 59]

tech-stack:
  added: []
  patterns:
    - "Перенос sqlite_sequence при перестройке таблицы - только через main.sqlite_sequence"

key-files:
  created:
    - migrations/V075__im_conversation_kinds.sql
    - crates/trackly-infra/tests/im_kinds_migration.rs
  modified:
    - crates/trackly-infra/tests/im_migration.rs
    - crates/trackly-infra/tests/suites/infra.rs

key-decisions:
  - "sqlite_sequence в V075 квалифицирован схемой main: SQL из RESEARCH без схемы терял счётчик id"
  - "request_id без внешнего ключа; CHECK связывает его наличие строго с kind = 'request'"

requirements-completed: []  # RCH-02 остаётся Pending: здесь только схема

duration: 8min
completed: 2026-12-26
---

# Phase 55 Plan 02: Миграция V075 (виды бесед) Summary

**`im_conversations` перестроена под четыре вида бесед с `request_id`, добавлена `im_reader_state`; обновление непустой базы с 74 сохраняет строки `im_*`, `chat_*`, `attachments` и не переиспользует id бесед.**

## Performance

- **Duration:** около 8 мин
- **Completed:** 2026-12-26
- **Tasks:** 2
- **Files modified:** 4

## Accomplishments

- `CHECK (kind IN ('dialog','room','request','announcement'))`, `CHECK ((kind = 'request') = (request_id IS NOT NULL))`, частичный уникальный индекс по `request_id`.
- `im_reader_state` без внешних ключей.
- Тесты `v075_*`: построчная сверка дампов всех `im_%`, `chat_%` и `attachments` до и после; ограничения; id удалённой беседы; отсутствие `REFERENCES im_conversations`; `foreign_key_check`; пустая база.
- Бесед заявок миграция не создаёт, `chat_*` не трогает (D-08).

## Task Commits

1. **Task 1: тест обновления непустой базы (RED)** - `1c88effb` (test)
2. **Task 2: V075 (GREEN)** - `40938351` (feat)

## Verification

- `cargo test -p trackly-infra --lib --test infra_tests`: 181 + 472 passed, 0 failed
- `cargo clippy -p trackly-infra --all-targets -- -D warnings`: чисто
- `cargo fmt --all -- --check`: чисто
- Последняя строка V075 - `PRAGMA user_version = 75;`; вне комментариев `chat_` не встречается
- Гейт приватности: PASS на обоих коммитах

## Decisions Made

См. `key-decisions` во frontmatter.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1 - Bug] Счётчик id бесед терялся при перестройке**
- **Found during:** Task 2
- **Issue:** SQL из 55-RESEARCH («Паттерн 5») обращался к `sqlite_sequence` без схемы. V015 создаёт TEMP-таблицу с AUTOINCREMENT, поэтому на соединении, прошедшем V015, это имя указывает на `temp.sqlite_sequence`: следующий id оказался 8 при удалённом максимальном 9.
- **Fix:** `main.sqlite_sequence` во всех трёх обращениях (тот же приём, что в V042).
- **Files modified:** migrations/V075__im_conversation_kinds.sql, crates/trackly-infra/tests/im_kinds_migration.rs
- **Verification:** два теста - после переоткрытия базы (путь обновления приложения) и на том же соединении.
- **Committed in:** `40938351`

Дополнение к тестам Task 1 внесено в коммит Task 2: тест на том же соединении, переоткрытие базы перед 75, чтение `main.sqlite_sequence`.

---

**Total deviations:** 1 auto-fixed (1 bug)
**Impact on plan:** объём не изменился.

## Issues Encountered

Нет.

## Known Stubs

Нет. `im_reader_state` и `request_id` пока никем не читаются: подключение - следующие планы фазы.

## User Setup Required

None.

## Next Phase Readiness

Схема готова для вычислителя доступа и функции создания request-беседы.

## Self-Check: PASSED

- Файлы `migrations/V075__im_conversation_kinds.sql`, `crates/trackly-infra/tests/im_kinds_migration.rs` на месте
- Коммиты `1c88effb`, `40938351` есть в истории
