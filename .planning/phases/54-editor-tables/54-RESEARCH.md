# Phase 54: Таблицы в редакторе - Research

**Researched:** 2026-12-26
**Domain:** TipTap 3.35.0 / prosemirror-tables 1.8.5, строгая серверная схема `im_doc.rs`, вставка из буфера, рендер `@trackly/chat`
**Confidence:** HIGH по схеме, командам таблиц и коду репозитория; MEDIUM/LOW по реальному HTML Word/Excel и поведению буфера в WebView

<user_constraints>
## User Constraints (from CONTEXT.md)

### Locked Decisions

### Вставка и управление таблицей (RTE-10…12, RTE-15)
- **D-01:** Новая таблица вставляется кнопкой «Таблица» в группе «Вставка» панели «Aa»; кнопка
  открывает **сетку выбора размера как в Word** (наведение — подпись «3 × 4», щелчок — вставка),
  сетка до 8×8. Таблицы крупнее растят добавлением строк/столбцов.
- **D-02:** Действия с таблицей (строка выше/ниже, столбец слева/справа, удалить строку/столбец,
  объединить/разъединить ячейки, строка заголовков, удалить таблицу) — **в одном меню, которое
  открывается двумя способами**: правым кликом в ячейке и маленькой кнопкой «⋯» у таблицы,
  видимой, пока курсор внутри неё. Облик — токены ДС Link (UI-SPEC Фазы 46), новых паттернов не
  вводить; если нужен новый элемент — показать на живой проверке.
- **D-03:** Новая таблица создаётся **с первой строкой-заголовком** (`tableHeader`: жирный, фон);
  в меню таблицы — переключатель «Строка заголовков» (вкл/выкл). `tableHeader` принимается схемой.
- **D-04:** Клавиши **как в Word**: Tab — следующая ячейка, Shift+Tab — предыдущая; Tab в последней
  ячейке добавляет строку. Enter внутри таблицы — новый абзац в ячейке; отправка из таблицы —
  Ctrl+Enter (то же правило, что в списках и блоке кода, D-19 Фазы 46). `indent.ts` внутри таблицы
  не перехватывает Tab.
- **D-05:** В **компактном поле** (панель «Aa» скрыта) вставка таблицы из буфера и меню таблицы
  (правый клик, «⋯») работают; только кнопка «Таблица» для новой живёт в «Aa». Автоматически
  разворачивать «Aa» не нужно.

### Лимиты (RTE-13, RTE-14)
- **D-06:** Предел одной таблицы: **≤ 20 столбцов, ≤ 100 строк**; **≤ 500 ячеек на сообщение
  суммарно** (по всем таблицам); **≤ 5 таблиц в сообщении**. `colspan` ≤ 20, `rowspan` ≤ 100 —
  естественно следуют из пределов сетки. Общие лимиты документа (20 000 знаков, 256 КБ, 5000 узлов,
  `MAX_DEPTH`, `MAX_MEDIA`) продолжают действовать. Значения — одни на сервере и в зеркале клиента
  (общая фикстура).
- **D-07:** Когда пользователь сам упирается в предел, **пункт меню неактивен с подсказкой**
  («Не больше 20 столбцов»), Tab в последней ячейке при 100 строках строку не добавляет; кнопка
  сетки не предлагает размеров сверх лимита.
- **D-08:** Вставка из Excel/Word **сверх предела не выполняется целиком** с понятным сообщением,
  называющим причину и число (пример: «Таблица слишком большая: 34 столбца, можно не больше 20.
  Приложите её файлом»). Молча ничего не обрезается.

### Вставка из Word/Excel (RTE-14)
- **D-09:** Внутри ячеек сохраняется **то же, что при обычной вставке** (D-07 Фазы 49): начертания,
  списки, ссылки безопасных схем; цвета, заливка, шрифты, ширины, рамки, стили отбрасываются.
  Заголовки h1–h6 и прочие блоки, недопустимые в ячейке, становятся абзацем (в ячейке — только
  абзац, списки, картинка из вложения). Это **пересматривает D-07 Фазы 49** в части таблиц:
  `tablesToRows` больше не разворачивает таблицу в текст (кроме случаев D-12 и Ctrl+Shift+V).
- **D-10:** Объединённые ячейки из Word/Excel **сохраняются, если сетка сходится**; рваная сетка
  выравнивается до прямоугольной добавлением пустых ячеек — на клиенте, до отправки, результат
  виден в поле. Сервер такую нормализацию не делает: он только принимает или отклоняет.
- **D-11:** Полностью пустые **крайние** строки и столбцы обрезаются до проверки предела; пустые
  внутри таблицы остаются.
- **D-12:** Вставка таблицы, когда курсор уже в таблице, **заполняет ячейки начиная с текущей**
  (как в Excel; штатное поведение prosemirror-tables), таблица дорастает в пределах лимита; сверх
  лимита — сообщение по D-08.
