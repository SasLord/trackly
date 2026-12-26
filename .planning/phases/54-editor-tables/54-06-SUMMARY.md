---
phase: 54-editor-tables
plan: 06
subsystem: ui
tags: [chat, tables, clipboard, formula-injection, svelte]

requires:
  - phase: 54-editor-tables (план 05)
    provides: TableView — настоящий `<table>` в отправленном сообщении
provides:
  - tableClipboard — HTML и TSV таблицы с экранированием и апострофом перед формулой
  - copyRich — запись двух форматов в буфер, с запасным путём для http
  - пункт «Копировать таблицу» в меню сообщения (своя и чужая лента)
affects: [54-editor-tables: живая проверка буфера в WKWebView и WebView2]

tech-stack:
  added: []
  patterns:
    - "Таблица под курсором запоминается порядковым номером; узел берётся из актуального документа"

key-files:
  created:
    - packages/chat/src/policies/tableCopy.ts
  modified:
    - packages/chat/src/render/copyText.ts
    - packages/chat/src/policies/messageMenu.ts
    - packages/chat/src/components/MessageContextMenu.svelte
    - packages/chat/src/components/MessageGroup.svelte
    - ui/scripts/check-chat-menu.mjs

key-decisions:
  - "Апостроф ставится и тогда, когда перед =, +, -, @ стоят пробелы или кавычки: HTML схлопывает пробелы, а вставка текста снимает кавычки поля"
  - "Триггер формулы проверяется до замены переносов и табуляций пробелом, иначе ведущие TAB/CR теряются"

requirements-completed: []

completed: 2026-12-26
---

# Phase 54 Plan 06: Копирование таблицы из сообщения Summary

**Правый клик по таблице в сообщении даёт «Копировать таблицу»: в буфер кладутся чистый HTML и текст с табуляциями, значения-формулы получают апостроф.**

## Accomplishments

- `tableClipboard`: объединённые ячейки расставляются по «первой свободной позиции», как на сервере; покрытые позиции в тексте пустые; в HTML только `table`, `tbody`, `tr`, `th`, `td`, `colspan`, `rowspan`; все значения экранированы (T-54-12, T-54-13).
- `copyRich`: `navigator.clipboard.write` с `ClipboardItem`, иначе временное поле внутри `.lk-root`, обработчик `copy` и `execCommand('copy')`. Ошибка — тост «Не удалось скопировать таблицу».
- Пункт стоит сразу после «Копировать текст», только при клике по таблице; копируется именно она. В чужой ленте без связи остаётся активным. С клавиатуры (Shift+F10) пункта нет.
- Обычное выделение и Ctrl+C не менялись: это копирование браузера по настоящему `<table>` из плана 05.

## Task Commits

1. **Task 1: чистая сборка буфера** — `375ab016` (test, RED: модуля ещё нет), `901b6865` (feat, GREEN)
2. **Task 2: пункт меню и запись в буфер** — `77ece8a3` (feat)

## Проверки

- `pnpm --dir ui lint`, `pnpm --dir link-ui lint`: exit 0.
- `svelte-check`: ui 0/0, link-ui 0/0. `pnpm --dir ui build`, `pnpm --dir link-ui build`: exit 0.
- `check-chat-menu --selftest`: 45 мутантов красные на Node 24 и Node 20.11. `check-chat-moderation`, `check-chat-render-safety`: PASS.
- Rust не менялся: clippy, fmt и cargo test не запускались.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2] Обход экранирования формул пробелами и кавычками**
- **Found during:** Task 1
- **Issue:** значения `  =1` и `"=1+1"` не начинаются с `=`, но после вставки могут стать формулой.
- **Fix:** апостроф ставится и для них; обычные значения в кавычках (`"Ромашка"`) не меняются. Это шире списка D-23.
- **Files modified:** policies/tableCopy.ts
- **Commit:** `901b6865`

**2. [Rule 3] ESLint `no-undef`**
- **Issue:** `Element` и `ClipboardItem` не объявлены в конфиге.
- **Fix:** приведение к `HTMLElement` и комментарий `/* global ClipboardItem */`.
- **Commit:** `77ece8a3`

Проверки `copyRich` на подменных `navigator` и `document` и проверки связки компонентов добавлены в `check-chat-menu.mjs` сверх требуемых планом. Формулировка пункта — «Копировать таблицу» по UI-SPEC §5.2 (D-18 называл «Скопировать таблицу»).

**RTE-15 не отмечен выполненным:** таблицы в чате заявок и объявлениях — вне этого плана.

## Checkpoints

В плане контрольных точек нет, автоматически ничего не одобрялось.

## Не проверено живьём

Меню и буфер в запущенном приложении не наблюдались (план 13 проверяет WKWebView и WebView2). Что проверить:

1. Отправить таблицу с заголовком и объединёнными ячейками. Правый клик по ней: есть «Копировать таблицу» после «Копировать текст»; правый клик по тексту того же сообщения — пункта нет.
2. Вставить в Excel: сетка того же размера, без лишних столбцов.
3. Ячейки `=1+1`, `+7`, `-1`, `@x`: в Excel остаются текстом (апостроф виден, это ожидаемо).
4. Две таблицы в одном сообщении: копируется та, по которой щёлкнули.
5. Повторить в браузере по LAN (http): пункт работает, в Excel приходит сетка.
6. Выделить таблицу мышью, Ctrl+C / Cmd+C, вставить в Excel.

## Known Stubs

Нет.

## Self-Check: PASSED

- `packages/chat/src/policies/tableCopy.ts` существует.
- Коммиты `375ab016`, `901b6865`, `77ece8a3` есть в истории.
