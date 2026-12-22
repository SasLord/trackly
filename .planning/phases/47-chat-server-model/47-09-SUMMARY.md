---
phase: 47-chat-server-model
plan: 09
subsystem: chat-server
tags: [im, left-member, revision-snapshot, tombstone, sync]
requires: [47-03, 47-08]
provides:
  - "SqliteImRepository::left_view_after_rev_on / left_view_last_page_on"
  - "sync и im_list для исключённого отдают снимок ревизии на left_seq либо надгробие"
affects: [47-10]
key-files:
  modified:
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-infra/tests/im_repo.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/tests/im_sync.rs
decisions:
  - "Окно исключённого читает сообщения по seq в [lo, left_seq] без фильтра rev; затем каждая строка с rev > left_seq заменяется снимком (revision_as_of_on) либо надгробием"
  - "Превью last_message (list, sync, conversation_dto_on) для вышедшего тоже идёт через left_view, иначе список утекал бы правкой после выхода"
requirements-completed: [CHT-03, CHT-06]
metrics:
  tasks: 2
  completed: 2026-12-05
---

# Фаза 47 План 09: окно исключённого со снимками ревизий

Исключённый участник видит неизменное прошлое: сообщение, правленное после выхода, приходит снимком на left_seq, а без снимка надгробием `{"v":1,"tombstone":true}` с пустым `body_text`. Закрыто обязательство D-13 / ADR 0003 §8; D-11 (вернувшийся видит всё) подтверждён тестом уровня sync.

## Сделано

- **Task 1** (b140a343): в `im_sqlite.rs` добавлены `left_view_after_rev_on` и `left_view_last_page_on` (общий приватный `left_view_rows_on` + `left_effective_on`). Дельта фильтруется и сортируется по эффективному rev, лимит применяется после подстановки. Параметризованные запросы, окно берётся из строки членства вызывающего. 6 тестов в `im_repo.rs`: снимок после двух правок, надгробие без снимка, скрытие сообщений после выхода, эффективный rev в дельте, неизменённое сообщение как есть, чужая беседа.
- **Task 2** (a99d36f3): ветка вышедшего в `sync` использует `left_view_*`; порог перезагрузки считается по `left_view_after_rev_on(limit THRESHOLD+1)` вместо `count_after_rev_on`. Хелпер `preview_last_on` применён в `list`, `conversation_dto_on` и итоговой сводке `sync`. Комментарий про «ограничение Фазы 43» заменён. Тесты: повторные правки после выхода, превью `im_list`, возврат в комнату (вся история, `last_read_seq == last_seq`, `read_only=false`, дельта после возврата).

## Верификация

- `cargo test -p trackly-app --test app_server im_`: 55 passed; `--test infra_tests im_`: 45 passed; новые тесты видны по именам (6 left_view в im_repo, 3 новых в im_sync).
- Мутации (исходник восстановлен после каждой): возврат `messages_last_page_on` в ветке вышедшего и в превью даёт красными `removed_member_sees_snapshot_after_repeated_edits`, `removed_member_list_preview_shows_pre_edit_text`, `edit_after_leaving_is_not_delivered`; подмена `visible_from_seq` в `rejoin_member_on` даёт красным тест возврата (D-11).
- `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings` и `cargo fmt --check` зелёные; privacy-хук PASS.

## Отклонения от плана

1. **[Rule 1 - Bug]** Существующий `edit_after_leaving_is_not_delivered` закреплял прежнее поведение (изменённое сообщение выпадает из окна, seq [1,3]). Обновлён: сообщение остаётся, тело надгробие.
2. **[Rule 2]** Превью `last_message` в `conversation_dto_on` и итоговой сводке `sync` тоже переведены на left_view (в плане указан только `list`): иначе давали бы последнее неизменённое сообщение, а не актуальное на left_seq.
3. Тест `im_list` исключённого проверен мутацией через подмену в `preview_last_on`-пути (якорь заменён на `messages_last_page_on`), а не через литерал `count == 1`: в коде `list` теперь единый хелпер.

## Известные заглушки

Нет.

## Self-Check: PASSED

- Коммиты b140a343 и a99d36f3 существуют; `grep -c "left_view_"` в im_service.rs = 4; упоминаний «добавит Фаза 47» = 0.
