---
phase: 52-uat-windows
plan: 01
subsystem: chat-moderation
tags: [sqlite, migration, authz, errors]
requires: []
provides:
  - im_moderation_log (V072), неизменяемый на уровне БД
  - Action::ModerateChat (только Admin)
  - AppError::InvestigationOff (HTTP 409, INVESTIGATION_OFF)
  - ImSystemEvent::AuthorAssignedByAdmin, RoomUnarchived
affects: [52-02, 52-06]
key-files:
  created:
    - migrations/V072__im_moderation.sql
    - crates/trackly-infra/tests/im_moderation_migration.rs
  modified:
    - crates/trackly-infra/tests/suites/infra.rs
    - crates/trackly-core/src/auth.rs
    - crates/trackly-core/src/error.rs
    - crates/trackly-core/src/domain/im.rs
    - crates/trackly-app/src/error_axum.rs
    - packages/transport/src/errors.ts
decisions:
  - "Журнал без FK и без колонок под текст/имена файлов; триггеры BEFORE UPDATE/DELETE с ABORT"
  - "InvestigationOff отдельным вариантом со статусом 409, чтобы onForbidden (403) не срабатывал"
metrics:
  tasks: 2
  completed: 2026-12-22
---

# Phase 52 Plan 01: контракт модерации чата Summary

Миграция V072 с бессрочным журналом модерации (UPDATE/DELETE запрещены триггерами), право ModerateChat только для Admin, ошибка InvestigationOff (409) в Rust и TS, два новых системных события комнаты.

## Commits

- 78489ae8: V072 + тест (4 теста: версия, append-only, CHECK via, аддитивность)
- 62b4e165: ModerateChat, InvestigationOff, события комнаты, TS-константа

## Verification

- `cargo test -p trackly-infra --test infra_tests -- im_moderation`: 4/4
- Мутационная проверка: при снятом триггере no_delete тест append-only краснеет; миграция восстановлена, diff пуст
- `cargo test -p trackly-core`: 232 passed; `export_bindings`: ok
- `check-transport-tauri`: OK; `cargo fmt --check`, clippy (core/app/infra, -D warnings), check-privacy: чисто

## Deviations from Plan

- **bindings.ts не изменился:** поле `code` в AppError — `string`, поэтому INVESTIGATION_OFF в сгенерированных привязках не появляется. Критерий «bindings.ts содержит INVESTIGATION_OFF» не выполним по природе типа; код закреплён в `error.rs` и `packages/transport/src/errors.ts` (константа `INVESTIGATION_OFF`, хелпер `isInvestigationOff`). Общий client.ts реагирует на 403/FORBIDDEN, 409 его не вызывает.
- Правка `client.ts` не потребовалась.

## Checkpoints

Нет.

## Known Stubs

Нет.

## Self-Check: PASSED
