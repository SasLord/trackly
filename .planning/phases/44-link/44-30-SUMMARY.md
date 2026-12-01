---
phase: 44-link
plan: 30
subsystem: ui
tags: [link, admin, ban, G-3, gate]
requires: [44-24, 44-25]
provides:
  - "вкладка «Компьютеры» в разделе Link"
  - "«Запретить компьютер» из использованного кода приглашения"
  - "правила [S7]/[S7b] в check-link-section"
key-files:
  created: [ui/src/features/link/ComputersTab.svelte]
  modified:
    - ui/src/features/link/linkApi.ts
    - ui/src/features/link/LinkPage.svelte
    - ui/src/features/link/InvitesTab.svelte
    - ui/scripts/check-link-section.mjs
requirements-completed: [LNK-07]
metrics:
  tasks: 2
  completed: 2026-12-01
---

# Phase 44 Plan 30: G-3 UI — вкладка «Компьютеры» Summary

Администратор видит все компьютеры Link и может запретить/разрешить любой; из использованного кода приглашения можно запретить выданный по нему компьютер. Один Modal запрета живёт в LinkPage.

## Commits
- 47e2144a: linkApi.devicesAll/devicesBan, ComputersTab, Modal «Запретить компьютер?» (фокус на «Отмена»), InvitesTab (имя компьютера-ссылка, «Запретить компьютер»)
- 47041153: гейт [S7]/[S7b] + 6 новых мутантов (selftest 16/16)

## Решения
- Вкладка «Компьютеры» между «Входы» и «Коды приглашения»; хэш `#/link?tab=computers`; перечитывание на link_changed/ресинк через общий loadAll.
- `focusDeviceId` подсвечивает строку (`TableRow selected`) и скроллит к ней; переход из кода: `onGoToComputer`.
- Блок «Запрещённые компьютеры» во вкладке «Входы» сохранён.
- DTO-поля camelCase (usedByDeviceId, enrolledViaInviteId), как в сгенерированных bindings.

## Deviations
- Правки InvitesTab (задача 2 по плану) вошли в коммит задачи 1: LinkPage передаёт новые пропы, раздельно коммиты не собирались бы.
- `pnpm check` в плане -> `pnpm svelte-check`.
- Пустое состояние вкладки: заголовок «Компьютеров пока нет» + текст из плана.

## Gates
- `pnpm lint` (84 гейта, вкл. selftest) зелёный; `pnpm svelte-check` 0/0; `pnpm build` зелёный; `check-link-section --selftest` 16 мутантов красные.
- Ручная порча `devicesBan` в LinkPage не прогонялась отдельно (BSD sed), покрыта мутантом selftest.

## Not verified
Реальный вид и поведение в WKWebView/WebView2 (подсветка/скролл строки, Modal) — план 44-31, человек.

## Known Stubs
Нет.

## Self-Check: PASSED
