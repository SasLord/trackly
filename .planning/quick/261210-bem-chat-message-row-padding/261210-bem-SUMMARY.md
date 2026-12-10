---
phase: quick-261210-bem
plan: 01
status: complete
commit: 1985db99
files_modified:
  - packages/chat/src/components/MessageGroup.svelte
  - packages/chat/src/components/PendingMessage.svelte
gates:
  lint: pass
  svelte-check: pass (676 files, 0 errors, 0 warnings)
  build: pass (built in 4.25s)
---

# Quick 261210-bem: отступы строки сообщения чата

Только CSS в двух компонентах, по ДС §10.3.

- MessageGroup: `.group` -> `padding: 0 16px; margin-top: 12px`; `.msg` -> `padding: 2px 8px; margin: 0 -8px; border-radius: var(--lk-radius-md)`, `margin-top: 4px` между строками убран; `.msg:first-child { padding-top: 4px }`; hover 55%.
- PendingMessage: `.group` -> `padding: 0 16px` (margin-top 4px сохранён); `.msg` получил ту же геометрию.
- Левый край текста не сдвинут (16 - 8 + 8). Вариант A: подложка начинается на 6px правее полосы 2px.

## Гейты

`pnpm --dir ui lint`, `pnpm --dir ui svelte-check`, `pnpm --dir ui build` зелёные; pre-commit check-privacy: 0 нарушений. ui/dist пересобран.

## Отложено

Живая проверка hover в LAN-браузере (подложка не касается аватара, текста, времени) ожидает пользователя. Не верифицировано в рантайме.

## Deviations

None.