- **D-13:** **Ctrl+Z сразу после вставки** таблицы превращает её в текст строками (прежнее
  поведение), второй Ctrl+Z отменяет вставку — по образцу markdown-сокращений (D-08 Фазы 49).
  Ctrl+Shift+V — по-прежнему вставка без форматирования (таблица → текст).

### Показ и старые клиенты (RTE-15, RTE-16)
- **D-14:** Широкая таблица в пузыре сообщения и в поле ввода **прокручивается вбок внутри себя**;
  пузырь не шире ленты; текст в ячейках переносится, у ячейки есть минимальная ширина.
- **D-15:** Превью (сайдбар, цитата ответа, тост, уведомление): если до таблицы есть текст — он;
  иначе текст ячеек через « · »; пустая таблица — «Таблица». Поиск находит текст в ячейках
  (`plain_text`: ячейки разделителем, строки через `\n`).
- **D-16:** Клиент, не знающий узла документа (таблица сейчас, любой новый узел в будущем),
  показывает **внутренний текст узла (если есть) и плашку «Часть сообщения не показана — обновите
  Trackly Link»**. Ничего не исчезает молча. Ветка общая, не специфичная для таблиц.
- **D-17:** Сервер **не фильтрует таблицы по версии клиента**: Link с таблицами выходит одним
  выпуском с сервером (Windows обновится сам), в заметках выпуска — предупреждение для macOS и
  Linux о ручном обновлении. Принятое следствие: уже установленный старый Link до обновления не
  покажет таблицу и заглушку тоже не получит.
- **D-18:** Скопировать таблицу из полученного сообщения можно **обычным выделением + Ctrl+C**
  (рендер — настоящий `<table>`) **и пунктом «Скопировать таблицу»** в контекстном меню при правом
  клике по таблице в сообщении: в буфер кладётся HTML и текст с табуляциями (вставляется в Excel
  сеткой).
- **D-19:** Правка, ревизии, пересылка и цитата сообщения с таблицей — **по общим правилам**;
  таблицу можно добавить и при правке. Открытие сообщения на правку **не меняет сетку** без
  действий пользователя (`fixTables` не должен «чинить» принятый сервером документ) — закрепить
  тестом.

### Перенесено из исследования и прежних фаз (не переспрашивалось)
- `@tiptap/extension-table@3.35.0` точным пином, `prosemirror-tables` транзитивно; `resizable: false`.
- `table` — только прямым ребёнком `doc`, вложенных таблиц нет; в ячейке минимум один блок.
- На проводе у ячейки только `colspan`, `rowspan` (целые ≥ 1); `colwidth`/`align` не принимаются —
  `toWireDoc` убирает `null`-атрибуты из `getJSON()`; пустой `tableRow` (после вертикального
  объединения) законен.
- Серверная проверка: раскладка в матрицу с учётом `rowspan`, отклонение наложений, дыр,
  непрямоугольности, выхода `rowspan` за последнюю строку; лимиты проверяются **до** выделения
  памяти, арифметика checked; документ принимается или отклоняется целиком (D-17…D-21 Фазы 47).
- Rust-валидатор, `docSchema.ts`, `wireDoc.ts` и фикстура меняются одним коммитом; в фикстуре —
  враждебные случаи и реальный вывод команд merge/split; property-тест «всё, что выдаёт редактор
  после merge/split, сервер принимает».

### Claude's Discretion

- Точный текст сообщений и подсказок у предела (в стиле существующих ошибок редактора).
- Разделитель ячеек в `plain_text` (таб или « · ») для поиска — при условии D-15 для превью.
- Что копирует «Скопировать таблицу» при объединённых ячейках в текстовом варианте.
- Положение кнопки «⋯» у таблицы и минимальная ширина ячейки.
- Где фильтровать лимиты в редакторе (`filterTransaction` в `limits.ts` или иначе).

### Deferred Ideas (OUT OF SCOPE)

None — discussion stayed within phase scope. (Ширина столбцов, цвета ячеек, вложенные таблицы —
вне вехи по исследованию FEATURES.md.)

### Reviewed Todos (not folded)
- «Супервизор — фоновая задача может навсегда остаться в статусе running» — совпадение 0.2 по слову, к таблицам не относится.
</user_constraints>

<phase_requirements>
## Phase Requirements

| ID | Описание | Что в исследовании это обеспечивает |
|----|----------|--------------------------------------|
| RTE-10 | Вставка и удаление таблицы | Паттерн 1 (схема), своя команда вставки (штатный `insertTable` режет список), `deleteTable`, strip хвостового абзаца |
| RTE-11 | Строки и столбцы | Штатные команды; фильтр лимитов (ловушка 5) |
| RTE-12 | Объединение и разъединение | Результат спайка: 24 000 случайных шагов без нарушений сетки; пустые `tableRow` законны |
| RTE-13 | Строгая проверка сервера | Паттерн 2 (алгоритм без аллокаций), обход `in_cell`, `empty_doc` |
| RTE-14 | Вставка из Word/Excel | Паттерн 3; ловушки 1, 2, 3, 4 |
| RTE-15 | Tab, все поверхности | Паттерн 4 (клавиши), `DocView` |
| RTE-16 | Заглушка и выпуск | Паттерн 6; заметки в `release-link.yml` и `release.yml` |
</phase_requirements>

