---
phase: 48-ui
plan: 20
subsystem: chat-ui
tags: [chat, sidebar, search, svelte-runes, gate]
requires: [48-19]
provides:
  - "components/ConversationRow.svelte: строка беседы (props conversation, selected, meId, draft, onopen, oncontextmenu)"
  - "components/ConversationList.svelte: закреплённые блоком, затем порядок сервера; стрелки вверх/вниз двигают фокус"
  - "components/SearchBar.svelte, components/SidebarPanel.svelte (props conversations, selectedId, meId, loaded, onopen, oncompose, oncontextmenu)"
  - "stores/peopleSearch.svelte.ts: chatPeople, searchPeople, clearPeopleSearch, PEOPLE_DEBOUNCE_MS, PEOPLE_LIMIT"
key-files:
  created:
    - packages/chat/src/components/ConversationRow.svelte
    - packages/chat/src/components/ConversationList.svelte
    - packages/chat/src/components/SearchBar.svelte
    - packages/chat/src/components/SidebarPanel.svelte
    - packages/chat/src/stores/peopleSearch.svelte.ts
  modified:
    - ui/scripts/check-chat-search.mjs
requirements: [CHT-07]
metrics:
  completed: 2026-12-08
---

# Phase 48 Plan 20: Сайдбар чата Summary

Сайдбар по §6.2 и прототипу S-02: строка поиска и кнопка «Написать» 32x32, один список бесед (закреплённые блоком сверху), поиск по беседам и людям с дебаунсом, пустые состояния.

## Что сделано

- `ConversationRow`: аватар 32 (человек — инициалы, комната — буква и значок группы), название 14/600 с ellipsis, время `listTime`, превью `previewLine` (при черновике жирное «Черновик:»), пилюля непрочитанного (`99+`), скрепка у закреплённых, «· отключён» и «· архив», выбранная — полоса 3px слева. Кнопка с `role="option"`, `aria-selected`.
- `ConversationList`: `role="listbox"`, закреплённые первыми с линией и отступом 8px; превью черновика берётся из `draftPreviewFor`.
- `SidebarPanel`: при запросе список заменяется секциями «Беседы» (`searchConversations`) и «Люди» (`peopleForSearch`, без существующих диалогов и себя); клик по человеку: `im_open_dialog` -> `upsertConversation` -> `onopen`. Пустой сайдбар «Бесед пока нет» и подсказка; «Ничего не найдено» только когда запрос не в пути; ошибка открытия с 404 даёт «Сотрудник не найден». Индикатор загрузки появляется с задержкой 300 мс (не мигает).
- `peopleSearch`: дебаунс 250 мс, limit 20, токен гонок, проверка формы ответа, `registerUserScopedReset`.
- Гейт `check-chat-search.mjs`: кейсы D1-D6 по настоящему стору и 7 новых мутантов (всего 16, все красные); C1/C2 — сканер компонентов ({@html}, нативный select, var(--tr-*) с пробами на плохих образцах.

## Deviations from Plan

- Поле поиска сделано собственным `<input>` в `SearchBar`, а не на `LkInput`: прототип S-02 требует фон `--lk-sunken`, кольцо `--lk-focus-side` и крестик 32px, а `LkInput` рисует другой облик (`--lk-bg`). Облик по прототипу приоритетнее.
- Клавиши вверх/вниз в списке двигают фокус (roving), а не отдельное состояние выбора: выбор остаётся за хостом по `onopen`.
- Сообщение «Сотрудник не найден» показывается при отказе `im_open_dialog` с кодом 404, как единственном месте, где такой случай возможен.

## Not verified

Живой рендер, доступность с клавиатуры и вид под тремя направлениями ДС не проверялись (UNVERIFIED, живая UAT — план 33). Svelte-check и сборка зелёные.

## Для следующих планов

- 48-21 (диалог «Написать»): `oncompose` — единственный вход; `SidebarPanel` не создаёт комнаты.
- 48-23 (ChatShell): передавать `conversations={chatConversations.list}`, `loaded`, `meId`, `selectedId`; `onopen` получает `ImConversation`; `oncontextmenu` (План 31) получает беседу и событие мыши.
- Секции «Сообщения» в поиске нет (вне Фазы 48).
