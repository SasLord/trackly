---
phase: 51-link
plan: 19
subsystem: chat-ui
tags: [notifications, svelte, link, a11y]
requires: ["51-04", "51-14", "51-15"]
provides:
  - "notifyLife.ts: lifeMs, createCountdown"
  - "NotifyCard, NotifyStack, NotifyToastHost (packages/chat)"
affects: [51-20, 51-21]
key-files:
  created:
    - packages/chat/src/policies/notifyLife.ts
    - packages/chat/src/components/NotifyCard.svelte
    - packages/chat/src/components/NotifyStack.svelte
    - packages/chat/src/components/NotifyToastHost.svelte
  modified:
    - ui/scripts/check-chat-notify-policy.mjs
    - ui/scripts/fixtures/chat-notify/cases.json
decisions:
  - "Таймер жизни карточки — Svelte-действие life в NotifyStack; правка текста не пересоздаёт отсчёт (ключ item.key, update() пересоздаёт только при смене срока)"
  - "Пауза по наведению и фокусу — pointerenter/leave и focusin/focusout в JS, без :focus-within"
metrics:
  tasks: 3
  commits: 3
  completed: 2026-12-17
---

# Phase 51 Plan 19: общие компоненты уведомлений Summary

Карточка, стопка (до 3 + плашка «Ещё N») и хост внутренних тостов с таймерами, паузой по наведению/фокусу и чистой политикой жизни, закреплённой гейтом с мутациями.

## Коммиты
- 17bc4a12 — notifyLife.ts, кейсы P17/P18, две новые мутации
- ab0a3e85 — NotifyCard, NotifyStack
- 04d146ef — NotifyToastHost

## Отклонения от плана
- **[Rule 3]** В гейте уже существовал кейс P16 (модули без DOM и рун), поэтому новые кейсы названы P17 (lifeMs) и P18 (createCountdown), а не P16/P17. notifyLife.ts добавлен в проверку P16. Мутации: «важные не висят до закрытия» (P17) и перестановка учёта паузы после остановки (P18); якоря уникальны.
- **[Rule 3]** `cases.json` переформатирован prettier (большой диффстат, содержимое прежних кейсов не менялось).
- **[Rule 3]** На карточке два `svelte-ignore` отдельными комментариями и `tabindex={0}`: svelte-check (fail-on-warnings) и eslint-plugin-svelte расходятся по составному комментарию.
- Кнопка «Прочитано» показывается, только если передан onRead (у внутреннего тоста не передаётся); у сводки кнопка «Открыть…» вызывает onOpen.

## Проверки
- check-chat-notify-policy (--selftest, обычный): зелёные, 17 мутантов.
- check-chat-render-safety, check-chat-shell: зелёные.
- svelte-check ui и link-ui: 0 ошибок, 0 предупреждений.
- `pnpm --dir ui lint` целиком: зелёный; `pnpm --dir link-ui lint` зелёный.
- grep по `{@html|innerHTML|:focus-within` в Notify*.svelte пуст; в notifyLife.ts нет setTimeout/document/window.

## Known Stubs
Нет. Подключение колбэков — планы 20 (Link) и 21 (Trackly).

## Self-Check: PASSED
