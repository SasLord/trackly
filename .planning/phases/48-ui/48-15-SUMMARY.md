---
phase: 48-ui
plan: 15
subsystem: chat-ui
tags: [chat, realtime, ws, stores]
requires: [48-14]
provides:
  - "@trackly/chat/stores/realtime.svelte: startChatRealtime/stopChatRealtime, subscribeFrames, subscribeResync, parseImFrame"
  - "@trackly/chat/stores/conversations.svelte: chatConversations, unreadTotal, loadConversations, scheduleRefresh, upsertConversation, setOpenConversation, onPrefsSignal, onDraftSignal, startChatConversations"
affects: [48-16, 48-18]
key-files:
  created:
    - packages/chat/src/stores/realtime.svelte.ts
    - packages/chat/src/stores/conversations.svelte.ts
    - ui/scripts/check-chat-realtime.mjs
    - ui/scripts/fixtures/chat-realtime/cases.json
  modified:
    - ui/scripts/check-ws-resync-registry.mjs
    - ui/package.json
    - packages/chat/package.json
    - pnpm-lock.yaml
decisions:
  - "Любой im_changed перечитывает im_list через дебаунс 500 мс, rev не сравнивается (ADR 0003 §7)"
  - "Сигнал draft отдаётся в onDraftSignal (подписчик появится в Плане 18); prefs в onPrefsSignal без перечитывания списка"
metrics:
  tasks: 2
  completed: 2026-12-08
---

# Phase 48 Plan 15: сводка бесед и реальное время Summary

Сторы списка бесед (im_list, unreadTotal с сервера) и единая подписка пакета чата на кадры im_changed / im_state_changed и ресинк, с поведенческим гейтом из 8 мутантов.

## Commits
- 40311a5c: realtime + MIN_SUBSCRIBERS 14 -> 15 (проверено: при 16 гейт красный)
- 979682ef: conversations, гейт check-chat-realtime, подключение в lint, peerDependency svelte

## Deviations from Plan
1. [Rule 3 - Blocking] У `packages/chat` не было ссылки на `svelte`, рун-харнесс падал (`Cannot find package 'svelte'`). Добавлен `peerDependencies.svelte ^5.55.0` (как в kit) и `pnpm install --offline`; изменился `pnpm-lock.yaml` (одна запись importer).
2. `untrack` не использован: записи в $state идут из обычных функций, не из $effect. Потребителям (Планы 16+) при вызове из $effect оборачивать в untrack.
3. realtime.svelte.ts не регистрирует registerUserScopedReset: нет обращения к API, гейт [A] зелёный; сброс списка/токена/таймера в conversations.

## Gates
- check-chat-realtime: обычный + --selftest (8 мутантов обнаружены), также под Node v20.11.0 и TZ=UTC: PASS
- check-ws-resync-registry (+selftest), check-user-scoped-reset: PASS
- pnpm --dir ui lint: PASS (exit 0, включая check-lint-selftest-wiring, 96 гейтов)
- svelte-check: 0 errors, 0 warnings
- Не запускались: pnpm build (стора пока не импортирует приложение), link-ui, Rust. Живая проверка в приложении: UNVERIFIED (только харнесс).

## Self-Check: PASSED
