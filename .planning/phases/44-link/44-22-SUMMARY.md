---
phase: 44-link
plan: 22
subsystem: ui
tags: [svelte, layout, gap-closure, G-6]
requires: []
provides:
  - PageBody (общий примитив тела страницы)
affects: [44-24]
key-files:
  created: [ui/src/lib/components/PageBody.svelte]
  modified:
    - ui/src/features/cartridges/CartridgesPage.svelte
    - ui/src/features/acts/ActsPage.svelte
    - ui/src/features/requests/RequestsPage.svelte
    - ui/src/features/printers/PrintersPage.svelte
    - ui/src/features/users/UsersPage.svelte
    - ui/src/features/employee/EmployeeDevicesPage.svelte
requirements-completed: [LNK-10]
metrics:
  completed: 2026-12-01
---

# Phase 44 Plan 22: PageBody Summary

Общий примитив `PageBody` (отступ `xl/2xl`, на узком экране `md`; режимы прокрутки `contain`/`self`, проп `gap="sm"` для Devices в плане 24) и миграция шести страниц без локальных `.page-content`.

## Commits
- e5fed5ee: PageBody + Cartridges/Acts/Requests/Printers
- 36428715: Users (`scroll="self"`) и EmployeeDevices

## Gates
`pnpm svelte-check` 0 ошибок, `pnpm lint` зелёный (83 гейта, prettier поправлен), `pnpm build` зелёный.
Правило `.models-list` в Cartridges переписано на `:global(.page-body) > :global(.models-list)`.

## Deviations
- В плане указан `pnpm check`; такого скрипта нет, использован `pnpm svelte-check`.
- Prettier переформатировал пять файлов (правка стиля).

## Not verified
Реальный вид и прокрутка в WKWebView/WebView2 не проверялись (план 44-31, человек).
Комментарии в `*MasterDetail.svelte` по-прежнему упоминают «page-content» (не в объёме плана).

## Self-Check: PASSED