## Summary

Команды `prosemirror-tables` 1.8.5 выдают сетку, совместимую со строгой проверкой: спайк прогнал 600 случайных сценариев (вставка строк и столбцов, удаление, merge, split, строка заголовков, переход по ячейкам; 24 000 шагов) через независимый матричный проверяющий и получил ноль нарушений и ноль исключений. Пустой `tableRow` встречается часто (вертикальное объединение) и должен приниматься. `fixTables` при загрузке документа не запускается, только по изменённым таблицам в транзакциях, поэтому принятый сервером документ он не меняет. [VERIFIED: спайк в scratchpad, исходники prosemirror-tables 1.8.5]

Риски лежат не в merge/split, а вокруг них. Штатные расширения TipTap пускают таблицу в список и цитату, `colspan=0/1000` и выход `rowspan` за сетку проходят разбор HTML, вставка в ячейку растит таблицу без предела, а запрет блоков в ячейке через content-выражение **выбрасывает** заголовок или цитату из таблицы и разваливает её. Значит, нужны: свой `doc` content, очистка до разбора HTML, чистая нормализация сетки на клиенте и `filterTransaction` с лимитами. [VERIFIED: спайк]

В коде есть ловушки, не названные в CONTEXT/UI-SPEC: `Composer.onPaste` может принять картинку из буфера Excel как файл и отменить вставку таблицы; `Indent` забирает Tab; `composerKeyAction` при закрытой «Aa» отправит сообщение по Enter внутри таблицы; пустую таблицу сервер отклонит как `empty_doc`; превью строится из `body_text`, по которому нельзя отличить таблицу от текста.

**Primary recommendation:** порядок волн: (1) Rust-валидатор + `docSchema.ts` + `wireDoc.ts` + фикстура одним коммитом, (2) схема редактора и рендер с заглушкой, (3) команды, меню, клавиши, лимиты, (4) вставка и копирование, (5) превью, заметки выпуска, живая проверка.

## Architectural Responsibility Map

| Capability | Primary Tier | Secondary Tier | Rationale |
|------------|-------------|----------------|-----------|
| Проверка сетки и лимитов | API / Backend (`trackly-core`) | Browser (зеркало) | Единственная граница доверия |
| `plain_text`, превью | API / Backend | Browser (зеркало для realtime, цитат, уведомлений) | Клиентскому `body_text` не доверяют |
| Правка таблиц, клавиши, меню | Browser (`@trackly/chat/editor`) | — | Общий пакет для Trackly и Link |
| Очистка и нормализация вставки | Browser (`policies/`) | — | Сервер ничего не нормализует (D-10) |
| Рендер, копирование, заглушка | Browser (`@trackly/chat/render`) | — | — |
| Заметки выпуска | CI workflows | — | RTE-16 |
| БД | — | — | Миграция не нужна: таблица живёт в `body_json` |

## Project Constraints (from CLAUDE.md)

- Репозиторий публичный: в коде, фикстурах, `.planning/` только вымышленные данные. Реальные документы Word/Excel пользователя как фикстуры не коммитить: снять структуру HTML и заменить содержимое и метаданные (в HTML Office есть автор и пути к файлам).
- Стек фиксирован: Rust, Tauri, Svelte 5, SCSS, SQLite. UI только на русском.
- Версии крейтов смотреть в `Cargo.toml`, а не в CLAUDE.md.
- Правки файлов через GSD-процесс.

## Standard Stack

| Library | Version | Purpose | Note |
|---------|---------|---------|------|
| `@tiptap/extension-table` | `3.35.0` (точный пин) | `Table`, `TableRow`, `TableCell`, `TableHeader` | peer: `@tiptap/core`, `@tiptap/pm` ровно 3.35.0 [VERIFIED: npm view] |
| `prosemirror-tables` | 1.8.5, транзитивно | `CellSelection`, `TableMap`, команды | уже есть в `pnpm-lock.yaml` через `@tiptap/pm`; импортировать из `@tiptap/pm/tables` |
| `@tiptap/pm/history` | 3.35.0 | `closeHistory` для D-13 | уже есть |

Добавить в `packages/chat/package.json`: `"@tiptap/extension-table": "3.35.0"`. Новых Rust-крейтов нет. `jsdom` в репозиторий не добавлять: гейты работают на `EditorState` без DOM.

## Package Legitimacy Audit

| Package | Registry | Age | Downloads/нед | Source Repo | slopcheck | Disposition |
|---------|----------|-----|---------------|-------------|-----------|-------------|
| `@tiptap/extension-table` | npm | с 2021-01; 3.35.0 от 2026-11-20 | 18,9 млн | github.com/ueberdosis/tiptap | [OK] | Approved |
| `prosemirror-tables` | npm | с 2017-06 | 43,9 млн | github.com/ProseMirror/prosemirror-tables | [OK] | Approved (транзитивно) |

