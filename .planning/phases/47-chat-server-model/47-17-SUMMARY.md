---
phase: 47-chat-server-model
plan: 17
subsystem: chat
tags: [im, sync, dialogs, user-disable, gap-closure, wr-01]
requires: [47-16]
provides:
  - im_ops::dialog_effects_of_user_on (эффекты Changed по диалогам пользователя)
  - sync отдаёт сводку диалога при любом курсоре
  - публикация сигналов диалога на путях отключения и оживления
  - позиционный гейт im_disable_paths_gate с оживляющими местами
affects: [47-chat-server-model, phase-48-chat-client]
key-files:
  created: []
  modified:
    - crates/trackly-infra/src/repos/im_ops.rs
    - crates/trackly-infra/tests/im_ops.rs
    - crates/trackly-app/src/services/im_service.rs
    - crates/trackly-app/src/services/auth.rs
    - crates/trackly-app/src/services/request_service.rs
    - crates/trackly-app/tests/im_sync.rs
    - crates/trackly-app/tests/im_user_disable.rs
    - crates/trackly-app/tests/im_disable_paths_gate.rs
decisions:
  - "Сигнал диалога несёт rev = last_seq; seq диалога НЕ растёт, строк не пишется (D-09/D-10)"
  - "Получатель — только годный собеседник; отключённому сигнал не шлётся"
  - "activate_pending тоже публикует (отключённый с открытой заявкой мог иметь диалоги); пустой набор безвреден"
metrics:
  tasks: 3
  completed: 2026-12-08
---

# Phase 47 Plan 17: WR-01, сигнал и сводка диалога при отключении/возврате собеседника

Отключение, удаление и возврат пользователя теперь доходят до собеседников по диалогам сигналом `ImSignal::Changed` после commit, а `sync` всегда отдаёт сводку диалога (read_only / peer_disabled), так что клиент узнаёт о состоянии без нового сообщения.

## Коммиты

- 526e4608: sync отдаёт сводку диалога всегда + `dialog_effects_of_user_on`
- b0f56b1c: публикация на путях отключения и оживления
- 578569b4: расширение гейта `im_disable_paths_gate`

## Что сделано

- `dialog_effects_of_user_on(conn, user_id)`: только чтение; по эффекту на каждый диалог пользователя; `recipients = [собеседник]` только если он годен (`is_eligible_user_on`); `rev = last_seq`; `seq` диалога не растёт, системных строк в диалогах нет.
- `ImService::sync`: ветка `Some(c) if c >= conv.last_seq` для `kind == "dialog"` больше не `continue`: отдаётся сводка с пустыми `messages`, `reload=false`. Комнаты без изменений опускаются, как раньше.
- Отключающие пути (`update_user`, `delete_user`, `reject_ad_register`) добавляют эффекты диалогов к эффектам комнат внутри той же транзакции; публикация после `.commit()`.

## Намеренное изменение существующего теста

`im_sync.rs::lagging_cursor_gets_delta_and_current_cursor_is_empty` утверждал пустой ответ для диалога при курсоре == last_seq. Теперь ожидается одна сводка диалога без сообщений (клиент получает актуальный read_only). Добавлены тесты: сводка отражает отключение и возврат собеседника при текущем курсоре; комната при курсоре == last_seq по-прежнему отсутствует в ответе.

## Таблица оживляющих мест (инвентарь от репозитория)

Воспроизводимый поиск: `grep -rn "UPDATE users" crates --include='*.rs'` (вне tests), затем разбор SET-части (`is_active` -> 1 либо `deleted_at_utc` -> NULL). `update_user` оживляет через динамический `COALESCE(?6, is_active)` и классифицирован отключающим местом (эффекты диалогов собираются при любом `patch.is_active`). Других файлов с `UPDATE users` вне auth.rs и request_service.rs нет.

| Место | Вердикт | Причина |
|-------|---------|---------|
| auth.rs `update_user` (is_active = true) | публикует | собирает при любом `patch.is_active` |
| auth.rs `force_admin_revive_blocked` | публикует | возврат заблокированного/удалённого |
| auth.rs `force_admin_activate_pending` | публикует | у ожидающего диалогов обычно нет, но отключённый с открытой заявкой мог их иметь; пустой набор безвреден |
| auth.rs `insert_user_in_tx` (revive) | публикует через `create_user` | сбор до commit в `create_user`, публикация после; `bootstrap_first_admin` ревайв запрещён |
| request_service.rs `approve_ad_register` (2 UPDATE) | публикует | активация и ревайв по одобрению |
| auth.rs `ensure_system_admin` | EXEMPT | системный «Администратор» вне чата (D-07), диалогов нет |
| auth.rs `force_admin_escalate_active`, `sync_active_user_name`, `change_password`, `reset_password` | не оживляют | is_active не трогают |

## Тесты (запущены)

- app_server `im_`: 112 passed (было 106; +2 sync, +4 im_user_disable). Полный `app_server`: 323 passed, 0 failed.
- app_gates полностью: 334 passed, 0 failed, 1 ignored. Гейт `im_disable_paths`: 17 passed.
- trackly-infra `infra_tests im_ops`: 19 passed (было 18, +1).
- `cargo fmt --check` и `cargo clippy -p trackly-app -p trackly-infra --all-targets -D warnings`: чисто.

## Мутационные проверки гейта

Мутации применяются к тексту реальных исходников в памяти (на диске ничего не менялось, восстанавливать нечего); якоря с `count == 1` проверяются `mutate_in_fn`. Красные: снятие вызова `dialog_effects_of_user_on(` на всех 7 путях (3 отключающих + 4 оживляющих), перестановка вызова за `.commit()` на всех 7, снятие публикации на 4 оживляющих, новое оживляющее место в чужой функции, плюс прежние мутации. Немутированное зелёное; инвентарь оживляющих мест не вакуумен (4 в auth.rs, 2 в request_service.rs).

## Deviations from Plan

Фиксировать «красное до правки» отдельным прогоном на старом коде не запускалось (git stash запрещён); красное до правки следует из того, что до правки не существовало ни сборщика, ни вызовов, а ветка `continue` пропускала диалог. Не запущено как отдельный шаг.

Сверх плана: сигнал на `create_user`-ревайве и в `force_admin_activate_pending` (см. таблицу); в плане activate_pending предлагался как освобождение.

## Для Фазы 48 (входное условие)

Клиент, отбрасывающий сигналы с `rev <= известного`, не должен полагаться на сигнал диалога: `rev` сигнала равен `last_seq`, то есть уже известному. Надёжный источник состояния диалога — ближайший `sync` (сводка диалога приходит всегда); сигнал служит лишь триггером раннего sync.

## Known Stubs

Нет.

## Threat Flags

Нет новых поверхностей (сигнал несёт только id беседы и ревизию; получатель только годный собеседник).

## Self-Check: PASSED

Коммиты 526e4608, b0f56b1c, 578569b4 существуют; privacy-гейт pre-commit пройден; в тестах только вымышленные имена.
