---
phase: 56-request-chat-im
plan: 21
subsystem: ui
tags: [chat, requests, stores, policies, gate]
requires:
  - phase: 56-09
    provides: "readByOther, peerLastReadSeq другой стороны, canPin в сводке"
provides:
  - "isRequest (policies/kinds.ts); ownTick и canPinIn для заявки"
  - "stores/openContext.svelte.ts: openContext, setOpenContext, clearOpenContext, findConversation, patchConversation"
  - "upsertConversation заявки обновляет только открытый контекст"
  - "гейт check-chat-open-context"
affects: [56-22, 56-24, 56-25, 56-33, 56-40]
tech-stack:
  added: []
  patterns:
    - "Вид беседы сравнивается только в policies/kinds.ts: гейт запрещает прямое сравнение и с 'request'"
key-files:
  created:
    - packages/chat/src/stores/openContext.svelte.ts
    - ui/scripts/check-chat-open-context.mjs
  modified:
    - packages/chat/src/stores/conversations.svelte.ts
    - packages/chat/src/types.ts
    - packages/chat/src/policies/kinds.ts
    - packages/chat/src/policies/feed.ts
    - packages/chat/src/policies/pinPolicy.ts
    - packages/chat/src/policies/infoPolicy.ts
    - packages/chat/src/components/MessageGroup.svelte
    - packages/chat/src/components/PinnedBar.svelte
    - ui/scripts/check-chat-kinds.mjs
    - ui/scripts/check-chat-pin.mjs
    - ui/scripts/check-chat-feed.mjs
    - ui/scripts/fixtures/chat-pin/cases.json
    - ui/scripts/fixtures/chat-feed/cases.json
    - ui/package.json
key-decisions:
  - "readByOther и canPin читаются только у вида request: диалоги и комнаты ведут себя как раньше"
  - "Закреп в заявке решает только canPin сводки, даже для администратора"
requirements-completed: []
completed: 2026-12-29
---

# Phase 56 Plan 21: вид request и беседа вне списка Summary

**Политики чата знают заявку (✓✓ по `peerLastReadSeq` или `readByOther`, закреп по `canPin`), а её сводка обновляет только открытую вне списка беседу и в раздел «Чат» не попадает.**

## Коммиты

| Задача | Коммит | Что сделано |
|---|---|---|
| 1 | `48d2a507` | `isRequest`, `ownTick`, `canPinIn`, гейты kinds, pin, feed |
| 2 | `dbbe3a60` | `openContext`, ветка в `upsertConversation`, новый гейт |

## Проверки

- `check-chat-open-context`: зелёный, 7 мутантов пойманы, среди них оба из плана (нет ветки `isRequest`; поиск сначала в списке - и в `upsertConversation`, и в `findConversation`).
- `check-chat-kinds` (19 фикстур, 3 мутанта), `check-chat-pin` (14 мутантов), `check-chat-feed` (28 мутантов): зелёные. Прежние ожидания для диалогов и комнат не менялись.
- Эти четыре гейта в обеих формах прошли и под Node 20.11.0.
- `check-chat-moderation` и `check-chat-info` в обеих формах; ещё 16 гейтов, которые ссылаются на изменённые файлы, с `--selftest`; `check-user-scoped-reset`, `check-gate-coverage`, `check-lint-selftest-wiring`, `check-workspace-boundaries`, `check-chat-effects`: зелёные.
- `svelte-check` `ui` и `link-ui`: 0 ошибок и предупреждений. eslint, prettier, сборка обоих приложений: чисто.

## Deviations from Plan

1. **`gate-coverage.baseline.json` не менялся:** новый гейт работает на `_rune-harness.mjs`, а не на `_roots.mjs`, строка в baseline ему не нужна; `check-gate-coverage` зелёный.
2. **Сверх плана:** `check-chat-kinds` запрещает и прямое сравнение вида с `'request'` и исполняет настоящий `kinds.ts` по таблице видов; `check-chat-pin` [P6] проверяет, что оба компонента передают `canPin`.
3. **`infoPolicy.ts` не в списке плана:** исправлен один комментарий о галочках.
4. **Места `kind ?? 'dialog'`** (`Feed.svelte`, `readTracker`, `ForeignFeedBody`) не менялись: запасное значение нужно, только когда беседа не найдена, а `buildFeed` вид не читает.

## Для следующих планов

- **40:** `messages`, `readTracker`, `pins`, `notifier` ещё ищут беседу прямо в списке. `setConversationMuted` тоже: у заявки не будет мгновенного переключения, а ошибка перечитает `im_list`. В списке файлов плана 40 `conversations.svelte.ts` есть, но заглушение не названо.
- **40:** `syncOnce` уже передаёт `conversationIds: [id]`, поэтому `im_sync` заявку отдаст; менять запрос не нужно.
- **22:** пустая лента заявки в `Feed.svelte` пишет «Это начало вашего диалога».
- **24:** `MessageInfoModal` ищет беседу в переданном списке, заявку надо передать явно.
- **25:** порядок такой: `setOpenContext(сводка)` до `openConversation`, при закрытии `clearOpenContext()`. Он очищает контекст без проверки id, поэтому закрытие прежней ветки должно идти раньше открытия новой. Черновик брать из `request_chat_open`: в `im_draft_list` его нет.
- **33:** `matchesKind` и `toConversation` в `packages/chatmod` считают диалогом всё, что не комната, то есть и заявку.
- **22, 25:** обращение, добавленное правкой уже прочитанного сообщения, гасит только `im_mentions_seen`. Его уже зовёт `Feed.svelte` (`noteMentionConfirmed`): ветке заявки вызов нужно сохранить. На заявке это не проверено.

## Не проверено

- Живое приложение и Link: чат заявки на этих сторах ещё не открывается.
- Полный `pnpm lint` одним прогоном и тесты Rust (план 36; Rust не менялся).
- RCH-01 и RCH-05 не отмечены Complete: ими заняты следующие планы.

## Self-Check: PASSED

`openContext.svelte.ts`, `check-chat-open-context.mjs` и оба коммита на месте.
