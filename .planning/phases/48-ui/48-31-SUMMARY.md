---
phase: 48-ui
plan: 31
subsystem: chat-ui
tags: [chat, menu, confirm, pin, leave, gates]
requires: [48-30]
provides:
  - "LkMenu и LkConfirm: примитивы ДС Link (меню внутри .lk-root, подтверждение §13)"
  - "conversationMenuItems, successorOnLeave, leaveConfirmText (политика меню беседы)"
  - "chatMembers/loadMembers (общий стор участников для Плана 32)"
  - "ConversationMenu: закрепить/открепить, Участники, Покинуть комнату, Убрать из списка"
affects: [48-32]
key-files:
  created:
    - packages/link-design/src/LkMenu.svelte
    - packages/link-design/src/LkConfirm.svelte
    - packages/chat/src/policies/conversationMenu.ts
    - packages/chat/src/stores/membership.svelte.ts
    - packages/chat/src/components/ConversationMenu.svelte
    - ui/scripts/check-chat-menu.mjs
    - ui/scripts/fixtures/chat-menu/cases.json
  modified:
    - packages/chat/src/components/ChatShell.svelte
    - ui/package.json
requirements: [CHT-07]
completed: 2026-12-08
---

# Phase 48 Plan 31: меню беседы «⋯»

Меню открывается кнопкой «Ещё» в шапке и правым кликом по строке сайдбара. Пункты: «Закрепить/Открепить беседу» (`im_pin`, затем перечитывание списка, без подтверждения), «Участники» (событие `onmembers`), после разделителя «Покинуть комнату» (danger, подтверждение «Покинуть комнату?», `im_leave`, закрытие беседы), для вышедшего «Убрать из списка» (`im_hide`). Ошибки сервера показываются тостом с его текстом. «Отключить уведомления» нет (Фаза 51).

## Решения
- Преемник Автора считается как `pick_successor` (joinedAtUtc, затем userId) по списку `im_members_list`; клиент не знает, отключён ли участник, поэтому фраза «Роль Автора перейдёт участнику: ФИО» это подсказка, сервер решает сам.
- `ChatShell`: проп `oncontextmenu` (его никто не передавал) заменён внутренней обработкой; `headerActions` теперь рисуется слева от кнопки «Ещё»; новый проп `onmembers` для Плана 32.
- Гейт `check-chat-menu` (11 мутантов, фикстура с вымышленными ФИО), пара в `lint`.

## Deviations
- `LkMenu` позиционируется `position: fixed` внутри `.lk-root` (как `LkModal`), а не `absolute`: у `.lk-root` нет `position`.
- `ConversationHeader.svelte` и `ConversationRow.svelte` не менялись: слот `actions` и `oncontextmenu` уже были, кнопка собирается в `ChatShell`.
- Критерий `grep -c check-chat-menu ui/package.json >= 2` заменён подсчётом вхождений (строка lint одна): 2.
- Новых команд чата нет: `im_pin/im_leave/im_hide/im_members_list` уже в фикстуре (План 26).

## Проверки
- check-chat-menu: selftest и прогон, в том числе под Node 20.11.0 и TZ=UTC; check-chat-section, check-lk-island, check-lk-tokens, check-focus-outline, check-privacy зелёные.
- svelte-check 0/0, `pnpm --dir ui build`, `cargo test -p trackly-app --test app_auth role_endpoint_matrix` 35/35.
- `pnpm --dir ui lint`: prettier падает на двух файлах `link-ui/scripts/check-link-layout.mjs`, `check-link-state.mjs` (из коммита 48-30, не тронуты здесь); остаток цепочки после prettier прогнан отдельно, без красных.

## Не проверено (UNVERIFIED)
Вид и клавиатура меню, фокус на «Отмена», реальный выход из комнаты и передача Автора: живая проверка в Плане 33.

## Для следующих планов
- 48-32: `ChatShell` принимает `onmembers(conv)`; кнопку «Участники» передавать через `headerActions`; `loadMembers(id)`/`chatMembers` из `stores/membership.svelte.ts` общие, `clearMembers()` при закрытии панели.
- Prettier-долг в `link-ui/scripts/check-link-*.mjs` (48-30) исправить.

## Self-Check: PASSED
