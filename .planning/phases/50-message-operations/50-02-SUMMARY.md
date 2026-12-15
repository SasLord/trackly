---
phase: 50-message-operations
plan: 02
subsystem: chat-repo
tags: [sqlite, im, visibility, fts, read-receipts]
requires: [50-01]
provides:
  - "ImMessageRow: deleted, edited_at_utc, fwd_author_user_id, fwd_author_name"
  - "left_effective_on по D-30 (deleted/edited из снимка)"
  - "message_live_in_window_on"
  - "im_ops::fts_update_on / fts_delete_on"
  - "advance_read_on пишет im_read_advances"
affects: [50-03, 50-04]
key-files:
  modified:
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/tests/im_history.rs
    - crates/trackly-infra/tests/im_repo.rs
    - crates/trackly-infra/tests/suites/infra.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/tests/im_draft_attachments.rs
  created:
    - crates/trackly-infra/tests/im_message_ops.rs
key-decisions:
  - "Строки удалённых не фильтруются в истории/sync; надгробие кодирует клиент по deleted"
  - "Без снимка на hi вышедший получает deleted=true и прежний tombstone JSON (замена в плане 03)"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 02: Слой видимости репозитория Summary

Строка сообщения знает об удалении, правке и пересылке; окно вышедшего берёт deleted/edited из снимка (D-30, нет ложного надгробия и утечки удаления); добавлены FTS-помощники и запись времени прочтения.

## Задачи

Обе задачи реализованы одним коммитом (правки сцеплены общей сигнатурой `ImMessageNew`): `ace0b90b`.

- Задача 1: поля ImMessageRow/ImRevisionRow, MSG_COLS/map_msg, snapshot с edited_at_utc, left_effective_on, unread без удалённых, `message_live_in_window_on`.
- Задача 2: `fts_update_on`, `fts_delete_on`, вставка в `im_read_advances` при продвижении курсора (вышедший не двигает).

## Проверки

- `cargo test -p trackly-infra --test infra_tests -- im_history im_message_ops im_client_state im_repo` — 53/53
- `cargo test -p trackly-app --test app_server -- im_read im_history im_unread` — 36/36
- `cargo clippy -p trackly-infra -p trackly-app --all-targets -D warnings`, `cargo fmt --check` — зелёные

## Deviations from Plan

**1. [Rule 3 - Blocking] ImMessageNew получил поля fwd_author_user_id/fwd_author_name** — все конструкторы (im_ops, im_service, тесты im_repo, im_draft_attachments) дополнены `None`. Сигнатуры функций `advance_read_on` не менялись (параметр now уже был).

Иных отклонений нет.

## Known Stubs

Нет (tombstone JSON в left_effective_on оставлен намеренно до плана 03).

## Threat Flags

Нет новой поверхности.

## Self-Check: PASSED
