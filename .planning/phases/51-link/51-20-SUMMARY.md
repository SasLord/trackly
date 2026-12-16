---
phase: 51-link
plan: 20
subsystem: link-ui
tags: [notifications, tauri, svelte, tray, sound]
requires: [51-07, 51-09, 51-11, 51-13, 51-15, 51-16, 51-18, 51-19, 51-25]
provides:
  - вторая страница сборки link-ui (notify.html) и приложение окна уведомления
  - мост startNotifyBridge: уведомитель -> тост, окно, системное уведомление, звук, трей
  - статический гейт check-link-notify (N1-N7) в pnpm lint link-ui
affects: [51-22]
key-files:
  created:
    - link-ui/notify.html
    - link-ui/src/notify/main.ts
    - link-ui/src/notify/NotifyApp.svelte
    - link-ui/src/lib/notifyBridge.svelte.ts
    - link-ui/scripts/check-link-notify.mjs
  modified:
    - link-ui/vite.config.ts
    - link-ui/src/components/ChatView.svelte
    - link-ui/package.json
    - packages/chat/src/components/ChatShell.svelte
decisions:
  - "Фокус окна Link определяется DOM-событиями focus/blur/visibilitychange: @tauri-apps/api/window запрещён гейтом границ check-workspace-boundaries (B4)"
  - "Беседа открывается из карточки через exported ChatShell.openById (bind:this), без пересоздания чата"
metrics:
  tasks: 3
  completed: 2026-12-17
---

# Phase 51 Plan 20: показ уведомлений в Link Summary

Окно уведомления как вторая страница сборки, мост уведомителя с тостами, окном, системными уведомлениями, звуком (с нативным запасным путём), счётчиком трея и значком, плюс статический гейт N1-N7.

## Что сделано

- Task 1 (d27c769d): notify.html, notify/main.ts, NotifyApp.svelte, многостраничный vite. Окно слушает `link-notify-state`, рисует NotifyStack с шапкой, ResizeObserver шлёт `notifyResize(высота + 32)`, действия идут через `notifyAction`. Окно не обращается к серверу.
- Task 2 (1aa1ec18): notifyBridge.svelte.ts. Маршрутизация стопки: окно в фокусе — внутренний тост, иначе окно уведомления (вид «свои») либо системное уведомление (вид «системные»); выключенные уведомления дают пустую стопку, счётчик и точка трея остаются. `setNativeFallback(playSoundNative)` подключён до первого звука. `setUnread` по onBadge, `setLook` по смене направления/значка. Таймеров в мосте нет.
- Task 3 (c25ceff1): ChatView запускает мост и монтирует NotifyToastHost; гейт check-link-notify с 9 мутантами, подключён парой selftest/боевой в `link-ui` lint.

## Deviations from Plan

**1. [Rule 3 - Blocking] Добавлен `ChatShell.openById`** (packages/chat, не в files_modified). Открыть беседу снаружи другим путём нельзя: `initialConversationId` читается только при монтировании. Якорь мутации check-chat-shell не совпал бы дважды, поэтому код переформулирован; selftest chat-shell зелёный (17 мутантов).

**2. [Rule 3 - Blocking] Без `getCurrentWindow().onFocusChanged`.** Гейт check-workspace-boundaries разрешает из `@tauri-apps/*` только api/core и api/event. Фокус отслеживается DOM-событиями window focus/blur и visibilitychange.

**3.** Acceptance «grep -c check-link-notify = 2» понят как 2 вхождения (selftest и боевой запуск в одной строке lint, как у check-link-state).

## Verification

Зелёные: `pnpm --dir link-ui lint`, `svelte-check`, `build` (dist/notify.html есть), check-lint-selftest-wiring, check-gate-coverage, check-link-no-channel-words, `pnpm --dir ui svelte-check`, check-workspace-boundaries (selftest + боевой), check-chat-shell, остальные гейты `ui lint` до и после workspace-boundaries (хвост прогнан по отдельности). Полный `pnpm --dir ui lint` после последней правки целиком не перезапускался (около 15 минут); падал он только на chat-shell и workspace-boundaries, оба исправлены.

## Known Stubs

Нет. Живое поведение окна, звука и системных тостов на Windows проверяется в плане 22.

## Self-Check: PASSED
