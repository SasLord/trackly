---
phase: 49-rich-editor
plan: 16
subsystem: chat-reply
tags: [reply, context-menu, quote, svelte5, rte-06]
requires: [49-06, 49-13, 49-14, 49-15]
provides:
  - replyPolicy.ts (canReply, replyLabel)
  - reply.svelte.ts (выбранный ответ по беседам)
  - ReplyBar, ReplyQuote, MessageContextMenu
  - jumpToMessage в messages.svelte.ts
  - check-chat-reply.mjs, кейс S15 в check-chat-messages.mjs
affects: [49-17, 50]
key-files:
  created:
    - packages/chat/src/policies/replyPolicy.ts
    - packages/chat/src/stores/reply.svelte.ts
    - packages/chat/src/components/ReplyBar.svelte
    - packages/chat/src/components/ReplyQuote.svelte
    - packages/chat/src/components/MessageContextMenu.svelte
    - ui/scripts/check-chat-reply.mjs
  modified:
    - packages/chat/src/stores/pending.svelte.ts
    - packages/chat/src/stores/messages.svelte.ts
    - packages/chat/src/components/MessageGroup.svelte
    - packages/chat/src/components/Composer.svelte
    - packages/chat/src/components/Feed.svelte
    - packages/link-design/src/LkMenu.svelte
    - packages/link-design/src/icons.ts
    - ui/scripts/check-chat-messages.mjs
    - ui/scripts/check-chat-send.mjs
    - ui/package.json
key-decisions:
  - "Каркас меню сообщения построен на LkMenu (позиция у точки клика, Esc, клик вне, возврат фокуса); в LkMenu добавлены необязательные `icon` у пункта и `minWidth`, остальные потребители не затронуты."
  - "replyToId запоминается в PendingMessage в момент отправки; ответ в сторе снимается после подтверждения сервера, только если выбран тот же оригинал."
  - "Просьба «прокрутить и подсветить» передаётся через chatMessages.focusReq {seq, n}; Feed ставит data-hl на 2 с и очищает таймер при размонтировании."
metrics:
  tasks: 3
  completed: 2026-12-10
---

# Phase 49 Plan 16: ответ на сообщение Summary

Ответ на сообщение: кнопка при наведении и пункт контекстного меню, строка ответа над полем, replyToId в im_send, цитата в сообщении и переход к оригиналу с догрузкой истории.

## Что сделано

- **Task 1.** `replyPolicy.ts`: `canReply` (нет у системных, удалённых и неотправленных), `replyLabel` (автор, начало текста до 80 знаков, без текста даёт mediaPreview). Стор `reply.svelte.ts` со сбросом при смене пользователя. `pending.send` берёт `replyToId`, `im_send` получает его только у ответа; после подтверждения ответ снимается. `ReplyBar` (40 px, черта 2 px, «Ответ: ФИО», крестик «Отменить ответ») смонтирован в рамке Composer; новый ответ переводит фокус в редактор. Гейт `check-chat-reply` (5 мутантов, в т.ч. перестановка «вложение раньше текста») подключён в `pnpm lint`.
- **Task 2.** `MessageContextMenu` с единственным пунктом «Ответить»; правый клик, Shift+F10 и клавиша «Меню» на сообщении; кнопка 32x32 при наведении и фокусе. В беседе только для чтения и у системных строк ответ не предлагается. Иконка `reply` добавлена в ДС Link.
- **Task 3.** `ReplyQuote` над текстом (черта, ФИО, одна строка с ellipsis; `available=false` даёт «Сообщение недоступно» без перехода). `jumpToMessage`: оригинал в окне — сразу; вне окна — `im_history` с `aroundSeq`, замена окна, затем прокрутка и подсветка на 2 с. Кейс S15 и 3 мутанта в `check-chat-messages`.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Якорь мутанта check-chat-send**
- **Found during:** Task 1
- **Issue:** мутант «новый clientMsgId на попытку» привязан к концу вызова im_send (`});`); добавленное поле replyToId сдвинуло конец, якорь встретился 0 раз.
- **Fix:** якорь сокращён до `clientMsgId…doc: item.text,`.
- **Commit:** feat(49-16) Task 1.

**2. [Rule 3 - Blocking] Иконка reply**
- Нужной иконки в ДС не было; добавлена в `icons.ts`.

### Отступления от текста плана

- `MessageContextMenu` использует существующий `LkMenu` пакета link-design, а не отдельный каркас (иконка и ширина 220 добавлены в LkMenu как необязательные). Ширина 220, пункт 32 px, иконка 16 и `role="menu"/menuitem` соблюдены.
- `ui/scripts/fixtures/gate-coverage.baseline.json` не менялся: `check-chat-reply` не обходит исходники через `_roots.mjs`, ключом perGate не является.
- Подсветка оригинала: класс снимается через `data-hl` на DOM-узле из Feed (селектор в MessageGroup через `:global`), стор подсветки не хранит.

## Облик кнопки при наведении

Облик кнопки при наведении показан пользователю: **ПОКА НЕТ — показать на живой UAT плана 17.**

## Проверки

- `check-chat-reply`, `check-chat-messages`, `check-chat-send` (selftest и обычный) зелёные под Node 24 и 20.11.0; `check-chat-feed`, `check-chat-menu`, `check-chat-shell`, `check-chat-ui`, `check-chat-effects`, `check-chat-render-safety`, `check-focus-outline`, `check-lk-island`, `check-lk-tokens` зелёные.
- `svelte-check` 0/0, `pnpm --dir ui build` зелёные; полный `pnpm --dir ui lint` — в конце.
- **Живая проверка в приложении НЕ выполнялась**: правый клик, Shift+F10, hover-кнопка, прокрутка и подсветка, догрузка вне окна, фокус после закрытия меню — UAT плана 17. Гейты доказывают только чистую логику и проводку стора.

## Known Stubs

Нет.

## Threat Flags

Нет новой поверхности: цитата выводится текстовыми узлами, доступность оригинала решает сервер.

## Self-Check: PASSED