`scripts.postinstall` у обоих пуст. Удалённых и подозрительных пакетов нет.

## Architecture Patterns

### Поток данных

```
буфер ─> Composer.onPaste (файлы? таблица в HTML => не файлы)
      ─> transformPastedHTML: cleanPastedHtml (colspan/rowspan clamp, h1-6/pre/quote в ячейке -> p)
      ─> transformPasted (Slice): обрезка пустых краёв, выравнивание сетки, лимиты
      ─> handlePaste: отказ с текстом | текст-версия + closeHistory + таблица
      ─> filterTransaction (лимиты, запрет блоков в ячейке) ─> документ
документ ─> toWireDoc (+ validateDoc) ─> im_send/im_edit ─> validate_doc ─> body_json, body_text, FTS
body_json ─> DocView (TableView | unknown-заглушка) ; превью: preview_text(body_json)
```

### Паттерн 1: схема редактора строго внутри серверной

Проверено спайком: вставка таблицы, команды и DOM-обёртка `div.tableWrapper` с этой конфигурацией работают.

```ts
// Document: table НЕ в group 'block', иначе окажется в listItem/blockquote
const Doc = Node.create({ name: 'doc', topNode: true, content: '(block | table)+' });
StarterKit.configure({ document: false, /* прежние опции */ });
Table.extend({ group: '' }).configure({ resizable: false, cellMinWidth: 80 });
const cell = {
  content: '(paragraph | bulletList | orderedList)+',   // image в редакторе inline, живёт в абзаце
  addAttributes() {
    const p = this.parent?.() ?? {};
    return { colspan: p.colspan, rowspan: p.rowspan };  // без colwidth/align
  },
};
TableCell.extend(cell); TableHeader.extend(cell);
```

- Гейт `check-chat-editor-schema` (часть B) сверяет узлы и атрибуты с `Kind::parse`/`allowed_attrs`; без удаления `colwidth`/`align` он покраснеет. Он же проверяет порядок панели «Aa».
- Штатный `insertTable` при курсоре в списке вставил таблицу перед списком и добавил абзац; UI-SPEC §1.3 требует «после блока верхнего уровня» (или замену пустого абзаца), поэтому своя команда: `createTable`-узлы плюс `tr.insert($from.after(1), …)`.
- `View` оставить штатным (`TableView` даёт `div.tableWrapper`).
- `trailingNode` из StarterKit добавляет пустой абзац после последней таблицы при **первой** транзакции, включая смену выделения. Это закрывает требование UI-SPEC «после таблицы можно поставить курсор», но меняет документ: в `toWireDoc` срезать пустые абзацы, идущие в конце сразу после таблицы. Без этого открытие на правку зажжёт «Сохранить» (D-19). [VERIFIED: спайк]

### Паттерн 2: серверная проверка сетки

Значения: `MAX_TABLE_COLS=20`, `MAX_TABLE_ROWS=100`, `MAX_TABLE_CELLS=500`, `MAX_TABLES=5`.

- `Kind::{Table, TableRow, TableCell, TableHeader}`; `table` разрешена только ребёнком `Kind::Doc` (в `is_block` не добавлять).
- `walk` получает флаг `in_cell`: в поддереве ячейки разрешены только `paragraph`, `bulletList`, `orderedList`, `listItem` и inline-узлы. Иначе `heading` внутри `listItem` внутри ячейки пройдёт.
- Атрибуты ячейки: только `colspan`, `rowspan`; отсутствие = 1; `as_int`, `1..=20` и `1..=100`.
- Пустые `content`: у `tableRow` законен, у `table` и ячейки отказ.
- Матрица без аллокаций: число строк проверить до всего, занятость хранить битовой маской.

```rust
// rows.len() уже проверен: 1..=MAX_TABLE_ROWS
let mut occ = [0u32; MAX_TABLE_ROWS];
for (r, row) in rows.iter().enumerate() {
    let mut c = 0usize;
    for (cs, rs) in spans(row) {                 // cs 1..=20, rs 1..=100 проверены
        while c < MAX_TABLE_COLS && occ[r] & (1 << c) != 0 { c += 1; }
        if c + cs > MAX_TABLE_COLS { return err("table_too_wide", ".."); }
        if r + rs > rows.len() { return err("table_rowspan", ".."); }
        let mask = ((1u32 << cs) - 1) << c;
        for y in r..r + rs {
            if occ[y] & mask != 0 { return err("table_overlap", ".."); }
            occ[y] |= mask;
        }
        c += cs;
    }
}
let full = occ[0];
// прямоугольник без дыр: full != 0, full = (1<<W)-1, все строки равны full
```

