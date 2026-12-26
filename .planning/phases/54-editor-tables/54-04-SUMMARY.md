---
phase: 54-editor-tables
plan: 04
subsystem: ui
tags: [chat, rich-text, tables, prosemirror, limits]

requires:
  - phase: 54-editor-tables (план 01)
    provides: серверная проверка сетки и JS-зеркало validateDoc, toWireDoc
  - phase: 54-editor-tables (план 03)
    provides: таблица в схеме редактора, insertChatTable, Tab по ячейкам
provides:
  - фильтр транзакций с пределами таблиц (20 столбцов, 100 строк, 500 ячеек, 5 таблиц) и запретом недопустимых узлов в ячейке
  - tableStats(doc) и тексты причин limitText
  - гейт check-chat-table.mjs с --selftest и --write
  - общий корпус table-corpus.json и Rust-тест golden_table_corpus
affects: [54-editor-tables: кнопка «Таблица», меню таблицы, вставка из Word/Excel]

tech-stack:
  added: []
  patterns:
    - "Редактор без DOM не подключает плагины: гейту нужен updateState(state.reconfigure({ plugins }))"

key-files:
  created:
    - ui/scripts/check-chat-table.mjs
    - scripts/fixtures/chat-doc/table-corpus.json
  modified:
    - packages/chat/src/editor/extensions/limits.ts
    - packages/chat/src/policies/composerKeys.ts
    - packages/chat/src/editor/Editor.svelte
    - crates/trackly-core/src/domain/im_doc.rs
    - ui/package.json
    - ui/scripts/check-chat-send.mjs

key-decisions:
  - "Сетка шире 20 или длиннее 100 строк не раскладывается через TableMap: colspan из вставки ничем не ограничен"
  - "Пределы проверяются одной функцией docLimitViolation по всему документу, отдельных проверок в командах нет"

requirements-completed: []

duration: около 45 мин
completed: 2026-12-26
---

# Phase 54 Plan 04: Пределы таблиц и корпус команд Summary

**Редактор отклоняет любую транзакцию, выводящую таблицу за пределы D-06, а выход настоящих команд строк, столбцов и объединения проверяется общим с сервером корпусом из 50 документов.**

## Accomplishments

- `docLimitViolation` различает `tableCols`, `tableRows`, `tableCells`, `tables`, `cellContent`; под полем показывается своя причина.
- Tab в последней ячейке при 100 строках строку не добавляет, нажатие поглощается, причина `tableRows` доходит до поля (событие изменения не уходит, подсказка не стирается).
- 600 случайных цепочек команд: каждый промежуточный документ проходит `validateDoc`; расхождений клиента и сервера не найдено.
- Открытие документов корпуса (начальное содержимое и `setContent`) не меняет сетку (D-19).

## Task Commits

1. **Task 1, RED: гейт пределов** — `1d0d8360` (test)
2. **Task 1, GREEN: фильтр и тексты** — `1372fe3a` (feat)
3. **Исправление якоря мутанта** — `fe0ec238` (fix)
4. **Task 2: корпус и Rust-тест** — `75a0edf1` (test)

Для задачи 2 отдельного RED нет: новой логики продукта она не добавляет, только проверки; они прошли сразу.

## Проверки

- `check-chat-table.mjs` и `--selftest` (10 мутантов): PASS на Node 24 и Node 20.11.
- `cargo test -p trackly-core --lib domain::im_doc`: 13 passed.
- `pnpm --dir ui lint`: exit 0 (после исправления `fe0ec238`).
- `svelte-check`: ui 0/0, link-ui 0/0. `pnpm --dir link-ui lint`: exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --all --check`: exit 0.

## Deviations from Plan

**1. [Rule 3] Мутант гейта отправки потерял якорь**
- **Issue:** тексты причин переехали в таблицу `LIMIT_TEXT`, и мутант «WR-06: limitText пустой» в `check-chat-send.mjs` перестал находить свою строку; `pnpm lint` упал.
- **Fix:** якорь переведён на новую строку.
- **Committed in:** fe0ec238

**2. Composer.svelte не менялся.** Он передаёт причину в `limitText` без объявления типа, поэтому тип заменён в `limits.ts`, `Editor.svelte` и `composerKeys.ts`.

## Checkpoints

В плане чекпоинтов нет; ничего не авто-одобрялось. Живая проверка в приложении не проводилась: кнопки таблицы ещё нет. Тексты причин под полем проверить вживую после плана 08/09: создать таблицу 1×100, нажать Tab в последней ячейке — под полем «Не больше 100 строк в таблице».

## Known Stubs

Нет.

## Next Phase Readiness

- RTE-11 и RTE-12 не отмечены: команды проверены, но кнопок в интерфейсе ещё нет (план 09).

## Self-Check: PASSED
