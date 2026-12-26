#!/usr/bin/env node
// [check-chat-table] Гейт таблиц редактора чата (Phase 54, RTE-11..13, D-06, D-07, D-19, D-24).
//
// Пределы редактора не защита (сервер проверяет сам), но без них пользователь собрал бы таблицу,
// которую нельзя отправить. Гейт ИСПОЛНЯЮЩИЙ: поднимает настоящий редактор без DOM
// (`element: null`) со всеми расширениями схемы и `Limits` и проверяет, что:
//   - таблица не растёт сверх 20 столбцов, 100 строк, 500 ячеек площади и 5 таблиц;
//   - внутри ячейки на любой глубине не появляется то, чего сервер не принимает;
//   - разъединение и удаления на границе проходят;
//   - четыре константы пределов равны в limits.ts, docSchema.ts и im_doc.rs.
//
// Usage:
//   node scripts/check-chat-table.mjs              # проверить репозиторий
//   node scripts/check-chat-table.mjs --selftest   # мутанты limits.ts и констант краснят гейт
//   --ext-dir=<path>     # проверить копию каталога packages/chat/src/editor/extensions
//   --doc-schema=<path>  # константы взять из копии docSchema.ts
//   --im-doc=<path>      # константы взять из копии im_doc.rs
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
const LIMIT_NAMES = ['MAX_TABLE_COLS', 'MAX_TABLE_ROWS', 'MAX_TABLE_CELLS', 'MAX_TABLES'];

function parseArgs(argv) {
  const args = { extDir: EXT_DIR, docSchema: DOC_SCHEMA, imDoc: IM_DOC, selftest: false };
  const paths = { '--ext-dir=': 'extDir', '--doc-schema=': 'docSchema', '--im-doc=': 'imDoc' };
  for (const arg of argv) {
    if (arg === '--selftest') args.selftest = true;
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
async function loadModules(extDir) {
  const dir = fs.mkdtempSync(path.join(CHAT_ROOT, `.gate-tmp-${process.pid}-`));
  try {
    const rewrite = (js) => js.replace(/(from\s+['"])(\.{1,2}\/[^'"]+)(['"])/g, '$1$2.mjs$3');
    const toSrc = (logical) => {
      if (logical.startsWith('editor/extensions/'))
        return path.join(extDir, logical.slice('editor/extensions/'.length));
      if (logical.startsWith('doc/')) return path.join(DOC_DIR, logical.slice('doc/'.length));
      return fail(`импорт вне editor/extensions и doc: ${logical}`);
    };
    const queue = ['editor/extensions/schema', 'editor/extensions/limits', 'doc/wireDoc'];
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
    const [schema, limits, wire, docSchema, core] = await Promise.all(
      [
        'editor/extensions/schema.mjs',
        'editor/extensions/limits.mjs',
        'doc/wireDoc.mjs',
        'doc/docSchema.mjs',
        'core.mjs',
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
  const m = await loadModules(args.extDir);
  const bad = [...checkConstants(args), ...checkLimits(m)];
  if (bad.length > 0) fail(`\n  ${bad.join('\n  ')}`);
  console.log(`${TAG} PASS — пределы таблиц`);
}

await main();
