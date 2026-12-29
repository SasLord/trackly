#!/usr/bin/env node
// [check-chat-file-transfer] Гейт политики «внешний файл или внутреннее перемещение»
// (Phase 49, план 26, G-9). Настоящий packages/chat/src/policies/fileTransfer.ts, данные вымышленные.
//   [F1] shouldAcceptDroppedFiles: внешний файл принимается, внутреннее перетаскивание нет;
//   [F2] shouldAcceptPastedFiles: скриншот принимается, копия картинки из редактора (data-pm-slice +
//        data-attachment-id) нет, срез чужого ProseMirror с настоящим файлом — да (WR-07),
//        один data-attachment-id маркером не считается, чужой <img src=https> принимается,
//        HTML с таблицей (Excel кладёт рядом картинку) не принимается (Phase 54);
//   [F3] isInternalDrag: null, объект без совпадения, объект внутри .ProseMirror;
//   [F5] splitDropped: папка отделена от файлов и названа, без записей файловой системы берётся files;
//   [F4] текстовый разбор DropOverlay.svelte и Composer.svelte: проводка политики.
// Ограничение: поведение WebView2 на Windows гейт не проверяет (подтверждает человек, план 49-28).
//
// Usage: node scripts/check-chat-file-transfer.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, PKGS, SRC } from './_rune-harness.mjs';

const TAG = '[check-chat-file-transfer]';
const POL = path.join(PKGS, 'chat/src/policies/fileTransfer.ts');
const REL = '../../packages/chat/src/policies/fileTransfer.ts';
const REL_DO = '../../packages/chat/src/editor/DropOverlay.svelte';
const REL_CO = '../../packages/chat/src/components/Composer.svelte';

const strip = (s) =>
  s
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/<!--[\s\S]*?-->/g, '')
    .replace(/(^|[^:])\/\/[^\n]*/g, '$1');