Площадь `W * rows` прибавлять к счётчику сообщения (`checked_add`) и сравнивать с 500. Расстановка «следующая свободная позиция» совпадает с `computeMap`, поэтому принятый документ не имеет `TableMap.problems`.

`plain_text`: строки таблицы через `\n`, ячейки через `\t`; внутри ячейки `\n` и `\t` заменить пробелом. Проверка пустоты: `blank && !has_media && !has_table` (иначе пустая таблица из D-15 отклоняется). То же в `docSchema.ts`, `plainProjection.ts`; `editorJsonToBody` иначе превратит пустую таблицу в пустое тело.

### Паттерн 3: вставка

1. `cleanPastedHtml` (строковый этап):
   - убрать `tablesToRows` из обычного пути; сохранять `table/tr/td/th`, `colspan`/`rowspan` только как целые, зажатые в `1..101` (превышение остаётся видимым), остальные атрибуты срезать. Сейчас `stripAttributes` срезает и span-атрибуты.
   - внутри таблицы `h1-6`, `pre`, `blockquote` переписать в `<p>` до разбора: content-выражение ячейки этого не делает, а выносит блок наружу и ломает таблицу. [VERIFIED: спайк]
   - вложенную таблицу развернуть в текст.
   - **до** разбора ProseMirror отклонить заведомо огромное (число `<td>`/`<th>`, сумма span): `computeMap` выделяет `width*height`, `colspan=100000` уже стоит ~0,5 с.
2. Чистый модуль `policies/tableGrid.ts` над абстрактными ячейками `{colspan,rowspan,empty,header}`: обрезка пустых краёв (с уменьшением span у объединённых), выравнивание до прямоугольника, подсчёт W/H/площади/числа таблиц, текст отказа. Вызывать из `transformPasted`. Порядок D-11: обрезка, затем лимит.
3. Отдельный plugin `handlePaste` должен стоять **раньше** `tableEditing` (приоритет расширения выше, чем у `Table`):
   - сверх лимита: `return true`, документ не меняется, сообщение в слот под полем;
   - вне таблицы (D-13): транзакция 1 вставляет абзацы с `\t` (строить узлами `schema.text`, HTML-разбор схлопывает табы), транзакция `closeHistory`, транзакция 2 заменяет их таблицей. Проверено: первый undo даёт текст, второй убирает вставку. Без `closeHistory` одна отмена убирает всё.
   - в таблице: штатный `insertCells` растит без предела (30 столбцов в 1×1 прошли), поэтому лимит проверять на результате.
4. Ctrl+Shift+V идёт через `clipboardTextParser`; табы остаются в абзацах. Внутри таблицы `handlePaste` из prosemirror-tables получит текстовый slice и вставит в ячейку: это нормально.

### Паттерн 4: клавиши и лимиты

