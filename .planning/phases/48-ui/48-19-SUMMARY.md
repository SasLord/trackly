---
phase: 48-ui
plan: 19
subsystem: chat-ui
tags: [chat, send, retry, reconcile, svelte-runes, gate]
requires: [48-18]
provides:
  - "sendPolicy.ts: CHAT_RETRY_DELAYS_MS, MIN_SLEEP_MS, interruptibleSleep, isRetryableForChat, isUnauthorized, isGoneOrForbidden"
  - "pending.svelte.ts: chatPending, send, retry, discard, reconcileAll, awaitReconcile, RECONCILE_WAIT_MS, setPendingSleep"
  - "drafts.svelte.ts: peekText; restore учитывает сохранённый черновик закрытой беседы"
  - "host.ts: необязательный onUnauthorized"
key-files:
  created:
    - packages/chat/src/policies/sendPolicy.ts
    - packages/chat/src/stores/pending.svelte.ts
    - ui/scripts/check-chat-send.mjs
    - ui/scripts/check-chat-pending.mjs
    - ui/scripts/fixtures/chat-send/cases.json
    - ui/scripts/fixtures/chat-pending/cases.json
  modified:
    - packages/chat/src/stores/drafts.svelte.ts
    - packages/chat/src/host.ts
    - ui/package.json
requirements: [CHT-09, CHT-10]
metrics:
  completed: 2026-12-08
---

# Phase 48 Plan 19: Отправка и неотправленное Summary

Отправка с окном автоповтора около минуты (1, 2, 4 и семь раз по 8 с, сумма 63 с) под одним `clientMsgId`, статус «Не отправлено» с повтором и удалением, сверка записей прошлого сеанса по `clientMsgId` после перезагрузки. Два гейта на настоящих сторах: 17 и 16 мутантов красные.

## Что сделано

- `send(conversationId)`: текст берётся через `peekText`; запись в localStorage (`pendingKey`) -> синхронно `beginSend` -> элемент `sending` -> очередь беседы (сообщения одной беседы уходят по порядку) -> `await ready` -> `im_send` через `sendWithRetry`. Успех: запись и элемент сняты, сообщение влито `ingestLocal`, `clearAfterSend`. Сбой: `failed`, текст в редактор не возвращается. Второй Enter получает `null`, лишняя запись откатывается.
- `retry` идёт с тем же `clientMsgId`; `discard` стирает запись. 401 вызывает `host.onUnauthorized` и не повторяется; 400/403/404 не повторяются.
- Пауза между попытками прерывается событием `online` и ресинком WebSocket, но не раньше 250 мс.
- `reconcileAll()`: общий promise на сеанс (сбрасывается при смене пользователя); записи, которых нет в памяти, группируются по беседе; `im_history` без указателей (последняя страница), при `hasNewer` один повтор, затем «не найдено»; найдено по `isOwn && clientMsgId` — запись снята; иначе текст возвращается через `restore` (порядок по `createdAtSec`, склейка через перевод строки), включая неоткрытые беседы. Сеть недоступна — запись остаётся; 403/404 — снята без возврата. `awaitReconcile(3000)` завершается по таймауту.
- `drafts.restore` для закрытой беседы склеивает с сохранённым (локальная копия или серверный черновик), равные тексты не удваиваются.
- Оба гейта подключены в `pnpm lint`.

## Deviations from Plan

- `send(conversationId)` без параметра `text`: текст берётся из `drafts.peekText` (новая функция), чтобы запись в localStorage и снимок `beginSend` не расходились.
- В `ChatHost` добавлен необязательный `onUnauthorized` (хук хоста из требования плана).
- Сброс пользователя в pending не вызывает `purgeRememberedUser` сам: ключ pending стирает сброс drafts (запоминает id); отдельный мутант снимает именно эту строку в drafts.
- Тестовый шов `setPendingSleep` подменяет паузу, чтобы проверить окно 63 с без ожидания; прерывание реальной паузы online проверено отдельным кейсом.
- Критерий `grep -c "check-chat-send" ui/package.json >= 2` буквально недостижим (`lint` одна строка); упоминаний два (selftest и прогон), для pending — четыре с учётом `check-chat-pending-behavior`.
- `onConversationLoaded` не вводился; вызовы `reconcileAll` в ChatShell и `startChatBadge` — Планы 23/24.

## Verification

- `check-chat-send`, `check-chat-pending`, `check-chat-drafts` (selftest + прогон), `check-send-retry`, `check-user-scoped-reset`: зелёные; новые гейты также под Node v20.11.0 и TZ=UTC.
- `pnpm --dir ui lint`, svelte-check, `pnpm --dir ui build`, `check-privacy`: см. итог ниже.
- Rust не менялся.
- UNVERIFIED: настоящая сеть, WebSocket, localStorage в WKWebView/браузере, поведение при реальном обрыве — План 33.

## Для следующих планов

- Composer: `import { send, retry, discard, chatPending }`; по Enter вызывать `send(id)`; `setText('')` не вызывать. Элементы `chatPending.items` (`status: 'sending' | 'failed'`, `text`) рисуются в ленте под сообщениями беседы: «Отправляется…» / «Не отправлено · Повторить · Удалить».
- ChatShell (План 23): `void reconcileAll()` после `loadDrafts`, `await awaitReconcile()` перед `openDraft`. Хост должен задать `onUnauthorized`.
- Записи в стор из `$effect` — через `untrack`.

## Self-Check: PASSED
