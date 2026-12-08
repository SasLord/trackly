---
phase: 48-ui
plan: 18
subsystem: chat-ui
tags: [chat, drafts, svelte-runes, gate]
requires: [48-15, 48-17]
provides:
  - "drafts.svelte.ts: chatDrafts, loadDrafts, openDraft, closeDraft, setText, flushLocal, beginSend, clearAfterSend, restore, draftPreviewFor, startChatDrafts"
  - "storage.ts: getStorage/setStorage, draftKey, pendingKey, noteUser, purgeUser, purgeRememberedUser"
  - "draftMerge.ts: restoreText, pickInitial"
key-files:
  created:
    - packages/chat/src/policies/draftMerge.ts
    - packages/chat/src/storage.ts
    - packages/chat/src/stores/drafts.svelte.ts
    - ui/scripts/check-chat-drafts.mjs
    - ui/scripts/fixtures/chat-drafts/cases.json
  modified:
    - packages/chat/src/stores/conversations.svelte.ts
    - ui/scripts/check-chat-realtime.mjs
    - ui/package.json
requirements: [CHT-10, CHT-07]
metrics:
  completed: 2026-12-08
---

# Phase 48 Plan 18: Стор черновиков Summary

Сервер как источник истины (`im_draft_put` через 500 мс), локальная копия при обрыве, «последний писавший» (D-02), стирание при отправке. Гейт `check-chat-drafts` исполняет настоящие сторы, 12 мутантов красные.

## Что сделано

- `drafts.svelte.ts`: `setText` с дебаунсом 500 мс по беседе; запись локальной копии до отправки, снятие после успешного put (только если копия не обновилась новым вводом). Повтор уже подтверждённого текста не отправляется.
- Сериализация: цепочка промисов на беседу (`queue`), монотонные метки `stamp`, отметка `clearedAt`. `isStale` отбрасывает put/flush старше отправки и до сети, и после ответа.
- `beginSend(conv)` синхронно возвращает `{ text, ready }`: очищает редактор, копию и таймер; `ready` ждёт put в полёте. `clearAfterSend` не трогает редактор, а набранное за время отправки переутверждает новым put.
- Сигнал `draft` обновляет только `serverDrafts`; редактор открытой беседы не меняется. `draftPreviewFor(conv)`: открытая — `editorValue`, иначе серверный черновик, иначе локальная копия.
- Подписка: `startChatDrafts()` (refcount) вешает `onDraftSignal` из conversations и `subscribeResync` (`loadDrafts` затем `flushLocal`). Обратного импорта нет, прямых `onWsEvent(` нет.
- `storage.ts`: подменяемая обёртка localStorage; `noteUser` запоминает первый id до сброса, `purgeRememberedUser` стирает ключи draft/pending именно запомненного id. При простой перезагрузке сброс не вызывается, копии живут.
- `restoreText` не склеивает равные тексты; `pickInitial` берёт новейшую из локальной и серверной версий.
- `check-chat-realtime`: кейс R7 (draft -> `im_draft_list` без `im_list`; read -> `im_list` без `im_draft_list`), мутант 9. Гейт подключён в `pnpm lint` (selftest и прогон).

## Deviations from Plan

- `beginSend` возвращает объект `{ text, ready }` вместо голого снимка: план требует одновременно синхронный снимок и ожидание put в полёте, иначе способа дождаться нет.
- Задача 2: обработка `scope=draft` в `conversations` (набор `draftHandlers`, `onDraftSignal`) уже была из Плана 15, поэтому в `conversations.svelte.ts` изменён только комментарий; связь сделана подпиской из `drafts` (без циклического импорта).
- Добавлено правило: локальная копия старше серверной версии (по ts) при `flushLocal` не отправляется и стирается (согласуется с «последним писавшим»).
- Критерий `grep -c "check-chat-drafts" ui/package.json >= 2` буквально недостижим: `lint` одна строка (то же, что в 48-17); упоминаний два.
- Мутант «старт стирает копии» использует `purgeRememberedUser` (в drafts нет `purgeUser`).

## Verification

- `check-chat-drafts` (selftest + прогон), `check-chat-realtime` (selftest + прогон), `check-user-scoped-reset`, `check-ws-resync-registry --selftest`: зелёные; drafts и realtime также под Node v20.11.0 и TZ=UTC.
- `pnpm --dir ui lint` (включая workspace-boundaries, gate-coverage, lint-selftest-wiring), `svelte-check` (0 ошибок), `build`, `check-privacy`: зелёные.
- Rust не менялся; cargo не запускался.
- UNVERIFIED: настоящий localStorage в WKWebView/браузере, фокус и ввод в редакторе, обмен с реальным сервером (`im_draft_put` в гейте подменён) — проверка в Плане 33.

## Для следующих планов

- Composer: `openDraft(id)` при открытии, `setText(id, v)` из oninput, отправка: перед `im_send` записать pending, затем `const { text, ready } = beginSend(id); await ready;` послать; при успехе `clearAfterSend(id)`; `setText('')` после отправки не вызывать. При ошибке текст в редактор не возвращается; `restore(id, text)` только после перезагрузки (D-12).
- В сайдбаре превью `previewLine(conv, meId, draftPreviewFor(conv.id) ?? undefined)`; `startChatDrafts()` вызывать вместе с `startChatConversations()`.
- Записи из `$effect` в стор оборачивать в `untrack`. `pendingKey` в storage.ts зарезервирован: сброс пользователя стирает и pending-ключ.
- Зеркало копий — в памяти модуля; несколько вкладок одного пользователя не синхронизируются (последний писавший).

## Self-Check: PASSED
