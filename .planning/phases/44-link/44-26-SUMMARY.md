---
phase: 44-link
plan: 26
subsystem: link-app
tags: [link, revoked, polling, gap-closure, G-2]
requires: [44-23]
provides:
  - Transport::device_status / clear_revoked (по умолчанию Unknown / no-op)
  - опрос link_device_status в состоянии Revoked (30 с, затем потолок 60 с)
affects: [44-31]
key-files:
  modified:
    - crates/link-app/src/connection.rs
    - crates/link-app/tests/connection_loop.rs
requirements: [LNK-07, LNK-09]
decisions:
  - "Пауза опроса: sleep(pause), затем pause = min(pause*2, 60 с); RetryNow проверяет сразу и возвращает паузу к 30 с"
  - "revoked_poll вынесен в SupervisorConfig (по умолчанию 30/60 с), чтобы тесты могли подменять"
metrics:
  tasks: 2
  files: 2
  completed: 2026-12-01
---

# Phase 44 Plan 26: опрос статуса устройства в Revoked (G-2, клиент) Summary

Link в состоянии Revoked сам спрашивает сервер `link_device_status` (30 с, затем каждые 60 с); при `banned=false` сбрасывает локальный признак revoked и идёт обычным входом (SSO/форма), красный callout уходит без перезапуска.

## Что сделано

- Task 1 (0c7adc51): `DeviceStatus {Banned, Allowed, Unknown}`, методы `Transport::device_status` и `clear_revoked` с реализацией по умолчанию (существующие моки не менялись); `RealTransport` шлёт POST `/api/v1/link_device_status` через `LinkHttp` (пин SPKI, device-учётные данные), любая ошибка -> `Unknown`; `clear_revoked` вызывает `LocalState::set_revoked(false)`.
- Task 2 (2dcc08bc): `idle()` в Revoked ждёт `select!` между командой и таймером; `Allowed` -> `clear_revoked` -> `Phase::Auth`; `Banned`/`Unknown` -> состояние и события не меняются. Вне Revoked (NeedsLogin, PinMismatch) опроса нет.
- 6 новых тестов на виртуальном времени: ровно один опрос в 60 с после потолка (проверены промежутки [60,60,60,60,60]), Allowed -> clear + auth + остановка опроса, Unknown не меняет состояние, RetryNow сразу + сброс паузы + без новых событий, внешний вход останавливает опрос, нет опроса в NeedsLogin/PinMismatch.

## Проверки

- `cargo test -p link-app` — зелёный (connection_loop 27/27).
- Мутации: без вызова `clear_revoked` тест Allowed краснеет; опрос «в любом состоянии» краснит тест no_polling; код восстановлен.
- `cargo clippy -p link-app --all-targets -D warnings`, `cargo fmt --check` — чисто.
- Не проверено: живой сценарий на Windows (Разрешить -> callout уходит) — план 44-31. Серверные тесты и UI-гейты не запускались (UI и сервер не менялись).

## Deviations from Plan

None - plan executed exactly as written.

## Known Stubs

None.

## Self-Check: PASSED
