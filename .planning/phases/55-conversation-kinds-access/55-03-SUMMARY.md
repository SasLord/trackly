---
phase: 55-conversation-kinds-access
plan: 03
subsystem: chat
tags: [rust, im, chat, exhaustive-match, refactor]

requires:
  - phase: 55-01
    provides: "ConversationKind без PartialEq"
  - phase: 55-02
    provides: "колонка im_conversations.request_id и виды request/announcement"
provides:
  - "ImConversationRow.kind и ModConversationRow.kind типа ConversationKind"
  - "ImConversationRow.request_id"
  - "create_conversation_on принимает ConversationKind"
  - "exhaustive match по виду во всех ветвлениях репозиториев и сервисов im_*"
affects: [55-04..55-10, 56, 59]

tech-stack:
  added: []
  patterns:
    - "Разбор вида из БД - conv_kind_at, неизвестное значение даёт FromSqlConversionFailure"
    - "Собеседник диалога берётся только через dialog_peer_of_on"

key-files:
  created: []
  modified:
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/src/repos/im_moderation_sqlite.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/services/attachment_service.rs
    - crates/trackly-app/src/services/im_moderation_service.rs
    - crates/trackly-infra/tests/im_repo.rs
    - crates/trackly-app/tests/im_support/mod.rs

key-decisions:
  - "Announcement явно закрыт в can_write_on и в файлах черновика (404 conversation), а не попадает в комнатную ветку (D-07)"
  - "Выход из беседы заявки - Validation «Из беседы заявки выйти нельзя»; Announcement в leave/Автор/архиве - NotFound"
  - "Wire-контракт не менялся: DTO отдают kind строкой через as_str()"

requirements-completed: []  # RCH-02 остаётся Pending: доступ меняют планы 04-07

duration: 12min
completed: 2026-12-26
---

# Phase 55 Plan 03: Типизированный вид беседы Summary

**Вид беседы в строках репозитория стал `ConversationKind`, строковые сравнения вида в продакшен-коде заменены на `match` без `_`; поведение диалогов и комнат не изменилось.**

## Performance

- **Duration:** около 12 мин
- **Completed:** 2026-12-26
- **Tasks:** 2
- **Files modified:** 8

## Accomplishments

- `ImConversationRow` получил `kind: ConversationKind` и `request_id`; у него и у `ModConversationRow` сняты `PartialEq, Eq`.
- Ветвления в `im_ops`, заголовках журнала модерации, `im_service` и `attachment_service` переписаны на `match`; Request и Announcement не получают комнатного закрепа, списка читателей и прав Автора.
- Три одинаковых выбора собеседника сведены в `dialog_peer_of_on`.

## Task Commits

1. **Task 1: тип kind в trackly-infra и match в репозиториях** - `87bf8fe3` (refactor)
2. **Task 2: match в сервисах trackly-app** - `805ad8a1` (refactor)

После первого коммита `trackly-app` отдельно не собирался: смена типа пересекает крейты, план делит её на две задачи.

## Verification

- `cargo test -p trackly-app --test app_server -- im_ chatmod_`: 398 passed, 0 failed
- `cargo test -p trackly-app --test app_attachments`: 113 passed, 0 failed
- `cargo test -p trackly-app --test app_gates -- im_`: 76 passed, 0 failed
- `cargo test -p trackly-infra --test infra_tests -- im_`: 171 passed, 0 failed
- `cargo clippy --workspace --all-targets -- -D warnings`: чисто
- `cargo fmt --all -- --check`: чисто
- Строковых сравнений вида беседы нет; оставшиеся `kind == "text"`/`"system"` относятся к сообщениям
- Ожидаемые значения в тестах не менялись

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2 - Security] Announcement не падает в комнатную ветку**
- **Found during:** Task 2
- **Issue:** «peer-проверка только Dialog» без отдельной ветки оставляла объявлению право записи и файлы черновика как у комнаты (противоречит D-07).
- **Fix:** `can_write_on` возвращает `false`; `ImDraft` в `attachment_service` отвечает `NotFound conversation`.
- **Committed in:** `805ad8a1`

**2. [Rule 2 - T-55-07] Тест на неизвестный вид в БД**
- **Found during:** Task 1
- **Fix:** `unknown_conversation_kind_is_read_error` в `im_repo.rs`.
- **Committed in:** `87bf8fe3`

## Issues Encountered

Нет.

## Known Stubs

Нет.

## Next Phase Readiness

Для планов 04-07:
- Доступ по-прежнему определяется строкой `im_members`. Для Request и Announcement строка участника всё ещё открывает чтение (история, сводка в list/sync), для Request - и запись. В продакшене таких бесед и строк нет.
- SQL-пути без фильтра по виду (список, поиск, непрочитанные реакции, расследование) не менялись.
- Вложения сообщений и ответы 403/404 для новых видов не менялись (план 08).
- `request_id` пока никем не читается.

## Self-Check: PASSED

- Коммиты `87bf8fe3`, `805ad8a1` есть в истории
- Изменённые файлы на месте, рабочее дерево после коммитов задач чистое
