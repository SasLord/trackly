---
phase: 51-link
plan: 14
subsystem: chat-ui
tags: [chat, mute, badges, svelte]
requires: [51-04, 51-05, 51-08, 51-10]
provides:
  - setConversationMuted (оптимистичное заглушение с откатом)
  - unreadTotal как число бесед с непрочитанным (D-23)
  - пункт меню «Отключить/Включить уведомления», иконки bell, bell-off, heart
  - серый счётчик, значки «@» и реакции в строке беседы, bell-off в шапке
affects: [packages/chat, packages/link-design, ui]
key-files:
  modified:
    - packages/chat/src/stores/conversations.svelte.ts
    - packages/chat/src/policies/conversationMenu.ts
    - packages/chat/src/components/ConversationMenu.svelte
    - packages/chat/src/components/ConversationRow.svelte
    - packages/chat/src/components/ConversationHeader.svelte
    - packages/link-design/src/icons.ts
    - ui/src/features/chat/chatBadge.svelte.ts
    - ui/src/features/layout/Sidebar.svelte
    - ui/src/features/layout/EmployeeLayout.svelte
    - ui/scripts/check-chat-realtime.mjs
    - ui/scripts/check-chat-menu.mjs
    - crates/trackly-app/tests/role_endpoint_matrix.rs
key-decisions:
  - "Поведенческие кейсы заглушения добавлены в check-chat-realtime (там настоящий рантайм-харнесс стора), а не в статический check-chat-section"
  - "Значок реакции без обработчика щелчка: интерактивный span даёт a11y-предупреждения, onreaction не вводился (prop был необязательным)"
requirements-completed: []
duration: 40min
completed: 2026-12-17
---

# Phase 51 Plan 14: сайдбар чата, заглушение и значки Summary

Общие компоненты чата показывают заглушение беседы, серый счётчик, значки «@» и реакции; счёт «Чат» теперь число бесед.

## Выполнено
1. Store: `setConversationMuted` (оптимистично, откат и тост «Не удалось изменить уведомления беседы. Повторите попытку.»), `unreadTotal` через `unreadConvCount`, сигналы `mute` и `reaction` перечитывают список. Тип беседы уже содержал новые поля.
2. Меню: `mute`/`unmute` сразу после закрепления, у вышедшей из комнаты нет; иконки bell, bell-off, heart в наборе ДС. Гейт check-chat-menu: порядок, left, диалог, заглушённая, 3 новых мутанта.
3. Строка и шапка: значки реакции и «@», серый счётчик `cnt--mute`, bell-off перед названием, aria-label; подписи бейджей Trackly «Бесед с непрочитанным».

## Deviations from Plan
- [Rule 3] `im_mute` не было в `employee-allowed-commands.json` и `employee_ui_commands()` (role_endpoint_matrix.rs); без них гейт check-chat-section (C2/C3) краснел. Добавлены в оба места.
- Кейсы R10 и 3 мутанта добавлены в check-chat-realtime вместо check-chat-section (см. key-decisions); существующие ожидания R1/R6/R8 пересчитаны на счёт бесед.
- `onreaction` не вводился (см. key-decisions).
- Rust-тест role_endpoint_matrix не запускался (правка данных в списке команд); соответствие проверено C3 гейтом.

## Гейты
check-chat-realtime, check-chat-menu, check-chat-section, check-chat-shell, check-chat-ui, check-chat-render-safety, svelte-check (ui, link-ui) зелёные; selftest-мутанты пойманы.

## Self-Check: PASSED
