# Phase 54: Таблицы в редакторе - Pattern Map

**Mapped:** 2026-12-26
**Источники:** 54-CONTEXT.md (D-01..D-24), 54-RESEARCH.md, 54-UI-SPEC.md

Сокращения путей: `chat/` = `packages/chat/src/`, `core/` = `crates/trackly-core/src/`, `app/` = `crates/trackly-app/`.

## File Classification

| Новый / изменяемый файл | Роль | Поток данных | Ближайший аналог | Совпадение |
|---|---|---|---|---|
| `core/domain/im_doc.rs` | domain validator | transform | он же: `walk`, `Ctx`, `Kind` | exact |
| `chat/doc/docSchema.ts` | зеркало схемы | transform | он же (зеркало `walk`) | exact |
| `chat/doc/wireDoc.ts` | utility | transform | он же: `NODE_ATTRS`, `pickAttrs` | exact |
| `chat/doc/plainProjection.ts` | utility | transform | он же | exact |
| `chat/policies/draftDoc.ts` | policy | transform | он же: `editorJsonToBody`, `mergeRestore` | exact |
| `scripts/fixtures/chat-doc/cases.json` | fixture | batch | он же | exact |
| `scripts/fixtures/chat-doc/table-corpus.json` (новый) | fixture | batch | `chat-doc/cases.json` + Rust-тест `golden_chat_doc_fixture` | role-match |
| `app/tests/im_doc_xss.rs` | test | request-response | он же (`expand`) | exact |
| `core/domain/im.rs` (`preview_text`) | domain | transform | `media_preview` в том же файле | exact |
| `app/src/services/im_service.rs`, `crates/trackly-infra/src/repos/im_ops.rs` | service / repo | CRUD | `message_preview` | exact |
| `scripts/fixtures/chat-preview/` (кейсы таблиц) | fixture | batch | `chat-preview/cases.json` (массив привязан к `media_preview`, лучше отдельный файл) | role-match |
| `chat/policies/preview.ts`, `replyPolicy.ts`, `stores/notifier.svelte.ts` | policy / store | transform | `mediaPreview` | exact |
| `packages/chat/package.json` | config | — | строки `@tiptap/*` `3.35.0` | exact |
| `chat/editor/extensions/table.ts` (новый, имя на усмотрение) | extension | event-driven | `extensions/schema.ts` (`SafeOrderedList`), `extensions/indent.ts` | role-match |
| `chat/editor/extensions/{schema,indent,limits,paste}.ts` | extension | event-driven | они же | exact |
| `chat/policies/pasteClean.ts` | policy | transform | он же | exact |
| `chat/policies/tableGrid.ts` (новый) | policy, чистая | transform | `policies/pasteClean.ts`, `policies/composerKeys.ts` | role-match |
| `chat/policies/fileTransfer.ts` | policy | event-driven | `isOwnImageCopy` / `shouldAcceptPastedFiles` | exact |
| `chat/policies/composerKeys.ts` | policy | event-driven | он же | exact |
| `chat/policies/toolbarModel.ts`, `editor/toolbarCommands.ts`, `editor/Toolbar.svelte` | model / component | event-driven | они же | exact |
| `chat/editor/TableGridPicker.svelte` (новый) | component | event-driven | `editor/FloatingMenu.svelte`, `packages/link-design/src/LkMenu.svelte` | partial |
| `chat/editor/TableHandle.svelte` («⋯», новый) | component | event-driven | `editor/FloatingMenu.svelte` | role-match |
| `chat/policies/tableMenu.ts` (новый) | policy | event-driven | `policies/messageMenu.ts` | exact |
| `chat/editor/Editor.svelte`, `chat/components/Composer.svelte` | component | event-driven | они же | exact |
| `packages/link-design/src/LkMenu.svelte`, `icons.ts` | component | event-driven | они же | exact |
| `chat/render/TableView.svelte` (новый) | component | transform | `render/CodeBlockView.svelte`, `render/DocView.svelte` | role-match |
| `chat/render/DocView.svelte` | component | transform | он же | exact |
| `chat/render/copyText.ts` (или соседний `copyRich`) + `chat/policies/tableCopy.ts` (новый) | utility / policy | file-I/O (буфер) | `render/copyText.ts`; чистая функция как `mediaPreview` | role-match |
| `chat/policies/messageMenu.ts`, `components/MessageContextMenu.svelte`, `components/MessageGroup.svelte` | policy / component | event-driven | пункт `copy` | exact |
| `ui/scripts/check-chat-table.mjs` (новый) | test gate | batch | `check-chat-doc-parity.mjs` (selftest), `check-chat-editor-schema.mjs` (`loadExtensions`) | role-match |
| `ui/scripts/check-chat-{doc-parity,editor-schema,linkify-editor,send,menu,render-safety,preview,file-transfer}.mjs`, `ui/package.json` | gate / config | batch | они же | exact |
| `.github/workflows/release.yml`, `release-link.yml` | config | — | они же | exact |

