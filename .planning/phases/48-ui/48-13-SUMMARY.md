---
phase: 48-ui
plan: 13
subsystem: chat
tags: [chat, policies, gates]
requires: [48-12]
provides: [packages/chat, ChatHost, check-chat-preview, check-chat-search]
affects: [ui/package.json, pnpm-lock.yaml]
key-files:
  created:
    - packages/chat/package.json
    - packages/chat/src/types.ts
    - packages/chat/src/host.ts
    - packages/chat/src/policies/dates.ts
    - packages/chat/src/policies/preview.ts
    - packages/chat/src/policies/search.ts
    - packages/chat/src/policies/roomTitle.ts
    - ui/scripts/check-chat-preview.mjs
    - ui/scripts/check-chat-search.mjs
    - ui/scripts/fixtures/chat-preview/cases.json
    - ui/scripts/fixtures/chat-search/cases.json
  modified: [ui/package.json, pnpm-lock.yaml]
metrics:
  completed: 2026-12-08
---

# Phase 48 Plan 13: каркас пакета @trackly/chat Summary

Source-пакет `@trackly/chat`: DTO im_*, адаптер `ChatHost {call, userId, now}` и чистые политики сайдбара (даты, превью, поиск, название комнаты), закрытые поведенческими гейтами с мутантами.

## Коммиты
- 48b506d5 пакет, типы, хост, даты и превью, check-chat-preview
- 610bf0c3 поиск и название комнаты, check-chat-search

## Решения
- «На этой неделе» = текущая календарная неделя с понедельником (иначе 03.12 при «сейчас» 08.12 стало бы «чт», что противоречит плану).
- Превью возвращает структуру `{draft, prefix, text, italic}`, а не строку: рендер текстовыми узлами (T-48-13-01).
- Вложение без текста показывается как «Вложение», вид kind `deleted` как «Сообщение удалено»: в `ImLastMessageDto` нет признаков вложения/удаления; когда сервер их добавит, нужно уточнить (картинка «Изображение» и «📎 Файл: имя» пока не различаются).
- Гейт T2 разбирает Rust-исходники (`is_invisible_title_char`, `is_spoofing_char`) и сверяет наборы кодов с `roomTitle.ts`.
- Мутант «время по UTC» не включён: зависит от пояса (в CI UTC он не краснел бы).

## Отклонения
Нет правил 1-4. `peopleForSearch` дополнительно фильтрует людей по запросу (сигнатура плана сохранена).

## Гейты
- check-chat-preview и check-chat-search: прогон и `--selftest` зелёные (8 и 9 мутантов), под Node 24 и Node 20.11.0.
- `pnpm --dir ui lint` и `pnpm --dir ui svelte-check` зелёные; check-workspace-boundaries зелёный; `pnpm install --frozen-lockfile` проходит; privacy-гейт чист.
- Не запускались: cargo (Rust не менялся), link-ui lint, сборка (`pnpm build`).
- `grep -c` по ui/package.json даёт 1, т.к. lint — одна строка; вхождений каждого гейта 2.

## Для следующего плана
`setChatHost({call, userId, now})` вызывается в `ChatScreen.svelte` (его ещё нет). Пакет объявлен зависимостью `ui`, но пока никем не импортируется.
