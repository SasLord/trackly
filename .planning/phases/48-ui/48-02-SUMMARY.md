---
phase: 48-ui
plan: 02
subsystem: infra/storage
tags: [migration, sqlite, im, drafts, prefs]
requires: [48-01]
provides:
  - V065: im_drafts, link_user_prefs, im_members.last_read_at_utc, im_members.hidden_at_utc
  - im_ops: advance_read_on, upsert_draft_on, delete_draft_on, list_drafts_on, prefs_get_on, prefs_set_on, hide_on
key-files:
  created:
    - migrations/V065__im_client_state.sql
    - crates/trackly-infra/tests/im_client_state.rs
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-infra/tests/im_migration.rs
    - crates/trackly-infra/tests/suites/infra.rs
decisions:
  - hide_on возвращает true только при реальной установке метки; повтор даёт false и метку не меняет
  - сброс hidden_at_utc сделан в rejoin_member_on (add_members_on идёт через него); insert_member_joined_on начинает с NULL по умолчанию колонки
metrics:
  tasks: 2
  completed: 2026-12-08
---

# Phase 48 Plan 02: хранилище клиентского состояния Summary

Миграция V065 (черновики, оформление, курсор прочтения, скрытие беседы) и семь операций репозитория в `im_ops.rs` с тестами.

## Commits
- миграция V065 и тест схемы (Task 1)
- операции репозитория и 7 тестов (Task 2)

## Deviations from Plan
Существующий тест v058 (список колонок im_members) обновлён под две новые колонки (Rule 1). Остальное выполнено как в плане.

## Notes for next plans
- Новые функции im_ops пока не вызываются из app; каждую вносить в `OPS_MUTATORS` + `OPS_CALL_SITES` в плане, который её вызывает.
- `prefs_get_on` возвращает `(String, i64)`; `ImDraftRow` экспортирован из `im_ops`.
- Скрытие (`hide_on`) не публикует сигналов; фильтрацию списка по `hidden_at_utc` делает серверный план списка бесед.

## Verification
- `infra_tests im_` 56 passed; `app_gates im_changed_gate` 20 passed; `app_gates suite_wiring` 5 passed
- clippy -p trackly-infra -D warnings, fmt --check, check-privacy: зелёные
- Полный прогон workspace не запускался.

## Self-Check: PASSED
