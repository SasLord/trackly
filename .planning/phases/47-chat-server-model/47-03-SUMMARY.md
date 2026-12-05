---
phase: 47-chat-server-model
plan: 03
subsystem: chat
tags: [rust, sqlite, migration, fts5, im]
requires: [47-01]
provides:
  - "Миграция V063: archived_at_utc, uq_im_members_one_creator, im_pins, im_message_revisions, im_messages_fts"
  - "SqliteImRepository: состав, роли, преемники, пины, люди, ревизии, FTS, вход с полной историей"
affects: [47-05, 47-06, 47-09]
key-files:
  created:
    - migrations/V063__im_rooms.sql
  modified:
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-infra/tests/im_migration.rs
    - crates/trackly-infra/tests/im_repo.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/services/request_service.rs
    - crates/trackly-app/tests/im_membership.rs
key-decisions:
  - "snapshot_message_revision_on принимает now (snapshot_at_utc), сверх сигнатуры плана"
  - "FTS-индексируется kind='text' (как пишет сервис); бэкфилл V058 берёт 'text' и 'user'"
requirements-completed: []
completed: 2026-12-05
---

# Фаза 47 План 03: схема V063 и репозиторий правил комнат

Аддитивная миграция V063 (`PRAGMA user_version = 63;` последней строкой, без DROP) и расширенный `SqliteImRepository`; вход и возврат участника теперь всегда с полной историей (D-11).

## Выполнено

- Задача 1 (925d81e2): V063 и 6 тестов миграции (один действующий Автор, вышедший Автор не мешает, FTS5 trigram по кириллице: подстрока от 3 знаков находится, 2 знака нет, регистр не важен; PK пинов и ревизий; файл без DROP с бэкфиллом FTS).
- Задача 2 (90d4ebf7): `ImConversationRow.archived_at_utc` (смещение `map_member` сдвинуто на 8); новые `*_on`: `conversation_row_on`, `set_archived_on`, `set_member_role_on`, `insert_member_joined_on`, `member_list_on`, `successor_candidates_on`, `active_rooms_of_user_on`, `active_users_on`, `user_name_on`, `dialog_peer_on`, `find_dialog_by_key_on`, пины, ревизии; `rejoin_member_on(conn, conv, user, now)`; `insert_message_on` пишет `kind='text'` в `im_messages_fts`. Тест окна переименован в `..._rejoin_shows_full_history` и переписан под D-11.

Тесты: `infra_tests im_` 23 passed; `app_server im_` 25 passed (в т.ч. im_membership). fmt и clippy (infra, app) чисты.

## Отклонения от плана

**1. [Rule 3 - Blocking] request_service.rs: вывод типа ошибки**
- **Найдено в:** Задача 2 (cargo check trackly-app)
- **Проблема:** `impl From<DocError> for AppError` из плана 47-02 сделал неоднозначным `??` в `RequestService::get` — trackly-app не компилировался.
- **Исправление:** `Ok::<_, AppError>(...)` в замыкании spawn_blocking.
- **Коммит:** 90d4ebf7

**2.** Тесты запускаются как `--test infra_tests <фильтр>` и `--test app_server <фильтр>` (суite-бинарники; отдельных `im_repo`/`im_migration` нет).

## Known Stubs

Нет.

## Self-Check: PASSED

V063, 47-03 коммиты 925d81e2 и 90d4ebf7 существуют.
