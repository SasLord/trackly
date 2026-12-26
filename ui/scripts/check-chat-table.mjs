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
//   - открытие документа из корпуса на правку не меняет сетку (D-19).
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
  };
  const paths = {
    '--menu-impl=': 'menuImpl',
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
async function loadModules(extDir, menuImpl) {
  const dir = fs.mkdtempSync(path.join(CHAT_ROOT, `.gate-tmp-${process.pid}-`));
  try {
    const rewrite = (js) => js.replace(/(from\s+['"])(\.{1,2}\/[^'"]+)(['"])/g, '$1$2.mjs$3');
    const toSrc = (logical) => {
      if (logical === 'policies/tableMenu') return menuImpl.replace(/\.ts$/, '');
      if (logical.startsWith('editor/extensions/'))
        return path.join(extDir, logical.slice('editor/extensions/'.length));
      if (logical.startsWith('doc/')) return path.join(DOC_DIR, logical.slice('doc/'.length));
      return fail(`импорт вне editor/extensions и doc: ${logical}`);
    };
    const queue = ['editor/extensions/schema', 'editor/extensions/limits', 'doc/wireDoc'];
    queue.push('policies/tableMenu');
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
        "export { TextSelection } from '@tiptap/pm/state';",
        "export { CellSelection, TableMap } from '@tiptap/pm/tables';",
        '',
      ].join('\n'),
    );
    const imp = (p) => import(pathToFileURL(path.join(dir, p)).href);
    const [schema, limits, wire, docSchema, core, menu] = await Promise.all(
      [
        'editor/extensions/schema.mjs',
        'editor/extensions/limits.mjs',
        'doc/wireDoc.mjs',
        'doc/docSchema.mjs',
        'core.mjs',
        'policies/tableMenu.mjs',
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
    if (got.join('\n') !== expected.join('\n'))
      bad.push(`меню, ${id}: ${JSON.stringify(got)}`);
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

// ---------------------------------------------------------------- равенство констант

function checkConstants(args) {
  const bad = [];
  const sources = {
    'limits.ts': read(path.join(args.extDir, 'limits.ts')),
    'docSchema.ts': read(args.docSchema),
    'im_doc.rs': read(args.imDoc),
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
    const targets = {
      limits: [path.join(extCopy, 'limits.ts'), path.join(EXT_DIR, 'limits.ts'), '--ext-dir='],
      docSchema: [path.join(tmp, 'docSchema.ts'), DOC_SCHEMA, '--doc-schema='],
      imDoc: [path.join(tmp, 'im_doc.rs'), IM_DOC, '--im-doc='],
      corpus: [path.join(tmp, 'table-corpus.json'), CORPUS, '--corpus='],
      // Копия лежит в policies/ по логическому пути: относительные импорты не меняются.
      menu: [path.join(tmp, 'tableMenu.ts'), TABLE_MENU, '--menu-impl='],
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
      const res = spawn(flag, mutant.file === 'limits' ? extCopy : copy);
      if (mutant.file === 'limits') fs.writeFileSync(copy, src);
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
  const m = await loadModules(args.extDir, args.menuImpl);
  const bad = [...checkConstants(args), ...checkLimits(m), ...checkMenu(m), ...checkCorpus(m, args)];
  if (bad.length > 0) fail(`\n  ${bad.join('\n  ')}`);
  console.log(`${TAG} PASS — пределы таблиц, меню, корпус команд, открытие без изменений`);
}

await main();
