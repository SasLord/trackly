---
phase: 50-message-operations
plan: 07
subsystem: chat-ui
tags: [context-menu, delete-modal, policy, golden-fixture]
requires: [50-05, 50-06]
provides:
  - "messageMenuItems(ctx): чистая политика пунктов меню сообщения (UI-SPEC §7.9)"
  - "MessageContextMenu: рисует только пункты с переданным обработчиком (handlers)"
  - "DeleteMessageModal и deleteMessage() в messageActions.svelte.ts: im_delete"
affects: [50-09, 50-11, 50-13, 50-15, 50-17]
key-files:
  created:
    - packages/chat/src/policies/messageMenu.ts
    - packages/chat/src/components/DeleteMessageModal.svelte
    - packages/chat/src/stores/messageActions.svelte.ts
  modified:
    - packages/chat/src/components/MessageContextMenu.svelte
    - packages/chat/src/components/MessageGroup.svelte
    - ui/scripts/check-chat-menu.mjs
    - ui/scripts/fixtures/chat-menu/cases.json
key-decisions:
  - "Меню рисует пункт, только если в handlers есть обработчик: edit/pin/unpin/forward/info подключают планы 09, 13, 15, 17"
  - "В read-only беседе скрыт и «Ответить» (D-11): остаются «Переслать», «Копировать текст», «Информация»"
  - "canPin считает MessageGroup: диалог, Автор комнаты или host.isAdmin(); сервер проверяет сам"
  - "«Копировать текст»: выделение внутри сообщения, иначе весь bodyText; ошибка буфера даёт тост"
requirements-completed: []
completed: 2026-12-15
---

# Phase 50 Plan 07: Меню сообщения и подтверждение удаления Summary

Состав меню сообщения задаётся чистой политикой messageMenuItems, зафиксированной golden-таблицей и мутациями. Удаление своего сообщения идёт через модалку «Удалить сообщение?» и вызов im_delete.

## Задачи и коммиты

| Задача | Коммит |
|---|---|
| 1. Политика messageMenu.ts, кейсы [M2] и 6 мутантов в check-chat-menu | 44bdcb5a |
| 2. Меню, «Копировать текст», DeleteMessageModal, messageActions | 55a4f2dd |

## Проверки

- `node ui/scripts/check-chat-menu.mjs --selftest` — 24 мутанта обнаружены (6 новых [M2]); без --selftest — OK.
- `pnpm --dir ui exec svelte-check` — 0 ошибок, 0 предупреждений.
- `pnpm --dir ui lint` — зелёный (114 гейтов).

## Deviations from Plan

**1. [Rule 1 - Bug] Гейт check-act-delete-confirm** принял имя функции `confirm()` в DeleteMessageModal за нативный confirm. Функция переименована в `submit`.

**2. Фокус по умолчанию на «Отмена»** обеспечен порядком кнопок: LkModal фокусирует первый фокусируемый элемент, в теле модалки таких нет, первой в подвале стоит «Отмена». Явного autofocus-атрибута нет.

## Known Stubs

Пункты «Переслать», «Закрепить/Открепить», «Информация», «Изменить» политикой описаны, но в меню не показываются, пока соответствующие планы не передадут обработчики (по плану). Реакции не пункты меню (план 11).

## Pending human verification

Живая проверка в приложении (по плану — UAT плана 19): правый клик по своему и чужому сообщению; «Копировать текст» с выделением и без; «Удалить» открывает модалку с фокусом на «Отмена», Esc закрывает без удаления, «Удалить» заменяет сообщение пометкой у всех участников; в беседе только для чтения в меню нет «Ответить» и «Удалить». svelte-check, eslint и build не ловят рантайм-ошибки рун.

## Threat Flags

Нет новой поверхности (T-50-22, T-50-23 приняты по плану).

## Self-Check: PASSED