Миграция БД не нужна.

## Pattern Assignments

### `core/domain/im_doc.rs` (validator)

**Лимиты:** `pub const` с doc-комментарием и ссылкой на решение (стиль `MAX_DEPTH`, `MAX_NODES`, `MAX_MEDIA`). Отказ только через `err(code, message)`.

**Узел:** вариант в `enum Kind`, строка в `Kind::parse`, ветка в `allowed_attrs`:
```rust
let allowed_attrs: &[&str] = match kind {
    Kind::Paragraph => &["textAlign", "indent"],
    ...
    Kind::Image | Kind::Attachment => &["attachmentId"],
    _ => &[],
};
let attrs = attrs_of(obj, allowed_attrs)?;   // null = отсутствие, чужой ключ = отказ
```
Гейт `check-chat-editor-schema` разбирает этот текст регулярками (`readServerSchema`): имя в `Kind::parse` записывать как `"table" => Kind::Table`, атрибуты литералом `Kind::TableCell | Kind::TableHeader => &["colspan", "rowspan"],`.

**Целые:** `as_int` (1, 1.0, 1e0), образец диапазона:
```rust
match as_int(v) {
    Some(i) if (0..=MAX_INDENT).contains(&i) => {}
    _ => return err("bad_indent", "indent вне 0..4"),
}
```

**Дети и проекция** (конец `walk`): `walk` возвращает `(Kind, String)`; состав проверяется таблицей `allowed = match kind {...}`, пустой `content` отклоняется перечнем, склейка:
```rust
let joined = match kind {
    Kind::Paragraph | Kind::Heading | Kind::CodeBlock => parts.concat(),
    _ => parts.join("\n"),
};
```
Для `TableRow` добавить `\t`. Флаг `in_cell` и счётчики таблиц/ячеек класть рядом с `media_nodes` в `struct Ctx` (или параметром `walk`). Сетке нужны `colspan`/`rowspan` детей, а `walk` отдаёт только вид и текст: расширить возвращаемое значение или прочитать атрибуты из уже проверенных `Value`.

**Пустота** (`validate_doc`):
```rust
let blank = plain_text.chars().all(|c| matches!(c, ' ' | '\n' | '\t'));
if blank && !ctx.has_media { return err("empty_doc", "пустое сообщение"); }
```
добавить `&& !has_table`.

`relabel_walk` и `remap_walk` рекурсивно идут по `content`: таблицы проходят без правок, но каждый заново зовёт `validate_doc`.

**Тесты:** `golden_chat_doc_fixture` (`include_str!` + пороги `ok_n >= 45`, `rj_n >= 150`); Rust-тест на `table-corpus.json` писать так же.

### `chat/doc/docSchema.ts`

Самодостаточен: **ни одного import** (гейт грузит его data:-URL). Правки повторяют Rust: `type Kind`, `KINDS`, `BLOCKS` (`table` туда не добавлять), `switch (kind)` для `allowedAttrs`, `walk`, `run()` (проверка `blank && !ctx.hasMedia`). Отказ: `reject('code')`, целые: `asInt`. Коды отказа совпадают с Rust.

Мутанты `check-chat-doc-parity --selftest` требуют, чтобы каждый якорь встречался ровно один раз. Новый код не должен дублировать строки существующих якорей (например `const MAX_DEPTH = 12;`, `ch === '@' || `).

