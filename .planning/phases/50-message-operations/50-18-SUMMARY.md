---
phase: 50-message-operations
plan: 18
subsystem: chat-ui
tags: [search, sidebar, im_search, gate]
requires: [50-16, 50-17, 50-13]
provides:
  - "search.ts: messageSearchEnabled (от 2 знаков), splitSnippet (по кодовым точкам)"
  - "messageSearch.svelte.ts: searchMessages, loadMoreMessages, clearMessageSearch поверх im_search"
  - "MessageSearchResults.svelte: секция «Сообщения» сайдбара"
  - "check-chat-search: кейсы MS1..MS7 и 8 новых мутантов"
key-files:
  created:
    - packages/chat/src/stores/messageSearch.svelte.ts
    - packages/chat/src/components/MessageSearchResults.svelte
  modified:
    - packages/chat/src/policies/search.ts
    - packages/chat/src/components/SidebarPanel.svelte
    - packages/chat/src/components/ChatShell.svelte
    - ui/scripts/check-chat-search.mjs
    - ui/scripts/fixtures/chat-search/cases.json
key-decisions:
  - "Индексы matchStart/matchLen сервера — в кодовых точках (Rust chars), поэтому splitSnippet режет Array.from, а не по UTF-16"
  - "Переход: SidebarPanel получил проп onjump; ChatShell.onjump открывает беседу через select и ждёт ленты, затем jumpToMessage (она же ставит подсветку 2 с, HIGHLIGHT_MS в Feed)"
  - "beforeId = messageId последнего элемента; limit клиент не передаёт (проверено гейтом)"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 18: Поиск по сообщениям (клиент) Summary

Секция «Сообщения» в сайдбаре от 2 знаков запроса: серверный `im_search` с дебаунсом 250 мс и токеном гонок, «Показать ещё» через `beforeId`, совпадение подсвечено тремя текстовыми узлами (`<mark>`, без `{@html}`), щелчок открывает беседу и ведёт к сообщению с подсветкой.

## Задачи и коммиты

| Задача | Коммит |
|---|---|
| 1. Политика, стор, гейт check-chat-search | 2365533e |
| 2. MessageSearchResults, SidebarPanel, ChatShell | e6d60d74 |

## Проверки

- `node ui/scripts/check-chat-search.mjs --selftest` и основной прогон: зелёные, 29 мутантов (8 новых: порог 1 знак, UTF-16 в сниппете, дебаунс, устаревший ответ, форма ответа, beforeId, замена вместо дописывания, сброс при смене пользователя).
- `pnpm --dir ui lint` сплошным прогоном: exit 0 (119 гейтов подключены).
- `pnpm --dir ui exec svelte-check`: 0 ошибок, 0 предупреждений (отдельно).

## Deviations from Plan

**1. [Rule 3 - Blocking] Якорь мутации check-chat-shell.** Первая версия `ChatShell.onjump` дублировала строку `feedReady && !openFailed) return;`, и гейт check-chat-shell упал с CRASH (якорь не уникален). Условие переписано через локальную переменную `ready`; гейт и lint зелёные.

**2. `messages.svelte.ts` не менялся:** длительность подсветки уже 2 с (`HIGHLIGHT_MS = 2000` в Feed), `jumpToMessage` сама догружает окно. Файл из `files_modified` оставлен без правок.

**3. ChatShell.svelte изменён сверх `files_modified`:** добавлен `onjump`, без него SidebarPanel не может открыть беседу (select локален оболочке).

## Known Stubs

Нет.

## Pending human verification

Живая проверка в приложении (UAT плана 19); svelte-check/eslint/build не ловят рантайм-ошибки рун, гейт проверяет политику и стор, не вид:
- Ввод 1 знака: секции «Сообщения» нет; от 2 знаков появляется под «Беседами» и «Людьми».
- Результаты: беседа, автор, дата-время, совпадение выделено; «Показать ещё» дописывает следующие 20 в прошлое.
- Щелчок по результату в другой беседе и в уже открытой: лента прокручивается к сообщению (в том числе вне загруженного окна), подсветка 2 с; недоступное сообщение даёт тост.
- «Ничего не найдено» после ответа без результатов; ошибка: «Не удалось выполнить поиск.» и «Повторить».
- Десктоп и LAN-браузер (после `pnpm --dir ui build`).

## Threat Flags

Нет новой поверхности (T-50-53: сниппет тремя текстовыми узлами, гейт MS7 проверяет отсутствие `{@html}`).

## Self-Check: PASSED
