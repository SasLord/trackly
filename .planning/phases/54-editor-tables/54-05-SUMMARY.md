---
phase: 54-editor-tables
plan: 05
subsystem: ui
tags: [chat, rich-text, tables, svelte, forward-compat]

requires:
  - phase: 54-editor-tables (план 01)
    provides: узлы table/tableRow/tableCell/tableHeader в серверной схеме и JS-зеркале, проекция в текст
provides:
  - TableView — показ таблицы в отправленном сообщении (браузерный Trackly и Link)
  - общая заглушка неизвестного узла документа с его внутренним текстом
  - запрет правки сообщения с неизвестным узлом (isEditable и меню сообщения)
  - ChatHost.isLink
affects: [54-editor-tables: копирование таблицы, живая проверка, заметки выпуска]

tech-stack:
  added: []
  patterns:
    - "Незнакомый узел рисует последняя ветка DocView; место единственной плашки выбирает корень и передаёт через ctx"

key-files:
  created:
    - packages/chat/src/render/TableView.svelte
    - packages/chat/src/policies/unknownNodes.ts
  modified:
    - packages/chat/src/render/DocView.svelte
    - packages/chat/src/policies/editPolicy.ts
    - packages/chat/src/policies/messageMenu.ts
    - packages/chat/src/components/MessageContextMenu.svelte
    - packages/chat/src/host.ts
    - link-ui/src/lib/chatHost.ts
    - ui/scripts/check-chat-render-safety.mjs
    - ui/scripts/check-chat-edit.mjs
    - ui/scripts/check-chat-linkify-editor.mjs

key-decisions:
  - "Ширину ячейки 80..320px держит внутренний блок .cell: min/max-width на td в автоматической раскладке браузер не соблюдает"
  - "Незнакомое содержимое внутри таблицы (не строка, не ячейка) оборачивается в td и тоже не пропадает"
  - "Список известных типов — отдельный в unknownNodes.ts; гейт сверяет его с KINDS из docSchema.ts"

requirements-completed: []

completed: 2026-12-26
---

# Phase 54 Plan 05: Показ таблицы и заглушка неизвестного узла Summary

**Отправленная таблица показывается настоящей сеткой с прокруткой вбок, а незнакомый клиенту узел даёт свой текст и плашку об обновлении; такое сообщение нельзя открыть на правку.**

## Accomplishments

- `TableView`: `table > tbody > tr`, `th scope="col"` и `td`, `colspan`/`rowspan` только числами, без разметки строкой и литералов цвета. Обёртка получает фокус и подпись «Таблица, прокручивается вбок», только когда таблица шире неё.
- `DocView`: ветка таблицы и последняя ветка для неизвестного узла. Плашка одна на сообщение: после первого незнакомого блочного узла, иначе в конце текста перед вложениями.
- Текст плашки зависит от хоста: в Link «обновите Trackly Link», в браузере «обновите страницу» (предложение UI-SPEC §7, не подтверждено).
- `isEditable`, стрелка вверх и пункт «Изменить» пропускают сообщение с неизвестным узлом.
- Пересылка и цитата (D-19) не менялись: идут по общим правилам.
- Мета сообщения после таблицы: CSS не менялся. `.body.doc` уже блочный, поэтому плавающая мета встаёт ниже последнего блока. Живьём не проверено.

## Task Commits

1. **Task 1: TableView и ветка таблицы** — `7db94f68` (feat)
2. **Task 2: заглушка неизвестного узла и запрет правки** — `b15310fa` (feat)

## Проверки

- `pnpm --dir ui lint`: exit 0. `svelte-check`: ui 0/0, link-ui 0/0.
- `pnpm --dir link-ui lint` и `build`, `pnpm --dir ui build`: exit 0.
- `check-chat-render-safety` (15 мутантов), `check-chat-edit` (30), `check-chat-menu` (37), с `--selftest`: PASS на Node 24 и Node 20.11. `check-chat-linkify-editor` (24): PASS на обоих.
- Разовый SSR-рендер `DocView` (скрипт вне репозитория): таблица с `th`/`td` и span, текст незнакомых узлов, ровно одна плашка, оба текста по хосту.
- Rust не менялся: clippy, fmt и cargo test не запускались.

## Deviations from Plan

### Auto-fixed Issues

**1. [Rule 2] Пункт «Изменить» остался бы в меню**
- **Issue:** `messageMenuItems` вызывает `isEditable` с собранным вручную объектом без тела сообщения; в меню был бы пункт, который ничего не делает.
- **Fix:** `MessageContextMenu` передаёт `bodyJson` в политику меню; проверка добавлена в E15.
- **Files modified:** policies/messageMenu.ts, components/MessageContextMenu.svelte (не было в списке файлов плана)
- **Committed in:** b15310fa

**2. [Rule 3] Два мутанта check-chat-linkify-editor перестали применяться**
- **Issue:** изменились строки `DocView`, на которые они были заякорены; selftest краснел и обрывал `pnpm lint`.
- **Fix:** обновлены якоря.
- **Committed in:** b15310fa

**3. Способ проверки проекции**
- `unknownText` использует `plainProjection` через проводную строку, `plainProjection.ts` не менялся. Строчный незнакомый узел склеивает детей в одну строку, а не через перенос.

**RTE-15 и RTE-16 не отмечены выполненными:** таблицы в чате заявок и объявлениях и заметки выпуска — вне этого плана.

## Checkpoints

В плане контрольных точек нет, автоматически ничего не одобрялось.

## Не проверено живьём

Внешний вид в запущенном приложении не наблюдался (ни браузер, ни Link). Что проверить:

1. Отправить таблицу 3×3 с заголовком: сетка с рамками, заголовок на подложке, время под таблицей и не наезжает на следующее сообщение.
2. Таблица из 20 столбцов: прокручивается внутри сообщения, лента не расширяется; Tab доходит до таблицы, видно кольцо фокуса; у узкой таблицы фокуса нет.
3. Длинный текст в ячейке переносится, столбец не шире 320px и не уже 80px; картинка в ячейке не выходит за ячейку. То же в Safari/WKWebView и WebView2.
4. Плашка неизвестного узла: на сервере такие узлы отклоняются, поэтому воспроизводится только старым клиентом (сборка до этой фазы плашки не имеет) или временной подменой ветки `kind === 'table'` в `DocView`. Проверить вид плашки, отсутствие «Изменить» в меню и подтвердить текст для браузера.

## Known Stubs

Нет.

## Self-Check: PASSED

- Файлы `TableView.svelte` и `unknownNodes.ts` существуют.
- Коммиты `7db94f68` и `b15310fa` есть в истории.
