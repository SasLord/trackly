#!/usr/bin/env node
// [check-chat-table] Гейт таблиц редактора чата (Phase 54, RTE-11..13, D-06, D-07, D-19, D-24).
//
// Пределы редактора не защита (сервер проверяет сам), но без них пользователь собрал бы таблицу,
// которую нельзя отправить. Гейт ИСПОЛНЯЮЩИЙ: поднимает настоящий редактор без DOM
// (`element: null`) со всеми расширениями схемы и `Limits` и проверяет, что:
//   - таблица не растёт сверх 20 столбцов, 100 строк, 500 ячеек площади и 5 таблиц;
//   - внутри ячейки на любой глубине не появляется то, чего сервер не принимает;
//   - разъединение и удаления на границе проходят;
//   - четыре константы пределов равны в limits.ts, docSchema.ts и im_doc.rs;
//   - всё, что выдают команды строк, столбцов, объединения и разъединения, принимает зеркало
//     сервера, а выборка этих документов лежит в scripts/fixtures/chat-doc/table-corpus.json (её же
//     читает Rust-тест `golden_table_corpus`);
//   - меню таблицы (`policies/tableMenu.ts`) даёт десять пунктов UI-SPEC §3 в заданном порядке,
//     с разделителями, подсказками неактивных и состоянием «Строка заголовков» (D-02, D-07);
//   - действия меню (`editor/tableActions.ts`): «Строка заголовков» переключает ровно первую
//     строку при любой форме таблицы, после удалений курсор в соседней ячейке или в абзаце на
//     месте таблицы, правый клик не сбрасывает выделение ячеек;
//   - открытие документа из корпуса на правку не меняет сетку (D-19);
//   - сетка вставки (`policies/tableGrid.ts`): выравнивание, обрезка пустых краёв до проверки
//     предела, тексты отказа UI-SPEC §6 и грубый потолок по сырому HTML (D-08, D-10, D-11, D-24);
//   - вставка (`editor/extensions/tablePaste.ts` и `paste.ts`): настоящие transformPasted и
//     handlePaste на редакторе с историей — двухшаговая отмена, заполнение ячеек, смешанные
//     срезы, отказ целиком (D-08, D-12, D-13, D-22). Разбор HTML не исполняется: нужен DOM;
//   - плейсхолдер (`policies/placeholder.ts`) виден только в документе из одного пустого абзаца, и
//     `Editor.svelte` берёт видимость из этого правила, а не из `ed.isEmpty`.
//
// Usage:
//   node scripts/check-chat-table.mjs              # проверить репозиторий
//   node scripts/check-chat-table.mjs --write      # перегенерировать корпус
//   node scripts/check-chat-table.mjs --selftest   # мутанты limits.ts, констант и корпуса краснят гейт
//   --ext-dir=<path>     # проверить копию каталога packages/chat/src/editor/extensions
//   --doc-schema=<path>  # константы взять из копии docSchema.ts
//   --im-doc=<path>      # константы взять из копии im_doc.rs
//   --corpus=<path>      # сверять копию корпуса
//   --menu-impl=<path>   # меню взять из копии tableMenu.ts
//   --actions-impl=<path> # действия взять из копии tableActions.ts
//   --grid-impl=<path>   # сетку вставки взять из копии tableGrid.ts
//   --placeholder-impl=<path> # правило плейсхолдера взять из копии placeholder.ts
//   --editor-src=<path>  # подключение правила проверить по копии Editor.svelte
//
// Node 20-совместимо: TS снимается через `typescript`, модули пишутся во временный каталог
// внутри packages/chat (чтобы разрешались голые импорты `@tiptap/*`).

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { createRequire } from 'node:module';
import { spawnSync } from 'node:child_process';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, '../..');
const CHAT_ROOT = path.join(REPO_ROOT, 'packages/chat');
const DOC_DIR = path.join(CHAT_ROOT, 'src/doc');
const EXT_DIR = path.join(CHAT_ROOT, 'src/editor/extensions');
const DOC_SCHEMA = path.join(DOC_DIR, 'docSchema.ts');
const IM_DOC = path.join(REPO_ROOT, 'crates/trackly-core/src/domain/im_doc.rs');
const TAG = '[check-chat-table]';
const TABLE_MENU = path.join(CHAT_ROOT, 'src/policies/tableMenu.ts');
const TABLE_ACTIONS = path.join(CHAT_ROOT, 'src/editor/tableActions.ts');
const TABLE_GRID = path.join(CHAT_ROOT, 'src/policies/tableGrid.ts');
const PLACEHOLDER = path.join(CHAT_ROOT, 'src/policies/placeholder.ts');
const EDITOR = path.join(CHAT_ROOT, 'src/editor/Editor.svelte');
const CORPUS = path.join(REPO_ROOT, 'scripts/fixtures/chat-doc/table-corpus.json');
const SEED = 54;
const SCENARIOS = 600;
const CORPUS_SIZE = 50;
const LIMIT_NAMES = ['MAX_TABLE_COLS', 'MAX_TABLE_ROWS', 'MAX_TABLE_CELLS', 'MAX_TABLES'];

function parseArgs(argv) {
  const args = {
    extDir: EXT_DIR,
    docSchema: DOC_SCHEMA,
    imDoc: IM_DOC,
    corpus: CORPUS,
    menuImpl: TABLE_MENU,
    actionsImpl: TABLE_ACTIONS,
    gridImpl: TABLE_GRID,
    placeholderImpl: PLACEHOLDER,
    editorSrc: EDITOR,
  };
  const paths = {
    '--menu-impl=': 'menuImpl',
    '--actions-impl=': 'actionsImpl',
    '--grid-impl=': 'gridImpl',
    '--placeholder-impl=': 'placeholderImpl',
    '--editor-src=': 'editorSrc',
    '--ext-dir=': 'extDir',
    '--doc-schema=': 'docSchema',
    '--im-doc=': 'imDoc',
    '--corpus=': 'corpus',
  };
  for (const arg of argv) {
    if (arg === '--selftest') args.selftest = true;
    else if (arg === '--write') args.write = true;
    else {
      const flag = Object.keys(paths).find((f) => arg.startsWith(f));
      if (flag) args[paths[flag]] = path.resolve(process.cwd(), arg.slice(flag.length));
      else fail(`неизвестный аргумент ${arg}`);
    }
  }
  return args;
}

function fail(msg) {
  console.error(`${TAG} FAIL — ${msg}`);
  process.exit(1);
}

function read(file) {
  try {
    return fs.readFileSync(file, 'utf8');
  } catch {
    return fail(`не удалось прочитать ${file}`);
  }
}

// ---------------------------------------------------------------- загрузка модулей

function transpile(tsSource, label) {
  const require = createRequire(import.meta.url);
  let ts;
  try {
    ts = require('typescript');
  } catch {
    fail(
      'не разрешается пакет `typescript` (devDependency ui/package.json); запусти `pnpm install`.',
    );
  }
  return ts.transpileModule(tsSource, {
    compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext },
    fileName: label,
    reportDiagnostics: false,
  }).outputText;
}

