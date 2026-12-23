---
phase: 52-uat-windows
plan: 51
subsystem: testing
tags: [boundary-run, gates, cargo-test, d-25]
requires:
  - phase: 52-uat-windows (планы 52-41…52-50, 52-52)
    provides: "код модерации в Link (D-25)"
provides:
  - "раздел «Рубеж после D-25» в 52-BOUNDARY-RUN.md, вердикт «Зелёный»"
affects: ["52-33", "52-35", "52-36"]
key-files:
  modified:
    - .planning/phases/52-uat-windows/52-BOUNDARY-RUN.md
    - .planning/phases/52-uat-windows/deferred-items.md
key-decisions:
  - "Красное из-за локального окружения (Intel-bash под Rosetta, Node 20.11.0) не лечилось правками кода"
requirements-completed: []
metrics:
  tasks: 2
  duration: 36min
  completed: 2026-12-23
---

# Phase 52 Plan 51: рубеж после D-25 Summary

Все гейты и один сплошной прогон на HEAD 44d36e2e зелёные: 54 набора, passed 4402, failed 0,
ignored 10 (349 с вместе с компиляцией). Команды и счётчики — в разделе «Рубеж после D-25»
файла 52-BOUNDARY-RUN.md. Код, гейты и белые списки не менялись.

## Отклонения от плана

Правок по правилам 1-3 нет. Два сбоя окружения, оба разобраны в протоколе:

1. Clippy и cargo test не собрались, когда конвейер шёл под x86_64-bash (Rosetta). Повтор
   нативно (`arch -arm64 /bin/bash`) зелёный. Сплошной прогон с тестами выполнен один раз.
2. svelte-check ui на Node 20.11.0 не читает `packages/svelte.config.js`. С
   `--experimental-detect-module` зелёный; в CI (Node 20.20.2) шаг зелёный без флага.

Выполнение прерывалось один раз (сессия остановлена); после возобновления все гейты прогнаны заново.

## Не проверено

UNVERIFIED: «Модерация» в запущенном Link глазами не проверялась, стенд и Link на macOS не
запускались (живая проверка — B-27…B-36, план 52-35). Release-сборка `trackly-app` не
выполнялась, CI на неотправленных коммитах не запускался.

## Замечания вне объёма плана

Записаны в `deferred-items.md`: красный cargo-deny на origin/main (serde_json, yanked-крейты),
отмена ci-fast по таймауту 45 минут.

## Коммиты

| Задача | Коммит | Содержимое |
|--------|--------|------------|
| 1 и 2 | b9529043 | раздел протокола и отложенные замечания |

## Self-Check: PASSED

Раздел «Рубеж после D-25» в 52-BOUNDARY-RUN.md есть; коммит b9529043 есть в git log.
