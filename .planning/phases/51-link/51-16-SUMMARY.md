---
phase: 51-link
plan: 16
subsystem: link-ui
tags: [link, chat, transport, csp, gate]
requires: ["51-02", "51-03", "51-06", "51-13", "51-14", "51-23"]
provides:
  - "ChatShell из @trackly/chat в окне Link вместо заглушки"
  - "installLinkChatHost: setApiTransport -> link_api, ChatHost, хост вложений (link_upload), звуки"
  - "пилюля непрочитанных бесед на вкладке «Чат»"
  - "гейт check-link-state S7-S9"
affects: [link-ui, packages/chat, crates/link-app]
tech-stack:
  added: []
  patterns: ["workspace-зависимости @trackly/chat, transport, attachments", "звуки как vite-ассеты 'self' через экспорт ./sounds/*"]
key-files:
  created:
    - link-ui/src/lib/chatHost.ts
    - link-ui/src/lib/chatBoot.svelte.ts
    - link-ui/src/lib/sounds.ts
    - link-ui/src/components/ChatView.svelte
  modified:
    - link-ui/package.json
    - link-ui/src/App.svelte
    - link-ui/src/lib/linkState.ts
    - link-ui/scripts/check-link-state.mjs
    - link-ui/scripts/check-link-layout.mjs
    - packages/chat/package.json
    - crates/link-app/tauri.conf.json
    - pnpm-lock.yaml
key-decisions:
  - "UNAUTHORIZED чата -> linkStore.refresh() (новый метод), экран входа выбирает screenFor, без тоста"
  - "пилюля показывает число бесед с непрочитанным (unreadTotal), 99+ при большем"
requirements-completed: []
duration: ~35 мин
completed: 2026-12-17
---

# Phase 51 Plan 16: чат в окне Link Summary

Окно Link показывает рабочий ChatShell: все вызовы идут через `link_api`, загрузка через `link_upload`, события и ресинк через `connectWs()`, на вкладке пилюля числа бесед с непрочитанным.

## Выполнено
- Task 1 (d7f3cd9b): зависимости, `chatHost.ts`, `chatBoot.svelte.ts`, `sounds.ts`, `linkStore.refresh()`.
- Task 2 (89e6d2b2): `ChatView.svelte` (connectWs/release), App.svelte с ChatView, пилюля, aria-label «Чат, бесед с непрочитанным: N».
- Task 3 (f4980fcd): CSP `media-src 'self'`, правила S7-S9 и мутанты в check-link-state.

## Deviations from Plan
1. [Rule 3 - блокер] Гейт check-link-layout (L1) требовал `<aside` и заглушку, а вкладку как `>Чат</button>`; обновлён под ChatView и новую вкладку (мутанты L1/L4/L6 перенацелены). Заглушечный `<aside>` со списком бесед удалён: список бесед внутри ChatShell, сетка стала одноколоночной.
2. [Rule 3 - блокер] Гейт check-workspace-boundaries запретил относительный импорт звуков из packages; в `packages/chat/package.json` добавлен экспорт `./sounds/*`.
3. Добавлен `linkStore.refresh()` (повторный `init()` — no-op, а для UNAUTHORIZED нужно перечитать состояние).
4. ChatToastHost отдельно не монтируется: он уже внутри ChatShell.

## Проверки
link-ui: svelte-check 0/0, build, lint (layout + state selftest), prettier, workspace-boundaries, ws-resync-registry (в т.ч. Node 20.11.0); `cargo build -p link-app` и `cargo test -p link-app` зелёные. Живая проверка сна/вложений — план 22.

## Known Stubs
Нет.

## Self-Check: PASSED