### `chat/doc/wireDoc.ts`, `plainProjection.ts`, `draftDoc.ts`

```ts
const NODE_ATTRS: Readonly<Record<string, readonly string[]>> = {
  doc: [], paragraph: ['textAlign', 'indent'], ... attachment: ['attachmentId'],
};
```
Добавить `table: []`, `tableRow: []`, `tableCell`/`tableHeader: ['colspan','rowspan']`. `pickAttrs` уже снимает `null`. `cleanNode` не пишет пустой `content`, это и даёт законный пустой `tableRow`. Срез хвостового пустого абзаца после таблицы делать в `toWireDoc` на `doc.content` до дописывания чипов `attachment`.

`wireDoc.ts` импортирует только `./docSchema` (гейт переписывает именно этот путь).

`plainProjection.project`: ветка `default` склеивает `\n`; добавить `tableRow` через `\t` и замену `\n`/`\t` внутри ячейки.

`mergeRestore` (`draftDoc.ts:150`) при отказе склейки молча возвращает `current`:
```ts
const r = editorJsonToBody({ type: 'doc', content });
return r.ok ? r.body : current;
```
Для суммы > 5 таблиц / 500 ячеек нужен явный путь и тест. Вызовы: `stores/pending.svelte.ts:454`, `stores/drafts.svelte.ts:496`.

### Расширения редактора: `table.ts`, `schema.ts`, `indent.ts`, `limits.ts`

**Урезание атрибутов** (`schema.ts`):
```ts
const SafeOrderedList = OrderedList.extend({
  addAttributes() { return { start: { default: 1 } }; },
});
```
Всё регистрируется в `buildExtensions({ isRoom })`. Для ячеек и `doc` content см. «Паттерн 1» в RESEARCH.

**Ограничение гейта:** `loadExtensions` идёт по графу импортов от `schema.ts` и падает на относительном импорте вне `editor/extensions/` и `doc/`. Расширения из этого графа не должны импортировать `policies/*` (в том числе `tableGrid.ts`). Логику с policies класть в отдельное расширение, подключаемое в `Editor.svelte` (как `Paste`, `Limits`).

**Клавиши** (`indent.ts`):
```ts
Tab: () => {
  if (this.editor.isActive('listItem')) return false;
  this.editor.commands.indent();
  return true;
},
```
Добавить `isActive('table')` первым условием в Tab и Shift-Tab.

**Лимиты** (`limits.ts`): расширить `LimitReason` и `docLimitViolation`; фильтр уже есть:
```ts
filterTransaction(tr: Transaction): boolean {
  if (!tr.docChanged) return true;
  const reason = docLimitViolation(tr.doc);
  if (reason === null) return true;
  onLimit?.(reason);
  return false;
},
```
Тип `'depth' | 'nodes'` повторён в `Editor.svelte` (проп `onLimit`) и `composerKeys.limitText`: менять все три. Тексты с числом требуют передавать число.

**Команды** объявляются через `declare module '@tiptap/core' { interface Commands<ReturnType> {...} }` + `addCommands` (образец `indent.ts`); так оформить свою вставку таблицы.

### `paste.ts`, `pasteClean.ts`, `tableGrid.ts`

```ts
props: {
  transformPastedHTML(html: string): string {
    return isInternalPaste(html) ? html : cleanPastedHtml(html);
  },
  clipboardTextParser(text, $context) { return textToSlice(text, $context); },
},
```
Внутренняя вставка (`data-pm-slice`) очистку обходит: лимиты для неё держит только `filterTransaction`, а нормализация из `transformPasted` не должна менять уже верную сетку.

`cleanPastedHtml` это конвейер чистых строковых шагов, порядок значим:
```ts
h = stripComments(h); h = dropBlocks(h); h = imagesToLinks(h);
h = tablesToRows(h); h = listParagraphs(h); h = stripAttributes(h);
```
`stripAttributes` оставляет атрибуты только у `<a>`: такую же ветку добавить для `td`/`th` (`colspan`/`rowspan`, только целые). `BLOCK_IN_CELL` и `tablesToRows` пригодятся для текстовой версии D-13 и вложенных таблиц.

