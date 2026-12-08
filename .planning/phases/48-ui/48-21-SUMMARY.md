---
phase: 48-ui
plan: 21
subsystem: chat-ui
tags: [chat, new-chat, people-picker, toast, gate]
requires: [48-20]
provides:
  - "policies/newChat.ts: newChatState({selected, title, conversations, meId}) -> {mode, label, disabled, hint?, existingId?}; NO_TITLE_HINT"
  - "components/PeoplePicker.svelte: чипы + список людей (props selected, onchange, meId, excludeUserIds, label, placeholder, inputId, between)"
  - "components/NewChatModal.svelte: диалог «Новая беседа» (props open, meId, conversations, onClose, onopen)"
  - "toast.svelte.ts: showChatToast(kind, text), dismissChatToast, chatToasts; components/ChatToastHost.svelte"
key-files:
  created:
    - packages/chat/src/policies/newChat.ts
    - packages/chat/src/components/PeoplePicker.svelte
    - packages/chat/src/components/NewChatModal.svelte
    - packages/chat/src/components/ChatToastHost.svelte
    - packages/chat/src/toast.svelte.ts
  modified:
    - packages/chat/src/stores/peopleSearch.svelte.ts
    - ui/scripts/check-chat-search.mjs
requirements: [CHT-07]
metrics:
  completed: 2026-12-08
---

# Phase 48 Plan 21: Диалог «Написать» Summary

Модальное окно 560px «Новая беседа» по §6.3 и прототипу S-03: поле «Кому» с чипами, список людей с галочками, один человек даёт диалог («Начать»/«Открыть диалог»), несколько дают комнату с обязательным названием.

## Что сделано

- `newChatState`: чистая функция; себя отбрасывает, дубли схлопывает; диалог с существующим находит через `findExistingDialog` (комната с тем же `peerUserId` диалогом не считается); для комнаты доступность и подсказка идут от `roomTitleError` (пустое, невидимки, 81 знак).
- `PeoplePicker`: люди берутся из стора `peopleSearch`; Backspace в пустом поле снимает последний чип, Enter выбирает первого найденного, пустой результат даёт «Сотрудник не найден», ошибка загрузки даёт «Не удалось загрузить список». Слот `between` нужен, чтобы «Название комнаты» стояло между полем и списком.
- `NewChatModal`: `im_open_dialog {peerUserId}` или `im_room_create {title, memberUserIds}`; ответ проверяется на форму, затем `upsertConversation`, закрытие, `onopen(conv)`. Флаг `busy` блокирует повторный щелчок (T-48-21-02), на ошибку тост «Не удалось создать беседу» с сохранением введённого.
- Тосты острова: очередь, автоскрытие 5 с, одинаковые подряд не множатся (таймер продлевается), сброс при смене пользователя.
- Гейт `check-chat-search.mjs`: кейсы N1 по настоящему `newChat.ts`, проверка N2 по тексту `NewChatModal`, 5 новых мутантов (всего 21, все красные); зелёный под Node 20 с TZ=UTC.

## Deviations from Plan

- В `searchPeople(raw, allowEmpty = false)` добавлен второй параметр: диалогу нужен весь список без запроса (сервер пустой запрос принимает). По умолчанию поведение прежнее, кейс D4 это держит.
- Подписи отдела/должности в списке нет: в `ImPerson` этих полей нет.
- Правило отключённых сотрудников из прототипа («только для диалога») не реализовано: у клиента нет признака отключения; сервер проверяет участников.

## Not verified

Живой рендер, фокус при открытии (возврат в поле «Кому» через `setTimeout(0)` после автофокуса `LkModal`), вид под тремя направлениями ДС, сценарий создания комнаты на сервере UNVERIFIED (живая UAT, план 33). svelte-check, lint (все гейты), check-lk-island, workspace-boundaries, gate-coverage, privacy зелёные.

## Для следующих планов

- 48-23 (ChatShell): смонтировать `NewChatModal` (open по `oncompose` сайдбара, `conversations={chatConversations.list}`, `meId`, `onopen`) и `ChatToastHost` внутри `.lk-root`.
- 48-2x (панель «Участники», D-14): `PeoplePicker` с `excludeUserIds` = текущие участники, `label="Кого добавить"`, другой `inputId`.
- `chatPeople` общий у сайдбара и пикера: пикер чистит стор при закрытии, поэтому открытый поиск сайдбара при этом сбрасывается.
