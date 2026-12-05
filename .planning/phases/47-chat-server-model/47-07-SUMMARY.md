---
phase: 47-chat-server-model
plan: 07
subsystem: app / мессенджер (каскад отключения пользователя)
tags: [im, disable-user, cascade, positional-gate, mutation-proof]
requires: [47-05, 47-06]
provides:
  - "AuthService/RequestService: with_im_hub + publish_im_effects (сигнал после коммита)"
  - "detach_user_on в update_user, delete_user, reject_ad_register — в транзакции писателя до commit"
  - "tests/im_user_disable.rs — 7 интеграционных тестов (три пути)"
  - "tests/im_disable_paths_gate.rs — позиционный гейт, 11 тестов, мутационные доказательства"
affects: [47-09, 47-10]
key-files:
  modified:
    - crates/trackly-app/src/services/auth.rs
    - crates/trackly-app/src/services/request_service.rs
    - crates/trackly-app/src/context.rs
    - crates/trackly-app/tests/suites/server.rs
    - crates/trackly-app/tests/suites/gates.rs
  created:
    - crates/trackly-app/tests/im_user_disable.rs
    - crates/trackly-app/tests/im_disable_paths_gate.rs
decisions:
  - "Замыкание писателя во всех трёх путях возвращает Vec<ImEffect>; публикация только после .await писателя, ошибка каскада откатывает всю админскую операцию"
  - "Оживляющие UPDATE users каскада не требуют (D-10); они перечислены в EXEMPT гейта с точным числом"
  - "Тесты интеграции подключены в app_server, гейт — в app_gates (новые файлы зарегистрированы в агрегаторах, тесты видны в выводе с ненулевым счётом)"
metrics:
  tasks: 3
  tests_added: 18
  completed: 2026-12-05
---

# Phase 47 Plan 07: каскад отключения пользователя в чате — Summary

Отключённая учётная запись выводится из всех комнат одной транзакцией с самим отключением, с передачей роли Автора и автоархивом, а позиционный гейт не даёт появиться четвёртому пути без каскада.

## Что сделано

- **Task 1** (`a7957fc4`): `AuthService` и `RequestService` получили поле `im_hub`, билдер `with_im_hub` и приватный `publish_im_effects`. `update_user` (при `is_active=false`), `delete_user` и `reject_ad_register` (ветка принятой регистрации) вызывают `im_ops::detach_user_on` внутри транзакции после `UPDATE users` и до `commit`. Сигнал `im_changed` уходит после коммита, получатели — оставшиеся участники. В `context.rs` хаб подключён к обеим цепочкам (`with_im_hub` встречается 3 раза).
- **Task 2** (`3660024a`): 7 тестов `im_user_disable` на все три пути: строка «Участник отключён», сигнал оставшемуся, порядок «отключён → Новый Автор» с передачей давнейшему, ничья по `joined_at_utc` уходит меньшему user_id, автоархив при единственном участнике, диалоги не тронуты и автовозврата при включении нет, отказанная операция (последний администратор) не оставляет следов, обычная правка не трогает комнаты.
- **Task 3** (`93c7d30e`): гейт `im_disable_paths_gate` (11 тестов). Инвентарь идёт от исходника: каждый литерал `UPDATE users SET` классифицируется по присваиванию `is_active` / `deleted_at_utc`. Отключающее место обязано быть в `VERDICTS`; `detach_user_on(` стоит между UPDATE и `.commit()`, `publish_im_effects(` после `.commit()`. Прочие места — в `EXEMPT` с точным числом, неизвестное место краснит гейт. Проверка на вакуум: найдено не менее 3 отключающих мест.

## Инвентарь путей отключения (от репозитория)

Грепом по всем крейтам (`UPDATE users`, `*.rs` и `*.sql`) найдены только места в `auth.rs` и `request_service.rs`. Отключающих ровно три, четвёртого пути нет. Прочие (оживляющие и не меняющие активность) закодированы в `EXEMPT`: `force_admin_activate_pending`, `force_admin_revive_blocked`, `force_admin_escalate_active`, `sync_active_user_name`, `change_password`, `reset_password`, `ensure_system_admin`, `insert_user_in_tx` (по 1) и `approve_ad_register` (2).

## Доказательство, что гейт несущий

- Мутации на реальном исходнике в памяти, якоря проверяются `count == 1`: снятие вызова и перестановка вызова за `commit` для каждого из трёх путей (6 тестов), публикация до `commit` и снятая публикация для всех путей, новый `UPDATE users SET is_active = 0` в постороннем `change_password`.
- Ручная проверка на файле: вызов `detach_user_on(` убран из `update_user` в `auth.rs` — боевой тест `gate_on_real_sources` покраснел («detach_user_on( не стоит между UPDATE users и .commit()»); файл восстановлен `git checkout`, затем `git status` показал только новые файлы тестов.

## Проверки

- `cargo test -p trackly-app --test app_server im_user_disable` — 7 passed; `--test app_server im_` — 38 passed (включая `im_ws_fanout`); `--test app_auth requests_ad_register` — 12 passed; `--test app_gates` целиком — 302 passed, 1 ignored (в нём 11 новых).
- `cargo clippy -p trackly-app --all-targets -- -D warnings` и `cargo fmt --check` — зелёные, отдельными командами; privacy-хук пройден на всех трёх коммитах.

## Deviations from Plan

**1. [Rule 3 - Blocking] Тест «отказ операции» использует последнего администратора вместо системного.** В БД всегда есть системный пользователь (`UNIQUE users.is_system`), посев второго невозможен. Отказ проверяется на единственном активном администраторе: и `update_user`, и `delete_user` отказывают, комната не тронута. Поведение пункта плана подтверждено.

**2. Расположение тестов.** Файлы зарегистрированы в агрегаторах `suites/server.rs` и `suites/gates.rs` (плановые `--test im_user_disable` / `--test im_disable_paths_gate` в проекте не существуют: `autotests = false`).

Иных отклонений нет. Угроз вне threat_model не найдено. Заглушек нет.

## Self-Check: PASSED

- Созданные файлы найдены: `im_user_disable.rs`, `im_disable_paths_gate.rs`, этот SUMMARY.
- Коммиты найдены: `a7957fc4`, `3660024a`, `93c7d30e`.
