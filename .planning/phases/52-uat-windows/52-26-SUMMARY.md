---
phase: 52-uat-windows
plan: 26
subsystem: chat-client
tags: [chat, mentions, read-tracker, svelte, gate]
requires: [52-24, 52-25]
provides:
  - "клиентский сигнал im_mentions_seen после подтверждённого просмотра упоминания от правки (R-WR-04, D-18)"
  - "гейт check-chat-mention-seen с 6 мутантами в pnpm lint"
affects: [packages/chat, ui/scripts, ui/package.json]
key-files:
  created:
    - packages/chat/src/stores/mentionSeen.svelte.ts
    - ui/scripts/check-chat-mention-seen.mjs
  modified:
    - packages/chat/src/components/Feed.svelte
    - ui/package.json
decisions:
  - "Признак — поле DTO mentionUnseen (объявлено планом 52-25 в types.ts); attention/attentionRev не используются"
  - "Единственный слушатель setConfirmedListener остаётся в Feed.svelte и вызывает noteConfirmed (реакции) и noteMentionConfirmed; readTracker не менялся, T3 не тронут"
  - "Дедупликация по ключу id:rev; учёт сбрасывается при смене беседы и пользователя (registerUserScopedReset)"
requirements-completed: []
metrics:
  tasks: 3
  completed: 2026-12-22
---

# Phase 52 Plan 26: сигнал «увидел упоминание» Summary

Клиент сообщает серверу im_mentions_seen один раз, когда сообщение с упоминанием от правки подтверждённо просмотрено тем же решением, что и прочтение; счётчик обращений гасится.

## Что сделано

- **mentionSeen.svelte.ts**: `noteMentionConfirmed(seqs)` отбирает сообщения открытой беседы с `mentionUnseen`, ещё не отправленные в состоянии `id:rev`, и шлёт `im_mentions_seen { conversationId }`. Успех вызывает `scheduleRefresh()` (сигнал `read` с сервера тоже перечитывает сводку). Ошибка сети убирает ключи, и следующее подтверждение повторяет. Смена беседы и пользователя сбрасывают учёт.
- **Feed.svelte**: общий слушатель подтверждённых просмотров вызывает оба обработчика. Второго наблюдателя нет, `readObserver` не добавлялся, readTracker не менялся.
- **check-chat-mention-seen.mjs** (K1-K7, selftest с 6 мутантами, подключён в `pnpm lint`): проходит под Node 20.11.0.
- Потребители счётчика (`notifyBadge`, сводка бесед): `scope=read` уже перечитывает список, правок не потребовалось.

## Отклонения от плана

- `packages/chat/src/index.ts` не существует (пакет без barrel-файла), экспорт не нужен. `types.ts` и `readTracker.svelte.ts` не менялись: поле `mentionUnseen` уже добавлено планом 52-25, а единый слушатель собран в Feed без правки readTracker.
- Привязка в Feed проверяется в гейте статически (K7), а не мутацией: Feed не загружается в стенд.

## Проверки

check-chat-mention-seen (+selftest, Node 20.11), check-chat-read-tracker (+selftest, 21 мутант), notifier/notify-behavior, check-lint-selftest-wiring, check-gate-coverage, svelte-check (ui, link-ui), `pnpm --dir link-ui build`: зелёные. Полный прогон всех `ui/scripts/check-*.mjs` (с selftest): ни одного FAIL.

## Не проверено вживую

Фактический просмотр в WKWebView/WebView2 (IntersectionObserver, фокус) и гашение точки трея Link: только на стенде плана 30 и в UAT-B. Чекпоинтов не было.

## Self-Check: PASSED
