---
phase: 52-uat-windows
plan: 38
subsystem: chat-server-debt
tags: [chat, d-18, r-wr-04, s-wr-02, tests]
requires: [52-25]
provides:
  - "S-WR-02: record_system_cursor_on пишет im_read_advances.synthetic = 1; реальный mark_read - synthetic = 0 явно"
  - "read_times_on отдаёт None для synthetic-строк; message_readers_until_on их исключает"
  - "Тесты поведения R-WR-04 (im_mentions_edit.rs)"
affects: []
key-files:
  created:
    - crates/trackly-app/tests/im_mentions_edit.rs
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/src/repos/im_sqlite.rs
    - crates/trackly-app/tests/im_message_info.rs
    - crates/trackly-app/tests/suites/server.rs
requirements-completed: []
metrics:
  tasks: 1
  completed: 2026-12-22
---

# Phase 52 Plan 38: тесты R-WR-04 и закрытие S-WR-02 Summary

Колонка synthetic из V073 теперь реально используется: системная установка курсора помечается synthetic = 1, «Информация о сообщении» по такой строке показывает «время неизвестно» независимо от значения at_utc. Серверная часть R-WR-04 покрыта тестами поведения. Требований план не закрывает (requirements-completed пуст).

## Коммиты

- 0cf106bd: synthetic в im_ops/im_sqlite, тесты im_mentions_edit и im_message_info, подключение в suites/server.rs.

## Что сделано

- `record_system_cursor_on` пишет synthetic = 1; путь настоящего продвижения (mark_read) пишет synthetic = 0 явно.
- `read_times_on`: `CASE WHEN synthetic = 1 THEN NULL ELSE at_utc END`; `message_readers_until_on` добавляет `a.synthetic = 0`.
- im_mentions_edit.rs (3 теста): правка прочитанного сообщения с новым упоминанием даёт +1 и только +1 (счётчик и mentionUnseen истинны у упомянутого, ложны у не упомянутого и автора); повторная правка с теми же упоминаниями, реакция и закреп счётчик не увеличивают; im_mentions_seen обнуляет счётчик и признак, вызов не упомянутого участника чужие строки не трогает, не участник беседы получает отказ; удаление сообщения снимает строку и счётчик.
- im_message_info: тест `im_message_info_synthetic_flag_hides_time_and_real_mark_read_clears_it` - системная строка имеет synthetic = 1, даже с проставленным at_utc время остаётся неизвестным, реальный mark_read пишет synthetic = 0.

## Мутационное доказательство

Одновременно: (1) цикл вставки в `mention_unread_record_on` обнулён (`.take(0)`), (2) в системной вставке synthetic = 0. Краснели все три теста im_mentions_edit и тест synthetic в im_message_info (4 FAILED). Файл возвращён из копии, повторный прогон зелёный.

## Верификация

- `cargo test -p trackly-app --test app_server -- im_`: 317 пройдено (в т.ч. im_mentions_edit, im_message_info).
- `cargo test -p trackly-infra --test infra_tests -- im_`: 158 пройдено.
- `cargo test -p trackly-app --test app_gates`: 367 пройдено (suite_wiring, im_changed_gate, im_caller_active_gate).
- `cargo test -p trackly-app --test app_auth -- role_endpoint_matrix`: 56 пройдено.
- `cargo fmt --all -- --check`, `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings`: чисто.
- UI не менялся, ui-гейты не запускались.

## Отклонения от плана

Нет. Миграция и маршрут уже были сделаны в 52-25; обработка в message_info (колонка synthetic) потребовала правки только репозитория, im_service.rs не менялся.

## Checkpoints

Нет.

## Known Stubs

Нет.

## Self-Check: PASSED
