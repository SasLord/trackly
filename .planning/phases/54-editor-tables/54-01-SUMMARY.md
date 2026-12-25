---
phase: 54-editor-tables
plan: 01
subsystem: api
tags: [chat, rich-text, tables, validation, rust, typescript]

requires:
  - phase: 47
    provides: серверная схема документа (validate_doc), JS-зеркало и общая golden-фикстура
provides:
  - узлы table/tableRow/tableCell/tableHeader в серверной схеме со строгой проверкой сетки
  - то же в JS-зеркале и проекции в обычный текст
  - toWireDoc, передающий только colspan/rowspan и срезающий пустые абзацы после последней таблицы
  - общий корпус ok/reject таблиц с кодами отказа
affects: [54-editor-tables: редактор, рендер, вставка, копирование, превью]

tech-stack:
  added: []
  patterns:
    - "Проверка сетки битовыми масками фиксированного размера: память не зависит от присланных span"
    - "Поле reason в reject-кейсах фикстуры: Rust и JS сверяют не только отказ, но и его код"

key-files:
  created: []
  modified:
    - crates/trackly-core/src/domain/im_doc.rs
    - packages/chat/src/doc/docSchema.ts
    - packages/chat/src/doc/wireDoc.ts
    - packages/chat/src/doc/plainProjection.ts
    - scripts/fixtures/chat-doc/cases.json
    - ui/scripts/check-chat-doc-parity.mjs
    - ui/scripts/check-chat-editor-schema.mjs
    - crates/trackly-app/tests/im_doc_xss.rs

key-decisions:
  - "Лимит 500 ячеек — сумма площадей сеток по всем таблицам сообщения (D-24)"
  - "Пустая таблица не считается пустым сообщением: empty_doc требует отсутствия текста, медиа и таблиц"
  - "Новый вид gen фикстуры: tables = [[строки, столбцы], ...]"

patterns-established:
  - "Запрет блоков в ячейке действует на всё поддерево (признак in_cell), а не только на прямых детей"

requirements-completed: [RTE-13]

duration: 19min
completed: 2026-12-26
---

# Phase 54 Plan 01: Строгая проверка таблиц Summary

**Сервер и JS-зеркало принимают только полный прямоугольник таблицы в пределах 20 столбцов, 100 строк, 500 ячеек по площади и 5 таблиц; всё остальное отклоняется целиком, и на отправке, и на правке.**

## Performance

- **Duration:** около 19 мин
- **Completed:** 2026-12-26
- **Tasks:** 2 из 2
- **Files modified:** 8

## Accomplishments

- `validate_doc` проверяет сетку после раскладки: наложения, дыры, рваные строки, rowspan за последнюю строку, ширину и суммарную площадь. Число строк, счётчик таблиц и диапазоны span проверяются до раскладки.
- В ячейке разрешены только абзацы и списки; заголовок, цитата, блок кода, таблица и attachment запрещены на любой глубине.
- Проекция: строки через `\n`, ячейки через `\t`, переводы строк и табуляции внутри ячейки заменены пробелом.
- `toWireDoc` отбрасывает `colwidth`, `align` и span, равный 1, и срезает пустые абзацы после последней таблицы (D-19).
- Корпус вырос с 201 до 263 кейсов (62 ok, 201 reject).
- Тесты маршрутов: восемь враждебных документов отклоняются на `im_send` и `im_edit`, тело прежнего сообщения и число ревизий не меняются; принятая таблица приходит получателю в `im_sync` без изменений.

## Task Commits

1. **Task 1: валидатор, зеркало, wireDoc, проекция, фикстура** - `473024bc` (feat)
2. **Task 2: отказ мимо редактора на im_send и im_edit** - `9375a6c4` (test)

## Verification

| Гейт | Результат |
|------|-----------|
| `cargo test -p trackly-core --lib domain::im_doc` | 12 passed |
| `cargo test -p trackly-app --test app_server im_doc_xss` (AD/SNMP mock) | 8 passed |
| `check-chat-doc-parity.mjs` и `--selftest` | PASS, 21 мутант (3 новых) |
| `check-chat-editor-schema.mjs` и `--selftest` | PASS, 46 мутантов |
| `pnpm --dir ui lint` | PASS (после `prettier --write` на docSchema.ts) |
| `pnpm --dir ui exec svelte-check` | 0 errors, 0 warnings |
| `pnpm --dir link-ui lint`, `pnpm --dir link-ui svelte-check` | PASS, 0 / 0 (до переформатирования docSchema.ts) |
| `cargo clippy --workspace --all-targets -- -D warnings` | PASS |
| `cargo fmt --all --check` | PASS |

Полный `cargo test --workspace` не запускался (по регламенту — на границе фазы).

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 3 - Blocking] Четвёртая развёртка `gen`**
- **Found during:** Task 1
- **Issue:** План называет три места развёртки `gen`, но `check-chat-editor-schema.mjs` имеет свою `expand` для сверки проекции и упал бы на `gen.tables`.
- **Fix:** Ветка `tables` добавлена и туда; там же лежат кейсы `toWireDoc` на срез пустого абзаца и отбрасывание `colwidth`/`align`.
- **Files modified:** ui/scripts/check-chat-editor-schema.mjs
- **Committed in:** 473024bc

**2. [Rule 2] Коды отказа сверяются фикстурой**
- **Issue:** Без кода reject-кейс проходит и при отказе по посторонней причине.
- **Fix:** Необязательное поле `reason` у reject-кейсов; его проверяют Rust-тест и гейт паритета.
- **Committed in:** 473024bc

**3. RTE-12 не отмечен выполненным**
- Он указан во frontmatter плана, но объединение и разъединение ячеек пользователем здесь не реализуется: план даёт только серверную поддержку span. Отмечен один RTE-13.

**TDD:** у Task 1 стоит `tdd="true"`, но план требует один коммит. Отдельного RED-коммита и RED-прогона не было. Несущесть проверок наложения, прямоугольности и площади подтверждена мутантами на JS-стороне; на Rust-стороне — только кейсами с кодами отказа.

**Total deviations:** 2 автоисправления и 1 уточнение по требованиям. Объём не расширен.

## Issues Encountered

Нет.

## Checkpoints

В плане чекпоинтов нет; ничего не авто-одобрялось. Живая проверка в приложении не проводилась: редактор таблицы ещё не создаёт.

## Known Stubs

Нет.

## Next Phase Readiness

- Редактору (следующие планы) нужно выдавать документы внутри этой схемы; `colwidth`/`align` можно не чистить вручную — это делает `toWireDoc`.
- Код в `relabel_mentions` и `remap_attachment_ids` менять не пришлось: они проходят по `content` и заново зовут `validate_doc`.

## Self-Check: PASSED
