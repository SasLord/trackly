---
phase: 44-link
plan: 28
subsystem: link-ui
tags: [link, ui, reset, gap-closure, G-4, G-2]
requires: [44-26, 44-27]
provides:
  - ResetEnrollmentModal и пункты «Подключиться заново» (меню, вход/отозван, несовпадение отпечатка)
  - заметка «Подключение задано администратором» при reset_available=false
  - кнопка «Проверить сейчас» в callout revoked
  - гейт зеркала контракта: правила S2/S3 для reset_available и link_reset_enrollment, новое S5
affects: [44-31]
key-files:
  created:
    - link-ui/src/components/ResetEnrollmentModal.svelte
  modified:
    - link-ui/src/lib/linkState.ts
    - link-ui/src/lib/linkApi.ts
    - link-ui/src/components/AccountMenu.svelte
    - link-ui/src/components/LoginScreen.svelte
    - link-ui/src/components/PinMismatchScreen.svelte
    - link-ui/src/App.svelte
    - link-ui/scripts/check-link-state.mjs
requirements: [LNK-07, LNK-08]
decisions:
  - "Модал с initialFocus на «Отмена»; ошибка команды показывается внутри модала; запрет при машинном конфиге держит ядро, UI только скрывает пункт"
  - "PinMismatchScreen по-прежнему не принимает сертификат: «Подключиться заново» ведёт на экран кода, новый код приносит свой отпечаток (D-07, D-03)"
metrics:
  tasks: 2
  completed: 2026-12-01
---

# Phase 44 Plan 28: UI «Подключиться заново» (G-4) Summary

Link-UI получил команду сброса подключения с подтверждением, заметку при машинном конфиге и кнопку «Проверить сейчас» в экране отозванного входа; контракт с Rust-ядром закреплён гейтом.

## Что сделано

- Task 1 (83608f47): `reset_available` в `LinkEvent` и `INITIAL_EVENT`, коды `device_exists`/`reset_forbidden` в `CmdErrorCode` и `KNOWN`, `resetEnrollment()`. В гейте мутанты для `reset_available` и `link_reset_enrollment`. Найдена и исправлена слабость [S2]: срез интерфейса шёл до конца файла и захватывал `INITIAL_EVENT`, поэтому удаление поля из интерфейса не краснело; теперь срез ограничен телом интерфейса.
- Task 2: `ResetEnrollmentModal` (kit Modal), пункт в `AccountMenu`, ghost-кнопка в `LoginScreen` и `PinMismatchScreen`, при `!resetAvailable` вместо них спокойная заметка. `App.svelte` передаёт `$linkStore.reset_available`. Правило [S5] и два мутанта (удалена кнопка, удалён вызов `retryNow`).

## Проверки

- link-ui: `pnpm lint`, `pnpm svelte-check` (0 ошибок/предупреждений), `pnpm build` зелёные; `check-link-state --selftest` ловит все мутанты.
- `pnpm --dir ui lint` зелёный (он же проверяет prettier link-ui).
- Не проверено: живой прогон на Windows (план 44-31); визуальный вид экранов в запущенном приложении.

## Deviations from Plan

**1. [Rule 1 - Bug] Слабое правило [S2] для полей события** — см. Task 1. Файл: check-link-state.mjs.

**2. [Rule 3 - Blocking] Имя функции `confirm` в модале** — гейт check-act-delete-confirm принял её за нативный `confirm(`; переименована в `doReset`.

**3. Форматирование** — `pnpm lint` в link-ui не запускает prettier, его проверяет только `ui lint`; файлы отформатированы prettier.

## Known Stubs

None.

## Self-Check: PASSED
