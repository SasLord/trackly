---
phase: 54-editor-tables
reviewed: 2026-12-26T00:00:00Z
depth: standard
files_reviewed: 57
files_reviewed_list:
  - .github/workflows/release-link.yml
  - .github/workflows/release.yml
  - crates/trackly-app/src/services/im_service.rs
  - crates/trackly-core/src/domain/im.rs
  - crates/trackly-core/src/domain/im_doc.rs
  - crates/trackly-infra/src/repos/im_ops.rs
  - link-ui/src/lib/chatHost.ts
  - packages/chat/src/components/Composer.svelte
  - packages/chat/src/components/MessageContextMenu.svelte
  - packages/chat/src/components/MessageGroup.svelte
  - packages/chat/src/components/MessageInfoModal.svelte
  - packages/chat/src/doc/docSchema.ts
  - packages/chat/src/doc/plainProjection.ts
  - packages/chat/src/doc/wireDoc.ts
  - packages/chat/src/editor/Editor.svelte
  - packages/chat/src/editor/TableGridPicker.svelte
  - packages/chat/src/editor/TableHandle.svelte
  - packages/chat/src/editor/Toolbar.svelte
  - packages/chat/src/editor/extensions/indent.ts
  - packages/chat/src/editor/extensions/limits.ts
  - packages/chat/src/editor/extensions/paste.ts
  - packages/chat/src/editor/extensions/schema.ts
  - packages/chat/src/editor/extensions/table.ts
  - packages/chat/src/editor/extensions/tablePaste.ts
  - packages/chat/src/editor/tableActions.ts
  - packages/chat/src/editor/toolbarCommands.ts
  - packages/chat/src/host.ts
  - packages/chat/src/policies/composerKeys.ts
  - packages/chat/src/policies/draftDoc.ts
  - packages/chat/src/policies/editPolicy.ts
  - packages/chat/src/policies/fileTransfer.ts
  - packages/chat/src/policies/messageMenu.ts
  - packages/chat/src/policies/pasteClean.ts
  - packages/chat/src/policies/preview.ts
  - packages/chat/src/policies/replyPolicy.ts
  - packages/chat/src/policies/tableCopy.ts
  - packages/chat/src/policies/tableGrid.ts
  - packages/chat/src/policies/tableMenu.ts
  - packages/chat/src/policies/toolbarModel.ts
  - packages/chat/src/policies/unknownNodes.ts
  - packages/chat/src/render/DocView.svelte
  - packages/chat/src/render/TableView.svelte
  - packages/chat/src/render/copyText.ts
  - packages/chat/src/stores/drafts.svelte.ts
  - packages/chat/src/stores/notifier.svelte.ts
  - packages/link-design/src/LkMenu.svelte
  - packages/link-design/src/icons.ts
  - scripts/fixtures/chat-doc/cases.json
  - scripts/fixtures/chat-doc/table-corpus.json
  - scripts/fixtures/chat-preview/table-cases.json
  - ui/scripts/check-chat-doc-parity.mjs
  - ui/scripts/check-chat-render-safety.mjs
  - ui/scripts/check-chat-table.mjs
  - crates/trackly-app/tests/im_doc_xss.rs
  - crates/trackly-app/tests/im_support/mod.rs
  - packages/chat/package.json
  - ui/package.json
findings:
  critical: 0
  warning: 4
  info: 6
  total: 10
status: issues_found
---

# Фаза 54: отчёт ревью кода

**Проверено:** 2026-12-26
**Глубина:** standard
**Файлов:** 57 (продуктовый код целиком; гейты `ui/scripts/check-*.mjs` и фикстуры — выборочно, на вакуумность)
**Статус:** issues_found

## Сводка

Граница доверия на сервере (`im_doc.rs::check_grid`) сделана аккуратно. Занятость хранится в битовых
масках фиксированного размера, `colspan`/`rowspan` ограничены диапазонами до раскладки, `rowspan`
не может выйти за последнюю строку, наложения отклоняются, «прямоугольность» проверена через
`full & (full+1)` и равенство всех строк, площадь считается через `checked_*`. Сценарий
«таблица только прямым ребёнком doc» закрыт и в `Kind::Doc`, и через `is_block`. Запрет
heading/blockquote/codeBlock/table/attachment действует на всё поддерево ячейки. Расхождений
между Rust и `docSchema.ts` я не нашёл: порядок проверок, коды отказов, обработка `null` и пустой
`tableRow`, покрытой rowspan, совпадают. Фикстура `cases.json` проверяет коды отказов (`reason`),
корпус редактора (`table-corpus.json`) прогоняется через Rust. У мутантов гейта якорь обязан
встречаться ровно один раз (`check-chat-table.mjs:1757`).

