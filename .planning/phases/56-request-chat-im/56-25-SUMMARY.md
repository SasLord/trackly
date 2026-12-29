---
phase: 56-request-chat-im
plan: 25
subsystem: ui
tags: [chat, requests, thread, drafts, gate]
requires:
  - phase: 56-22
    provides: "лента с событиями, setThreadEvents, startTracking с onreadevents"
  - phase: 56-23
    provides: "Composer: mentions, peopleSource, placeholder, removedFileHint"
  - phase: 56-24
    provides: "canForward, deleteFilesNote, note, request_closed"
  - phase: 56-40
    provides: "openConversation(id, { summary })"
provides:
  - "createThreadSession, startThreadRuntime (threadSession.ts)"
  - "Thread.svelte, ThreadTexts (policies/threadModels.ts)"
  - "openDraft(conv, { server }), applyServerDraft, dropDraft; dropDraftFiles"
  - "Feed: errorText, loadingLabel, closedPending"
  - "гейт check-thread-session"
affects: [56-26, 56-28, 56-36]
tech-stack:
  added: []
  patterns:
    - "Открыть и закрыть беседу можно только через threadSession"
key-files:
  created:
    - packages/chat/src/threadSession.ts
    - packages/chat/src/components/Thread.svelte
    - ui/scripts/check-thread-session.mjs
  modified:
    - packages/chat/src/components/ChatShell.svelte
    - packages/chat/src/components/Feed.svelte
    - packages/chat/src/components/MessageGroup.svelte
    - packages/chat/src/components/PendingMessage.svelte
    - packages/chat/src/policies/threadModels.ts
    - packages/chat/src/stores/drafts.svelte.ts
    - packages/chat/src/stores/draftFiles.svelte.ts
    - ui/scripts/check-chat-drafts.mjs
    - ui/scripts/check-chat-presence.mjs
    - ui/scripts/check-chat-section.mjs
    - ui/scripts/check-chat-shell.mjs
    - ui/package.json
key-decisions:
  - "Черновик с другого ПК встаёт в поле ветки, только если оно пустое или показывает прежний серверный текст"
  - "5 секунд после своей записи ответ сервера с другим текстом и не новее неё считается устаревшим"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 25: ветка Summary

**`Thread` открывает беседу вне списка со всеми частями чата: полосы, лента с событиями, поле ввода, черновик с сервера. Раздел «Чат» открывает беседы той же последовательностью из `threadSession.ts`.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 2 | `bbf0aa6d` | черновик ветки |
| 1 | `a8827e68` | `threadSession`, `ChatShell` на нём |
| 3 | `f7a1bf4f` | `Thread.svelte`, закрытие при открытой ветке, гейт |

## Проверки

- `check-thread-session` (новый): 29 мутантов пойманы. Исполняются настоящие `threadSession` со сторами и `Thread.svelte` в подставной DOM.
- `check-chat-drafts`: 11 новых мутантов, прежние кейсы не менялись. `check-chat-shell`: 19 мутантов, порядок «сверка раньше черновика» проверяется и здесь.
- Все 292 шага `pnpm --dir ui lint` пройдены по отдельности: зелёные. Это и гейты плана: section, kinds, pending, draft-files, lk-island, workspace-boundaries.
- `link-ui lint`, `svelte-check` `ui` и `link-ui` (0 ошибок и предупреждений), сборка обоих приложений: чисто.
- Под Node 20.11.0: `check-thread-session`, `check-chat-shell`, `check-chat-section` с `--selftest`, `check-chat-drafts` без него.

## Deviations from Plan

1. **Порядок коммитов 2, 1, 3:** последовательность открытия вызывает новые функции черновика. `check-thread-session` вошёл в коммит задачи 3, потому что проверяет и `Thread`.
2. **[Rule 2] Закрытие заявки при открытом чате (просьба плана 24):** `MessageGroup` закрывает меню, облачко и подтверждение удаления, когда беседа становится только для чтения. Это действует и в разделе «Чат», например при архивации комнаты.
3. **Файлы вне списка плана:** `Feed` и `PendingMessage` (тексты ветки, неотправленное без «Повторить»), `draftFiles` (`dropDraftFiles`), `threadModels` (`ThreadTexts`), гейты `check-chat-section` и `check-chat-presence` (код, который они читают, переехал).
4. **[Rule 1] Защита от устаревшего ответа:** при быстром А -> Б -> А ответ с беседой мог быть прочитан до записи черновика, и поле открылось бы пустым.
5. **Уход из раздела «Чат»** теперь сбрасывает и реакции: раньше `ChatShell` при размонтировании этого не делал.
6. **Новые необязательные props `Thread`:** `onopenconv` (ссылка в тосте после пересылки) и `externalToasts`.
7. **`gate-coverage.baseline.json` не менялся:** гейту на `_rune-harness` строка там не нужна.

## Для следующих планов

- **26:** `conversation` - живая сводка, `summary` - снимок из `request_chat_open`, `draft` - `draft` оттуда же. На сигнал черновика достаточно передать новый `draft`, ветка сама решит, менять ли поле. Новый объект `conversation` с тем же id обновляет ветку. Устаревшую сводку после свежей не передавать: она её заменит.
- **26:** `onreadevents` обязан помнить номер своей заявки: последний вызов приходит при уходе из неё. `setOpenContext` и `setThreadEvents` вызывает сам `Thread`.
- **26:** `peopleSource` читается один раз на беседу. Для объединённой заявки «Сообщения перенесены в заявку №N» передать через `emptyTitle`. «Нет доступа» и «Переписка ещё не перенесена» показывает владелец вместо `Thread`.
- **26, 28:** список для «Переслать» берётся из `chatConversations.list`, сам `Thread` его не загружает. В браузере его держит бейдж чата, в десктопе нужен `canForward={false}`.
- **26, 28:** `startChatDrafts` по-прежнему зовёт `im_draft_list`; в десктопе такой команды нет, ошибка гасится в сторе.
- **28:** чтобы снова перейти к тому же `jumpSeq`, сначала передать `null`. `Thread` и `ChatShell` одновременно не монтировать.

## Известные ограничения

- Сверка неотправленного может пройти до открытия заявки (её запускает бейдж чата). Тогда она не знает серверного черновика этой заявки, и возвращённый текст может его заменить.
- Копия черновика, оставшаяся на ПК без связи, при запуске уходит на сервер без сравнения с версией другого ПК: для заявок её неоткуда узнать до открытия.
- Если черновик с другого ПК сохранён в ту же секунду, что и свой, он в поле не попадёт до следующего изменения.

## Не проверено

- Живое приложение: `Thread` пока никто не монтирует (планы 26, 28). Высота, вид, прокрутка и переход фокуса на ленту при закрытии проверены только типами и сборкой.
- Раздел «Чат» после переноса вживую не открывался, только гейты.
- Закрытие меню и подтверждения удаления проверено по тексту `MessageGroup`, а не щелчком.
- Rust не менялся, cargo не запускался. RCH-01 и RCH-13 не отмечены Complete: ими заняты следующие планы.

## Self-Check: PASSED

Три созданных файла и три коммита на месте.
