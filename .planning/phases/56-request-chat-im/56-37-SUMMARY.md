---
phase: 56-request-chat-im
plan: 37
subsystem: testing
tags: [uat, windows, release]
requires:
  - phase: 56-36
    provides: "полный прогон зелёный"
provides:
  - "сборки Trackly 1.6.0-phase56 и Link 0.0.23 из одного коммита"
  - "живая проверка на Windows, одобренная пользователем"
affects: [57]
tech-stack:
  added: []
  patterns: []
key-files:
  created:
    - .planning/phases/56-request-chat-im/56-HUMAN-UAT.md
  modified:
    - .planning/phases/56-request-chat-im/56-VALIDATION.md
key-decisions:
  - "Черновик релиза не опубликован"
  - "Пять вопросов пользователю остались без ответа, фазу не держат"
requirements-completed: [RCH-01, RCH-03, RCH-04, RCH-05, RCH-06, RCH-08, RCH-09, RCH-10, RCH-11, RCH-12, RCH-13]
completed: 2026-12-30
---

# Phase 56 Plan 37: сборки Windows и живая проверка Summary

**Пользователь ответил «Одобрено» 2026-12-30 на чеклист из 24 пунктов, без замечаний.**

## Задачи

| Задача | Коммиты | Итог |
|---|---|---|
| 1. Сборки и чеклист | `dcb3504d`, `8705b4bd`, `f917dd99` | обе сборки из `d3152236` |
| 2. Живая проверка | коммит этого файла | одобрено самим пользователем |

Ответ общий: чисел (время переноса, скорость счётчиков, длительность «Удалить навсегда») и отчёта по
отдельным пунктам нет.

## CI

- На `d3152236`: windows зелёный, ubuntu и macos сняты по пределу 75 минут во время `pnpm lint`.
- На `7a9dc891` (PR SasLord/trackly#2, код программы тот же): ci-full зелёный целиком, включая `procmon`.

## Отклонения

- `release-link.yml` при ручном запуске черновика не создаёт, Link передан артефактом запуска (до 2027-01-05).
- Link для macOS не собран: GitHub не выделил машину.
- Базу версии 79 для пункта 4 дала временная правка `stand_chat_access.rs`, она откачена.

## Осталось

- Пять вопросов из `56-HUMAN-UAT.md`, раздел «Ждут решения пользователя».
- BE-IN-03 (скорость счётчиков на большой базе) не измерена.
- PR SasLord/trackly#2 не влит: без него ci-full на main снова упрётся в 75 минут.

## Self-Check: PASSED
