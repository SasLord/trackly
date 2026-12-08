---
phase: 48-ui
plan: 23
subsystem: chat-ui
tags: [svelte, chat, composer, shell]
requires: [48-15, 48-16, 48-17, 48-18, 48-19, 48-20, 48-21, 48-22]
provides:
  - "ChatShell: корневой компонент чата (сайдбар + шапка + лента + поле)"
  - "Composer: простое поле ввода (граница для редактора Фазы 49)"
  - "composerKeyAction / canSend: чистая политика клавиш и лимита"
affects: [48-24, 48-31, 48-32]
key-files:
  created:
    - packages/chat/src/policies/composerKeys.ts
    - packages/chat/src/components/Composer.svelte
    - packages/chat/src/components/ReadOnlyBar.svelte
    - packages/chat/src/components/ConversationHeader.svelte
    - packages/chat/src/components/ChatShell.svelte
  modified:
    - ui/scripts/check-chat-send.mjs
    - packages/link-design/src/icons.ts
    - packages/chat/src/components/SidebarPanel.svelte
requirements-completed: []
completed: 2026-12-08
---

# Фаза 48 План 23: поле ввода, шапка, ChatShell

`ChatShell` собирает экран чата из готовых сторов и компонентов; поле ввода простое (Enter / Shift+Enter / IME) с черновиком из `chatDrafts`.

## Коммиты

- 8bad36c8 — Composer, composerKeys, гейт check-chat-send (S11, 4 новых мутанта; всего 21, все красные; Node 20 и 24)
- 96ceff53 — ChatShell, ConversationHeader, ReadOnlyBar, иконка `lock`, `requery` в SidebarPanel

## Что сделано

- `composerKeys.ts`: Enter отправляет, Shift+Enter новая строка, `isComposing` и `keyCode 229` ничего не делают; `canSend` — не пусто и не больше 20000 знаков.
- `Composer.svelte`: значение из `chatDrafts.editorValue`, ввод в `setText`, Enter и кнопка «Отправить» вызывают `send(id)` (очистка поля внутри `beginSend`, `setText('')` не вызывается); плейсхолдеры §9.1/§15, подсказка, счётчик у лимита, `min-height` 44px, рост до 40% высоты `[data-chat-area]`, кольцо фокуса через `box-shadow` на рамке. `$effect` только правит DOM.
- `ReadOnlyBar`: тексты §7.12 для `left`, `archived`, `peer_disabled` (+ общий запасной).
- `ConversationHeader`: 56px, аватар, название, «Диалог» / «Пользователь отключён» / «N участников» через `pluralizeRu`; слот `actions` под «Участники»/«Ещё».
- `ChatShell`: порядок onMount — `startChatRealtime`, `startChatConversations`, `startChatDrafts`, `await loadDrafts()`, `void reconcileAll()`. Выбор беседы под токеном `sel`: `openConversation` → `startTracking(id, readSeqAtOpen)` → лента → `awaitReconcile` → `openDraft` → поле. Лента в `{#key}`. Беседа, пропавшая из списка (после загрузки), закрывается (`untrack`). `setOpenConversation(id)` только при видимом и сфокусированном окне, иначе `null`. Монтирует `NewChatModal` и `ChatToastHost`. Пропсы: `initialConversationId`, `headerActions`, `oncontextmenu`.
- Секция «Люди» сайдбара: `PeoplePicker` чистит общий `chatPeople` при закрытии; оболочка увеличивает `requery`, SidebarPanel перезапрашивает активный поиск.

## Отклонения

1. План: `chatPending.send(conversationId, text.trim())`. Фактический API — `send(conversationId)` (текст берётся из черновика внутри `beginSend`); использован он.
2. Добавлена иконка `lock` в ДС Link (для полосы только чтения; в наборе её не было).
3. Вместо отдельного `startChatRealtime` + `loadConversations` вызывается `startChatConversations()` (подписки на кадры нужны для обновления списка); `startChatRealtime()` вызван и явно, пара `stop` симметрична (refcount).
4. Подписка на «Убрать из списка» (пункт меню) не делалась — это План 31; в оболочке готова только реакция на исчезновение беседы из списка.

## Не проверено (UNVERIFIED)

Рантайм-поведение (монтирование, быстрое переключение бесед, рост поля, фокус, фокус/видимость окна для бейджа) в живом приложении не проверялось; компиляционные гейты рун-ошибок не видят. Живая проверка — План 33. Харнесс для монтирования ChatShell не писался (поведенческие гейты сторов уже существуют, S11 покрывает политику клавиш).

## Гейты

`pnpm --dir ui lint` (включая check-chat-send, focus-outline), svelte-check 0/0, `pnpm build`, check-workspace-boundaries, check-gate-coverage, check-lint-selftest-wiring, check-lk-island, check-privacy — зелёные. `grep "{@html\|var(--tr-" packages/chat/src` пусто.

## Для следующих планов

- 48-24 (хост): `setChatHost` с `onUnauthorized` до монтирования `ChatShell` внутри `.lk-root`; высота родителя ограничена.
- 48-31/32: кнопки через `headerActions` (снипет получает беседу), правый клик через `oncontextmenu`. Для панели «Участники» `PeoplePicker` с другим `inputId`; сайдбар после закрытия диалога перезапрашивает людей через `requery`.
- Composer рендерится только при `draftReady` и не для `readOnly`-бесед.

## Self-Check: PASSED
