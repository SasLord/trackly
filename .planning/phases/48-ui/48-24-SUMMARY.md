---
phase: 48-ui
plan: 24
requirements: [CHT-11, CHT-07, CHT-10]
key-files:
  created:
    - ui/src/features/chat/chatHost.ts
    - ui/src/features/chat/chatBadge.svelte.ts
    - ui/src/features/chat/ChatScreen.svelte
  modified:
    - packages/chat/package.json
    - ui/src/main.ts
---

# Фаза 48 План 24: хост чата, бейдж, ChatScreen — Summary

Хост чата для ui (apiCall + id из authStore), бейдж с refcount-запуском и экран с островом LkRoot; маршрут не подключён (План 25).

## Что сделано

- `chatHost.ts`: `installChatHost()` задаёт `call` через `apiCall`, `userId` из `authStore`, `now` в секундах и `onUnauthorized` (сброс пользователя, `#/login`). Вызов из `main.ts` после `setApiHooks`, до mount.
- `chatBadge.svelte.ts`: `startChatBadge/stopChatBadge/chatUnreadTotal`; не запускается на десктопе и без пользователя (T-48-24-01); realtime и список не ждут сверку, затем `loadDrafts` и `void reconcileAll()`.
- `ChatScreen.svelte`: `LkRoot` с темой `themeStore.resolved`, направление из `link_prefs_get` через `normalizePrefs` (при ошибке умолчание A), перечитывание по `onPrefsSignal`; выбора направления нет.
- Задача 2: запуск идемпотентен без правок сторов: `startChatRealtime` с refcount, `reconcileAll` делит один promise, `loadConversations` под токеном; `check-chat-realtime` и `check-chat-pending` зелёные.

## Отклонения

1. **[Rule 3] exports пакета chat.** Шаблон `./*.svelte` и `./*` не разрешал `@trackly/chat/stores/x.svelte` и `components/X.svelte` в svelte-check. Добавлены `./components/*` и `./stores/*` в `packages/chat/package.json`.
2. **EXEMPT в check-page-body не добавлен.** Гейт сканирует только `*Page.svelte`, запись для `ChatScreen.svelte` даёт `[P0] запись EXEMPT не существует`. ChatScreen гейтом не сканируется, дерево зелёное без записи.
3. `host.ts` уже содержал `onUnauthorized` (План 19), правка не нужна.

## Проверки

svelte-check 0 ошибок, `pnpm --dir ui lint` (включая check-page-body, gate-coverage, workspace-boundaries, lint-selftest-wiring) и `pnpm --dir ui build` зелёные, check-privacy PASS. Node 20 отдельно не гонялся (новых check-*.mjs нет). UNVERIFIED вживую: запуск бейджа и экрана в браузере (План 33).

## Для следующих планов

- План 25: подключить маршрут, вызывать `startChatBadge()` после входа и `stopChatBadge()` при выходе; бейдж читать через `chatUnreadTotal()`.
- Импорты пакета чата: `@trackly/chat/components/X.svelte`, `@trackly/chat/stores/x.svelte`, `@trackly/chat/host`.
- ChatScreen корень `height:100%; min-height:0`: родитель должен давать ограниченную высоту.

## Self-Check: PASSED
