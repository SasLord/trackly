---
phase: 52-uat-windows
plan: 20
subsystem: ui-chat
tags: [chat, pending-queue, debt, gate]
requirements-completed: []
key-files:
  modified:
    - ui/src/features/requests/chat/RequestChat.svelte
    - ui/src/features/requests/chat/ChatPendingMessage.svelte
    - ui/src/features/requests/chat/ChatComposer.svelte
    - ui/src/features/requests/chat/pendingStore.svelte.ts
    - ui/scripts/check-chat-pending-behavior.mjs
metrics:
  tasks: 3
  completed: 2026-12-22
---

# Phase 52 Plan 20: долг чата заявок WR-01..03 Summary

Три предупреждения ревью фазы 43 закрыты кодом и закреплены кейсами и мутациями гейта check-chat-pending-behavior (selftest: 25 мутантов красные). Требований план не закрывает.

## Что сделано

- **WR-01** (7655053b): `onToDraft` сначала проверяет `canPost` и заявку, и только потом снимает запись из очереди. Пузырь на закрытой заявке показывает «Заявка закрыта — сообщение не отправлено» вместо «Повторить» и «В поле ввода», текст остаётся для копирования. `canPost` передан в `ChatPendingMessage`. Гейт: W1, W1b.
- **WR-02** (0a053eb3): `sentChips` и `sentChipIds` берутся один раз до цикла загрузки. Файл, приложенный во время отправки, остаётся в поле. Гейт: W2 (структурная проверка порядка, два мутанта).
- **WR-03** (fe229a98): `seenByRequest` в pendingStore, `markFailed` при сетевом сбое снимает запись, если сообщение уже есть в ленте. Сброс пользователя очищает карту. Гейт: P16, P16b, P16c, три мутанта.

## Отклонения

- Кейсы и мутации WR-02 попали в коммит Task 1, потому что гейт правился одним файлом; код WR-02 закоммичен отдельно.
- Изменён `ChatPendingMessage.svelte`, которого нет в files_modified плана: вид пузыря живёт там (Rule 3).
- W1/W2 — структурные проверки порядка, а не исполнение компонентов: Svelte-компоненты гейтом не запускаются. Живая проверка не проводилась.

## Проверка

selftest и основной прогон check-chat-pending-behavior, check-chat-pending, svelte-check (0 ошибок), check-privacy зелёные. `pnpm --dir ui lint` красный из-за prettier-замечания в `ui/../packages/transport/src/errors.ts`: файл не затронут планом, записано в deferred-items.md.

## Known Stubs

Нет.

## Self-Check: PASSED
