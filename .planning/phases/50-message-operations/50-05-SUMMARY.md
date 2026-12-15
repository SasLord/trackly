---
phase: 50-message-operations
plan: 05
subsystem: chat-ui
tags: [dto-mirror, deleted, requote, golden-fixture, render-safety]
requires: [50-03]
provides:
  - "types.ts: deleted, editedAtUtc, reactions, forwardedFrom, pinnedMessage, запросы/ответы семи маршрутов"
  - "requoteReplies (replyPolicy.ts): клиентская доставка изменений цитаты"
  - "гейты: сверка types.ts с dto-visibility.json (M4), S16, R6-R8, R5 render-safety"
affects: [50-06, 50-07, 50-08, 50-09, 50-10]
key-files:
  modified:
    - packages/chat/src/types.ts
    - packages/chat/src/policies/preview.ts
    - packages/chat/src/policies/replyPolicy.ts
    - packages/chat/src/stores/messages.svelte.ts
    - packages/chat/src/components/MessageGroup.svelte
    - packages/chat/src/components/ReplyQuote.svelte
    - packages/link-design/src/icons.ts
    - ui/scripts/check-chat-messages.mjs
    - ui/scripts/check-chat-preview.mjs
    - ui/scripts/check-chat-reply.mjs
    - ui/scripts/check-chat-render-safety.mjs
key-decisions:
  - "requoteReplies вызывается в mergeAccepted (дельта im_sync и ingestLocal): ответ сам в дельту не попадает, цитату переписывает клиент"
  - "сброс ReplyBar удалённого также при hasNewer и reload, не только при обычном слиянии"
  - "в ДС Link добавлена иконка pencil для метки «изменено»"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 05: Клиентский слой видимости Summary

Клиент рисует удалённое сообщение, цитату удалённого и метку «изменено» по явным полям DTO; зеркало types.ts сверяется с Rust через общую golden-фикстуру.

## Задачи и коммиты

| Задача | Коммит |
|---|---|
| 1. Зеркало DTO, политики, requoteReplies, гейты, хук в messages.svelte.ts | f0665276 |
| 2. Компоненты: удалённое, «изменено», цитата, render-safety R5 | 066ec3ad |

## Что сделано

- types.ts: поля `deleted`, `editedAtUtc`, `reactions`, `forwardedFrom`, `replyTo.deleted`, `lastMessage.deleted`, `pinnedMessage` и типы запросов семи маршрутов.
- preview.ts: ветка deleted не читает bodyText; replyPolicy.ts: `canReply` false при deleted, `requoteReplies`.
- messages.svelte.ts: `mergeAccepted` переписывает цитаты и сбрасывает ReplyBar (T-50-16); точка расширения под план 09.
- MessageGroup: «Сообщение удалено» без вложений, реакций, меню, ответа, галочек; «изменено» с карандашом по `editedAtUtc`. ReplyQuote: цитата удалённого без перехода.

## Проверки

- check-chat-messages (30 мутантов), check-chat-reply (11), check-chat-preview (14), check-chat-render-safety (9): зелёные с --selftest.
- `pnpm --dir ui exec svelte-check`: 0 ошибок; `pnpm --dir ui lint`: зелёный (114 гейтов).

## Deviations from Plan

**1. [Rule 3] Хук в messages.svelte.ts вошёл в коммит задачи 1,** а не 2: кейс S16 гейта check-chat-messages исполняет стор и не проходит без него.
**2. [Rule 3] Якоря трёх старых мутантов check-chat-messages** обновлены под `mergeAccepted` и блок hasNewer.
**3. [Rule 2] Иконка `pencil`** добавлена в packages/link-design/src/icons.ts (в плане не перечислена, в ДС карандаша не было).

## Known Stubs

Нет. Реакции в UI не рисуются (план 08), плашка закрепа не рисуется (план закрепа): типы готовы.

## Threat Flags

Нет новой поверхности; T-50-16 и T-50-17 закрыты кодом и гейтами.

## Self-Check: PASSED
