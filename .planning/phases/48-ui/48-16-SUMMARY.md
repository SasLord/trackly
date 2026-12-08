---
phase: 48-ui
plan: 16
subsystem: chat-ui
tags: [chat, messages, feed, stores, sync]
requires: [48-15]
provides:
  - "@trackly/chat/policies/merge: mergeMessages, trimToCeiling, maxRev, lowestSeq, highestSeq, FEED_CEILING"
  - "@trackly/chat/stores/messages.svelte: chatMessages, openConversation, closeConversation, loadOlder, loadNewer, syncOpen, ingestLocal, setAtBottom"
affects: [48-19, 48-22, 48-23]
key-files:
  created:
    - packages/chat/src/policies/merge.ts
    - packages/chat/src/stores/messages.svelte.ts
    - ui/scripts/check-chat-messages.mjs
    - ui/scripts/fixtures/chat-messages/cases.json
  modified:
    - ui/package.json
decisions:
  - "Окно открытия: aroundSeq = lastReadSeq + 1 только при unreadCount > 0, иначе последняя страница; readSeqAtOpen = lastReadSeq сводки"
  - "reload с пустым messages не заменяет окно (ADR 0003 §8); ingestLocal не пишет при hasNewer=true"
  - "Серия im_changed во время идущего im_sync схлопывается флагом syncDirty (повторный заход, без параллельных запросов)"
metrics:
  tasks: 2
  completed: 2026-12-08
---

# Phase 48 Plan 16: стор ленты открытой беседы Summary

Стор окна ленты (открытие вокруг первого непрочитанного, листание, дельта im_sync по сигналу, слияние по id и clientMsgId, потолок 500) и политика слияния; поведенческий гейт check-chat-messages с 14 мутантами.

## Commits
- a6724eb5: политика merge.ts, гейт (блок политик, 3 мутанта), подключение в lint
- d8f84209: messages.svelte.ts и блок стора в гейте (S1-S9, ещё 11 мутантов)

## Что нужно знать следующим планам
- `await openConversation(id)` возвращает true/false; `readSeqAtOpen` и `items` заданы к завершению. Беседа должна быть в `chatConversations.list` (иначе окно без указателя, readSeqAtOpen = наибольший seq окна, разделителя не будет). Вызов из $effect — через untrack.
- Стор сам держит refcount `startChatRealtime` на время открытия, подписки снимает `closeConversation`/смена пользователя.
- `ingestLocal` (для Плана 19) ничего не делает, если окно не у хвоста (`hasNewer`) или беседа другая.
- Потолок 500 применяется только при `atBottom=true`; UI обязан вызывать `setAtBottom`.
- Нет защиты от усечённой дельты im_sync (лимит сервера не передаётся): при очень большом отставании сервер сам вернёт reload.

## Deviations from Plan
None - план выполнен как написан.

## Gates
- check-chat-messages: обычный + --selftest (14 мутантов обнаружены), также под Node v20.11.0 и TZ=UTC: PASS
- check-user-scoped-reset, check-ws-resync-registry: PASS
- pnpm --dir ui lint: PASS (97 гейтов, включая check-lint-selftest-wiring); svelte-check: 0 errors, 0 warnings; pnpm build: OK
- check-privacy: PASS перед каждым коммитом
- Не запускались: link-ui, Rust (не затронут). Живая проверка в приложении: UNVERIFIED (только харнесс, стор UI пока не использует).

## Threat Flags
Нет новых поверхностей: стор хранит данные, рендер текстов вне плана.

## Self-Check: PASSED