`check-chat-linkify-editor`: кейс `P5` (стр. 71-76) и мутант «таблица не разворачивается» с якорем `  h = tablesToRows(h);\n` переписать.

`tableGrid.ts`: чистый модуль без DOM и рун, с шапкой-комментарием о проверяющем гейте, как `composerKeys.ts` и `toolbarModel.ts`. Склонения через `plural(n, ['столбец','столбца','столбцов'])` из `policies/plural.ts`.

### `fileTransfer.ts`

```ts
export function shouldAcceptPastedFiles(args: { fileCount: number; html: string }): boolean {
  if (args.fileCount <= 0) return false;
  return !isOwnImageCopy(args.html);
}
```
Добавить отказ при `<table` в HTML. Вызывающий `Composer.onPaste` не меняется.

### `composerKeys.ts`, `Composer.svelte`, `Editor.svelte`

`composerKeyAction`, порядок веток значим:
```ts
if (e.ctrlKey || e.metaKey) return 'send';
if (ctx.toolbarOpen && !e.shiftKey) return 'continue';
```
`if (ctx.inTable) return 'continue';` ставить после `send`. Shift+Enter в таблице проверить отдельно (ниже есть ветка `splitItem`).

`composerHint`: `if (ctx.suggestOpen) ...` затем новая ветка `inTable`, затем `toolbarOpen`.

`Editor.svelte` уже вычисляет `inList` обходом `sel.depth` в двух местах (`publish()` и `handleKeyDown`); `inTable` добавить там же и в `interface EditorState`. Начальное значение `edState` есть в `Composer.svelte` (~стр. 100).

Сообщение о пределе: слот уже есть.
```svelte
onLimit={(reason) => (limitNote = limitText(reason))}
...
{:else if limitNote}
  <span class="count over" role="status">{limitNote}</span>
```
`limitNote` сбрасывается в `onDoc`.

Стили таблицы в поле: блок `<style>` в `Editor.svelte`, селекторы вида `.host :global(.ProseMirror table)`.

### `toolbarModel.ts`, `toolbarCommands.ts`, `Toolbar.svelte`

```ts
{ id: 'insert', buttons: [
  btn(isMac, 'link', 'Ссылка', { key: 'K', icon: 'link' }),
  btn(isMac, 'code', 'Код', { icon: 'code' }),
  btn(isMac, 'codeBlock', 'Блок кода', { icon: 'code-block' }),
]}
```
Добавить `btn(isMac, 'table', 'Таблица', { menu: true, icon: 'table' })`. Внимание: `Toolbar.click()` сводит любой `menu: true` к `style`/`align`:
```ts
menu = { kind: b.id === 'style' ? 'style' : 'align', anchor: e.currentTarget as HTMLElement };
```
`table` нужна своя ветка (сетка, не `LkMenu`), и в `moreItems()`/`pick()` пункт «Таблица…». Неактивность: `disabled[...]` в `readToolbarState`; кнопка сейчас использует нативный `disabled`, `title` берётся из модели, а UI-SPEC требует `aria-disabled` и `title` с причиной.

Нажатие не уводит выделение: `onmousedown={keep}` (`e.preventDefault()`). Выбор из меню: `menu = null; void tick().then(() => runToolbarCommand(...))`.

### `TableGridPicker.svelte`, `TableHandle.svelte`

Образец `FloatingMenu.svelte`: пропсы `{ editor, rev, ... }`, позиция в `$derived.by` с `void rev`, `ed.view.coordsAtPos`, `use:mountInIsland`, `position: fixed`, `z-index: 55`, кнопка 32×32, `onmousedown={keep}`, подписка `ed.on('focus'/'blur')` с отпиской в возврате `$effect`.
Закрытие всплывающего окна сетки (Esc, клик вне, blur окна, возврат фокуса) копировать из `LkMenu.svelte` (`onDocDown`, `close`, `prev.focus`). Горизонтальная прокрутка таблицы не меняет `rev`: для «⋯» нужен свой слушатель `scroll`/`ResizeObserver` (образец `ResizeObserver` в `Toolbar.svelte`).

### `LkMenu.svelte`, `tableMenu.ts`, `icons.ts`

