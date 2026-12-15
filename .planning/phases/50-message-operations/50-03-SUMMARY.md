---
phase: 50-message-operations
plan: 03
subsystem: chat-app
tags: [dto, visibility, im, golden-fixture, attachments]
requires: [50-01, 50-02]
provides:
  - "DTO: deleted, editedAtUtc, reactions, forwardedFrom, pinnedMessage + запросы/ответы семи маршрутов"
  - "to_dto - единая точка слоя видимости удалённого (пустая обёртка EMPTY_DOC_JSON)"
  - "visible_original: цитата вышедшего по снимку на left_seq (D-30)"
  - "require_can_write_on / can_write_on, prepare_doc, resolve_mentions_on, validate_emoji"
  - "authorize_im по D-08/D-30"
  - "golden-фикстура ui/scripts/fixtures/chat-messages/dto-visibility.json"
affects: [50-04, 50-05, 50-06, 50-07, 50-08, 50-09, 50-10]
key-files:
  created:
    - crates/trackly-app/tests/im_dto_golden.rs
    - ui/scripts/fixtures/chat-messages/dto-visibility.json
  modified:
    - crates/trackly-app/src/dto/im.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/services/attachment_service.rs
    - crates/trackly-core/src/domain/im.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-app/tests/im_reply.rs
    - crates/trackly-app/tests/im_attachments.rs
    - crates/trackly-app/tests/suites/server.rs
key-decisions:
  - "left_effective_on без снимка отдаёт EMPTY_DOC_JSON вместо tombstone-JSON; метод стал pub для цитат и выдачи файла"
  - "can_write_on (bool) вынесен рядом с require_can_write_on: им пользуются и черновики, чтобы can_post_in вызывался в одном месте"
  - "реакции в to_dto пока пусты (наполнит план 08), pinnedMessage в сводке None (наполнит закреп)"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 03: Контракт DTO и слой видимости Summary

Контракт DTO семи новых маршрутов зафиксирован, удалённое сообщение отдаётся единственной точкой `to_dto` пустой обёрткой, общие помощники записи вынесены из `send_request`, выдача файла учитывает удаление и снимок вышедшего.

## Задачи и коммиты

| Задача | Коммит |
|---|---|
| 1. Контракт DTO и слой видимости | 62c10bf4 |
| 2. require_can_write_on, prepare_doc, resolve_mentions_on, validate_emoji | d71e4c9c |
| 3. authorize_im по D-08/D-30, golden-фикстура | 21e6920d |

## Проверки

- `cargo test -p trackly-app --test app_server -- im_` - 189/189
- `cargo test -p trackly-app --test app_attachments -- im_attachments` - 15/15
- `cargo test -p trackly-infra --test infra_tests -- im_` - 87/87; `cargo test -p trackly-core -- im` - 48/48
- `cargo test -p trackly-app --test app_gates -- suite_wiring` - 5/5
- `cargo clippy -p trackly-app -p trackly-core -p trackly-infra --all-targets -D warnings`, `cargo fmt --check` - зелёные
- Новые тесты: D-30 для вложений и цитаты вышедшего, ответ на удалённое отклоняется, превью сайдбара удалённого, выдача файла удалённого, golden DTO.

## Deviations from Plan

**1. [Rule 3 - Blocking] Правка репозитория trackly-infra.** Снятие tombstone из body_json требовало правки `left_effective_on` в `im_sqlite.rs` (в `files_modified` плана не было); метод сделан `pub` для `visible_original` и `authorize_im`. Тесты, фиксировавшие tombstone-JSON (im_sync, im_repo, im_message_ops, im_history), переведены на EMPTY_DOC_JSON.

**2. [Rule 3] `can_write_on` помимо `require_can_write_on`.** Критерий «`can_post_in(` ровно один раз» требовал перевести на общий помощник и черновики (draft_put, draft_list); для draft_list нужна булева форма.

**3. Тест выдачи файла** добавлен в `im_attachments.rs` (suite `app_attachments`), а не в `app_server`; golden-тест подключён в `server.rs`, как и требовал план.

## Known Stubs

- `to_dto.reactions` всегда пуст, `pinned_message` в сводке беседы всегда `None` - намеренно, наполняют планы 08 и закрепа.

## Threat Flags

Нет новой поверхности сверх threat_model плана (T-50-07..10 закрыты кодом и тестами).

## Self-Check: PASSED

Файлы и коммиты 62c10bf4, d71e4c9c, 21e6920d существуют.
