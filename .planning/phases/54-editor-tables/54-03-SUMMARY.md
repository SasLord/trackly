---
phase: 54-editor-tables
plan: 03
subsystem: ui
tags: [chat, rich-text, tables, tiptap, prosemirror]

requires:
  - phase: 54-editor-tables (план 01)
    provides: серверная схема таблиц, JS-зеркало, toWireDoc со срезом colwidth/align и хвостового абзаца
provides:
  - таблица в схеме редактора строго внутри серверной (extensions/table.ts)
  - команда insertChatTable({ cols, rows }) с первой строкой-заголовком
  - Tab и Shift+Tab по ячейкам, Tab в последней добавляет строку
affects: [54-editor-tables: лимиты, копирование, поле ввода, кнопка «Таблица», меню, вставка]

tech-stack:
  added: ["@tiptap/extension-table 3.35.0 (MIT), в packages/chat"]
  patterns:
    - "Гейт редактора поднимает настоящий Editor с element: null и гоняет реальные keymap и input rules без DOM"

key-files:
  created:
    - packages/chat/src/editor/extensions/table.ts
  modified:
    - packages/chat/package.json
    - pnpm-lock.yaml
    - packages/chat/src/editor/extensions/schema.ts
    - packages/chat/src/editor/extensions/indent.ts
    - ui/scripts/check-chat-editor-schema.mjs

key-decisions:
  - "insertChatTable живёт в отдельном расширении chatTableCommands, штатный insertTable не используется"
  - "Shift+Tab в первой ячейке поглощается расширением таблицы, чтобы фокус не уходил из поля"

patterns-established:
  - "table не в группе block: разрешена только своим узлом doc «(block | table)+»"

requirements-completed: []

duration: около 60 мин (из них большая часть — прогоны pnpm lint)
completed: 2026-12-26
---

# Phase 54 Plan 03: Таблица в схеме редактора Summary

**Редактор знает таблицу в пределах серверной схемы, создаёт её с заголовком командой `insertChatTable` и ходит по ячейкам клавишами Tab и Shift+Tab.**

## Accomplishments

- `table` разрешена только прямым ребёнком `doc`; у ячейки только `colspan` и `rowspan`, содержимое — абзацы и списки; изменение ширины выключено.
- `insertChatTable`: пустой абзац верхнего уровня заменяется, иначе таблица встаёт после блока верхнего уровня; внутри таблицы команда возвращает `false`.
- `Indent` внутри таблицы не перехватывает Tab. Вне таблицы поведение прежнее.
- Набранные в ячейке `# `, `> ` и три обратных апострофа остаются текстом.

## Task Commits

1. **Task 1: зависимость, расширения, схема** — `4198f2f2` (feat)
2. **Task 2, RED: проверки Tab и сокращений** — `77557090` (test)
3. **Task 2, GREEN: Tab в таблице** — `a099ac4a` (feat)

## Проверки

- `check-chat-editor-schema.mjs` и `--selftest`: PASS, 54 мутанта (8 новых), на Node 24 и Node 20.11.
- `pnpm --dir ui lint`: exit 0. `svelte-check`: ui 0/0, link-ui 0/0.
- `pnpm --dir link-ui lint` и `build`: exit 0.
- Rust не менялся: clippy, fmt и cargo test не запускались.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 1] Shift+Tab в первой ячейке уводил бы фокус из поля**
- **Issue:** после того как `Indent` уступает, нажатие в первой ячейке никем не обрабатывалось и уходило браузеру; в списке первой ячейки пункт списка менял бы вложенность.
- **Fix:** расширение таблицы поглощает Shift+Tab внутри таблицы.
- **Files modified:** packages/chat/src/editor/extensions/table.ts (не было в списке файлов задачи 2)
- **Committed in:** a099ac4a

**2. [Rule 3] Гейт падал на Node 20 (CI)**
- **Issue:** keymap ядра TipTap читает `navigator`, которого в Node 20 нет.
- **Fix:** гейт подставляет пустой `navigator`, если его нет.
- **Committed in:** a099ac4a

**3. Способ проверки клавиш**
- План допускал подмену `editor.isActive`. Вместо неё гейт нажимает клавиши по настоящей цепочке keymap редактора без DOM, поэтому проверяется и порядок расширений.

**RTE-10 и RTE-15 не отмечены выполненными:** кнопки вставки, удаления и отображения таблиц ещё нет.

## Issues Encountered

В RED-коммите `77557090` файл гейта ещё не был отформатирован prettier; отформатирован в `a099ac4a`.

## Checkpoints

В плане чекпоинтов нет; ничего не авто-одобрялось. Живая проверка в приложении не проводилась: создать таблицу из интерфейса пока нечем, вставка из буфера по-прежнему превращает таблицу в текст (план 10). Клавиши проверены только без DOM.

## Known Stubs

Нет. `insertChatTable` пока никто не вызывает: кнопка — план 08.

## Next Phase Readiness

- Лимиты строк и столбцов команда и Tab ещё не проверяют — это план 04.

## Self-Check: PASSED
