---
phase: 52-uat-windows
plan: 27
subsystem: load-test
tags: [chat, load, websocket, sqlite, fts]
requires: [52-18, 52-21, 52-25]
provides:
  - "нагрузочный тест chatmod_load: 300 WS-клиентов к build_router и 50 000 сообщений (D-24)"
  - "52-LOAD-RESULT.md: таблица цифр release-прогона, все пороги Q9 пройдены"
affects: [crates/trackly-app/Cargo.toml]
key-files:
  created:
    - crates/trackly-app/tests/chatmod_load.rs
    - .planning/phases/52-uat-windows/52-LOAD-RESULT.md
  modified:
    - crates/trackly-app/Cargo.toml
decisions:
  - "Тест в отдельной цели [[test]] chatmod_load с #[ignore]: обычный прогон и cargo test --workspace его не запускают"
  - "Таблица печатается до assert-ов порогов; пороги Q9 не ослаблялись"
  - "Молчаливая потеря кадров = клиент получил меньше im_changed, чем отправок, и не получил resync_required"
requirements-completed: []
metrics:
  tasks: 3
  completed: 2026-12-22
---

# Phase 52 Plan 27: нагрузочный тест на 300 подключений Summary

Тест chatmod_load поднимает настоящий build_router, 300 WS-клиентов и 50 000 сообщений (комната на 300 человек плюс 60 малых комнат и 40 диалогов) и измеряет семь групп показателей. В release-прогоне на M3 Pro все пороги пройдены с большим запасом.

## Результаты (подробно в 52-LOAD-RESULT.md)

- cold_open p95 0,2 мс (порог 150), fts p95 6,3 мс и короткий 21,7 мс (порог 300 и 600).
- Доставка im_send -> im_changed у 300 клиентов p95 2,5 мс, потерь 0; 300 одновременных im_sync p95 335 мс.
- 300 одновременных im_send: WriteQueueBusy 0, resync_required 0, молчаливых потерь 0.
- БД 30,4 МиБ, -wal 31,1 МиБ; backup_to_path 4,61 с (порог 30); RSS 184 МиБ.

## Коммиты

- 46942761: тест и запись [[test]] в Cargo.toml (задачи 1 и 2 вошли в один коммит, так как оба меняют один новый файл)
- b5404952: отчёт 52-LOAD-RESULT.md и правки теста под аудит приватности

## Deviations from Plan

Задачи 1 и 2 закоммичены одним коммитом: файл создавался целиком, разделение было бы искусственным. Иных отклонений нет.

## Оговорки

- Клиенты и сервер в одном процессе по loopback, страничный кэш прогрет заливкой; цифры macOS ориентировочны для Windows-сервера (A4, на Windows не запускалось).
- Холодное открытие измерено через сервис im_history на пуле читателей, а не на заново открытом файле БД.
- Lagged напрямую не читается из хаба: учитывается по кадрам resync_required на клиентах (их 0 при данной нагрузке).

## Checkpoints

Чекпоинтов нет. Rust в routes/http/services не менялся (только тестовая цель), поэтому app_gates и role_endpoint_matrix не запускались.

## Known Stubs

Нет.

## Self-Check: PASSED

Файлы chatmod_load.rs, 52-LOAD-RESULT.md существуют; коммиты 46942761 и b5404952 в журнале; check-privacy зелёный; audit-artifacts-privacy не показывает находок по файлам этого плана (остальные находки принадлежат другим планам); fmt и clippy -D warnings зелёные.
