---
phase: 51-link
plan: 01
subsystem: database
tags: [sqlite, migrations, requirements, link, notifications]
requires: []
provides:
  - "V068: link_user_prefs.theme + 5 полей уведомлений (с CHECK и DEFAULT)"
  - "V069: im_mentions, im_reaction_unread, im_added_notice"
  - "ALR-08..ALR-11 в REQUIREMENTS.md и ROADMAP.md"
affects: [51-05, 51-08, 51-10]
key-files:
  created:
    - migrations/V068__link_notify_prefs.sql
    - migrations/V069__im_mentions_reaction_unread.sql
    - crates/trackly-infra/tests/im_notify_migration.rs
  modified:
    - .planning/REQUIREMENTS.md
    - .planning/ROADMAP.md
    - crates/trackly-infra/tests/im_migration.rs
    - crates/trackly-infra/tests/suites/infra.rs
key-decisions:
  - "Миграции только аддитивные, без backfill (D-30); учёт реакций не зависит от notif_reactions (D-10, D-31)"
metrics:
  tasks: 2
  completed: 2026-12-17
---

# Phase 51 Plan 01: Схема уведомлений и требования ALR-08..11 Summary

Добавлены миграции V068 (тема и настройки уведомлений в link_user_prefs) и V069 (упоминания, непрочитанные реакции, метки «меня добавили»), а также требования ALR-08..ALR-11.

## Commits
- 50b53b6b: docs(51-01): ALR-08..ALR-11 в REQUIREMENTS/ROADMAP
- b742d186: feat(51-01): миграции V068/V069 и тест

## Deviations from Plan

**1. [Rule 3 - Blocking] Тест подключён через suite-бинарник.** В trackly-infra тесты собираются одним таргетом `infra_tests` (tests/suites/infra.rs), отдельного таргета `im_notify_migration` нет. Модуль добавлен в infra.rs; проверка: `cargo test -p trackly-infra --test infra_tests -- im_notify_migration`.

**2. [Rule 1 - Bug] im_migration::v065_client_state_schema** утверждал прежний список колонок link_user_prefs; обновлён под колонки V068.

## Verification
Тесты im_notify_migration, link_migration, im_migration, im_ops: 42 passed. check-privacy: PASS.

## Known Stubs
Нет.

## Self-Check: PASSED
