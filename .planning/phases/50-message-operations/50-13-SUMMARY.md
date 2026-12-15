---
phase: 50-message-operations
plan: 13
subsystem: chat-ui
tags: [pin, pinned-bar, policy, gate]
requires: [50-10, 50-11]
provides:
  - "pinPolicy.ts: canPinIn, canUnpinFromBar, pinnedBarVisible, isPinned"
  - "pins.svelte.ts: pinMessage, unpinMessage поверх im_message_pin"
  - "PinnedBar.svelte над лентой, пункты меню «Закрепить»/«Открепить»"
affects: [50-19]
key-files:
  created:
    - packages/chat/src/policies/pinPolicy.ts
    - packages/chat/src/stores/pins.svelte.ts
    - packages/chat/src/components/PinnedBar.svelte
    - ui/scripts/check-chat-pin.mjs
    - ui/scripts/fixtures/chat-pin/cases.json
  modified:
    - packages/chat/src/components/ChatShell.svelte
    - packages/chat/src/components/MessageGroup.svelte
    - ui/package.json
key-decisions:
  - "Ответ im_message_pin (плашка или null) пишется прямо в сводку беседы chatConversations; остальным участникам плашка приходит серверной сводкой im_sync"
  - "Системная строка закрепа выводится прежним SystemRow по серверному bodyText: особой ветки не потребовалось"
  - "MessageContextMenu не менялся: он уже принимает canPin/pinned и фильтрует пункты по переданным handlers; добавлены только handlers pin/unpin в MessageGroup"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 13: Клиентское закрепление Summary

Плашка закреплённого сообщения над лентой с переходом к сообщению, пункты меню «Закрепить»/«Открепить» и гейт политики по D-15/D-16/D-32.

## Задачи и коммиты

| Задача | Коммит |
|---|---|
| 1. Политика, store, гейт check-chat-pin | 40361c0c |
| 2. PinnedBar, подключение в ChatShell и MessageGroup | a5fc2f7d |

## Что сделано

- **Политика**: `canPinIn` истинна в диалоге (оба), в комнате у Автора и администратора, ложна в read-only (D-11); крестик плашки следует тому же правилу; плашка видна только при `pinnedMessage != null` (D-32).
- **Store**: `pinMessage`/`unpinMessage` зовут `im_message_pin` (`messageId` или `null`), ответ записывается в сводку беседы (новая плашка заменяет прежнюю, D-15); ошибка даёт один тост «Не удалось закрепить сообщение.» / «Не удалось открепить сообщение.».
- **Гейт** `check-chat-pin` (в `pnpm lint`, selftest и основной прогон): сценарии P1..P5 на настоящих политике и store, 9 мутантов, все обнаружены.
- **UI**: `PinnedBar` (иконка булавки, «Закреплённое сообщение», автор и превью одной строкой с обрезкой, текстовые узлы без `{@html}`), щелчок вызывает `jumpToMessage(conversationId, seq)` с существующей подсветкой; крестик «Открепить» только при `canUnpinFromBar`. Плашка встаёт `flex: none` между шапкой и лентой, лента сохраняет собственный скролл. Только токены Link.

## Проверки

- `node ui/scripts/check-chat-pin.mjs --selftest` и без аргумента: зелёные; `check-lint-selftest-wiring`: 117 гейтов подключены.
- `pnpm --dir ui lint`: EXIT=0 сплошным прогоном (включая check-privacy, check-lint-selftest-wiring).
- `pnpm --dir ui exec svelte-check`: 0 ошибок, 0 предупреждений (отдельно).
- `pnpm --dir ui build` отдельно не прогонялся.

## Deviations from Plan

**1. Критерий `grep -c "check-chat-pin.mjs" ui/package.json` >= 2.** Скрипт lint одной строкой, счётчик строк даёт 1; оба вызова (selftest и основной) в строке есть, подключение подтверждает check-lint-selftest-wiring (так же, как в плане 11).

**2. MessageContextMenu.svelte и SystemRow.svelte без правок.** Меню уже принимало `canPin`/`pinned`, пункты фильтруются по переданным handlers; SystemRow выводит серверный текст для любого системного кода.

**3. Изменена `canPin` в MessageGroup:** вместо встроенного выражения вызывается `canPinIn` (учитывает read-only).

## Known Stubs

Нет.

## Pending human verification

Живая проверка в приложении (UAT плана 19); svelte-check/eslint/build не ловят рантайм-ошибки рун, а гейт проверяет только политику и store:
- Правый клик по сообщению в комнате: у Автора и администратора есть «Закрепить», у обычного участника нет; в диалоге есть у обоих.
- После закрепления над лентой появляется плашка (автор, превью), в ленте системная строка «Закреплено сообщение: {ФИО}»; новое закрепление заменяет плашку; открепление строки не даёт.
- Щелчок по плашке прокручивает к сообщению и подсвечивает его (в том числе вне загруженного окна ленты).
- Крестик на плашке виден только Автору/администратору (в диалоге обоим), у остальных его нет; в read-only беседе нет ни крестика, ни пунктов меню.
- После правки закреплённого плашка показывает новый текст; после удаления плашка исчезает.
- Лента под плашкой по-прежнему скроллится своим внутренним блоком; десктоп и LAN-браузер (после `pnpm --dir ui build`).

## Threat Flags

Нет новой поверхности сверх threat_model (T-50-40 закрыт: превью только текстовым узлом, без `{@html}`).

## Self-Check: PASSED

Коммиты 40361c0c, a5fc2f7d и созданные файлы существуют.
