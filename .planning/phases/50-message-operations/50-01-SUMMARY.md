---
phase: 50-message-operations
plan: 01
subsystem: chat-schema
tags: [migration, sqlite, domain, adr, im]
requires: []
provides:
  - "V067: im_reactions, im_read_advances, закреп сообщения, колонки пересылки, edited_at_utc ревизий"
  - "домен: REACTIONS_PER_USER_MAX, FORWARD_MAX_TARGETS, SEARCH_PAGE и др., EMPTY_DOC_JSON, ImSystemEvent::MessagePinned"
  - "im_doc::remap_attachment_ids"
  - "SQL-функция tr_fold (query-only)"
  - "ADR 0003: Дополнения Фазы 50"
affects: [50-02, 50-03, 50-04]
tech-stack:
  added: []
  patterns: ["аддитивная миграция без FK", "ремап документа с повторной validate_doc"]
key-files:
  created:
    - migrations/V067__im_message_ops.sql
  modified:
    - crates/trackly-core/src/domain/im.rs
    - crates/trackly-core/src/domain/im_doc.rs
    - crates/trackly-infra/src/db/pragmas.rs
    - crates/trackly-infra/tests/im_migration.rs
    - docs/adr/0003-chat-model-fts-delivery.md
key-decisions:
  - "EMPTY_DOC_JSON серверная: validate_doc её отвергает (empty_content), клиент прислать не может"
  - "Бэкфилл im_read_advances с at_utc NULL (D-31), last_read_at_utc не копируется"
requirements-completed: [MOP-02, MOP-03, MOP-05, MOP-06, MOP-07, MOP-08]
duration: ~25min
completed: 2026-12-15
---

# Phase 50 Plan 01: Фундамент операций над сообщениями Summary

Аддитивная миграция V067 (реакции, прочтения по времени с NULL-бэкфиллом, закреп, поля пересылки), доменные константы и событие MessagePinned, remap_attachment_ids, SQL-функция tr_fold и раздел ADR «Дополнения Фазы 50».

## Задачи и коммиты

| Задача | Коммит |
|---|---|
| 1. Миграция V067 + тест | 592eac27 |
| 2. Домен, remap, tr_fold | 67e13595 |
| 3. ADR 0003 | 2ccfbbbf |

## Проверки

- `cargo test -p trackly-infra --test infra_tests -- im_migration` — 13/13
- `cargo test -p trackly-core -- im` — 47/47; `tr_fold` юнит-тест зелёный
- `cargo clippy -p trackly-core -p trackly-infra --all-targets -D warnings`, `cargo fmt --check`, `cargo check --workspace --all-targets` — зелёные

## Deviations from Plan

**1. [Rule 1 - Bug] Существующий тест v058 фиксировал точный список колонок im_conversations** — дополнен тремя новыми колонками закрепа (im_migration.rs).

**2. Уточнение формулировки:** `validate_doc` отвергает пустую обёртку кодом `empty_content` (в плане предполагался `empty_doc`); комментарий и тест приведены к факту.

Тест бэкфилла перезапускает INSERT из миграции на засеянной БД (прежняя БД с данными в тестовой инфраструктуре недоступна) и проверяет по тексту файла, что `last_read_at_utc` не используется.

## Known Stubs

Нет.

## Threat Flags

Нет новой поверхности: только схема и чистые функции.

## Self-Check: PASSED

Файлы и коммиты 592eac27, 67e13595, 2ccfbbbf существуют.