- `indent.ts`: `if (this.editor.isActive('table')) return false;` в Tab и Shift-Tab (сейчас он вернёт `true` и переход по ячейкам пропадёт). Tab внутри списка в ячейке переходит в следующую ячейку и при стандартном приоритете `Table`, когда `Indent` уступает (проверено спайком; закрепить тестом).
- `composerKeyAction`: добавить `inTable`. Без Ctrl/⌘ Enter в таблице возвращает `continue` независимо от `toolbarOpen`. Это **исключение** из правила G-2 «Enter определяет только панель Aa»; D-04 и UI-SPEC §2.3 требуют именно его. `composerHint` получает тот же признак. Ctrl+Enter уже отправляет.
- Штатный Tab в последней ячейке добавляет строку (проверено). Отклонение по лимиту должно показывать «Не больше 100 строк в таблице».
- `limits.ts`: расширить `LimitReason` (`tableCols`, `tableRows`, `tableCells`, `tables`, `cellContent`) и передавать число; одна функция `docLimitViolation` обслуживает команды, Tab, вставку в ячейки и `mergeRestore`. `limitText` в `composerKeys.ts` расширить.
- Markdown-сокращения `# `, `> `, ` ``` ` в ячейке: content-выражение их не пропустит; проверить тестом, что текст остаётся и таблица не разваливается.
- Правый клик: `Table` уже сохраняет `CellSelection` при contextmenu (`preserveCellSelectionOnContextMenu`).

### Паттерн 5: рендер и копирование

- Отдельный `render/TableView.svelte`: `<div class="wrap"><table><tbody><tr><th scope="col">|<td>`; содержимое ячеек рендерит `DocView` с тем же `ctx` и `root={false}`. `tbody` обязателен. Мета сообщения (float) после таблицы требует `clear`.
- Ленту расширять нельзя: `min-width:0` на цепочке контейнеров пузыря, `overflow-x:auto` на обёртке.
- Копирование: запасной путь для LAN по http — обработчик события `copy` с `clipboardData.setData('text/html')` и `('text/plain')` плюс `execCommand('copy')`; `copyText.ts` сейчас умеет только текст.
- HTML для буфера не собирать конкатенацией в `render/`: гейт `check-chat-render-safety` [R1] запрещает `innerHTML`/`outerHTML`. Делать чистую функцию в `policies/` с экранированием и тестом.

### Паттерн 6: неизвестный узел и превью

- `DocView`: последняя ветка `{:else}` — текст узла (`plainProjection`-логика) и одна плашка на сообщение (признак вычисляет корень).
- Сообщение с неизвестным узлом нельзя открывать на правку: редактор потеряет узел и сохранит документ без него. Отключить «Изменить».
- Превью D-15 нельзя вывести из `body_text` (пользователь может набрать таб сам). Нужна `preview_text(body_json, body_text)` в `trackly-core` и JS-зеркало с общей фикстурой. Дешёвый предфильтр: `body_json.contains("\"table\"")`.
- Места потребления: `im_service.rs` `message_preview` (строки ~313 цитата, ~464 закреп, ~583 сайдбар: там условие «body_text пуст»), `im_ops.rs` ~2106 (`body.chars().take(120)`), клиент `replyPolicy.ts` (`replyLabel`, `quotePreview`), `notifier.svelte.ts` (~276, ~477), `preview.ts`. Как обновляется `lastMessage` по realtime, планировщику проверить по стору бесед.

### Anti-Patterns
- Звать `fixTables` вручную или нормализовать сетку на сервере.
- Оставить `table` в группе `block`.
- Полагаться на content-выражение ячейки как на очистку вставки.
- Выделять матрицу по присланным `colspan`/`rowspan`.

## Don't Hand-Roll

| Problem | Don't Build | Use Instead |
|---------|-------------|-------------|
| merge/split, вставка строк и столбцов, выделение ячеек | свои транзакции | команды `prosemirror-tables` |
| Заполнение ячеек от курсора (D-12) | свой алгоритм | штатный `handlePaste`/`insertCells` + фильтр лимитов |
| Переход по Tab | свой обход | `goToNextCell`, keymap `Table` |
| Undo-группировка | свой стек | `closeHistory` |

## Common Pitfalls

1. **Excel кладёт в буфер картинку.** `Composer.svelte` `onPaste` (`onpastecapture`) при `files.length > 0` делает `preventDefault` и прикладывает файл; исключение только для своей картинки. Правка: в `shouldAcceptPastedFiles` возвращать `false`, если HTML содержит `<table`. Логика кода проверена; что Excel/Word кладут `image/png` вместе с HTML — [ASSUMED], проверить на Windows и macOS.
2. **Особенности HTML Office** [ASSUMED]: `mso-ignore:colspan` у Excel помечает не настоящее объединение, а выход текста за ячейку; скрытая строка `supportMisalignedColumns` (`display:none`), чьи условные комментарии `stripComments` снимает, а саму строку нет. Снять реальный буфер на Windows до фиксации тестов.
3. **Span из HTML не проверяется TipTap:** `colspan="0"`, `colspan="1000"`, `rowspan` за сеткой и рваные строки проходят разбор. [VERIFIED: спайк] Нормализация обязана их исправить.
4. **Атрибуты режутся дважды:** `stripAttributes` (вставка) и `NODE_ATTRS` в `wireDoc.ts` (провод). Оба места.
5. **Таблица растёт мимо кнопок:** вставка в ячейку, Tab, команды меню. Только `filterTransaction` ловит всё.
6. **`toggleHeaderRow` при объединениях** меняет тип ячеек первой строки, включая те, что тянутся вниз: это штатно, сетка не меняется.
7. **`MAX_DEPTH=12`:** `doc>table>row>cell` уже 4 уровня; в ячейке помещаются максимум три уровня списка. Отказ идёт через существующий `limitText('depth')`; добавить кейс в фикстуру.
8. **`mergeRestore`** склеивает два тела; сумма может превысить 5 таблиц или 500 ячеек, и тогда возвращаемое отправленное тело теряется молча (возвращается `current`). Нужен явный путь и тест.
9. **Старые гейты станут красными намеренно:** `check-chat-linkify-editor` кейс P5 («таблица в абзацы») и мутант «таблица не разворачивается»; кейс фикстуры `rj-node-table` остаётся reject (пустой `content`), его переименовать.
10. **`LkMenu.enabled()`** выбирает `[role="menuitem"]:not([disabled])`; с `menuitemcheckbox` и `aria-disabled` селектор и выбор надо поправить.
11. **Выпуск:** `release-link.yml` задаёт `--notes` строкой, `release.yml` использует `generate_release_notes: true`. Предупреждение D-17 добавить в оба (в `release.yml` через `body:`; `check-release-isolation` запрещает там только `link-app`/`link-v`). Номер Link: по памяти проекта стендовая 0.0.14 уже занята, значит следующий не ниже 0.0.15 [ASSUMED], сверить перед сборкой.

## State of the Art

| Old | Current | Impact |
|-----|---------|--------|
| D-07 ф.49: таблица в абзацы с табами | таблица остаётся таблицей | меняются `pasteClean.ts` и его гейт |
| отдельные пакеты `@tiptap/extension-table-row/cell/header` | всё в `@tiptap/extension-table` 3.x | один пакет [VERIFIED: tarball] |

## Assumptions Log

| # | Claim | Section | Risk if Wrong |
|---|-------|---------|---------------|
| A1 | Excel/Word кладут `image/png` рядом с HTML | Pitfall 1 | правка безвредна, если не кладут |
| A2 | `mso-ignore:colspan`, скрытая строка выравнивания | Pitfall 2 | ложные объединения или пустые строки |
| A3 | «500 ячеек» = площадь сетки W×H, а не число узлов ячеек (UI-SPEC §1.1 считает площадь) | Паттерн 2 | расхождение чисел в сообщениях |
| A4 | Следующий номер Link не ниже 0.0.15 | Pitfall 11 | конфликт выпуска |
| A5 | Поведение `ClipboardItem`/`execCommand` с двумя типами в WKWebView и WebView2 | Паттерн 5 | копирование только текстом |

## Open Questions (RESOLVED)

1. **D-13 при вставке внутрь существующей таблицы (D-12).** «Превратить в текст» там неоднозначно. Рекомендация: двухшаговая отмена только вне таблицы, внутри — обычная.
   **RESOLVED → D-22.**
2. **Формулы в скопированной таблице.** Ячейка собеседника вида `=HYPERLINK(...)` при вставке в Excel исполняется как формула. D-18 преобразований не предусматривает. Рекомендация: в модели угроз принять явно или префиксовать апострофом только `text/plain`; решить на plan-checker.
   **RESOLVED → D-23** (экранирование апострофом `=`,`+`,`-`,`@` в text/plain и text/html).
3. **Пустая строка `<tr>` в WebKit/WebView2** может схлопываться по высоте. Сетка не меняется; проверить глазами на живой проверке.
   **RESOLVED → живая проверка (план 54-13).**
4. **Текст плашки в браузере** UI-SPEC оставил на подтверждение живой проверкой.
   **RESOLVED → живая проверка (план 54-13).**

## Environment Availability

| Dependency | Available | Version |
|------------|-----------|---------|
| Node (локально / CI) | да | 24.21.0 / 20 — новые гейты должны работать на Node 20 |
| cargo (локально / CI) | да | 1.92.0 / 1.88 |
| Windows с Word и Excel | не на dev-машине | нужна для реального HTML и живой проверки |

## Validation Architecture

### Test Framework
| Property | Value |
|----------|-------|
| Framework | `cargo test` (suite-бинарники), `ui/scripts/check-*.mjs` с `--selftest`, `svelte-check`, clippy, fmt |
| Quick run | `cargo test -p trackly-core --lib domain::im_doc` и `node ui/scripts/check-chat-doc-parity.mjs` |
| Full suite | команды из «Phase gate» ниже |

### Общий корпус Rust ↔ JS

`proptest` в проекте нет, новых зависимостей не нужно. Схема:
- `scripts/fixtures/chat-doc/cases.json`: ручные враждебные случаи (наложение, дыра, рваная сетка, `rowspan` за концом, `colspan` 0/21/1e9/1.5/строка, 101 строка, 501 ячейка суммарно, 6 таблиц, таблица в ячейке/списке/цитате, heading в списке в ячейке, `colwidth`, `align`, пустая ячейка; ok: пустая строка после merge, пустая таблица, ровно 20×25). Расширить развёртку `gen` под таблицы в обоих читателях и в `im_doc_xss.rs`.
- Новый `scripts/fixtures/chat-doc/table-corpus.json`: выход настоящих команд (merge/split/удаления) с детерминированным seed, пропущенный через `toWireDoc`. Новый гейт `check-chat-table.mjs` на `EditorState` перегенерирует и сравнивает с файлом, плюс прогоняет `validateDoc`; Rust-тест читает тот же файл и требует `validate_doc` ok. Так выполняется «всё, что выдаёт редактор, сервер принимает».

### Phase Requirements → Test Map

| Req | Behavior | Type | Command | Exists |
|-----|----------|------|---------|--------|
| RTE-10..12 | команды дают принимаемые документы | gate + unit | `node ui/scripts/check-chat-table.mjs --selftest && node ui/scripts/check-chat-table.mjs` | Wave 0 |
| RTE-10 | схема ⊆ сервера, порядок кнопок, strip хвостового абзаца, D-19 документ не меняется | gate | `node ui/scripts/check-chat-editor-schema.mjs` | расширить |
| RTE-13 | отказы и лимиты | unit | `cargo test -p trackly-core --lib domain::im_doc` | расширить |
| RTE-13 | отказ мимо редактора на `im_send` | integration | `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test -p trackly-app --test app_server im_doc_xss` | расширить; добавить и edit |
| RTE-13 | паритет зеркала | gate | `node ui/scripts/check-chat-doc-parity.mjs --selftest && node ui/scripts/check-chat-doc-parity.mjs` | расширить мутантами сетки |
| RTE-14 | очистка HTML | gate | `node ui/scripts/check-chat-linkify-editor.mjs` | переписать P5 |
| RTE-14 | `tableGrid.ts`, тексты отказов, файлы-против-таблицы | gate | `check-chat-table.mjs`, `node ui/scripts/check-chat-file-transfer.mjs` | Wave 0 / расширить |
| RTE-15 | Enter/Ctrl+Enter/подсказка | gate | `node ui/scripts/check-chat-send.mjs` | расширить |
| RTE-15 | рендер без HTML-строк; меню «Копировать таблицу» | gate | `check-chat-render-safety.mjs`, `check-chat-menu.mjs` | расширить |
| D-15 | превью Rust и JS | unit + gate | `cargo test -p trackly-core --lib domain::im`; `node ui/scripts/check-chat-preview.mjs` | новая фикстура |
| D-15 | сайдбар/цитата/закреп/поиск по ячейке | integration | `cargo test -p trackly-app --test app_chat` | расширить |
| RTE-16 | ветка неизвестного узла | gate (текст `DocView`) | `check-chat-render-safety.mjs` | расширить |
| RTE-10..16 | DOM: вставка, меню, «⋯», undo, правый клик, прокрутка, Link и браузер | manual | стенд браузера + десктоп Windows/macOS | HUMAN-UAT |

Гейты не видят DOM и рантайм рун: поведение `handlePaste` на реальном буфере, фокус, позиция «⋯» проверяются только вживую. `human_verify_mode: end-of-phase`.

### Sampling Rate
- **Per task commit:** quick run плюс гейт затронутого модуля.
- **Per wave merge** (разные гейты, `lint` не включает `svelte-check`):
  `cargo fmt --all -- --check`; `cargo clippy --workspace --all-targets -- -D warnings`; `pnpm --dir ui svelte-check`; `pnpm --dir ui lint`; `pnpm --dir link-ui lint && pnpm --dir link-ui build && pnpm --dir link-ui svelte-check`.
- **Phase gate:** перечисленное плюс `pnpm --dir ui build` и `TRACKLY_AD_MOCK=1 TRACKLY_SNMP_MOCK=1 cargo test --workspace --no-fail-fast -- --test-threads=1` (один `cargo test` за раз).

### Wave 0 Gaps
- [ ] `ui/scripts/check-chat-table.mjs` (с `--selftest`, подключить в `pnpm lint`; `check-lint-selftest-wiring` это требует)
- [ ] `scripts/fixtures/chat-doc/table-corpus.json` и Rust-тест на него
- [ ] фикстура превью таблиц в `scripts/fixtures/chat-preview/`
- [ ] обезличенные образцы HTML Word/Excel (снимаются на Windows)

## Security Domain

| ASVS | Applies | Control |
|------|---------|---------|
| V2 / V3 | нет | не меняются |
| V4 | без изменений | существующие проверки `im_send`/`im_edit` |
| V5 | да | `validate_doc`: отклонение целиком, лимиты до вычислений |
| V6 | нет | — |

| Threat | STRIDE | Mitigation |
|--------|--------|------------|
| DoS сеткой (`colspan`/`rowspan`/площадь) | DoS | битовая матрица фиксированного размера, checked-арифметика; `MAX_RAW_BYTES`, `MAX_NODES` |
| Дыры/наложения ломают редактор получателя или правку | Tampering | требование прямоугольности |
| XSS через вставку или рендер | Tampering | только текстовые узлы Svelte; `colspan`/`rowspan` числа; whitelist атрибутов |
| Зависание вкладки враждебным буфером | DoS | отклонение до разбора ProseMirror |
| Внедрение формул при копировании в Excel | Tampering | открытый вопрос 2 |
| Молчаливая потеря содержимого старым клиентом | Repudiation | заглушка, запрет правки, заметки выпуска |

## Sources

### Primary (HIGH)
- Исходники `@tiptap/extension-table@3.35.0` и `prosemirror-tables@1.8.5` (npm tarball): схема, keymap, `fixTables`, `computeMap`, `handlePaste`, `insertCells`, merge/split.
- Спайк в scratchpad на Node + jsdom: 24 000 случайных шагов, вставка, Tab, undo, trailing node. Это не WKWebView/WebView2.
- `npm view`, npm downloads API, `slopcheck scan`.
- Код репозитория: `im_doc.rs`, `im_service.rs`, `packages/chat/src/**`, `ui/scripts/check-chat-*.mjs`, `ci-fast.yml`, workflows выпуска.

### Tertiary (LOW)
- Особенности HTML и буфера Office — знания модели, не проверялись (A1, A2, A5).

## Metadata

**Confidence:** Stack HIGH; Architecture HIGH; Pitfalls HIGH (код и спайк), LOW (Office, WebView).
**Research date:** 2026-12-26
**Valid until:** 2027-01-25 (версии запинены).
