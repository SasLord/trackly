---
phase: 48-ui
plan: 14
subsystem: chat
tags: [chat, policies, gates, read-receipts]
requires: [48-13]
provides: [policies/feed.ts, policies/readDecision.ts, check-chat-feed, check-chat-read-policy]
affects: [ui/package.json]
key-files:
  created:
    - packages/chat/src/policies/feed.ts
    - packages/chat/src/policies/readDecision.ts
    - ui/scripts/check-chat-feed.mjs
    - ui/scripts/check-chat-read-policy.mjs
    - ui/scripts/fixtures/chat-feed/cases.json
    - ui/scripts/fixtures/chat-read/cases.json
  modified: [ui/package.json]
metrics:
  completed: 2026-12-08
---

# Phase 48 Plan 14: политики ленты и прочтения Summary

Чистые политики: плоская лента (дни, группы автора до 5 минут, системные строки, разделитель «Новые сообщения», ✓/✓✓) и решение «прочитано» с пакетированием отметок; оба закрыты поведенческими гейтами с 8 мутантами каждый.

## Коммиты
- 97264943 feed.ts + check-chat-feed
- 651ca62b readDecision.ts + check-chat-read-policy

## Решения
- `FeedItem` = day | new | group | system; ключи `day:<дата>`, `new`, `grp:<id первого>`, `sys:<id>`.
- Разделитель внутри группы режет её надвое; вторая половина помечена `continued`, `stripNewDivider` склеивает обратно (нужно для `repositionNewDivider`).
- Непрочитанное = seq > lastReadSeq, kind `text`, чужое; в группы идут `text` и `deleted`, остальные kind — системные строки.
- `createReadBatcher`: первая отметка взводит таймер 500 мс, следующие только поднимают максимум (шторм невозможен, отправка не откладывается бесконечно); при ошибке `sent` не двигается; отметка во время полёта отправляется следующей.
- `ownTick` — только свои `text` в диалоге; без peerLastReadSeq = `sent`.

## Отклонения
Нет. Единственная правка по ходу: `setImmediate` импортирован из `node:timers` (eslint no-undef в .mjs).

## Гейты
- check-chat-feed и check-chat-read-policy: прогон и `--selftest` зелёные (по 8 мутантов, каждый красный), под Node 24 и Node 20.11.0 с TZ=UTC.
- `pnpm --dir ui lint` зелёный (оба гейта подключены в lint), `svelte-check` 0 ошибок, privacy-гейт чист.
- Не запускались: cargo (Rust не менялся), link-ui, `pnpm build`.
- Это логика без DOM: реальная видимость сообщений (IntersectionObserver), фокус окна и рендер ленты UNVERIFIED до живой проверки.

## Для следующего плана
Рендер должен брать `buildFeed` -> `placeNewDivider(items, lastReadSeqAtOpen)`; при возврате вкладки `repositionNewDivider`. Подписи дня считать `dayLabel(item.tsSec, now)`. Отметки слать через `createReadBatcher` (`initialSent` = lastReadSeq беседы), условие попадания в отметку — `readDecision`. Пакет пока никем не импортируется.