function readMut(rel, overrides, bad) {
  let src = fs.readFileSync(path.join(SRC, rel), 'utf8');
  for (const [from, to] of overrides[path.join(SRC, rel)] ?? []) {
    if (src.split(from).length - 1 !== 1) bad.push(`[F4] якорь мутации не уникален: ${from}`);
    src = src.replace(from, to);
  }
  return strip(src);
}

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const m = await import(pathToFileURL(POL).href);
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  eq(
    'F1',
    'внешний файл',
    m.shouldAcceptDroppedFiles({ types: ['Files'], internalDrag: false }),
    true,
  );
  eq(
    'F1',
    'внутреннее перетаскивание (Windows: img как файл)',
    m.shouldAcceptDroppedFiles({
      types: ['Files', 'text/html', 'text/uri-list'],
      internalDrag: true,
    }),
    false,
  );
  eq(
    'F1',
    'нет файлов',
    m.shouldAcceptDroppedFiles({ types: ['text/plain'], internalDrag: false }),
    false,
  );

  eq('F2', 'скриншот', m.shouldAcceptPastedFiles({ fileCount: 1, html: '' }), true);
  eq(
    'F2',
    'копия из редактора',
    m.shouldAcceptPastedFiles({
      fileCount: 1,
      html: '<img data-pm-slice="1 1 []" data-attachment-id="5" src="x">',
    }),
    false,
  );
  eq(
    'F2',
    'чужой ProseMirror-редактор с настоящим файлом (WR-07)',
    m.shouldAcceptPastedFiles({ fileCount: 1, html: '<p data-pm-slice="1 1 []">отчёт</p>' }),
    true,
  );
  eq(
    'F2',
    'один data-attachment-id не маркер',
    m.shouldAcceptPastedFiles({ fileCount: 1, html: '<img data-attachment-id="5" src="x">' }),
    true,
  );
  eq('F2', 'нет файлов', m.shouldAcceptPastedFiles({ fileCount: 0, html: '' }), false);
  eq(
    'F2',
    'чужой img',
    m.shouldAcceptPastedFiles({ fileCount: 1, html: '<img src="https://example.org/a.png">' }),
    true,
  );

  eq(
    'F2',
    'таблица Excel с картинкой рядом',
    m.shouldAcceptPastedFiles({ fileCount: 1, html: '<html><table border=0><tr></tr></table>' }),
    false,
  );
  eq(
    'F2',
    'таблица в другом регистре',
    m.shouldAcceptPastedFiles({ fileCount: 1, html: '<TABLE>\n<TR></TR></TABLE>' }),
    false,
  );
  eq(
    'F2',
    'тег с похожим именем не таблица',
    m.shouldAcceptPastedFiles({ fileCount: 1, html: '<tableau-viz></tableau-viz>' }),
    true,
  );

  eq('F3', 'null', m.isInternalDrag(null), false);
  eq('F3', 'не Element', m.isInternalDrag('x'), false);
  eq('F3', 'вне редактора', m.isInternalDrag({ closest: () => null }), false);
  eq('F3', 'внутри редактора', m.isInternalDrag({ closest: () => ({}) }), true);

  const item = (name, isDirectory = false) => ({
    kind: 'file',
    getAsFile: () => name,
    webkitGetAsEntry: () => ({ isDirectory, name }),
  });
  const text = { kind: 'string', getAsFile: () => null };
  eq(
    'F5',
    'папка среди файлов',
    m.splitDropped({ items: [item('а.pdf'), item('Отчёты', true), text], files: ['а.pdf', 'x'] }),
    { files: ['а.pdf'], folders: ['Отчёты'] },
  );
  eq('F5', 'одни папки', m.splitDropped({ items: [item('Отчёты', true)], files: ['x'] }), {
    files: [],
    folders: ['Отчёты'],
  });
  eq('F5', 'без items', m.splitDropped({ files: ['а.pdf'] }), { files: ['а.pdf'], folders: [] });
  eq(
    'F5',
    'без webkitGetAsEntry',
    m.splitDropped({ items: [{ kind: 'file', getAsFile: () => 'а.pdf' }] }),
    { files: ['а.pdf'], folders: [] },
  );

  const dov = readMut(REL_DO, overrides, bad);
  const com = readMut(REL_CO, overrides, bad);
  if (!/fileTransfer/.test(dov)) bad.push('[F4] DropOverlay не импортирует fileTransfer');
  if (!/addEventListener\(\s*'dragstart'\s*,\s*[\w$]+\s*,\s*true\s*\)/.test(dov))
    bad.push('[F4] DropOverlay: нет слушателя dragstart с capture=true');
  if (!/shouldAcceptDroppedFiles\(/.test(dov))
    bad.push('[F4] DropOverlay: нет вызова shouldAcceptDroppedFiles');
  if (
    !/= splitDropped\(e\.dataTransfer\);/.test(dov) ||
    !/for \(const name of folders\)\s*showChatToast\('error', `«\$\{name\}» — это папка\./.test(dov)
  )
    bad.push('[F4] DropOverlay не называет брошенную папку');
  if (!/fileTransfer/.test(com)) bad.push('[F4] Composer не импортирует fileTransfer');
  const body = /function onPaste\([^)]*\)[^{]*\{([\s\S]*?)\n {2}\}/.exec(com)?.[1] ?? '';
  const iPol = body.indexOf('shouldAcceptPastedFiles(');
  const iAdd = body.indexOf('addFiles(');
  if (iPol < 0) bad.push('[F4] Composer.onPaste не вызывает shouldAcceptPastedFiles');
  else if (iAdd >= 0 && iPol > iAdd) bad.push('[F4] Composer.onPaste: политика после addFiles');
  return bad;
}

const POLM = (name, from, to, expect) => ({ name, file: REL, from, to, expect });
const MUTANTS = [
  POLM('папка уходит как файл', 'if (entry?.isDirectory) {', 'if (false) {', 'F5'),
  {
    name: 'о папке не сказано',
    file: REL_DO,
    from: 'for (const name of folders)',
    to: 'for (const name of [])',
    expect: 'F4',
  },
  POLM('drop всегда принимает', 'if (args.internalDrag) return false;', '', 'F1'),
  POLM('paste без проверки html', 'return !isOwnImageCopy(args.html);', 'return true;', 'F2'),
  POLM('таблица принимается как файл', 'if (TABLE_HTML.test(args.html)) return false;', '', 'F2'),
  POLM(
    'маркером считается data-attachment-id',
    '  return isInternalPaste(html) && /\\bdata-attachment-id=/u.test(html);',
    "  return isInternalPaste(html) || html.includes('data-attachment-id');",
    'F2',
  ),
  POLM(
    'WR-07: маркером считается один data-pm-slice',
    '  return isInternalPaste(html) && /\\bdata-attachment-id=/u.test(html);',
    '  return isInternalPaste(html);',
    'F2',
  ),
  POLM(
    'isInternalDrag всегда false',
    'return t.closest(EDITOR_SURFACE_SELECTOR) != null;',
    'return false;',
    'F3',
  ),
  {
    name: 'в Composer удалён вызов политики',
    file: REL_CO,
    from: '!shouldAcceptPastedFiles({',
    to: '!(({ fileCount }) => fileCount > 0)({',
    expect: 'F4',
  },
  {
    name: 'удалён dragstart-слушатель',
    file: REL_DO,
    from: "el.addEventListener('dragstart', start, true);",
    to: '',
    expect: 'F4',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