`LkMenuItem` расширяется полями `hint?`, `checked?` (у интерфейса у каждого поля doc-комментарий). Ломающееся место:
```ts
el.querySelectorAll<HTMLElement>('[role="menuitem"]:not([disabled])')
```
нужно включить `menuitemcheckbox`; пункт с `hint` получает `aria-disabled` (остаётся в обходе), и `onclick` обязан его игнорировать. Стиль `.item:disabled { opacity: 0.45 }` не должен гасить подсказку. Остальные потребители `LkMenu` должны работать без изменений.

`tableMenu.ts`: чистая функция ctx -> пункты, по образцу `messageMenuItems` (`items.push({ id, label, danger: true, separatorBefore: true })`).

Иконка: `table: [p('M3.5 4.5h13v11h-13zM3.5 8.5h13M3.5 12h13M8 4.5v11M12.5 4.5v11')]` рядом с `code-block`; `check`, `more`, `trash`, `info` уже есть.

### `render/DocView.svelte`, `render/TableView.svelte`

Ветвление по `kind` цепочкой `{#if}`; дети через сниппет:
```svelte
{#snippet kids()}
  {#each children as c, i (i)}
    <DocView node={c} ctx={childCtx} root={false} linkText={runs[i]} />
  {/each}
{/snippet}
...
{:else if kind === 'codeBlock'}
  <CodeBlockView text={plain(node)} />
```
Добавить ветку `table` и последнюю `{:else}` (D-16; сейчас её нет, неизвестный узел молча исчезает). `onlyFewEmoji` и `mediaIds` уже рекурсивны. Для Link/браузера выбор текста плашки по хосту: `getChatHost()` (`host.ts`), признака «это Link» в `ChatHost` нет, его надо добавить или вывести из имеющихся свойств.

Обёртка с прокруткой: `CodeBlockView.svelte` (`margin: 4px 0; overflow-x: auto`). Стили соседства блоков через `.doc :global(...)`.

Гейт `check-chat-render-safety`: [R1] без `{@html}`/`innerHTML`/`outerHTML`; [R2]/[R4] анализируют порядок веток ссылки в `DocView` — не переставлять `{:else}` внутри `marked`.

Сообщение с неизвестным узлом нельзя править: условие рядом с `isEditable` в `policies/editPolicy.ts` (вызов в `messageMenu.ts`).

### Копирование таблицы

`copyText.ts`: сначала `navigator.clipboard`, затем запасной путь через элемент внутри `.lk-root`:
```ts
const parent = host?.closest('.lk-root') ?? host;
if (!parent) return false;
parent.appendChild(ta); ta.select();
const ok = document.execCommand('copy');
```
Для двух типов повторить структуру (`ClipboardItem`, запасной путь через событие `copy`). HTML и текст с табуляциями собирать чистой функцией в `policies/tableCopy.ts` с экранированием и апострофом по D-23.

`messageMenu.ts`: добавить `'copyTable'` в `MessageMenuId`, `hasTable` в `MessageMenuCtx`, пункт сразу после `copy` в обеих функциях (`messageMenuItems` и `foreignMenuItems`).

`MessageGroup.svelte`: `copyTable` добавить в `storeMenuHandlers` и `foreignMenuHandlers` (пункт без обработчика отфильтруется); таблицу под курсором запомнить в `openAt` (`e.target.closest('table')`), как там уже хранится `menu.el`. Ошибка: `showChatToast('error', ...)`.

`MessageContextMenu.svelte`: в чужой ленте без связи всё кроме `copy` неактивно:
```ts
.map((i) => ({ ...i, disabled: foreign && foreignDisabled && i.id !== 'copy' }));
```
`copyTable` тоже локален, включить в исключение.

### Превью (D-15)

`core/domain/im.rs::media_preview` — образец «правило в Rust, зеркало в JS (`preview.ts::mediaPreview`), общая фикстура, гейт `check-chat-preview`».

