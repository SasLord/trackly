---
phase: 53-debt-overlay-spike
plan: 07
subsystem: server
tags: [shutdown, drain, tokio, tauri, writer]

requires:
  - phase: 53-debt-overlay-spike
    provides: "Гейт атомарности записей (53-06)"
provides:
  - "start_server_with_drain: обработчики запросов и соединения в TaskTracker, потолок IN_FLIGHT_CEILING = 60 с"
  - "AppCtx.request_tracker"
  - "WriterHandle::drain"
  - "Дренаж на RunEvent::Exit с потолком EXIT_DRAIN_CEILING = 15 с"
affects: [53-11, 53-12]

tech-stack:
  added: []
  patterns:
    - "Обработчик HTTP-запроса выполняется отдельной задачей: обрыв соединения не отменяет запись и действия после .await"

key-files:
  created: []
  modified:
    - crates/trackly-app/src/server/mod.rs
    - crates/trackly-app/src/context.rs
    - crates/trackly-app/src/main.rs
    - crates/trackly-app/src/http/settings.rs
    - crates/trackly-app/src/tauri_cmds/auth.rs
    - crates/trackly-infra/src/db/writer_worker.rs
    - crates/trackly-app/tests/server_drain_on_stop.rs

key-decisions:
  - "В трекер попадают не только задачи запросов, но и задачи соединений: иначе выход мог завершить процесс до отправки готового ответа"
  - "start_server и start_server_on_addr сохранены как обёртки с собственным трекером; гейт в тестах запрещает start_server в src/"
  - "По истечении потолка соединение обрывается, задача запроса не прерывается"

requirements-completed: []

duration: 17min
completed: 2026-12-25
---

# Phase 53 Plan 07: Дренаж запросов и писателя Summary

**Остановка сервера больше не отменяет начатый запрос, а выход из приложения ждёт начатые запросы и очередь писателя не дольше 15 секунд.**

## Выполнено

- D-11: `DRAIN_GRACE` (3 с) удалён. Обработчик выполняется задачей `TaskTracker`; паника задачи даёт ответ 500. Потолок 60 с действует только против зависших соединений.
- D-15: три места запуска сервера (старт приложения, переключатель по HTTP, переключатель из Tauri) передают `AppCtx.request_tracker`.
- D-15: `main.rs` использует `.build()` + `app.run` и на `RunEvent::Exit` отменяет `shutdown`, закрывает трекер, ждёт `tracker.wait()` и `writer.drain()`.
- Отдельного пути «выход из трея» нет: у серверного приложения нет трея.
- `app_restart` отдельного дренажа не требует: по исходнику tauri 2.12.7 `request_restart` проходит через тот же `RunEvent::Exit`, перезапуск выполняется после обработчика.

## Коммиты

1. `22eab5ea` test(53-07): красные тесты дренажа запроса
2. `c26e17f3` fix(53-07): начатый запрос переживает остановку сервера
3. `867122a6` test(53-07): красные тесты drain писателя
4. `46fcbcf3` fix(53-07): выход дожидается запросов и очереди писателя

Красные тесты до правки: запрос при занятом 4 с писателе и запрос после обрыва клиентом; оба теста `drain` (на заглушке). Красные коммиты оставляют красными только свои цели (`app_server`, `trackly-infra`), не `app_gates`.

## Отклонения от плана

**1. [Rule 3] Поле `request_tracker` в литералах `AppCtx`.** Добавлено в `http/health.rs`, `tauri_cmds/health.rs` и шести тестовых файлах, которых нет в `files_modified`.

**2. [Rule 2] Задачи соединений тоже в трекере.** План называл только задачи запросов; без соединений `tracker.wait()` мог вернуться раньше, чем ответ ушёл клиенту.

**3. Тесты сверх плана:** паника даёт 500; гейт дополнительно требует ровно три передачи `ctx.request_tracker.clone()`.

## Проверки (`TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1`)

| Команда | Результат |
|---|---|
| `cargo test -p trackly-app --test app_server` (финальный код) | 635 passed |
| `cargo test -p trackly-app --test app_gates` (финальный код) | 380 passed, 1 ignored |
| `cargo test -p trackly-infra` (финальный код) | 181 + 464 passed, 2 ignored |
| `cargo test -p trackly-app --lib` (код задачи 1) | 507 passed |
| `--test app_reports` / `app_cartridges` / `templates_status` (код задачи 1) | 179 / 93 / 3 passed |
| `server_drain_on_stop`, серия 20 прогонов | 0 падений |
| `cargo clippy -p trackly-app -p trackly-infra --all-targets -- -D warnings` | exit 0 |
| `cargo fmt --all -- --check` | exit 0 |

**Живой запуск (macOS, копия debug-бинарника с чистой базой):** штатный quit через `NSRunningApplication.terminate`, сервер включён (health отвечал 200) и выключен. Оба раза код 0, паники нет, в логе `exit: requests and writer queue drained`.

## Не проверено (для 53-12)

- Закрытие окна кнопкой и `app_restart` в запущенном приложении.
- Выход во время реально выполняющегося запроса и срабатывание потолка 15 с: на `drain_before_exit` автотеста нет.
- Windows и Linux.
- Остальные цели `trackly-app` и полный прогон workspace.

## Замечания

- Многошаговые Tauri-команды десктопа в трекер не входят: на выходе дожидаются только их задания, уже стоящие в очереди писателя.
- Задания, поставленные после пустого задания `drain` (например, из закрывающихся WebSocket-задач), не ожидаются.
- Вне объёма плана (`deferred-items.md`): при первом живом запуске с неполным `[server]` (нет `cert_path`) процесс не проработал и 8 секунд: в логе паника `rfd` «impossible to spawn dialog from thread different than main» на диалоге ошибки конфигурации, код выхода 133. Запускался отдельный бинарник без `.app`; в собранном приложении не проверялось.

## Threat Flags

Нет. T-53-20 и T-53-21 закрыты потолками; UF-1 закрыт в коде, живая проверка в 53-12.

## Self-Check: PASSED

Коммиты `22eab5ea`, `c26e17f3`, `867122a6`, `46fcbcf3` есть в репозитории; изменённые файлы на месте.
