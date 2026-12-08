---
phase: 48-ui
plan: 32
subsystem: chat-ui
tags: [chat, members, panel, author, gates]
requires: [48-31]
provides:
  - "policies/memberActions.ts: memberActions(conv, members, meId) -> {canAdd, rows[{isAuthor,isMe,actions}]}; removeConfirm, transferConfirm, ACTION_LABELS"
  - "components/MembersPanel.svelte: панель «Участники» (320px / 280px)"
  - "components/AddMembersModal.svelte: «Добавить в комнату» (im_members_add)"
  - "ChatShell: кнопка «Участники» в шапке, щелчок по «N участников», пункт меню; ConversationMenu.askLeave экспортирован"
key-files:
  created:
    - packages/chat/src/policies/memberActions.ts
    - packages/chat/src/components/MembersPanel.svelte
    - packages/chat/src/components/AddMembersModal.svelte
  modified:
    - packages/chat/src/components/ChatShell.svelte
    - packages/chat/src/components/ConversationHeader.svelte
    - packages/chat/src/components/ConversationMenu.svelte
    - ui/scripts/check-chat-menu.mjs
    - ui/scripts/fixtures/chat-menu/cases.json
requirements: [CHT-07]
completed: 2026-12-08
---

# Phase 48 Plan 32: панель «Участники»

Панель выезжает справа поверх ленты внутри области беседы. Состав берётся из общего стора `chatMembers`. Автору доступны «Добавить участников» и меню ⋯ в строке («Исключить из комнаты», «Сделать Автором») с подтверждениями §13 (фокус на «Отмена»). Всем доступна ссылка «Покинуть комнату» внизу, она вызывает то же подтверждение, что и меню беседы. После успеха перечитываются состав и список бесед.

## Коммиты
- baf36e8f: политика memberActions, тексты подтверждений, гейт (18 мутантов, все красные; Node 24 и Node 20.11.0 с TZ=UTC)
- e055d30b: MembersPanel, AddMembersModal, подключение в ChatShell и шапку

## Решения
- Роль вызывающего берётся из списка участников (`role === 'creator'` у меня), а не из `conversation.myRole`: список уже загружен панелью и точнее.
- Исключение себя через меню строки невозможно (у своей строки `actions: []`), выход только через «Покинуть комнату».
- Панель только для комнат и только пока не вышел; у вышедшего и в архиве управление скрыто (`frozen`), в архиве просмотр состава остаётся.
- Текст подтверждений: ФИО с точкой в конце (инициалы) не получает второй точки (`sentenceEnd`).
- Текст передачи роли в спеке не задан дословно: «Роль Автора перейдёт участнику: ФИО. Вы останетесь участником комнаты.», кнопка «Сделать Автором».

## Deviations
- `<aside>` заменён на `div role="dialog"`: svelte-check (fail-on-warnings) не допускает обработчик клавиш на неинтерактивном элементе.
- Узкая ширина 280px задана через `@media (max-width: 720px)` (окно), а не через container query.
- Тень панели `var(--lk-shadow-2)`: check-tokens запрещает `rgb(` литералы.
- `ConversationMenu` экспортирует `askLeave`, ChatShell вызывает его через `bind:this`: так подтверждение выхода общее. Prettier-долг link-ui из 48-30 к этому моменту уже закрыт, `pnpm --dir ui lint` целиком rc=0.

## Проверки
`pnpm --dir ui lint` rc=0 (целиком, без пайпа), svelte-check 0/0, `pnpm --dir ui build`, check-chat-menu (+Node 20), check-chat-section, check-lk-island, check-workspace-boundaries, check-gate-coverage, check-lint-selftest-wiring, check-privacy, `cargo test -p trackly-app --test app_auth role_endpoint_matrix` 35/35. `grep "{@html\|var(--tr-\|Создател" packages/chat/src` пусто.

## Не проверено (UNVERIFIED)
Рендер и позиционирование панели, фокус (панель берёт фокус при открытии, Esc закрывает), меню ⋯ в строке, сценарий трёх пользователей (добавить, исключить, передать роль, выход), реакция на изменение состава от других пользователей по WS (состав перечитывается только при открытии и после своих действий): живая UAT, План 33. Мутанты гейта проверяют политику, а не разметку компонентов.

## Для следующих планов
- 48-33: проверять в живом приложении: панель поверх ленты не перекрывает поле ввода неудобно, подтверждения, отсутствие панели в диалоге и у вышедшего, смена Автора отображается после перечитывания.
- Известное ограничение: событий состава по WS панель не слушает.

## Self-Check: PASSED
