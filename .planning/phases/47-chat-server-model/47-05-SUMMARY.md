---
phase: 47-chat-server-model
plan: 05
subsystem: infra / мессенджер
tags: [im, rooms, roles, archive, sqlite]
requires: [47-01, 47-03]
provides:
  - "infra::repos::im_ops: ImEffect, create_room_on, open_dialog_on, add_members_on, remove_member_on, leave_on, transfer_author_on, detach_user_on, archive_if_empty_on"
affects: [47-06, 47-07]
key-files:
  created:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/tests/im_ops.rs
  modified:
    - crates/trackly-infra/src/repos/mod.rs
    - crates/trackly-infra/tests/suites/infra.rs
decisions:
  - "Все операции — свободные функции над &Connection, возвращают ImEffect, сигналов не публикуют (публикует сервис после коммита)"
  - "Единый хелпер depart_on для выхода, исключения и отключения: строка события первой, left_seq = её seq, затем понижение прежнего Автора и только потом повышение преемника"
  - "Строка о собственном входе добавленного/возвращённого участника не считается непрочитанной (last_read_seq = seq этой строки)"
requirements-completed: [CHT-03, CHT-06]
metrics:
  tasks: 3
  tests: 16
  completed: 2026-12-05
---

# Фаза 47 План 05: операции состава, ролей и архива комнат

Серверные композитные операции над составом, ролями и архивом комнат в `im_ops.rs`: один кодовый путь для ImService, каскада отключения и RequestService; каждое изменение пишет системную строку (bump seq/rev) с текстами из `system_text` (D-06).

## Что сделано

- Task 1 и Task 2 реализованы в одном файле `im_ops.rs` и закоммичены одним коммитом `d5cef0f8` (функции Task 2 используют общий `depart_on`, разделять смысла нет).
- Task 3: 16 тестов `tests/im_ops.rs`, коммит `c6729fa8`.
- `require_author_on`: чужая беседа даёт NotFound (не раскрывается), не Автор — Forbidden, архивная комната — Forbidden, диалог — Validation.
- Автор при выходе/исключении/отключении: сначала строка события, затем `left_seq`, затем `member` прежнему и `creator` преемнику (min joined_at_utc, ничья по min user_id), строка «Новый Автор»; нет преемника, и никого не осталось — «Комната перенесена в архив».
- `detach_user_on` диалоги не трогает.

## Проверка

- `cargo test -p trackly-infra --test infra_tests im_ops` — 16/16 зелёные.
- `cargo clippy -p trackly-infra --all-targets -- -D warnings` и `cargo fmt --check -p trackly-infra` — чисто (отдельно).
- Мутации (каждая поймана, исходник восстановлен):
  1. перестановка `set_member_role_on` в `transfer_author_on` — падает UNIQUE (`transfer_author_demotes_before_promoting`);
  2. `left_seq = seq - 1` в `depart_on` (вместо невозможной перестановки вызовов, т.к. seq нужен для mark_left) — падают 3 теста;
  3. «Новый Автор» раньше строки «Участник отключён» — падают 2 теста порядка D-06.
- Privacy-хук коммита: PASS, 0 нарушений. Прямой `node scripts/check-privacy.mjs` требует `--hashes`, отдельно не гонялся. Реальных ФИО в тестах нет.

## Deviations from Plan

**1. [Rule 3 - Blocking] Тесты зарегистрированы в агрегаторе**
- Плановая команда `--test im_ops` невозможна: файлы подключаются через `tests/suites/infra.rs` (`#[path]`). Добавлен `mod im_ops`; запуск — `--test infra_tests im_ops`.

**2. Мутация порядка выбытия** — «перестановка push_system и mark_left» невыполнима по смыслу (нужен seq), заменена на `seq - 1`; эффект тот же.

Прочее выполнено по плану.

## Известные ограничения

- Если Автор уходит, а оставшиеся активные участники все отключены (is_active=0, но не выведены из состава), преемника нет и комната не архивируется. В нормальном пути отключение пользователя выводит его из комнат через `detach_user_on`, так что состояние недостижимо.
- Возврат из архива в этой фазе не реализован (D-05).

## Known Stubs

Нет.

## Self-Check: PASSED

- im_ops.rs, tests/im_ops.rs найдены; коммиты d5cef0f8, c6729fa8 существуют.
