---
phase: 52-uat-windows
plan: 33
subsystem: release
tags: [builds, workflow-dispatch, link, uat]
requires:
  - phase: 52-uat-windows (52-51, рубеж после D-25)
    provides: "зелёные гейты и сплошной прогон на 44d36e2e"
provides:
  - "черновик релиза Trackly 1.5.0-phase52 и сборка Link 0.0.12 с main fedbea2f"
  - "52-BUILDS.md: запуски, контрольные суммы, порядок установки"
affects: ["52-34", "52-35", "52-36"]
key-files:
  created:
    - .planning/phases/52-uat-windows/52-BUILDS.md
  modified:
    - .planning/phases/52-uat-windows/52-UAT-CHECKLIST.md
key-decisions:
  - "Пользователь: одна сборка Link 0.0.12 вместо 0.0.8/0.0.9/0.0.10 (номера ниже выпущенной 0.0.11); A-14…A-18 и A-23 сняты"
  - "ci-fast на HEAD снят по таймауту 45 мин без упавших шагов; сборки запущены по локальному рубежу 52-51 и зелёному ci-full"
requirements-completed: []
metrics:
  completed: 2026-12-24
---

# Phase 52 Plan 33: сборки для живой проверки Summary

Trackly 1.5.0-phase52 собран (черновик релиза, тега нет). Link собран в одной версии, 0.0.12, с того же коммита fedbea2f.
Для macOS понадобилось пять попыток: GitHub не выдавал раннер arm64.

## Отклонения

- План предусматривал Link 0.0.8, 0.0.9 и 0.0.10. Они собраны, но отменены пользователем: последний выпущенный Link — 0.0.11.
  Номера взяли из D-21 и не сверили с последним выпуском.
- ci-fast на HEAD снят по лимиту в 45 минут. Ни один шаг не упал, ci-full зелёный (подробности в 52-BUILDS.md).
- Исполнитель остановился, не завершив план. Скачивание 0.0.12, 52-BUILDS.md, чек-лист и этот отчёт доделал оркестратор.
