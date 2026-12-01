---
phase: 44-link
plan: 24
subsystem: ui
tags: [svelte, layout, gap-closure, G-6, gate]
requires: [44-22]
provides:
  - все страницы разделов на PageBody
  - гейт check-page-body.mjs в pnpm lint
key-files:
  created: [ui/scripts/check-page-body.mjs]
  modified:
    - ui/src/features/devices/DevicesPage.svelte
    - ui/src/features/places/PlacesPage.svelte
    - ui/src/features/groups/GroupsPage.svelte
    - ui/src/features/link/LinkPage.svelte
    - ui/src/features/reports/ReportsPage.svelte
    - ui/src/features/dashboard/DashboardPage.svelte
    - ui/scripts/fixtures/gate-coverage.baseline.json
    - ui/package.json
requirements-completed: [LNK-10]
metrics:
  completed: 2026-12-01
---

# Phase 44 Plan 24: PageBody для остальных страниц и гейт Summary

Devices (`gap="sm"`), Places, Groups, Link (`scroll="self"`, вкладки внутри тела с зазором `md`), Reports (подменю внутри тела) и Dashboard (`scroll="self"`) переведены на PageBody; гейт `check-page-body.mjs` закрепляет стандарт.

## Commits
- b53914ed: миграция шести страниц, чистка комментариев «page-content» в `*MasterDetail.svelte`
- 9f200b42: гейт check-page-body + baseline + подключение в lint

## Решения
- У DashboardPage есть тело (сетка с padding 24), поэтому она мигрирована, а не внесена в EXEMPT. EXEMPT закрыт: LoginPage, ShowcasePage.
- Гейт: P0 (инвентарь >= 10, EXEMPT существует), P1 (нет `.page-content` в style), P2 (PageBody на странице), P3 (padding xl/2xl в PageBody), P4 (Tabs внутри PageBody в Link). Selftest с мутантами по уникальным якорям.
- Ключ в baseline perGate называется `page-body` (без префикса `check-`), 239 файлов.

## Gates
- `pnpm svelte-check` 0 ошибок/0 предупреждений; `pnpm build` зелёный; `pnpm lint` зелёный (84 гейта).
- Ручная мутация (`.page-content{padding}` в PlacesPage) краснит гейт [P1], откат выполнен.

## Deviations
- В плане `pnpm check`; использован `pnpm svelte-check` (скрипта `check` нет).
- Dashboard мигрирован сверх списка файлов плана (требование «EXEMPT только если нет тела»).
- Reports: сохранён внутренний `.reports-content` (gap xs) внутри PageBody.

## Not verified
Реальный вид, прокрутка и отступы в WKWebView/WebView2 не проверялись (план 44-31, человек): особенно Devices (таблица заполняет остаток), Reports, Dashboard, вкладки Link.

## Self-Check: PASSED