XSS-поверхность чистая. `TableView`/`DocView` строятся только на привязках Svelte: из документа
берутся лишь числовые `colspan`/`rowspan`, текст неизвестного узла рисуется текстовым узлом.
`tableCopy` экранирует все пять HTML-символов, апостроф перед формулой ставится и в HTML, и в TSV.
`pasteClean` оставляет у `td/th` только целочисленные span.

Блокеров нет. Найдены четыре WARNING:
- потеря таблицы при правке сообщения старым Link;
- заметки выпуска с текстом про таблицы навсегда вшиты в оба workflow;
- окно «Информация о сообщении» теряет текст после таблицы;
- `insertOutside` выполняет второй шаг вставки по позициям, которые не перепроверены на актуальном
  состоянии.

Реальных данных организации или людей в коде, фикстурах и заметках выпуска нет: в тестах только
«Иванов И.И.» и «Петров П.П.».

## Narrative Findings (AI reviewer)

## Warnings

### WR-01: старый Link молча стирает таблицу при правке сообщения

**Файл:** `packages/chat/src/policies/editPolicy.ts:44-48` (защита есть только в новом клиенте); `.github/workflows/release.yml:64`, `.github/workflows/release-link.yml:463`
**Проблема:** по D-17 сервер не фильтрует таблицы по версии клиента. Принятое следствие там описано
так: старый Link таблицу «не покажет». Но `hasUnknownNode` (RTE-16) появился только в этой фазе.
У уже установленного Link на macOS и Linux пункт «Изменить» для своего сообщения с таблицей
доступен. Его редактор не знает узла `table`, при разборе содержимого TipTap этот узел отбрасывает.
Если сохранить правку, на сервер уйдёт валидный документ без таблицы, а сервер его примет. Это
тихая потеря данных автора, а не «не покажет». Заметки выпуска говорят только «таблицы не видны»
и о риске правки не предупреждают.
**Исправление:** минимум — дописать в заметки выпуска «не редактируйте сообщения с таблицами из
старого Link». Надёжно — проверка на сервере в `edit`: если у прежней ревизии были узлы `table`, а
в новой их нет, а у клиента нет признака поддержки таблиц, вернуть отказ. Признак — например,
заголовок или поле `clientCaps`, которое шлёт новый `chatHost`. Без такого признака хотя бы писать
предупреждение в журнал.

### WR-02: текст про таблицы вшит в заметки каждого будущего выпуска

**Файл:** `.github/workflows/release.yml:63-64`, `.github/workflows/release-link.yml:463`
**Проблема:** `body: 'Сообщения с таблицами. … таблицы в сообщениях не видны.'` и такой же хвост в
`--notes` — константы без условия. Каждый следующий черновик релиза Trackly и Link (v1.6.x, v1.7…)
получит заметку о «новых» таблицах и предупреждение о ручном обновлении, которое к тому моменту
ложно. Удалить эти строки после выпуска забудут: это уже случалось с другими разовыми правками
release.yml.
**Исправление:** брать текст из файла в репозитории (например, `.github/release-notes/next.md`) и
очищать его после выпуска. Другой вариант — включать текст только для конкретной версии:
`if (version === '1.6.0') body = …`. Ещё вариант — оставить черновик пустым и вписывать заметки
руками при публикации.

### WR-03: «Информация о сообщении» показывает только текст до таблицы

**Файл:** `packages/chat/src/components/MessageInfoModal.svelte:76`
**Проблема:** `{previewText(m.bodyJson, m.bodyText)}` возвращает текст блоков до первой таблицы. Всё,
что идёт после таблицы, и сама таблица в окне не видны. D-15 перечисляет только места превью:
сайдбар, цитату ответа, тост, уведомление. В окне информации раньше был полный `bodyText`. Для
сообщения «Итоги: <таблица> Подробности ниже…» окно покажет одно «Итоги:», и пользователь не
поймёт, о каком сообщении речь, если таких несколько.
**Исправление:** вернуть полный текст: `{m.bodyText}`. Проекция уже кладёт ячейки через таб, строки
через `\n`, а `white-space: pre-wrap` её покажет. Либо рисовать документ через `DocView`
(`root={false}`), как в ленте.

### WR-04: второй шаг вставки вне таблицы идёт по позициям, которые не перепроверены на актуальном состоянии

