---
phase: 52-uat-windows
plan: 32
subsystem: uat-review
tags: [uat, d-20, review, d-25]
requires: ["52-30", "52-31"]
provides:
  - "52-D20-REVIEW.md: решение пользователя по показу «Модерации» (ОДОБРЕНО 2026-12-23)"
  - "52-CONTEXT.md: D-25 — «Модерация» в клиенте Trackly Link до сборок 52-33"
affects: ["52-33", "52-35", "52-36"]
key-files:
  modified:
    - .planning/phases/52-uat-windows/52-D20-REVIEW.md
    - .planning/phases/52-uat-windows/52-CONTEXT.md
    - ui/src/features/link/moderation/modeStore.svelte.ts
    - ui/src/features/link/moderation/InvestigationTab.svelte
    - ui/package.json
  created:
    - ui/scripts/check-mode-sync-effect.mjs
requirements-completed: []
metrics:
  completed: 2026-12-23
---

# Phase 52 Plan 32: показ «Модерации» (D-20) Summary

Пользователь посмотрел «Модерацию» на стенде и прямо ответил «Одобрено» (2026-12-23). При показе
найдены и исправлены два дефекта, объём расширен решением D-25.

## Коммиты

- bf291926: сверка режима зацикливала `$effect` Layout у администратора (`effect_update_depth_exceeded`,
  разделы не открывались). `startModeSync` запускает сверку в `untrack`; поведенческий гейт
  `check-mode-sync-effect` исполняет настоящий стор в таком же эффекте, краснел до исправления, мутант
  «без untrack» обнаружен. Включён в `pnpm lint`.
- 2bb61cfb: тёмная плашка вокруг карточки «Это чужая беседа.» (подложка `--tr-bg` → `--tr-surface`).
- 08121aa2: решение в `52-D20-REVIEW.md`, D-25 в `52-CONTEXT.md`.

## Отклонения

- Дефект зацикливания не ловили ни svelte-check, ни eslint, ни сборка, ни текстовый гейт
  check-chat-moderation: стенд 52-30 проверял API, не интерфейс.
- D-25 расширяет фазу: «Модерация» в клиенте Trackly Link (отдельный экран из меню, всё как в Trackly).
  Планы под D-25 ещё не составлены; 52-33 (сборки) ждёт их исполнения.