/** Схема редактора, `Limits`, `toWireDoc` и `validateDoc` — по графу относительных импортов. */
async function loadModules({ extDir, menuImpl, actionsImpl, gridImpl, placeholderImpl }) {
  const dir = fs.mkdtempSync(path.join(CHAT_ROOT, `.gate-tmp-${process.pid}-`));
  try {
    const rewrite = (js) => js.replace(/(from\s+['"])(\.{1,2}\/[^'"]+)(['"])/g, '$1$2.mjs$3');
    const overrides = {
      'policies/tableMenu': menuImpl,
      'policies/tableGrid': gridImpl,
      'editor/tableActions': actionsImpl,
      'policies/placeholder': placeholderImpl,
    };
    const toSrc = (logical) => {
      if (overrides[logical]) return overrides[logical].replace(/\.ts$/, '');
      if (logical.startsWith('editor/extensions/'))
        return path.join(extDir, logical.slice('editor/extensions/'.length));
      return path.join(CHAT_ROOT, 'src', logical);
    };
    const queue = ['editor/extensions/schema', 'editor/extensions/limits', 'doc/wireDoc'];
    queue.push('editor/extensions/paste', 'editor/extensions/tablePaste');
    queue.push('editor/extensions/linkify');
    queue.push('policies/tableMenu', 'editor/tableActions', 'policies/tableGrid');
    queue.push('policies/placeholder');
    const done = new Set();
    while (queue.length > 0) {
      const logical = queue.pop();
      if (done.has(logical)) continue;
      done.add(logical);
      const text = read(`${toSrc(logical)}.ts`);
      const out = path.join(dir, `${logical}.mjs`);
      fs.mkdirSync(path.dirname(out), { recursive: true });
      fs.writeFileSync(out, rewrite(transpile(text, path.basename(logical))));
      for (const m of text.matchAll(/from\s+['"](\.{1,2}\/[^'"]+)['"]/g))
        queue.push(path.posix.join(path.posix.dirname(logical), m[1]));
    }
    fs.writeFileSync(
      path.join(dir, 'core.mjs'),
      [
        "export { Editor } from '@tiptap/core';",
        "export { Plugin, TextSelection } from '@tiptap/pm/state';",
        "export { Fragment, Slice } from '@tiptap/pm/model';",
        "export { undoDepth } from '@tiptap/pm/history';",
        "export { CellSelection, TableMap } from '@tiptap/pm/tables';",
        '',
      ].join('\n'),
    );
    const imp = (p) => import(pathToFileURL(path.join(dir, p)).href);
    const [
      schema,
      limits,
      wire,
      docSchema,
      core,
      menu,
      actions,
      grid,
      paste,
      tablePaste,
      linkify,
      ph,
    ] = await Promise.all(
      [
        'editor/extensions/schema.mjs',
        'editor/extensions/limits.mjs',
        'doc/wireDoc.mjs',
        'doc/docSchema.mjs',
        'core.mjs',
        'policies/tableMenu.mjs',
        'editor/tableActions.mjs',
        'policies/tableGrid.mjs',
        'editor/extensions/paste.mjs',
        'editor/extensions/tablePaste.mjs',
        'editor/extensions/linkify.mjs',
        'policies/placeholder.mjs',
      ].map(imp),
    );
    return {
      ...core,
      buildExtensions: schema.buildExtensions,
      Limits: limits.Limits,
      docLimitViolation: limits.docLimitViolation,
      tableStats: limits.tableStats,
      toWireDoc: wire.toWireDoc,
      validateDoc: docSchema.validateDoc,
      tableMenuItems: menu.tableMenuItems,
      actions,
      grid,
      Paste: paste.Paste,
      TablePaste: tablePaste.TablePaste,
      Linkify: linkify.Linkify,
      showPlaceholder: ph.showPlaceholder,
    };
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

// ---------------------------------------------------------------- построение документов

const emptyP = { type: 'paragraph' };
const para = (text) => ({ type: 'paragraph', content: [{ type: 'text', text }] });
const doc = (...content) => ({ type: 'doc', content });
const cell = (attrs, ...content) => ({
  type: 'tableCell',
  ...(attrs ? { attrs } : {}),
  content: content.length > 0 ? content : [emptyP],
});
const table = (rows, cols) => ({
  type: 'table',
  content: Array.from({ length: rows }, () => ({
    type: 'tableRow',
    content: Array.from({ length: cols }, () => cell()),
  })),
});
/** Таблица 1×1, в ячейке список из одного пункта. */
const listInCell = () =>
  doc({
    type: 'table',
    content: [
      {
        type: 'tableRow',
        content: [
          cell(null, {
            type: 'bulletList',
            content: [{ type: 'listItem', content: [para('пункт')] }],
          }),
        ],
      },
    ],
  });

/** Редактор без DOM; `log` копит причины отказов и число событий изменения. */
function makeEditor(m, content) {
  // В Node 20 (CI) нет `navigator`, а keymap ядра TipTap спрашивает у него платформу.
  if (!globalThis.navigator) globalThis.navigator = { platform: '', userAgent: '' };
  const log = { reasons: [], updates: 0 };
  const ed = new m.Editor({
    element: null,
    extensions: [
      ...m.buildExtensions({ isRoom: true }),
      m.Limits.configure({ onLimit: (r) => log.reasons.push(r) }),
    ],
    content,
    onUpdate: () => {
      log.updates += 1;
    },
  });
  // Без DOM редактор не подключает плагины (это делается при монтировании): без этой строки не
  // работали бы ни `filterTransaction`, ни tableEditing, ни TrailingNode.
  ed.view.updateState(ed.state.reconfigure({ plugins: ed.extensionManager.plugins }));
  return { ed, log };
}

/** Позиции всех узлов заданных типов. */
function positions(ed, ...names) {
  const found = [];
  ed.state.doc.descendants((node, pos) => {
    if (names.includes(node.type.name)) found.push(pos);
    return true;
  });
  return found;
}

const cellPositions = (ed) => positions(ed, 'tableCell', 'tableHeader');

/** Курсор в конце первого текстового блока n-й ячейки (отрицательное n — с конца). */
function caretInCell(m, ed, n) {
  const all = cellPositions(ed);
  const at = all.at(n);
  const $from = ed.state.doc.resolve(at + 1);
  const sel = m.TextSelection.findFrom($from, 1, true);
  ed.view.dispatch(ed.state.tr.setSelection(sel));
}

function pressTab(ed) {
  const event = {
    key: 'Tab',
    keyCode: 9,
    shiftKey: false,
    ctrlKey: false,
    altKey: false,
    metaKey: false,
    preventDefault() {},
  };
  const view = {
    get state() {
      return ed.state;
    },
    dispatch: (tr) => ed.view.dispatch(tr),
    endOfTextblock: () => false,
    composing: false,
  };
  return ed.extensionManager.plugins.some((pl) => pl.props.handleKeyDown?.call(pl, view, event));
}

// ---------------------------------------------------------------- пределы

/**
 * Один сценарий: `act` над документом `content`. С `reason` транзакция обязана быть отклонена
 * с этой причиной и не изменить документ; без него — пройти и изменить.
 */
function expectEdit(m, bad, { id, content, act, reason }) {
  let ed;
  try {
    const made = makeEditor(m, content);
    ed = made.ed;
    const { log } = made;
    // Первый курсорный шаг даёт TrailingNode дописать абзац до замера.
    ed.view.dispatch(ed.state.tr.setSelection(ed.state.selection));
    let before;
    act(ed, () => {
      before = ed.state.doc;
      log.reasons.length = 0;
      log.updates = 0;
    });
    if (before === undefined) throw new Error('сценарий не отметил начало действия');
    const changed = !ed.state.doc.eq(before);
    if (reason) {
      if (changed) bad.push(`${id}: документ изменился`);
      if (log.updates !== 0) bad.push(`${id}: ушло событие изменения (подсказка сотрётся)`);
      if (log.reasons.join(',') !== reason)
        bad.push(`${id}: причины «${log.reasons.join(',')}», ожидали «${reason}»`);
    } else {
      if (!changed) bad.push(`${id}: документ не изменился`);
      if (log.reasons.length > 0) bad.push(`${id}: отклонено (${log.reasons.join(',')})`);
    }
  } catch (e) {
    bad.push(`${id}: исключение ${e.message}`);
  } finally {
    ed?.destroy();
  }
}

/** Действие командой над курсором в ячейке `n`. */
const inCell = (m, n, command) => (ed, mark) => {
  caretInCell(m, ed, n);
  mark();
  command(ed);
};

/** Узел `json` вставляется в пункт списка внутри ячейки прямой транзакцией. */
const intoListItem = (json) => (ed, mark) => {
  const [item] = positions(ed, 'listItem');
  const at = item + ed.state.doc.nodeAt(item).nodeSize - 1;
  mark();
  ed.view.dispatch(ed.state.tr.insert(at, ed.schema.nodeFromJSON(json)));
};

function checkLimits(m) {
  const bad = [];
  const run = (c) => expectEdit(m, bad, c);

  run({
    id: '21-й столбец',
    content: doc(table(2, 20)),
    act: inCell(m, 0, (ed) => ed.commands.addColumnAfter()),
    reason: 'tableCols',
  });
  run({
    id: '20-й столбец',
    content: doc(table(2, 19)),
    act: inCell(m, 0, (ed) => ed.commands.addColumnAfter()),
  });
  run({
    id: '101-я строка',
    content: doc(table(100, 1)),
    act: inCell(m, 0, (ed) => ed.commands.addRowAfter()),
    reason: 'tableRows',
  });
  run({
    id: '100-я строка',
    content: doc(table(99, 1)),
    act: inCell(m, 0, (ed) => ed.commands.addRowAfter()),
  });
  run({
    id: 'площадь выше 500 столбцом',
    content: doc(table(100, 5)),
    act: inCell(m, 0, (ed) => ed.commands.addColumnAfter()),
    reason: 'tableCells',
  });
  run({
    id: 'площадь выше 500 строкой во второй таблице',
    content: doc(table(24, 20), para('x'), table(1, 20)),
    act: inCell(m, -1, (ed) => ed.commands.addRowAfter()),
    reason: 'tableCells',
  });
  run({
    id: 'шестая таблица',
    content: doc(...Array.from({ length: 5 }, () => table(1, 1)), para('x')),
    act: (ed, mark) => {
      ed.commands.focus('end');
      ed.view.dispatch(ed.state.tr.setSelection(m.TextSelection.atEnd(ed.state.doc)));
      mark();
      ed.commands.insertChatTable({ cols: 2, rows: 2 });
    },
    reason: 'tables',
  });
  run({
    id: 'вставка таблицы с непомерным colspan',
    content: doc(para('x')),
    act: (ed, mark) => {
      const huge = {
        type: 'table',
        content: [{ type: 'tableRow', content: [cell({ colspan: 1000000 })] }],
      };
      mark();
      ed.view.dispatch(ed.state.tr.insert(0, ed.schema.nodeFromJSON(huge)));
    },
    reason: 'tableCols',
  });

  // ------------------------------------------------ запрещённое в ячейке
  const forbidden = {
    heading: { type: 'heading', attrs: { level: 2 }, content: [{ type: 'text', text: 'x' }] },
    blockquote: { type: 'blockquote', content: [para('x')] },
    codeBlock: { type: 'codeBlock', content: [{ type: 'text', text: 'x' }] },
    attachment: { type: 'attachment', attrs: { attachmentId: 7 } },
  };
  for (const [name, json] of Object.entries(forbidden)) {
    run({
      id: `${name} в списке ячейки`,
      content: listInCell(),
      act: intoListItem(json),
      reason: 'cellContent',
    });
  }
  const commands = {
    toggleHeading: (ed) => ed.commands.toggleHeading({ level: 2 }),
    toggleBlockquote: (ed) => ed.commands.toggleBlockquote(),
    toggleCodeBlock: (ed) => ed.commands.toggleCodeBlock(),
  };
  // Команда над вторым абзацем пункта: первый абзац пункта схема не даёт сменить.
  const twoInItem = listInCell();
  twoInItem.content[0].content[0].content[0].content[0].content[0].content.push(para('второй'));
  for (const [name, command] of Object.entries(commands)) {
    run({
      id: `команда ${name} в списке ячейки`,
      content: twoInItem,
      act: (ed, mark) => {
        const paragraphs = positions(ed, 'paragraph');
        const at = paragraphs[1] + 1;
        ed.view.dispatch(ed.state.tr.setSelection(m.TextSelection.create(ed.state.doc, at)));
        mark();
        command(ed);
      },
      reason: 'cellContent',
    });
  }
  run({
    id: 'картинка в абзаце списка ячейки',
    content: listInCell(),
    act: (ed, mark) => {
      caretInCell(m, ed, 0);
      mark();
      ed.commands.insertContent({ type: 'image', attrs: { attachmentId: 9 } });
    },
  });
  {
    // Вложенную таблицу не пускает сама схема; предел проверяется на собранном в обход неё узле.
    const { ed } = makeEditor(m, doc(table(1, 1)));
    const { schema } = ed;
    const inner = schema.nodeFromJSON(table(1, 1));
    const td = schema.nodes.tableCell.create(null, inner);
    const outer = schema.nodes.table.create(null, schema.nodes.tableRow.create(null, td));
    const got = m.docLimitViolation(schema.nodes.doc.create(null, outer));
    if (got !== 'cellContent') bad.push(`таблица в ячейке: причина «${got}»`);
    ed.destroy();
  }

  // ------------------------------------------------ на границе всё, что уменьшает, проходит
  const merged = doc({
    type: 'table',
    content: [
      { type: 'tableRow', content: [cell({ colspan: 20, rowspan: 2 })] },
      { type: 'tableRow', content: [] },
      ...table(23, 20).content,
    ],
  });
  run({
    id: 'splitCell при площади 500',
    content: merged,
    act: inCell(m, 0, (ed) => ed.commands.splitCell()),
  });
  run({
    id: 'deleteRow при 100 строках',
    content: doc(table(100, 5)),
    act: inCell(m, 0, (ed) => ed.commands.deleteRow()),
  });
  run({
    id: 'deleteColumn при 20 столбцах',
    content: doc(table(25, 20)),
    act: inCell(m, 0, (ed) => ed.commands.deleteColumn()),
  });
  run({
    id: 'deleteTable при 5 таблицах',
    content: doc(...Array.from({ length: 5 }, () => table(1, 1))),
    act: inCell(m, 0, (ed) => ed.commands.deleteTable()),
  });

  // ------------------------------------------------ Tab в последней ячейке (D-07)
  run({
    id: 'Tab в последней ячейке при 100 строках',
    content: doc(table(100, 1)),
    act: (ed, mark) => {
      caretInCell(m, ed, -1);
      mark();
      if (!pressTab(ed)) bad.push('Tab при 100 строках не поглощён: фокус уйдёт из поля');
    },
    reason: 'tableRows',
  });
  return bad;
}

// ---------------------------------------------------------------- меню таблицы (UI-SPEC §3)

/** Таблица 3×3, одна ячейка под курсором: всё, кроме объединения и разъединения, доступно. */
const MENU_CTX = {
  width: 3,
  height: 3,
  cells: 9,
  selectedRows: 1,
  selectedCols: 1,
  canMerge: false,
  canSplit: false,
  headerRow: true,
};

/** `|` — разделитель перед пунктом; после `#` — подсказка неактивного пункта. */
const view = (items) =>
  items.map(
    (i) =>
      `${i.separatorBefore ? '|' : ''}${i.id}:${i.label}` +
      `${i.disabled ? '#' + (i.hint ?? 'БЕЗ ПОДСКАЗКИ') : ''}`,
  );

const NO_MERGE = 'Выделите несколько соседних ячеек';
const NO_SPLIT = 'Ячейка не объединена';
const BASE_MENU = [
  'addRowBefore:Вставить строку выше',
  'addRowAfter:Вставить строку ниже',
  'addColumnBefore:Вставить столбец слева',
  'addColumnAfter:Вставить столбец справа',
  '|deleteRow:Удалить строку',
  'deleteColumn:Удалить столбец',
  `|mergeCells:Объединить ячейки#${NO_MERGE}`,
  `splitCell:Разъединить ячейку#${NO_SPLIT}`,
  '|toggleHeaderRow:Строка заголовков',
  '|deleteTable:Удалить таблицу',
];

/** Базовое меню с заменёнными строками: `{ номер: строка }`. */
const menuWith = (changes) => BASE_MENU.map((line, i) => changes[i] ?? line);

const rowsOff = (why) => ({
  0: `addRowBefore:Вставить строку выше#${why}`,
  1: `addRowAfter:Вставить строку ниже#${why}`,
});
const colsOff = (why) => ({
  2: `addColumnBefore:Вставить столбец слева#${why}`,
  3: `addColumnAfter:Вставить столбец справа#${why}`,
});
const CELLS = 'Не больше 500 ячеек в сообщении';

const MENU_CASES = [
  ['обычная ячейка', {}, menuWith({})],
  ['100 строк', { height: 100, cells: 300 }, menuWith(rowsOff('Не больше 100 строк'))],
  ['99 строк', { height: 99, cells: 297 }, menuWith({})],
  ['20 столбцов', { width: 20, cells: 60 }, menuWith(colsOff('Не больше 20 столбцов'))],
  ['500 ячеек', { cells: 500 }, menuWith({ ...rowsOff(CELLS), ...colsOff(CELLS) })],
  ['ровно до 500', { cells: 497 }, menuWith({})],
  ['строка не влезает, столбец влезает', { width: 5, cells: 496 }, menuWith(rowsOff(CELLS))],
  ['столбец не влезает, строка влезает', { height: 5, cells: 496 }, menuWith(colsOff(CELLS))],
  [
    'единственная строка',
    { height: 1, cells: 3 },
    menuWith({ 4: '|deleteRow:Удалить строку#Единственная строка — удалите таблицу' }),
  ],
  [
    'единственный столбец',
    { width: 1, cells: 3 },
    menuWith({ 5: 'deleteColumn:Удалить столбец#Единственный столбец — удалите таблицу' }),
  ],
  [
    'выделение строк и столбцов',
    { selectedRows: 2, selectedCols: 2, canMerge: true },
    menuWith({
      4: '|deleteRow:Удалить строки',
      5: 'deleteColumn:Удалить столбцы',
      6: '|mergeCells:Объединить ячейки',
    }),
  ],
  ['объединённая ячейка', { canSplit: true }, menuWith({ 7: 'splitCell:Разъединить ячейку' })],
];

function checkMenu(m) {
  const bad = [];
  for (const [id, changes, expected] of MENU_CASES) {
    const got = view(m.tableMenuItems({ ...MENU_CTX, ...changes }));
    if (got.join('\n') !== expected.join('\n')) bad.push(`меню, ${id}: ${JSON.stringify(got)}`);
  }
  for (const headerRow of [true, false]) {
    const items = m.tableMenuItems({ ...MENU_CTX, headerRow });
    const toggles = items.filter((i) => i.checked !== undefined);
    if (toggles.map((i) => `${i.id}=${i.checked}`).join() !== `toggleHeaderRow=${headerRow}`)
      bad.push(`меню: переключатель при headerRow=${headerRow}`);
    const marked = items.filter((i) => i.danger || i.icon);
    if (marked.map((i) => `${i.id}/${i.danger}/${i.icon}`).join() !== 'deleteTable/true/trash')
      bad.push('меню: danger и значок только у «Удалить таблицу»');
  }
  return bad;
}

// ---------------------------------------------------------------- действия меню

/** Таблица, в ячейках которой написаны их координаты «строка.столбец». */
const labelled = (rows, cols) => ({
  type: 'table',
  content: Array.from({ length: rows }, (_, r) => ({
    type: 'tableRow',
    content: Array.from({ length: cols }, (_, c) => cell(null, para(`${r}.${c}`))),
  })),
});

const tableOf = (ed) => ed.getJSON().content.find((n) => n.type === 'table');
/** Типы ячеек по строкам: `h` — заголовок, `d` — обычная. */
const kinds = (ed) =>
  tableOf(ed)
    .content.map((row) =>
      (row.content ?? []).map((c) => (c.type === 'tableHeader' ? 'h' : 'd')).join(''),
    )
    .join('/');

/** Выделение ячеек с `a`-й по `b`-ю в порядке документа. */
function selectCells(ed, a, b) {
  const all = cellPositions(ed);
  ed.commands.setCellSelection({ anchorCell: all[a], headCell: all[b] });
}

function checkActions(m) {
  const bad = [];
  const { readTableContext, runTableAction, menuSelection } = m.actions;
  const withEditor = (id, content, body) => {
    const { ed, log } = makeEditor(m, content);
    const eq = (what, got, want) => {
      if (JSON.stringify(got) !== JSON.stringify(want))
        bad.push(`${id}: ${what} ${JSON.stringify(got)}, ожидали ${JSON.stringify(want)}`);
    };
    try {
      ed.view.dispatch(ed.state.tr.setSelection(ed.state.selection));
      body(ed, eq);
      if (log.reasons.length > 0) bad.push(`${id}: отклонено (${log.reasons.join(',')})`);
    } catch (e) {
      bad.push(`${id}: исключение ${e.message}`);
    } finally {
      ed.destroy();
    }
  };
  const where = (ed) => ed.state.selection.$from.parent.textContent;

  withEditor('контекст', doc(labelled(3, 3), para('x'), table(1, 2)), (ed, eq) => {
    caretInCell(m, ed, 4);
    eq('одна ячейка', readTableContext(ed.state), {
      width: 3,
      height: 3,
      cells: 11,
      selectedRows: 1,
      selectedCols: 1,
      canMerge: false,
      canSplit: false,
      headerRow: false,
    });
    selectCells(ed, 0, 4);
    const two = readTableContext(ed.state);
    eq('выделение 2×2', [two.selectedRows, two.selectedCols, two.canMerge], [2, 2, true]);
    ed.commands.mergeCells();
    const merged = readTableContext(ed.state);
    eq('объединённая', [merged.canSplit, merged.canMerge, merged.selectedRows], [true, false, 2]);
    ed.commands.focus('end');
    ed.view.dispatch(ed.state.tr.setSelection(m.TextSelection.atEnd(ed.state.doc)));
    eq('вне таблицы', readTableContext(ed.state), null);
  });

  // ------------------------------------------------ строка заголовков (D-03)
  for (const [rows, cols] of [
    [1, 1],
    [1, 3],
    [3, 1],
    [3, 3],
  ]) {
    withEditor(`заголовки ${rows}×${cols}`, doc(para('x')), (ed, eq) => {
      ed.commands.insertChatTable({ cols, rows });
      // Курсор в последней строке: переключается всё равно первая.
      caretInCell(m, ed, -1);
      const rest = Array.from({ length: rows - 1 }, () => 'd'.repeat(cols));
      const on = ['h'.repeat(cols), ...rest].join('/');
      const off = ['d'.repeat(cols), ...rest].join('/');
      eq('исходная', [kinds(ed), readTableContext(ed.state).headerRow], [on, true]);
      runTableAction(ed, 'toggleHeaderRow');
      eq('выключена', [kinds(ed), readTableContext(ed.state).headerRow], [off, false]);
      runTableAction(ed, 'toggleHeaderRow');
      eq('включена', [kinds(ed), readTableContext(ed.state).headerRow], [on, true]);
    });
  }

  // ------------------------------------------------ курсор после удаления
  const removals = [
    ['строка из середины', 'deleteRow', 4, '2.1'],
    ['последняя строка', 'deleteRow', 7, '1.1'],
    ['столбец из середины', 'deleteColumn', 4, '1.2'],
    ['последний столбец', 'deleteColumn', 5, '1.1'],
  ];
  for (const [id, action, at, want] of removals) {
    withEditor(id, doc(labelled(3, 3), para('после')), (ed, eq) => {
      caretInCell(m, ed, at);
      runTableAction(ed, action);
      eq('курсор', where(ed), want);
    });
  }
  const shape = (ed) => ed.getJSON().content.map((n) => n.type);
  const tableRemovals = [
    [
      'перед абзацем',
      [para('до'), labelled(2, 2), para('после')],
      ['paragraph', 'paragraph'],
      'после',
    ],
    [
      'перед таблицей',
      [para('до'), labelled(1, 1), table(1, 1), para('после')],
      ['paragraph', 'paragraph', 'table', 'paragraph'],
      '',
    ],
  ];
  for (const [id, content, want, text] of tableRemovals) {
    withEditor(`удаление таблицы ${id}`, doc(...content), (ed, eq) => {
      const before = ed.getJSON();
      caretInCell(m, ed, 0);
      runTableAction(ed, 'deleteTable');
      eq('блоки', shape(ed), want);
      eq('курсор', [where(ed), ed.state.selection.$from.depth], [text, 1]);
      eq('курсор на месте таблицы', ed.state.selection.$from.index(0), 1);
      ed.commands.undo();
      eq('один шаг отмены', ed.getJSON(), before);
    });
  }

  // ------------------------------------------------ прочие действия доходят до команд
  withEditor('команды', doc(labelled(2, 2)), (ed, eq) => {
    const size = () => {
      const c = readTableContext(ed.state);
      return `${c.width}x${c.height}`;
    };
    caretInCell(m, ed, 0);
    for (const action of ['addRowBefore', 'addRowAfter', 'addColumnBefore', 'addColumnAfter'])
      runTableAction(ed, action);
    eq('размер', size(), '4x4');
    selectCells(ed, 0, 1);
    runTableAction(ed, 'mergeCells');
    eq('объединение', readTableContext(ed.state).canSplit, true);
    runTableAction(ed, 'splitCell');
    eq('разъединение', cellPositions(ed).length, 16);
  });

  // ------------------------------------------------ правый клик
  withEditor('правый клик', doc(labelled(2, 2)), (ed, eq) => {
    const all = cellPositions(ed);
    const inside = (n) => all[n] + 3;
    selectCells(ed, 0, 1);
    eq('внутри выделения ячеек', menuSelection(ed.state, all[1], inside(1)), null);
    const outside = menuSelection(ed.state, all[2], inside(2));
    eq('вне выделения', [outside?.empty, outside?.from], [true, inside(2)]);
    const missed = menuSelection(ed.state, all[2], inside(3));
    eq('точка мимо ячейки', missed?.$from.parent.textContent, '1.0');
    const none = menuSelection(ed.state, all[3], null);
    eq('без точки', none?.$from.parent.textContent, '1.1');
    ed.view.dispatch(
      ed.state.tr.setSelection(m.TextSelection.create(ed.state.doc, all[2] + 2, all[2] + 5)),
    );
    eq('внутри выделенного текста', menuSelection(ed.state, all[2], inside(2)), null);
  });
  return bad;
}

// ---------------------------------------------------------------- корпус команд

/** mulberry32: один и тот же seed даёт один и тот же корпус на любой версии Node. */
function makeRandom(seed) {
  let a = seed >>> 0;
  return (n) => {
    a = (a + 0x6d2b79f5) >>> 0;
    let t = Math.imul(a ^ (a >>> 15), a | 1);
    t = (t ^ (t + Math.imul(t ^ (t >>> 7), t | 61))) >>> 0;
    return (((t ^ (t >>> 14)) >>> 0) % n) >>> 0;
  };
}

const TEXTS = ['Иванов И.И.', 'Петров П.П.', 'ячейка', 'итого', '10 шт.'];

/** Выделить прямоугольник ячеек и объединить; в трети случаев — на всю ширину таблицы. */
function mergeRandom(m, ed, rnd) {
  const cells = cellPositions(ed);
  let anchorCell = cells[rnd(cells.length)];
  let headCell = cells[rnd(cells.length)];
  if (rnd(3) === 0) {
    const [tablePos] = positions(ed, 'table');
    const map = m.TableMap.get(ed.state.doc.nodeAt(tablePos));
    const top = rnd(map.height);
    const bottom = top + rnd(map.height - top);
    anchorCell = tablePos + 1 + map.map[top * map.width];
    headCell = tablePos + 1 + map.map[bottom * map.width + map.width - 1];
  }
  ed.commands.setCellSelection({ anchorCell, headCell });
  return ed.commands.mergeCells();
}

function splitRandom(m, ed, rnd) {
  const all = cellPositions(ed);
  const spanned = [];
  all.forEach((pos, i) => {
    const { colspan, rowspan } = ed.state.doc.nodeAt(pos).attrs;
    if (colspan > 1 || rowspan > 1) spanned.push(i);
  });
  if (spanned.length === 0) return false;
  caretInCell(m, ed, spanned[rnd(spanned.length)]);
  return ed.commands.splitCell();
}

/** Команда над курсором в случайной ячейке. */
const atRandomCell = (command) => (m, ed, rnd) => {
  caretInCell(m, ed, rnd(cellPositions(ed).length));
  return command(ed, rnd);
};

const STEPS = {
  addRowBefore: atRandomCell((ed) => ed.commands.addRowBefore()),
  addRowAfter: atRandomCell((ed) => ed.commands.addRowAfter()),
  addColumnBefore: atRandomCell((ed) => ed.commands.addColumnBefore()),
  addColumnAfter: atRandomCell((ed) => ed.commands.addColumnAfter()),
  deleteRow: atRandomCell((ed) => ed.commands.deleteRow()),
  deleteColumn: atRandomCell((ed) => ed.commands.deleteColumn()),
  toggleHeaderRow: atRandomCell((ed) => ed.commands.toggleHeaderRow()),
  type: atRandomCell((ed, rnd) => {
    ed.view.dispatch(ed.state.tr.insertText(TEXTS[rnd(TEXTS.length)]));
    return true;
  }),
  mergeCells: mergeRandom,
  splitCell: splitRandom,
};
/** Объединение повторено: без него почти не бывает объединённых ячеек и пустых строк. */
const STEP_NAMES = [...Object.keys(STEPS), 'mergeCells', 'mergeCells'];

function features(wireDoc) {
  const found = new Set();
  for (const block of wireDoc.doc.content) {
    if (block.type !== 'table') continue;
    for (const row of block.content) {
      if (!row.content) found.add('emptyRow');
      for (const c of row.content ?? []) {
        if (c.attrs?.colspan > 1) found.add('colspan');
        if (c.attrs?.rowspan > 1) found.add('rowspan');
      }
    }
  }
  return found;
}

/** Случайные цепочки команд; каждый промежуточный документ обязан пройти `validateDoc`. */
function generate(m, bad) {
  const rnd = makeRandom(SEED);
  const wires = new Set();
  const done = Object.fromEntries(Object.keys(STEPS).map((name) => [name, 0]));
  for (let n = 0; n < SCENARIOS && bad.length === 0; n += 1) {
    const { ed, log } = makeEditor(m, doc(emptyP));
    const size = { cols: 1 + rnd(5), rows: 1 + rnd(5) };
    const trace = [`insert ${size.cols}x${size.rows}`];
    try {
      ed.commands.insertChatTable(size);
      const steps = 2 + rnd(10);
      for (let i = 0; i < steps; i += 1) {
        const name = STEP_NAMES[rnd(STEP_NAMES.length)];
        trace.push(name);
        if (STEPS[name](m, ed, rnd)) done[name] += 1;
        const out = m.toWireDoc(ed.getJSON());
        const verdict = out.ok ? m.validateDoc(out.wire) : out;
        if (!verdict.ok) {
          bad.push(`сценарий ${n} (${trace.join(', ')}): сервер не примет — ${verdict.reason}`);
          break;
        }
        wires.add(out.wire);
      }
      if (log.reasons.length > 0) bad.push(`сценарий ${n}: сработал предел ${log.reasons[0]}`);
    } catch (e) {
      bad.push(`сценарий ${n} (${trace.join(', ')}): исключение ${e.message}`);
    } finally {
      ed.destroy();
    }
  }
  for (const [name, count] of Object.entries(done))
    if (bad.length === 0 && count < 50) bad.push(`команда ${name} сработала всего ${count} раз`);
  return [...wires];
}

/** Выборка: по 10 документов на каждую особенность, остальные — равномерно по всему прогону. */
function pickCorpus(wires) {
  const picked = new Set();
  for (const feature of ['emptyRow', 'colspan', 'rowspan']) {
    let left = 10;
    for (const wire of wires) {
      if (left === 0) break;
      if (picked.has(wire) || !features(JSON.parse(wire)).has(feature)) continue;
      picked.add(wire);
      left -= 1;
    }
  }
  const stride = Math.max(1, Math.floor(wires.length / CORPUS_SIZE));
  for (let i = 0; i < wires.length && picked.size < CORPUS_SIZE; i += stride) picked.add(wires[i]);
  return wires.filter((wire) => picked.has(wire));
}

const CORPUS_ABOUT =
  'Выход настоящих команд таблиц редактора. Не править руками: ' +
  'node ui/scripts/check-chat-table.mjs --write';

const serializeCorpus = (wires) =>
  `{\n  "_about": ${JSON.stringify(CORPUS_ABOUT)},\n  "docs": [\n    ${wires.join(',\n    ')}\n  ]\n}\n`;

/** Открытие на правку: ни начальное содержимое, ни `setContent` не меняют сетку (D-19). */
function checkReopen(m, wires) {
  const bad = [];
  let trailing = 0;
  const reopen = (wire, how) => {
    const source = JSON.parse(wire).doc;
    const { ed } = makeEditor(m, how === 'content' ? source : doc(emptyP));
    try {
      if (how === 'setContent') ed.commands.setContent(source, { emitUpdate: false });
      const { TextSelection } = m;
      ed.view.dispatch(ed.state.tr.setSelection(TextSelection.atStart(ed.state.doc)));
      ed.view.dispatch(ed.state.tr.setSelection(TextSelection.atEnd(ed.state.doc)));
      if (source.content.at(-1).type === 'table') {
        if (ed.state.doc.lastChild.type.name === 'paragraph') trailing += 1;
        else bad.push('TrailingNode не дописал абзац: проверка D-19 ничего не проверяет');
      }
      const out = m.toWireDoc(ed.getJSON());
      if (!out.ok) bad.push(`${how}: после открытия отказ (${out.reason})`);
      else if (out.wire !== wire) bad.push(`${how}: документ изменился при открытии: ${wire}`);
    } finally {
      ed.destroy();
    }
  };
  for (const wire of wires) {
    reopen(wire, 'content');
    reopen(wire, 'setContent');
  }
  if (trailing === 0) bad.push('в корпусе нет документа, оканчивающегося таблицей');
  return bad.slice(0, 5);
}

function checkCorpus(m, args) {
  const bad = [];
  const wires = pickCorpus(generate(m, bad));
  if (bad.length > 0) return bad;
  const found = new Set(wires.flatMap((wire) => [...features(JSON.parse(wire))]));
  for (const feature of ['colspan', 'rowspan', 'emptyRow'])
    if (!found.has(feature)) bad.push(`в корпусе нет документа с признаком ${feature}`);
  if (wires.length < 40) bad.push(`в корпусе ${wires.length} документов < 40`);
  const expected = serializeCorpus(wires);
  if (args.write) fs.writeFileSync(args.corpus, expected);
  else if (read(args.corpus) !== expected)
    bad.push('table-corpus.json разошёлся с командами редактора: перегенерировать через --write');
  return [...bad, ...checkReopen(m, wires)];
}

// ---------------------------------------------------------------- сетка вставки (D-08, D-10, D-11)

/** Абстрактная ячейка: `x` — с содержимым, пустая строка — пустая. */
const g = (data = '', colspan = 1, rowspan = 1, header = false) => ({
  colspan,
  rowspan,
  header,
  empty: data === '',
  data: data === '' ? null : data,
});
/** `данные:colspan×rowspan`, пустая ячейка — точка. */
const gridView = (rows) =>
  rows.map((r) => r.map((c) => `${c.data ?? '.'}:${c.colspan}x${c.rowspan}`).join(' ')).join(' / ');

const AREA = (n) =>
  `Слишком много ячеек: в сообщении получится ${n}, можно не больше 500. Приложите таблицу файлом.`;

function checkGrid(m) {
  const bad = [];
  const { normalizeGrid, trimEmptyEdges, prepareGrid, measure, refusalText } = m.grid;
  const eq = (id, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`сетка, ${id}: ${JSON.stringify(got)}, ожидали ${JSON.stringify(want)}`);
  };
  const run = (id, body) => {
    try {
      body();
    } catch (e) {
      bad.push(`сетка, ${id}: исключение ${e.message}`);
    }
  };

  run('выравнивание', () => {
    const valid = [[g('a', 2, 1, true)], [g('b', 1, 2), g('c')], [g('d')]];
    eq('верная сетка без изменений', normalizeGrid(valid), valid);
    eq(
      'рваные строки',
      gridView(normalizeGrid([[g('a')], [g('b'), g('c'), g('d')], []])),
      'a:1x1 .:1x1 .:1x1 / b:1x1 c:1x1 d:1x1 / .:1x1 .:1x1 .:1x1',
    );
    eq(
      'rowspan за концом',
      gridView(normalizeGrid([[g('a', 1, 5), g('b')], [g('c')]])),
      'a:1x2 b:1x1 / c:1x1',
    );
    eq(
      'colspan налезает на объединение сверху',
      gridView(normalizeGrid([[g('a'), g('b', 1, 2)], [g('c', 2)]])),
      'a:1x1 b:1x2 / c:1x1',
    );
    eq('непомерный colspan', normalizeGrid([[g('a', 1e9)]]), null);
    eq('непомерная площадь', normalizeGrid([[g('a', 4000)], ...Array(4000).fill([])]), null);
  });

  run('обрезка краёв', () => {
    const e = g();
    eq(
      'пустые края и внутренние пустые',
      gridView(
        trimEmptyEdges([
          [e, e, e, e, e],
          [e, g('a'), e, g('b'), e],
          [e, e, e, e, e],
          [e, g('c'), e, e, e],
          [e, e, e, e, e],
        ]),
      ),
      'a:1x1 .:1x1 b:1x1 / .:1x1 .:1x1 .:1x1 / c:1x1 .:1x1 .:1x1',
    );
    eq(
      'объединения уменьшаются',
      gridView(
        trimEmptyEdges(normalizeGrid([[g('заголовок', 3)], [g('a', 1, 2), g('b'), e], [e, e]])),
      ),
      'заголовок:2x1 / a:1x1 b:1x1',
    );
    eq('одна объединённая', gridView(trimEmptyEdges([[g('a', 3, 1)]])), 'a:1x1');
    const blank = [
      [e, e],
      [e, e],
    ];
    eq('целиком пустая не меняется', trimEmptyEdges(blank), blank);
  });

  const row = (filled, empty = 0) => [
    ...Array.from({ length: filled }, () => g('x')),
    ...Array.from({ length: empty }, () => g()),
  ];
  const sheet = (rows, cols) => Array.from({ length: rows }, () => row(cols));
  const verdict = (raws, already = { cells: 0, tables: 0 }) =>
    refusalText(measure(raws.map(prepareGrid), already));

  run('пределы и тексты', () => {
    const cols = (n) => `Таблица слишком большая: ${n}, можно не больше 20. Приложите её файлом.`;
    eq('34 столбца', verdict([sheet(1, 34)]), cols('34 столбца'));
    eq('21 столбец', verdict([sheet(1, 21)]), cols('21 столбец'));
    eq('25 столбцов', verdict([sheet(1, 25)]), cols('25 столбцов'));
    eq(
      '250 строк',
      verdict([sheet(250, 1)]),
      'Таблица слишком большая: 250 строк, можно не больше 100. Приложите её файлом.',
    );
    eq('оба превышения', verdict([sheet(250, 34)]), cols('34 столбца'));
    eq('640 ячеек', verdict([sheet(32, 20)]), AREA(640));
    eq('площадь с уже набранным', verdict([sheet(10, 10)], { cells: 401, tables: 1 }), AREA(501));
    eq('ровно 500', verdict([sheet(25, 20)]), null);
    eq(
      '7 таблиц',
      verdict(
        Array.from({ length: 3 }, () => sheet(1, 1)),
        { cells: 4, tables: 4 },
      ),
      'Слишком много таблиц: получится 7, в сообщении можно не больше 5. ' +
        'Отправьте остальные отдельным сообщением.',
    );
    eq('сначала обрезка, потом предел', verdict([[row(19, 6), row(19, 6)]]), null);
  });

  run('сырой HTML', () => {
    const { oversizedHtmlRefusal } = m.grid;
    const html = (cells) => `<table><tr>${cells}</tr></table>`;
    eq('обычная таблица', oversizedHtmlRefusal(html('<td>a</td>'.repeat(2000))), null);
    eq('2001 ячейка', oversizedHtmlRefusal(html('<td></td>'.repeat(2001))), AREA(2001));
    eq('сумма span 5000', oversizedHtmlRefusal(html('<td colspan="100" rowspan="50">')), null);
    eq('colspan', oversizedHtmlRefusal(html('<td colspan="100000">')), AREA(100000));
    eq('без кавычек, th', oversizedHtmlRefusal(html('<TH COLSPAN=5001>')), AREA(5001));
    eq(
      'угловая скобка в атрибуте',
      oversizedHtmlRefusal(html('<td title=">" colspan="6000">')),
      AREA(6000),
    );
    eq(
      'числовые ссылки в значении',
      oversizedHtmlRefusal(html('<td colspan="&#54;&#x30;00">')),
      AREA(6000),
    );
    eq(
      'поддельный data-pm-slice',
      oversizedHtmlRefusal(
        '<p data-pm-slice="1 1 [&quot;table&quot;,null,&quot;tableRow&quot;,null,' +
          '&quot;tableCell&quot;,{&quot;colspan&quot;:1e9}]">a</p>',
      ),
      AREA(1000000001 - 1),
    );
  });
  return bad;
}

// ---------------------------------------------------------------- вставка (D-08, D-12, D-13, D-22)

const list = (...texts) => ({
  type: 'bulletList',
  content: texts.map((t) => ({ type: 'listItem', content: [para(t)] })),
});
/** Список из `n` уровней. */
const nested = (n) => ({
  type: 'bulletList',
  content: [{ type: 'listItem', content: [para(`у${n}`), ...(n > 1 ? [nested(n - 1)] : [])] }],
});
const tableRows = (rows) => ({
  type: 'table',
  content: rows.map((r) => ({
    type: 'tableRow',
    content: r.map((c) => (typeof c === 'string' ? cell(null, c ? para(c) : emptyP) : c)),
  })),
});
const PASTED = () =>
  tableRows([
    ['Иванов И.И.', '10'],
    ['Петров П.П.', '20'],
  ]);
const sized = (rows, cols) =>
  tableRows(Array.from({ length: rows }, () => Array.from({ length: cols }, () => 'я')));

/** Редактор со вставкой; `paste` повторяет порядок ProseMirror: transform, handlePaste, default. */
function pasteEditor(m, content) {
  if (!globalThis.navigator) globalThis.navigator = { platform: '', userAgent: '' };
  const log = { refused: [], limits: [] };
  const ed = new m.Editor({
    element: null,
    extensions: [
      ...m.buildExtensions({ isRoom: true }),
      m.Linkify,
      m.Paste.configure({ onRefuse: (t) => log.refused.push(t) }),
      m.TablePaste.configure({
        onRefuse: (t) => log.refused.push(t),
        onLimit: (r) => log.limits.push(r),
      }),
      m.Limits.configure({ onLimit: (r) => log.limits.push(`фильтр:${r}`) }),
    ],
    content,
  });
  ed.view.updateState(ed.state.reconfigure({ plugins: ed.extensionManager.plugins }));
  ed.view.dispatch(ed.state.tr.setSelection(ed.state.selection));
  // Без DOM `ed.view` — новый объект при каждом обращении, а метка отказа держится за view.
  const view = ed.view;
  const run = (slice) => {
    for (const pl of ed.state.plugins) {
      const f = pl.props.transformPasted;
      if (f) slice = f.call(pl, slice, view, false);
    }
    for (const pl of ed.state.plugins) {
      const f = pl.props.handlePaste;
      if (f && f.call(pl, view, {}, slice)) return;
    }
    ed.view.dispatch(ed.state.tr.replaceSelection(slice).setMeta('paste', true));
  };
  const paste = (blocks, openStart = 0, openEnd = 0) => {
    const nodes = blocks.map((b) => ed.schema.nodeFromJSON(b));
    run(new m.Slice(m.Fragment.from(nodes), openStart, openEnd));
  };
  return { ed, view, log, paste, run };
}

/** Блоки документа в виде `p:текст`, `table:2x2[а,б;в,г]`, `bulletList:…`. */
function outline(ed) {
  const out = [];
  ed.state.doc.forEach((node) => {
    if (node.type.name !== 'table') {
      out.push(`${node.type.name}:${node.textContent}`);
      return;
    }
    const rows = [];
    node.forEach((row) => {
      const cells = [];
      row.forEach((c) => {
        const blocks = [];
        c.forEach((b) => blocks.push(b.textContent));
        cells.push(blocks.join('|'));
      });
      rows.push(cells.join(','));
    });
    out.push(`table[${rows.join(';')}]`);
  });
  return out;
}

/** Документ без пустого абзаца в конце (его дописывает TrailingNode). */
function bare(ed) {
  const blocks = outline(ed);
  while (blocks.length > 0 && blocks.at(-1) === 'paragraph:') blocks.pop();
  return blocks;
}

function checkPaste(m) {
  const bad = [];
  const withPaste = (id, content, body) => {
    let made;
    const eq = (what, got, want) => {
      if (JSON.stringify(got) !== JSON.stringify(want))
        bad.push(`вставка, ${id}: ${what} ${JSON.stringify(got)}, ожидали ${JSON.stringify(want)}`);
    };
    try {
      made = pasteEditor(m, content);
      body({ ...made, eq });
    } catch (e) {
      bad.push(`вставка, ${id}: исключение ${e.message}`);
    } finally {
      made?.ed.destroy();
    }
  };
  /** Отказ: документ цел, события отмены нет, причина ровно одна. */
  const refused = (id, content, place, blocks, text, reason) =>
    withPaste(id, content, ({ ed, log, paste, eq }) => {
      place?.(ed);
      const before = ed.getJSON();
      const depth = m.undoDepth(ed.state);
      paste(blocks);
      eq('документ не изменился', ed.getJSON(), before);
      eq('в истории ничего не прибавилось', m.undoDepth(ed.state), depth);
      eq('причина', [log.refused, log.limits], [text ? [text] : [], reason ? [reason] : []]);
    });
  const atEnd = (ed) =>
    ed.view.dispatch(ed.state.tr.setSelection(m.TextSelection.atEnd(ed.state.doc)));
  const inCellN = (n) => (ed) => caretInCell(m, ed, n);

  // ------------------------------------------------ вне таблицы: две отмены (D-13)
  withPaste('чистая таблица', doc(para('до')), ({ ed, log, paste, eq }) => {
    atEnd(ed);
    const source = ed.getJSON();
    // Office кладёт вокруг таблицы пустые абзацы.
    paste([emptyP, PASTED(), emptyP]);
    const inserted = ['paragraph:до', 'table[Иванов И.И.,10;Петров П.П.,20]'];
    eq('вставлено', bare(ed), inserted);
    eq('курсор в последней ячейке', ed.state.selection.$from.parent.textContent, '20');
    ed.commands.undo();
    eq('первая отмена', bare(ed), [
      'paragraph:до',
      'paragraph:Иванов И.И.\t10',
      'paragraph:Петров П.П.\t20',
    ]);
    ed.commands.undo();
    eq('вторая отмена', ed.getJSON(), source);
    eq('отказов нет', [log.refused, log.limits], [[], []]);
  });
  withPaste('набранное до вставки не отменяется', doc(emptyP), ({ ed, paste, eq }) => {
    ed.view.dispatch(ed.state.tr.insertText('набрано'));
    paste([PASTED()]);
    ed.commands.undo();
    ed.commands.undo();
    eq('две отмены убирают только вставку', bare(ed), ['paragraph:набрано']);
  });
  withPaste('пустой абзац заменяется', doc(emptyP), ({ ed, paste, eq }) => {
    paste([PASTED()]);
    eq('таблица первой', outline(ed)[0].startsWith('table['), true);
  });
  withPaste('обрезка и выравнивание', doc(emptyP), ({ ed, paste, eq }) => {
    paste([
      tableRows([
        ['', '', ''],
        ['', 'а', 'б'],
        ['', 'в'],
        ['', '', ''],
      ]),
    ]);
    eq('сетка', bare(ed), ['table[а,б;в,]']);
  });
  withPaste('заголовки только из источника', doc(emptyP), ({ ed, paste, eq }) => {
    const th = { type: 'tableHeader', content: [para('ш')] };
    paste([tableRows([[th], ['я']])]);
    eq('типы ячеек', kinds(ed), 'h/d');
  });
  for (const [name, wrap, shown] of [
    ['список', list('пункт'), 'bulletList:пункт'],
    ['цитата', { type: 'blockquote', content: [para('цитата')] }, 'blockquote:цитата'],
  ]) {
    withPaste(`курсор в блоке ${name}`, doc(wrap, para('после')), ({ ed, paste, eq }) => {
      ed.view.dispatch(ed.state.tr.setSelection(m.TextSelection.atStart(ed.state.doc)));
      paste([sized(1, 1)]);
      eq('таблица после блока', bare(ed), [shown, 'table[я]', 'paragraph:после']);
    });
  }

  withPaste('адрес в ячейке — ссылка, отмены те же', doc(emptyP), ({ ed, paste, eq }) => {
    const source = ed.getJSON();
    const links = () => JSON.stringify(ed.getJSON()).split('"type":"link"').length - 1;
    paste([tableRows([['https://example.com', 'я']])]);
    eq('ссылка в таблице', [bare(ed)[0].startsWith('table['), links()], [true, 1]);
    ed.commands.undo();
    eq('первая отмена', bare(ed), ['paragraph:https://example.com\tя']);
    ed.commands.undo();
    eq('вторая отмена', ed.getJSON(), source);
  });

  // ------------------------------------------------ второй шаг на чужом состоянии (ревью 54, WR-04)
  const addPlugin = (ed, spec) =>
    ed.view.updateState(
      ed.state.reconfigure({ plugins: [...ed.state.plugins, new m.Plugin(spec)] }),
    );
  // Документ нарочно содержит такие же абзацы, что и строки первого шага.
  const likeRows = () => doc(para('Иванов И.И.\t10'), para('Петров П.П.\t20'), para('до'));
  withPaste('первый шаг отклонён фильтром', likeRows(), ({ ed, paste, eq }) => {
    atEnd(ed);
    let offered = 0;
    addPlugin(ed, {
      filterTransaction: (tr) => tr.getMeta('paste') !== true || ++offered !== 1,
    });
    const before = ed.getJSON();
    paste([PASTED()]);
    eq('второй шаг не отправлялся', offered, 1);
    eq('документ не изменился', ed.getJSON(), before);
  });
  withPaste('плагин сдвинул строки после первого шага', doc(para('до')), ({ ed, paste, eq }) => {
    atEnd(ed);
    let shifted = false;
    addPlugin(ed, {
      appendTransaction: (trs, _old, next) => {
        if (shifted || !trs.some((t) => t.getMeta('paste') === true)) return null;
        shifted = true;
        const p = next.schema.nodes.paragraph.create(null, next.schema.text('от плагина'));
        return next.tr.insert(0, p);
      },
    });
    paste([PASTED()]);
    eq('таблица на месте строк', bare(ed), [
      'paragraph:от плагина',
      'paragraph:до',
      'table[Иванов И.И.,10;Петров П.П.,20]',
    ]);
  });
  withPaste('ссылка в ячейке вставляемой таблицы', doc(para('до')), ({ ed, paste, eq }) => {
    atEnd(ed);
    paste([
      tableRows([
        ['см.', 'https://example.test/a'],
        ['Петров П.П.', '20'],
      ]),
    ]);
    eq('таблица, а не строки', bare(ed), [
      'paragraph:до',
      'table[см.,https://example.test/a;Петров П.П.,20]',
    ]);
    eq('ссылка повешена', JSON.stringify(ed.getJSON()).includes('"type":"link"'), true);
  });

  // ------------------------------------------------ смешанный срез (D-13)
  const MIXED = () => [para('начало'), PASTED(), para('конец')];
  withPaste('смешанный вне таблицы', doc(para('до')), ({ ed, paste, eq }) => {
    atEnd(ed);
    const source = ed.getJSON();
    paste(MIXED(), 1, 1);
    eq('все три части', bare(ed), [
      'paragraph:доначало',
      'table[Иванов И.И.,10;Петров П.П.,20]',
      'paragraph:конец',
    ]);
    ed.commands.undo();
    eq('первая отмена', bare(ed), [
      'paragraph:доначало',
      'paragraph:Иванов И.И.\t10',
      'paragraph:Петров П.П.\t20',
      'paragraph:конец',
    ]);
    ed.commands.undo();
    eq('вторая отмена', ed.getJSON(), source);
  });
  withPaste('смешанный в середине абзаца', doc(para('абвг')), ({ ed, paste, eq }) => {
    ed.view.dispatch(ed.state.tr.setSelection(m.TextSelection.create(ed.state.doc, 3)));
    paste([sized(1, 1), para('х')], 0, 1);
    eq('абзац разрезан', bare(ed), ['paragraph:аб', 'table[я]', 'paragraph:хвг']);
  });
  withPaste('смешанный в списке', doc(list('пункт'), para('после')), ({ ed, paste, eq }) => {
    ed.view.dispatch(ed.state.tr.setSelection(m.TextSelection.atStart(ed.state.doc)));
    paste(MIXED(), 1, 1);
    eq('после списка', bare(ed), [
      'bulletList:пункт',
      'paragraph:начало',
      'table[Иванов И.И.,10;Петров П.П.,20]',
      'paragraph:конец',
      'paragraph:после',
    ]);
  });
  withPaste('смешанный в ячейке', doc(tableRows([['а', 'б']])), ({ ed, paste, eq }) => {
    caretInCell(m, ed, 0);
    const source = ed.getJSON();
    paste(MIXED(), 1, 1);
    eq('всё в текущей ячейке', bare(ed), [
      'table[начало|Иванов И.И.\t10|Петров П.П.\t20|конеца,б]',
    ]);
    ed.commands.undo();
    eq('одна отмена', ed.getJSON(), source);
  });
  withPaste('смешанный в выделении ячеек', doc(tableRows([['а', 'б']])), ({ ed, paste, eq }) => {
    selectCells(ed, 0, 1);
    paste([para('н'), sized(1, 1)]);
    eq('в ячейку anchor', bare(ed), ['table[а|н|я,б]']);
  });

  // ------------------------------------------------ в таблицу (D-12, D-22)
  const grid2 = () =>
    doc(
      tableRows([
        ['а', 'б'],
        ['в', 'г'],
      ]),
    );
  withPaste('заполнение от текущей', grid2(), ({ ed, paste, eq }) => {
    caretInCell(m, ed, 3);
    const source = ed.getJSON();
    paste([emptyP, PASTED(), emptyP]);
    eq('таблица доросла', bare(ed), ['table[а,б,;в,Иванов И.И.,10;,Петров П.П.,20]']);
    ed.commands.undo();
    eq('одна отмена', ed.getJSON(), source);
  });
  withPaste('копия ячеек из редактора', grid2(), ({ ed, paste, eq }) => {
    caretInCell(m, ed, 0);
    paste(PASTED().content, 1, 1);
    eq('ячейки заменены', bare(ed), ['table[Иванов И.И.,10;Петров П.П.,20]']);
  });
  withPaste('копия ячеек вне таблицы', doc(emptyP), ({ ed, paste, eq }) => {
    paste(PASTED().content, 1, 1);
    eq('новая таблица', bare(ed), ['table[Иванов И.И.,10;Петров П.П.,20]']);
  });
  withPaste('копия текста из ячейки', doc(para('до')), ({ ed, paste, eq }) => {
    atEnd(ed);
    paste([tableRows([['хвост']])], 4, 4);
    eq('текст, а не таблица', bare(ed), ['paragraph:дохвост']);
  });

  const blocksInCell = [
    [
      'heading',
      { type: 'heading', attrs: { level: 2 }, content: [{ type: 'text', text: 'з' }] },
      1,
    ],
    ['blockquote', { type: 'blockquote', content: [para('з')] }, 2],
    ['codeBlock', { type: 'codeBlock', content: [{ type: 'text', text: 'з' }] }, 1],
  ];
  for (const [name, block, depth] of blocksInCell) {
    // Из обычного буфера срез закрыт, из data-pm-slice — открыт внутрь блока.
    for (const [how, open] of [
      ['из буфера', 0],
      ['из редактора', depth],
    ]) {
      withPaste(`${name} в ячейку ${how}`, grid2(), ({ ed, log, paste, eq }) => {
        caretInCell(m, ed, 0);
        paste([block], open, open);
        const got = bare(ed);
        eq('таблица одна и цела', [got.length, got[0].includes(',б;в,г]')], [1, true]);
        eq('текст на месте', got[0].includes('з'), true);
        eq('отказов нет', log.limits, []);
      });
    }
  }
  withPaste('строки кода и вложенное в ячейку', grid2(), ({ ed, paste, eq }) => {
    caretInCell(m, ed, 0);
    paste([
      { type: 'codeBlock', content: [{ type: 'text', text: 'один\nдва' }] },
      {
        type: 'bulletList',
        content: [
          {
            type: 'listItem',
            content: [para('п'), { type: 'blockquote', content: [para('ц')] }],
          },
        ],
      },
      { type: 'attachment', attrs: { attachmentId: 7 } },
    ]);
    eq('абзацы', bare(ed), ['table[один|два|пц|а,б;в,г]']);
  });

  // ------------------------------------------------ отказ целиком (D-08)
  refused(
    '30 столбцов в таблицу 1×1',
    doc(tableRows([['а']])),
    inCellN(0),
    [sized(1, 30)],
    'Таблица слишком большая: 30 столбцов, можно не больше 20. Приложите её файлом.',
  );
  refused(
    'рост за 100 строк',
    doc(sized(100, 1)),
    inCellN(-1),
    [sized(2, 1)],
    'Таблица слишком большая: 101 строка, можно не больше 100. Приложите её файлом.',
  );
  refused(
    '34 столбца вне таблицы',
    doc(para('до')),
    atEnd,
    [sized(1, 34)],
    'Таблица слишком большая: 34 столбца, можно не больше 20. Приложите её файлом.',
  );
  refused('площадь с набранным', doc(sized(25, 20), para('до')), atEnd, [sized(1, 1)], AREA(501));
  refused('смешанный сверх предела', doc(para('до')), atEnd, [para('н'), sized(32, 20)], AREA(640));
  const deep = () => tableRows([[cell(null, nested(4))]]);
  refused('глубина в ячейке', doc(para('до')), atEnd, [deep()], null, 'depth');
  refused('глубина при заполнении', grid2(), inCellN(0), [deep()], null, 'depth');
  refused(
    'узлы',
    doc(para('до')),
    atEnd,
    [tableRows([[cell(null, list(...Array.from({ length: 1700 }, () => 'п')))]])],
    null,
    'nodes',
  );
  const headingCell = () => ({
    type: 'table',
    content: [{ type: 'tableRow', content: [cell()] }],
  });
  withPaste('запрещённое внутри ячейки источника', doc(para('до')), ({ ed, log, run, eq }) => {
    atEnd(ed);
    const { schema } = ed;
    const heading = schema.nodeFromJSON(blocksInCell[0][1]);
    const table = schema.nodeFromJSON(headingCell());
    const broken = table.copy(
      m.Fragment.from(
        table.firstChild.copy(m.Fragment.from(schema.nodes.tableCell.create(null, heading))),
      ),
    );
    const before = ed.getJSON();
    run(new m.Slice(m.Fragment.from(broken), 0, 0));
    eq('документ не изменился', ed.getJSON(), before);
    eq('причина', log.limits, ['cellContent']);
  });

  // ------------------------------------------------ сырой HTML (T-54-21)
  withPaste('непомерный HTML', doc(para('до')), ({ ed, view, log, run, eq }) => {
    atEnd(ed);
    ed.commands.setTextSelection({ from: 1, to: 3 });
    const before = ed.getJSON();
    const huge = '<table><tr><td colspan="100000">a</td></tr></table>';
    for (const html of [huge, `<div data-pm-slice="0 0 []">${huge}</div>`]) {
      log.refused.length = 0;
      let out = html;
      for (const pl of ed.state.plugins) {
        const f = pl.props.transformPastedHTML;
        if (f) out = f.call(pl, out, view);
      }
      eq('HTML не разбирается', out, '');
      eq('причина', log.refused, [AREA(100000)]);
      // Пустой срез от пустой строки не должен стереть выделенное.
      run(m.Slice.empty);
      eq('выделенное цело', ed.getJSON(), before);
    }
    run(m.Slice.empty);
    eq('отказ разовый', bare(ed), []);
  });
  return bad;
}

// ---------------------------------------------------------------- плейсхолдер

function checkPlaceholder(m, args) {
  const bad = [];
  const expect = (id, ed, want) => {
    const got = m.showPlaceholder(ed.state.doc);
    if (got !== want) bad.push(`плейсхолдер, ${id}: ${got}, ожидалось ${want}`);
    ed.destroy();
  };
  const make = (content) => makeEditor(m, content).ed;
  expect('пустой абзац', make(doc(emptyP)), true);
  // Пустые блоки — настоящими командами из пустого абзаца, как их получает пользователь.
  const commands = {
    'маркированный список': (ed) => ed.commands.toggleBulletList(),
    'нумерованный список': (ed) => ed.commands.toggleOrderedList(),
    цитата: (ed) => ed.commands.toggleBlockquote(),
    'блок кода': (ed) => ed.commands.toggleCodeBlock(),
    таблица: (ed) => ed.commands.insertChatTable({ cols: 2, rows: 2 }),
  };
  for (const [id, run] of Object.entries(commands)) {
    const ed = make(doc(emptyP));
    if (!run(ed)) bad.push(`плейсхолдер, ${id}: команда не выполнилась`);
    expect(id, ed, false);
  }
  // Восстановленный черновик: TrailingNode ещё не дописал абзац, блок в документе один.
  expect('только пустой блок кода', make(doc({ type: 'codeBlock' })), false);
  expect('абзац с текстом', make(doc(para('x'))), false);
  expect('два пустых абзаца', make(doc(emptyP, emptyP)), false);
  if (!/^\s*empty = showPlaceholder\(ed\.state\.doc\);$/m.test(read(args.editorSrc)))
    bad.push('Editor.svelte: `empty` присваивается не из showPlaceholder(ed.state.doc)');
  return bad;
}

// ---------------------------------------------------------------- равенство констант

function checkConstants(args) {
  const bad = [];
  const sources = {
    'limits.ts': read(path.join(args.extDir, 'limits.ts')),
    'docSchema.ts': read(args.docSchema),
    'im_doc.rs': read(args.imDoc),
    'tableGrid.ts': read(args.gridImpl),
  };
  for (const name of LIMIT_NAMES) {
    const values = Object.entries(sources).map(([file, src]) => {
      const found = src.match(new RegExp(`const ${name}(?:: usize)? = (\\d+);`));
      if (!found) bad.push(`${file}: нет константы ${name}`);
      return [file, found?.[1]];
    });
    if (new Set(values.map(([, v]) => v)).size > 1)
      bad.push(`${name} расходится: ${values.map(([f, v]) => `${f}=${v}`).join(', ')}`);
  }
  return bad;
}

// ---------------------------------------------------------------- selftest

const MUTANTS = [
  {
    name: 'нет проверки столбцов',
    file: 'limits',
    from: "  if (tables.some((t) => t.cols > MAX_TABLE_COLS)) return 'tableCols';\n",
    to: '',
  },
  {
    name: 'нет проверки строк',
    file: 'limits',
    from: "  if (tables.some((t) => t.rows > MAX_TABLE_ROWS)) return 'tableRows';\n",
    to: '',
  },
  {
    name: 'нет проверки площади',
    file: 'limits',
    from: "cells > MAX_TABLE_CELLS ? 'tableCells' : null",
    to: 'cells > MAX_TABLE_CELLS ? null : null',
  },
  {
    name: 'нет проверки числа таблиц',
    file: 'limits',
    from: "  if (tables.length > MAX_TABLES) return 'tables';\n",
    to: '',
  },
  {
    name: 'нет проверки содержимого ячейки',
    file: 'limits',
    from: "  if (badCell) return 'cellContent';\n",
    to: '',
  },
  {
    name: 'запрет только на прямых детей ячейки',
    file: 'limits',
    from: "const childInCell = inCell || name === 'tableCell'",
    to: "const childInCell = name === 'tableCell'",
  },
  {
    name: 'меню пускает 101-ю строку',
    file: 'menu',
    from: 'ctx.height >= MAX_TABLE_ROWS',
    to: 'ctx.height > MAX_TABLE_ROWS',
  },
  {
    name: 'меню не считает площадь строки',
    file: 'menu',
    from: 'ctx.cells + ctx.width > MAX_TABLE_CELLS',
    to: 'ctx.cells >= MAX_TABLE_CELLS',
  },
  {
    name: 'меню даёт удалить все строки',
    file: 'menu',
    from: 'ctx.selectedRows >= ctx.height',
    to: 'ctx.height < 1',
  },
  {
    name: 'переключатель заголовка всегда включён',
    file: 'menu',
    from: 'checked: ctx.headerRow',
    to: 'checked: true',
  },
  {
    name: 'заголовок переключается командой движка',
    file: 'actions',
    from: "  if (action === 'toggleHeaderRow') return toggleFirstRow(ed);\n",
    to: '',
  },
  {
    name: 'курсор после удаления строки не переставлен',
    file: 'actions',
    from: '      tr.setSelection(neighbour(tr, tablePos, rect.top, rect.left));\n',
    to: '',
  },
  {
    name: 'на месте таблицы нет абзаца',
    file: 'actions',
    from: "!== 'paragraph'",
    to: "=== 'никогда'",
  },
  {
    name: 'правый клик сбрасывает выделение ячеек',
    file: 'actions',
    from: '  if (keep) return null;\n',
    to: '',
  },
  {
    name: 'константа limits.ts разошлась',
    file: 'limits',
    from: 'export const MAX_TABLE_COLS = 20;',
    to: 'export const MAX_TABLE_COLS = 21;',
  },
  {
    name: 'константа docSchema.ts разошлась',
    file: 'docSchema',
    from: 'const MAX_TABLE_ROWS = 100;',
    to: 'const MAX_TABLE_ROWS = 101;',
  },
  {
    name: 'константа im_doc.rs разошлась',
    file: 'imDoc',
    from: 'pub const MAX_TABLES: usize = 5;',
    to: 'pub const MAX_TABLES: usize = 6;',
  },
  {
    name: 'обрезка после лимита',
    file: 'grid',
    from: '  return grid === null ? null : trimEmptyEdges(grid);\n',
    to: '  return grid;\n',
  },
  {
    name: 'без выравнивания',
    file: 'grid',
    from: '      if (!taken[r]![c]) placed[r]!.push({ col: c, cell: filler<T>() });\n',
    to: '',
  },
  {
    name: 'нет потолка по сырому HTML',
    file: 'grid',
    from: 'spans > HTML_MAX_SPAN_SUM',
    to: 'spans < 0',
  },
  {
    name: 'константа tableGrid.ts разошлась',
    file: 'grid',
    from: 'export const MAX_TABLE_ROWS = 100;',
    to: 'export const MAX_TABLE_ROWS = 101;',
  },
  {
    name: 'без closeHistory',
    file: 'tablePaste',
    from: '  return closeHistory(tr).setMeta(',
    to: '  return tr.setMeta(',
  },
  {
    name: 'второй шаг после отклонённого первого',
    file: 'tablePaste',
    from: 'plan.second !== null && view.state.doc !== before',
    to: 'plan.second !== null && before !== null',
  },
  {
    name: 'второй шаг по позициям первого',
    file: 'tablePaste',
    from: 'const places = refindRows(current.doc, groups, planned);',
    to: 'const places = planned as typeof planned | null;',
  },
  {
    name: 'строки только по тождеству узлов',
    file: 'tablePaste',
    from: 'if (same !== null) return same;',
    to: 'return same;',
  },
  {
    name: 'без предварительной проверки docLimitViolation',
    file: 'tablePaste',
    from: '    const reason = docLimitViolation(doc);\n',
    to: '    const reason = null as LimitReason | null;\n',
  },
  {
    name: 'копия текста из ячейки считается таблицей',
    file: 'tablePaste',
    from: 'slice.openStart < 4 || slice.openEnd < 4',
    to: 'slice.openStart >= 0',
  },
  {
    name: 'в ячейку без приведения блоков',
    file: 'tablePaste',
    from: 'return { slice: isInTable(state) ? cellSafe(out) : out };',
    to: 'return { slice: out };',
  },
  {
    name: 'отказ по HTML не гасит вставку',
    file: 'tablePaste',
    from: '            if (refusedPaste.delete(view)) return true;\n',
    to: '',
  },
  {
    name: 'сырой HTML не проверяется до разбора',
    file: 'paste',
    from: 'if (refusal !== null) {',
    to: "if (refusal === '') {",
  },
  {
    name: 'плейсхолдер в любом пустом блоке',
    file: 'placeholder',
    from: "first?.type.name === 'paragraph' && ",
    to: '',
  },
  {
    name: 'плейсхолдер поверх текста',
    file: 'placeholder',
    from: ' && first.content.size === 0',
    to: '',
  },
  {
    name: 'плейсхолдер при нескольких абзацах',
    file: 'placeholder',
    from: 'doc.childCount === 1 && ',
    to: '',
  },
  {
    name: 'плейсхолдер снова по isEmpty',
    file: 'editor',
    from: 'empty = showPlaceholder(ed.state.doc);',
    to: 'empty = ed.isEmpty;',
  },
  {
    name: 'корпус правили руками',
    file: 'corpus',
    from: '"_about"',
    to: '"about"',
  },
];

function selftest() {
  const self = fileURLToPath(import.meta.url);
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'chat-table-selftest-'));
  const extCopy = fs.mkdtempSync(path.join(CHAT_ROOT, `.gate-tmp-ext-${process.pid}-`));
  let green = 0;
  try {
    const inExt = (name) => [path.join(extCopy, name), path.join(EXT_DIR, name), '--ext-dir='];
    const targets = {
      limits: inExt('limits.ts'),
      paste: inExt('paste.ts'),
      tablePaste: inExt('tablePaste.ts'),
      docSchema: [path.join(tmp, 'docSchema.ts'), DOC_SCHEMA, '--doc-schema='],
      imDoc: [path.join(tmp, 'im_doc.rs'), IM_DOC, '--im-doc='],
      corpus: [path.join(tmp, 'table-corpus.json'), CORPUS, '--corpus='],
      // Копия лежит в policies/ по логическому пути: относительные импорты не меняются.
      menu: [path.join(tmp, 'tableMenu.ts'), TABLE_MENU, '--menu-impl='],
      actions: [path.join(tmp, 'tableActions.ts'), TABLE_ACTIONS, '--actions-impl='],
      grid: [path.join(tmp, 'tableGrid.ts'), TABLE_GRID, '--grid-impl='],
      placeholder: [path.join(tmp, 'placeholder.ts'), PLACEHOLDER, '--placeholder-impl='],
      editor: [path.join(tmp, 'Editor.svelte'), EDITOR, '--editor-src='],
    };
    // Копия каталога extensions лежит на той же глубине, что и оригинал, не будучи им.
    fs.cpSync(EXT_DIR, extCopy, { recursive: true });
    const spawn = (flag, value) =>
      spawnSync(process.execPath, [self, `${flag}${value}`], { encoding: 'utf8' });
    const clean = spawn('--ext-dir=', extCopy);
    if (clean.status !== 0) fail(`selftest: немутированная копия не зелёная\n${clean.stderr}`);
    for (const mutant of MUTANTS) {
      const [copy, original, flag] = targets[mutant.file];
      const src = read(original);
      const count = src.split(mutant.from).length - 1;
      if (count !== 1)
        fail(`selftest: якорь мутанта «${mutant.name}» встречается ${count} раз, нужен ровно 1`);
      fs.writeFileSync(copy, src.replace(mutant.from, mutant.to));
      const ext = flag === '--ext-dir=';
      const res = spawn(flag, ext ? extCopy : copy);
      if (ext) fs.writeFileSync(copy, src);
      if (res.status === 0) {
        console.error(`${TAG} selftest: мутант «${mutant.name}» НЕ покраснил гейт`);
        green += 1;
      } else console.error(`${TAG} selftest: мутант «${mutant.name}» краснит гейт (ок)`);
    }
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
    fs.rmSync(extCopy, { recursive: true, force: true });
  }
  if (green > 0) fail(`selftest: ${green} мутантов не покраснили гейт`);
  console.log(`${TAG} selftest PASS — ${MUTANTS.length} мутантов краснят гейт`);
}

// ---------------------------------------------------------------- запуск

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.selftest) return selftest();
  const m = await loadModules(args);
  const bad = [
    ...checkConstants(args),
    ...checkLimits(m),
    ...checkMenu(m),
    ...checkActions(m),
    ...checkCorpus(m, args),
    ...checkGrid(m),
    ...checkPaste(m),
    ...checkPlaceholder(m, args),
  ];
  if (bad.length > 0) fail(`\n  ${bad.join('\n  ')}`);
  console.log(
    `${TAG} PASS — пределы таблиц, меню и действия, корпус команд, открытие без изменений, сетка и поведение вставки, плейсхолдер`,
  );
}

await main();