**Файл:** `packages/chat/src/editor/extensions/tablePaste.ts:359-372, 423-424`
**Проблема:** `places` (границы абзацев-строк) считаются по `first.doc`. Второй шаг выполняется на
`view.state` после `dispatch(plan.first)`, а это состояние уже прошло `appendTransaction` всех
плагинов: `emojiSystem`, `linkify` и будущих. Если какой-то плагин изменит размер содержимого до
этих позиций или внутри них, `replaceWith(places[i].from, places[i].to, table)` заменит не те
узлы: срежет соседний абзац или оставит хвост строк. `emojiSystem` сейчас не сдвигает позиции,
потому что эмодзи уже конвертированы его `transformPasted`. Но это совпадение порядка плагинов, а
не инвариант, и тест его не держит. Кроме того, `checked()` проверяет второй шаг на
`EditorState.create({ doc: first.doc })`, а не на фактическом состоянии. Если первый dispatch
отклонит `filterTransaction`, второй шаг применится к старому документу по чужим позициям.
**Исправление:** во втором шаге искать строки заново по идентичности узлов в `current.doc` через
`findRows(current.doc, groups)` и при `null` второй шаг не выполнять. Перед вызовом `second`
проверять, что `view.state.doc === plan.first.doc` (или `.eq`).
```ts
view.dispatch(plan.first);
if (plan.second !== null && view.state.doc.eq(plan.first.doc)) {
  view.dispatch(pasteStep(plan.second(view.state)));
}
// и внутри second: const ranges = findRows(current.doc, groups); if (!ranges) return current.tr;
```

## Info

### IN-01: запасной путь `copyRich` уводит фокус и может оставить textarea в DOM

**Файл:** `packages/chat/src/render/copyText.ts:62-83`
**Проблема:** `holder.select()` забирает фокус и не возвращает его прежнему элементу, поэтому
клавиатурная навигация по ленте сбрасывается. Если `execCommand` бросит исключение,
`removeChild` не выполнится, и скрытое поле останется в `.lk-root`.
**Исправление:** запомнить `document.activeElement` до копирования, удалять поле в `finally` и
возвращать фокус.

### IN-02: `th scope="col"` у всех заголовочных ячеек

**Файл:** `packages/chat/src/render/TableView.svelte:52`
**Проблема:** `tableHeader` бывает и в первом столбце: схема это разрешает, вставка из Excel или Word
это даёт. Такая ячейка помечается как заголовок столбца, и экранный диктор озвучивает её неверно.
**Исправление:** `scope={r === 0 ? 'col' : 'row'}` (гейт R6 ищет литерал `scope="col"` — поправить и его).

### IN-03: квадратичные регулярки на враждебном буфере

**Файл:** `packages/chat/src/policies/pasteClean.ts:88 (HIDDEN_ROW), 76 (flattenNested inner)`
**Проблема:** если в буфере много незакрытых `<tr style="display:none">` или `<table>`, каждый матч
просматривает строку до конца: O(n²). `oversizedHtmlRefusal` ограничивает только теги
`td`/`th`, а не `tr`/`table`. Веб-страница, скопированная пользователем, может так подвесить
вкладку. Риск ограничен собственным полем ввода, но зависание есть.
**Исправление:** в `oversizedHtmlRefusal` считать ещё теги `<tr` и `<table` (тот же порог) или
ограничить длину HTML до вызова `cleanTables`.

### IN-04: «Копировать таблицу» доступно только по правому щелчку

**Файл:** `packages/chat/src/components/MessageGroup.svelte:141-143`
**Проблема:** меню с клавиатуры (`onMsgKey`) всегда ставит `table: null`, поэтому пункта нет. У
пользователя без мыши остаётся только выделение и Ctrl+C.
**Исправление:** при открытии с клавиатуры брать первую таблицу сообщения (`table: 0`), если в
документе она есть.

### IN-05: перетаскивание вызывает `adaptSlice` по выделению-источнику

**Файл:** `packages/chat/src/editor/extensions/tablePaste.ts:406-412`
**Проблема:** `transformPasted` вызывается и при drop, но `adaptSlice` решает «в таблице ли мы» по
`view.state.selection`, то есть по месту, откуда тащат, а не куда бросают. `cellSafe` применяется
не к тому срезу, и `planTablePaste` для drop не вызывается. Из-за этого таблица, брошенная в
ячейку, отклоняется лимитом `cellContent` без разворачивания в текст, а при перетаскивании из
ячейки наружу заголовки превращаются в абзацы. Документ не портится: его держит `Limits`.
**Исправление:** в `transformPasted` различать вызов по третьему аргументу
(`plain`/`isDrop`, prosemirror-view передаёт `false` при drop) и для drop отдавать срез без
`cellSafe`. Либо добавить `handleDrop` с тем же планом.

### IN-06: правило ввода заголовка в ячейке «съедает» пробел

**Файл:** `packages/chat/src/editor/extensions/limits.ts:119-125`
**Проблема:** `# ` (или `> `, ```` ``` ````) в ячейке запускает input rule. `filterTransaction`
отклоняет транзакцию целиком вместе с введённым пробелом. Пользователь видит «В ячейке таблицы это
недоступно», а пробел не появился.
**Исправление:** отключить блочные input rules, когда курсор в таблице (обернуть `find` правил
heading/blockquote/codeBlock проверкой `isInTable`), чтобы пробел вставлялся обычным текстом.

---

_Проверено: 2026-12-26_
_Ревьюер: Claude (gsd-code-reviewer)_
_Глубина: standard_
