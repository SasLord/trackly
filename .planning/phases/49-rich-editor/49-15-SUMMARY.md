---
phase: 49-rich-editor
plan: 15
subsystem: chat-editor
tags: [tiptap, svelte5, toolbar, link, rte]
requires: [49-07, 49-09, 49-14]
provides:
  - toolbarModel.ts (группы панели «Aa», стили текста, выравнивание, linkError, overflowGroups)
  - Toolbar.svelte, FloatingMenu.svelte, LinkPopover.svelte
  - toolbarCommands.ts (общие команды и состояние кнопок)
  - гейт check-chat-editor-schema, часть D
affects: [49-16, 49-17]
key-files:
  created:
    - packages/chat/src/policies/toolbarModel.ts
    - packages/chat/src/editor/toolbarCommands.ts
    - packages/chat/src/editor/Toolbar.svelte
    - packages/chat/src/editor/FloatingMenu.svelte
    - packages/chat/src/editor/LinkPopover.svelte
  modified:
    - packages/chat/src/editor/Editor.svelte
    - packages/chat/src/components/Composer.svelte
    - packages/link-design/src/icons.ts
    - packages/link-design/src/LkMenu.svelte
    - ui/scripts/check-chat-editor-schema.mjs
key-decisions:
  - "Выпадающие списки панели открывает LkMenu (собственное меню ДС Link), а не Dropdown из kit: Dropdown завязан на токены --tr-* и в острове Link не стилизуется. Нативного select нет."
  - "Ctrl/Cmd+K: на не-латинской раскладке ловит PhysicalKeys (event.code), на латинской добавлен обработчик в handleKeyDown редактора (штатного сочетания у Link нет)."
  - "Ссылка по клику на ней в поле не открывает поповер: открытие по Ctrl+K, кнопке «Ссылка» панели и плавающего меню; существующая ссылка под курсором распознаётся (isActive link) и поповер показывает «Убрать ссылку»."
metrics:
  tasks: 3
  completed: 2026-12-10
---

# Phase 49 Plan 15: панель «Aa», плавающее меню, ссылка Summary

Панель форматирования по §9.2, плавающее меню по выделению по §9.3 и поповер ссылки по §9.4 смонтированы в редакторе; небезопасные схемы отклоняются через `isAllowedHref` на месте.

## Что сделано

- **Task 1 (dfa465eb).** `toolbarModel.ts`: чистый модуль. `toolbarGroups(isMac)` отдаёт 4 группы в порядке §9.2 с названиями дословно и `title` вида «Жирный · Ctrl+B» (macOS «⌘B»); `headingOptions` (Обычный текст, Заголовок 1..6), `alignOptions`, `FLOATING_IDS`, `linkError` (текст ошибки под полем), `overflowGroups(width)` с порогом 560. Новые иконки ДС (списки, цитата, отступы, выравнивание, ссылка, код, блок кода). Гейт `check-chat-editor-schema`: часть D, кейсы и 6 мутантов (linkError без проверки, `<=` вместо `<`, перестановка групп, потерян Заголовок 6, Ctrl вместо ⌘, нет сочетания у ссылки); selftest 32 мутанта зелёный под Node 24 и 20.11.0.
- **Task 2.** `Toolbar.svelte`: строка 32px над полем, активный формат нажат (`--lk-sunken`, `aria-pressed`), «Обычный текст ▾» и «Выравнивание ▾» через LkMenu, при ширине ленты < 560 (ResizeObserver) группы 3 и 4 уходят в «Ещё» (⋯), кнопки отступа неактивны на границах 0 и 4 (в списках отступ — вложенность списка), sup/sub взаимоисключающие, стрелки/Home/End между кнопками, Esc возвращает фокус в поле. `FloatingMenu.svelte`: 4 кнопки над выделением, скрывается при пустом выделении, Esc, потере фокуса и в блоке кода; не зависит от «Aa». `Editor.svelte` монтирует оба (панель по `toolbarOpen` из Composer).
- **Task 3.** `LinkPopover.svelte`: 320px, «Адрес» (https://…), «Текст», «Сохранить ссылку», «Отмена», «Убрать ссылку» для существующей; `linkError` при сохранении, адрес только trim; Enter сохраняет, Esc отменяет с возвратом фокуса. `openLinkPopover()` в API редактора.

## Deviations from Plan

- **[Rule 3] LkMenu вместо kit Dropdown** (см. key-decisions). В LkMenu добавлено необязательное поле `fontSize` у пункта: стили текста показаны своим размером (Заголовок 1 и 2; остальные шаги §4.2 не различаются).
- **План: клик по ссылке в поле открывает поповер** не реализован: клик по ссылке в поле остаётся обычной установкой курсора; поповер открывается Ctrl+K или кнопкой (при курсоре внутри ссылки — в режиме правки). Вынесено в UAT.
- **Roving tabindex** не сделан: все кнопки панели в порядке Tab, плюс навигация стрелками.
- Иконки форматирования добавлены в `icons.ts` (в наборе ДС их не было); для Ж/К/Ч/З/x²/x₂ используются текстовые глифы.

## Проверки

`pnpm --dir ui lint` (полный), `svelte-check` 0/0, `pnpm --dir ui build` зелёные. Гейт `check-chat-editor-schema` (selftest и прогон) зелёный под Node 24 и 20.11.0.

**Живая проверка в приложении НЕ выполнялась.** Положение плавающего меню и поповера, фокус и выделение при нажатии кнопок панели, работа LkMenu над WebView, активное состояние кнопок, поведение ResizeObserver на узкой ленте, Ctrl+K на разных раскладках, замена текста ссылки (метки исходного текста теряются) — UAT плана 17. Гейты доказывают только чистую модель (порядок, тексты, порог, схемы ссылок); рантайм-ошибок рун они не видят.

## Known Stubs

Нет.

## Self-Check: PASSED (после финального lint)
