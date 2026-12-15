---
phase: 50-message-operations
plan: 17
subsystem: chat-ui
tags: [message-info, read-receipts, modal, gate]
requires: [50-14, 50-15]
provides:
  - "infoPolicy.ts: readTimeText, readerLabel, sectionTitle, moreNote, dialogReadLine, tickFor, reactionTabs, tabPeople"
  - "messageInfo.svelte.ts: openInfo, retryInfo, closeInfo поверх im_message_info"
  - "MessageInfoModal.svelte: окно «Информация о сообщении» 560px"
  - "гейт check-chat-info (8 мутантов) в pnpm lint"
affects: [50-19]
key-files:
  created:
    - packages/chat/src/policies/infoPolicy.ts
    - packages/chat/src/stores/messageInfo.svelte.ts
    - packages/chat/src/components/MessageInfoModal.svelte
    - ui/scripts/check-chat-info.mjs
    - ui/scripts/fixtures/chat-info/cases.json
  modified:
    - packages/chat/src/components/MessageGroup.svelte
    - packages/chat/src/components/ChatShell.svelte
    - ui/package.json
key-decisions:
  - "tickFor — обёртка над feed.ownTick с проверкой deleted: ownTick остаётся под мутацией check-chat-feed, дублирования формулы нет"
  - "Время «сегодня, 14:35 / вчера, … / 3 декабря 2026, 14:35» строится на dayKey/timeHHmm/fullDateTitle из dates.ts; клиент время прочтения не вычисляет"
  - "Пункт меню «Информация» уже выдавала messageMenu (по наличию handler): достаточно handler info в MessageGroup"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 17: Информация о сообщении (клиент) Summary

Модалка «Информация о сообщении»: в комнате секции «Прочитали · N» (время или «время неизвестно»), «Ещё не прочитали · M» и «Реакции» с вкладками-чипами; в диалоге 1:1 строка «Прочитано: …» / «Ещё не прочитано» с пояснением значков. ✓/✓✓ считает общая политика `tickFor` (только свои неудалённые сообщения диалога).

## Задачи и коммиты

| Задача | Коммит |
|---|---|
| 1. Политика, стор, гейт check-chat-info | 48da5924 |
| 2. MessageInfoModal, меню, ChatShell | da7b200a |

## Проверки

- `node ui/scripts/check-chat-info.mjs --selftest` и основной прогон: зелёные, 8 мутантов пойманы (подстановка времени при timeUnknown, приблизительное «сегодня», галочки на удалённых, потеря неизвестного времени в диалоге, непрочитанное как прочитанное, «Все» считает не всех, удалённое открывает окно, ошибка без флага).
- `pnpm --dir ui lint` (полностью, exit 0; check-lint-selftest-wiring видит 119 гейтов), `pnpm --dir ui exec svelte-check` (0 ошибок) — отдельными командами.

## Deviations from Plan

**1. [Rule 3 - Blocking] Размер аватара 32 вместо 28.** Компонент Avatar принимает только 20/32/40; в списках модалки 32 (как в MembersPanel).

**2. «Показаны первые N» вынесено в отдельную строку `moreNote`** под списком, а не в заголовок секции (заголовок остаётся «Прочитали · N»).

**3. Критерий `grep -c "check-chat-info.mjs" ui/package.json` >= 2:** lint — одна строка, счётчик строк даёт 1; оба вызова (selftest и основной) в ней есть, подключение подтверждает check-lint-selftest-wiring.

**4. `MessageContextMenu.svelte` не менялся:** пункт «Информация» уже в messageMenu, показывается при наличии handler; handler добавлен в MessageGroup.

## Known Stubs

Нет.

## Pending human verification

Живая проверка в приложении (UAT плана 19); svelte-check/eslint/build не ловят рантайм-ошибки рун, гейт проверяет политику и стор, не вид:
- Правый клик по сообщению: «Информация» есть и в беседе «только чтение», нет у удалённого и неотправленного.
- Комната: окно 560px, сверху сообщение уменьшенным видом, «Прочитали · N» со временем, у старых прочтений «время неизвестно», «Ещё не прочитали · M», автора в списках нет, вкладки реакций переключают список.
- Диалог 1:1: строка «Прочитано: сегодня, 14:35» или «Ещё не прочитано» и пояснение «✓ — отправлено, ✓✓ — прочитано»; ✓/✓✓ в ленте как раньше.
- Ошибка загрузки: «Не удалось загрузить информацию.» и «Повторить».
- Десктоп и LAN-браузер (после `pnpm --dir ui build`); формат даты на macOS.

## Threat Flags

Нет новой поверхности (T-50-51: имена и эмодзи текстовыми узлами, `@html` нет; T-50-52: гейт с мутациями).

## Self-Check: PASSED