`im_service.rs`:
```rust
fn message_preview(body_text: &str, atts: &[ImMessageAttachmentDto]) -> String {
    let t = first_line_preview(body_text);
    if !t.is_empty() { return t; }
    ...
```
Вызовы: строки ~313 (цитата), ~464 (закреп), ~583 (сайдбар, только при пустом `body_text` — для таблиц условие недостаточно). `im_ops.rs:2106` берёт `body.chars().take(120)` из SQL (колонку `body_json` придётся добавить в SELECT). В строках репозитория `body_json` уже есть (`im_sqlite.rs:56`).

Клиент: `replyPolicy.ts` (`replyLabel`, `quotePreview`), `notifier.svelte.ts:276,477` (`m.bodyText`), `preview.ts::previewLine`. `PreviewConv.lastMessage` не содержит `bodyJson`; присваиваний `lastMessage` в сторах grep не нашёл, значит, вероятно, строка приходит с сервера (проверить при планировании).

### Гейт `check-chat-table.mjs`

Шапка-комментарий с Usage, `parseArgs` с `--impl=`/`--selftest`, `fail()` с `TAG`, транспиляция через `typescript`; загрузка расширений по образцу `loadExtensions` (tmp-каталог внутри `packages/chat`, чтобы резолвились `@tiptap/*`). Selftest:
```js
const count = src.split(m.anchor).length - 1;
if (count !== 1) { /* якорь обязан быть уникальным */ }
...
if (r.status === 0) { /* мутант НЕ покраснил гейт: провал */ }
```
В `ui/package.json` `lint` добавить и `--selftest`, и обычный прогон (`check-lint-selftest-wiring`). Node 20: локально 24, CI 20.

Фикстура `cases.json`: кейс `rj-node-table` (стр. 1027) остаётся reject, переименовать. Развёртка `gen` живёт в трёх местах: `im_doc.rs::tests::expand`, `app/tests/im_doc_xss.rs::expand`, `check-chat-doc-parity.mjs::expand`; новый вид `gen` добавлять во все три.

### Выпуск

`release-link.yml:463`: `--notes "Сборки Trackly Link ${VERSION}: ..."` (строка). `release.yml:63`: `generate_release_notes: true`, добавить `body:` рядом.

## Shared Patterns

| Паттерн | Источник | Применить к |
|---|---|---|
| Rust + JS-зеркало + фикстура одним коммитом | `im_doc.rs`, `docSchema.ts`, `cases.json` | схема, лимиты, превью |
| Правила без рун и DOM в `policies/`, проверяются гейтом | `composerKeys.ts`, `messageMenu.ts` | `tableGrid`, `tableMenu`, `tableCopy`, превью |
| Всплывающие элементы переносятся в `.lk-root` | `link-design/src/portal.ts` (`mountInIsland`) | сетка, «⋯», меню |
| Только токены `--lk-*`, без литералов цвета | `LkMenu.svelte`, `FloatingMenu.svelte` | все новые стили |
| Editor в `$state.raw`, пересчёт по `rev`; без записей в сторы из `$effect` | `Editor.svelte` | «⋯», меню, сетка |
| В тестах только вымышленные данные (репозиторий публичный) | `cases.json` | фикстуры, образцы HTML Office |

## No Analog Found

| Файл / часть | Причина | Откуда брать |
|---|---|---|
| Матричная проверка сетки (Rust и JS) | геометрических проверок в валидаторе нет | RESEARCH «Паттерн 2» |
| Сетка выбора 8×8 (`role="grid"`, стрелки) | есть только линейные меню; `EmojiPicker.svelte` не читался | UI-SPEC §1.2 |
| Плагин `handlePaste` с `closeHistory` (D-13) | двухшаговой вставки в коде расширений не читалось; markdown-отмена штатная у TipTap | RESEARCH «Паттерн 3» |
| Копирование `text/html` + `text/plain` | `copyText` умеет только текст | RESEARCH «Паттерн 5», UI-SPEC §5.2 |

## Metadata

**Область поиска:** `core/domain`, `app/src/services`, `app/tests`, `trackly-infra/src/repos`, `packages/chat/src`, `packages/link-design/src`, `ui/scripts`, `scripts/fixtures`, `.github/workflows`.
**Проверка `cargo test`:** suite интеграционных тестов чата — `--test app_chat` (`app/tests/suites/chat.rs`).
