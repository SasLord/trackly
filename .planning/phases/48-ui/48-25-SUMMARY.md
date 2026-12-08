---
phase: 48-ui
plan: 25
requirements: [CHT-11]
key-files:
  modified:
    - ui/src/routes.ts
    - ui/src/features/layout/sidebar-config.ts
    - ui/src/features/layout/Sidebar.svelte
    - ui/src/features/layout/Layout.svelte
    - ui/scripts/check-employee-routes.mjs
---

# Фаза 48 План 25: маршрут /chat, пункт сайдбара, бейдж — Summary

Маршрут `/chat` (персонал и сотрудник), пункт «Чат» после «Заявок» с бейджем, запуск бейджа в Layout; в десктопе пункт скрыт, маршрут отдаёт NotFound, бейдж не стартует.

## Что сделано

- `routes.ts`: `'/chat': isTauri ? NotFound : ChatScreen` в `routes`, `'/chat': ChatScreen` в `employeeRoutes` (в десктопе сотрудников нет).
- `sidebar-config.ts`: пункт «Чат» (`counter: 'chatUnread'`, без roles), PINNED 15+4=19; `getVisibleItems(role, isTauri = false)` скрывает `/chat` в десктопе.
- `Sidebar.svelte`: передаёт `isTauri`, `UnreadBadge` с `chatUnreadTotal()`.
- `Layout.svelte`: `startChatBadge()`/`stopChatBadge()` в `onMount` и его cleanup.
- `check-employee-routes`: `/chat` → ChatScreen в EXPECTED/IMPORTS, 2 новых мутанта (16 пойманы).

## Отклонения

1. `isTauri` передаётся параметром в `getVisibleItems`, а не импортируется в `sidebar-config.ts`: гейт `check-sidebar-active` транспилирует модуль в data-URL и не разрешает `@trackly/transport`.
2. `check-sidebar-active` и `check-groups-section` правок не потребовали: уже проходят (PINNED читается из реального файла).

## Проверки

svelte-check 0 ошибок, `pnpm --dir ui lint`, `build`, check-privacy зелёные; три гейта под Node 20 и TZ=UTC зелёные. Фильтр isTauri в getVisibleItems гейтом не покрыт. UNVERIFIED вживую (План 33).

## Для следующих планов

- План 26: вкладка сотрудника; `startChatBadge` в EmployeeLayout не вызывается (только Layout персонала).

## Self-Check: PASSED
