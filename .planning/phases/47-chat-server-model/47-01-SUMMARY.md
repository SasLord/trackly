---
phase: 47-chat-server-model
plan: 01
subsystem: chat
tags: [rust, domain, im, pure-functions]
requires: []
provides:
  - "Чистые доменные функции мессенджера в trackly-core::domain::im"
affects: [47-02, 47-03, 47-05, 47-08]
tech-stack:
  added: []
  patterns: ["чистые функции без IO, регистр и ё=е только в Rust"]
key-files:
  created: []
  modified:
    - crates/trackly-core/src/domain/im.rs
key-decisions:
  - "ФИО не кладётся в body_json системного события; готовый текст живёт в body_text"
  - "can_post(left_at_utc) оставлен без изменений; новый единый вычислитель — read_only_reason/can_post_in"
requirements-completed: [CHT-01, CHT-02, CHT-04, CHT-05, CHT-12, CHT-13]
duration: 10 мин
completed: 2026-12-05
---

# Фаза 47 План 01: чистые доменные функции мессенджера

Лимиты, нормализация ё=е, сопоставление ФИО, валидация названия комнаты, тексты системных строк D-06, вычислитель «только чтение» и детерминированный выбор преемника Автора — всё чистыми функциями в `domain/im.rs`.

## Выполнено

- Задача 1 (bad592f2): константы (`IM_MAX_TEXT_CHARS`, `ROOM_TITLE_MAX_CHARS`, `ADD_MEMBERS_MAX_PER_OP`, `PINS_MAX`, лимиты поиска, `PIN_LIMIT_MESSAGE`), `norm_fts`, `fold_name`, `name_matches`, `normalize_room_title`, `pick_successor`.
- Задача 2 (65c06a7f): `ImSystemEvent` + `system_text` + `system_body_json`, `ReadOnlyReason` + `read_only_reason` + `can_post_in`.

Тесты `cargo test -p trackly-core --lib domain::im`: 15 passed. `cargo fmt --check` и `cargo clippy -p trackly-core --all-targets -- -D warnings` чисты. Слова «Создатель» в файле нет; имена в тестах вымышленные.

## Отклонения от плана

None - план выполнен как написан.

## Known Stubs

Нет.

## Self-Check: PASSED

Файл im.rs и коммиты bad592f2, 65c06a7f существуют.
