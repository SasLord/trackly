#!/usr/bin/env node
// [check-attachments-viewer] Гейт окна просмотра вложений (Phase 49, план 27, G-7 и G-10).
// Настоящий packages/attachments/src/zoomMode.ts, данные вымышленные.
//   [Z1] parseZoomMode: белый список четырёх режимов, остальное даёт 'fit';
//   [Z2] fitSize: режимы fit/width/height/actual, увеличение, округление, нулевые входы;
//   [Z3] load/save с подменой хранилища, бросающее хранилище не ломает просмотр;
//   [V1-V6] текстовый разбор AttachmentViewer.svelte: нет vh, нет серого фона сцены,
//        футер с четырьмя режимами, load/save/fitSize вызываются, явная раскладка сцены.
// Ограничение: вид и прокрутку на экране гейт не проверяет (подтверждает человек, план 49-28).
//
// Usage: node scripts/check-attachments-viewer.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, PKGS, SRC } from './_rune-harness.mjs';

const TAG = '[check-attachments-viewer]';
const ZM = path.join(PKGS, 'attachments/src/zoomMode.ts');
const REL_AV = '../../packages/attachments/src/AttachmentViewer.svelte';
const REL_ZM = '../../packages/attachments/src/zoomMode.ts';

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const m = await import(pathToFileURL(ZM).href);
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };

  for (const v of ['fit', 'width', 'height', 'actual'])
    eq('Z1', `допустимое ${v}`, m.parseZoomMode(v), v);
  for (const v of [null, '', 'x', 5, 'FIT', undefined])
    eq('Z1', `недопустимое ${JSON.stringify(v)}`, m.parseZoomMode(v), 'fit');

  const fz = (mode, nw, nh, sw, sh) => m.fitSize(mode, { w: nw, h: nh }, { w: sw, h: sh });
  eq('Z2', 'fit увеличивает', fz('fit', 800, 600, 1600, 1200), { width: 1600, height: 1200 });
  eq('Z2', 'fit уменьшает', fz('fit', 1600, 1200, 800, 1000), { width: 800, height: 600 });
  eq('Z2', 'width', fz('width', 800, 600, 400, 1000), { width: 400, height: 300 });
  eq('Z2', 'width высокая', fz('width', 400, 2000, 400, 1000), { width: 400, height: 2000 });
  eq('Z2', 'height', fz('height', 800, 600, 1000, 300), { width: 400, height: 300 });
  eq('Z2', 'height широкая', fz('height', 2000, 400, 1000, 200), { width: 1000, height: 200 });
  eq('Z2', 'actual', fz('actual', 800, 600, 100, 100), { width: 800, height: 600 });
  eq('Z2', 'округление вниз', fz('fit', 3, 3, 10, 10), { width: 10, height: 10 });
  eq('Z2', 'округление дроби', fz('width', 3, 2, 10, 10), { width: 10, height: 6 });
  eq('Z2', 'минимум 1', fz('width', 1000, 1, 10, 10), { width: 10, height: 1 });
  eq('Z2', 'нулевая картинка', fz('fit', 0, 10, 10, 10), { width: 0, height: 0 });
  eq('Z2', 'нулевая сцена', fz('fit', 10, 10, 0, 10), { width: 0, height: 0 });
  eq('Z2', 'отрицательная сцена', fz('width', 10, 10, -5, 10), { width: 0, height: 0 });

  const mem = new Map();
  const store = { getItem: (k) => mem.get(k) ?? null, setItem: (k, v) => mem.set(k, v) };
  eq('Z3', 'пустое хранилище', m.loadZoomMode(store), 'fit');
  m.saveZoomMode('height', store);
  eq('Z3', 'ключ', [...mem.keys()], ['trackly:attachments:viewer-zoom']);
  eq('Z3', 'чтение записанного', m.loadZoomMode(store), 'height');
  mem.set('trackly:attachments:viewer-zoom', 'мусор');
  eq('Z3', 'порча значения', m.loadZoomMode(store), 'fit');
  const boom = {
    getItem: () => {
      throw new Error('нет доступа');
    },
    setItem: () => {
      throw new Error('нет доступа');
    },
  };
  let loaded = 'бросило';
  try {
    loaded = m.loadZoomMode(boom);
  } catch {
    // остаётся 'бросило'
  }
  eq('Z3', 'бросающее чтение', loaded, 'fit');
  let threw = false;
  try {
    m.saveZoomMode('width', boom);
  } catch {
    threw = true;
  }
  eq('Z3', 'бросающая запись молчит', threw, false);

  // Текстовая часть. Правки мутанта применяются к тексту исходника.
  const avPath = path.join(PKGS, 'attachments/src/AttachmentViewer.svelte');
  let src = fs.readFileSync(avPath, 'utf8');
  for (const [from, to] of overrides[path.join(SRC, REL_AV)] ?? []) {
    if (src.split(from).length - 1 !== 1) bad.push(`[V1] якорь мутации не уникален: ${from}`);
    src = src.replace(from, to);
  }
  const code = src
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/<!--[\s\S]*?-->/g, '')
    .replace(/(^|[^:])\/\/[^\n]*/g, '$1');
  const ruleOf = (sel) => {
    const r = [...code.matchAll(new RegExp(`(^|\\n)[ \\t]*${sel}\\s*\\{([^}]*)\\}`, 'g'))];
    return r.length === 1 ? r[0][2] : null;
  };
  if (/\b(70|75)vh\b|min-height:\s*70/.test(code))
    bad.push('[V1] в AttachmentViewer остались 70vh/75vh');
  const stage = ruleOf('\\.stage');
  if (stage === null) bad.push('[V2] нет единственного правила .stage { }');
  else {
    if (/surface-sunken/.test(stage)) bad.push('[V2] .stage окрашена серым фоном (surface-sunken)');
    if (/align-items:\s*center|justify-content:\s*center/.test(stage))
      bad.push('[V6] .stage с жёстким центрированием');
    if (!/overflow:\s*auto/.test(stage)) bad.push('[V6] .stage без overflow: auto');
    if (!/scrollbar-gutter:\s*stable/.test(stage))
      bad.push('[V6] .stage без scrollbar-gutter: stable');
  }
  const photo = ruleOf('\\.photo');
  if (photo === null) bad.push('[V6] нет единственного правила .photo { }');
  else {
    if (!/margin:\s*auto/.test(photo)) bad.push('[V6] .photo без margin: auto');
    if (!/flex:\s*none/.test(photo)) bad.push('[V6] .photo без flex: none');
  }
  if (/stage-scroll/.test(code)) bad.push('[V6] остался stage-scroll');
  const footer = /\{#snippet footer\(\)\}([\s\S]*?)\{\/snippet\}/.exec(code);
  const ft = footer ? footer[1] : '';
  if (
    (ft.match(/<IconZoomMode\b/g) ?? []).length !== 1 ||
    !/\{#each ZOOM_MODES as m \(m\)\}/.test(ft)
  )
    bad.push('[V3] в footer нет перебора режимов с IconZoomMode');
  if (!/ariaPressed=\{zoomMode === m\}/.test(ft)) bad.push('[V3] у кнопок режима нет ariaPressed');
  for (const mode of ['fit', 'width', 'height', 'actual'])
    if (!(m.ZOOM_MODES ?? []).includes(mode)) bad.push(`[V3] ZOOM_MODES без ${mode}`);
  if (!/loadZoomMode\(/.test(code) || !/saveZoomMode\(/.test(code))
    bad.push('[V4] нет вызовов loadZoomMode/saveZoomMode');
  if (!/saveZoomMode\(mode\)/.test(code)) bad.push('[V4] выбор режима не сохраняется');
  if (!/fitSize\(zoomMode/.test(code) || !/style:width=/.test(code))
    bad.push('[V5] размер изображения не из fitSize');
  return bad;
}

const AV_MUTANTS = [
  {
    name: 'жёсткое центрирование сцены',
    from: '    display: flex;\n    overflow: auto;',
    to: '    display: flex;\n    align-items: center;\n    justify-content: center;\n    overflow: auto;',
    expect: 'V6',
  },
  { name: 'без scrollbar-gutter', from: '    scrollbar-gutter: stable;\n', to: '', expect: 'V6' },
  {
    name: 'img без flex: none',
    from: '    flex: none;\n    margin: auto;',
    to: '    margin: auto;',
    expect: 'V6',
  },
  {
    name: 'min-height: 70vh вернулся',
    from: '    flex: 1;\n    min-height: 0;\n    display: flex;\n    overflow: auto;',
    to: '    flex: 1;\n    min-height: 70vh;\n    display: flex;\n    overflow: auto;',
    expect: 'V1',
  },
  { name: 'нет saveZoomMode при выборе', from: '    saveZoomMode(mode);\n', to: '', expect: 'V4' },
  {
    name: 'одна из иконок убрана',
    from: '{#each ZOOM_MODES as m (m)}',
    to: '{#each ZOOM_MODES.slice(1) as m (m)}',
    expect: 'V3',
  },
  {
    name: 'серый фон сцены вернулся',
    from: '    scrollbar-gutter: stable;\n    border-radius',
    to: '    scrollbar-gutter: stable;\n    background: var(--tr-surface-sunken);\n    border-radius',
    expect: 'V2',
  },
].map((x) => ({ ...x, file: REL_AV }));

const MUTANTS = [
  ...AV_MUTANTS,
  {
    name: 'fit без увеличения',
    file: REL_ZM,
    from: 'scale = Math.min(stage.w / natural.w, stage.h / natural.h);',
    to: 'scale = Math.min(1, stage.w / natural.w, stage.h / natural.h);',
    expect: 'Z2',
  },
  {
    name: 'width и height поменяны местами',
    file: REL_ZM,
    edits: [
      [
        "else if (mode === 'width') scale = stage.w / natural.w;",
        "else if (mode === 'width') scale = stage.h / natural.h;",
      ],
    ],
    expect: 'Z2',
  },
  {
    name: 'parse принимает любую строку',
    file: REL_ZM,
    from: "return raw === 'fit' || raw === 'width' || raw === 'height' || raw === 'actual'\n    ? raw\n    : DEFAULT_ZOOM;",
    to: "return typeof raw === 'string' && raw !== '' ? (raw as ZoomMode) : DEFAULT_ZOOM;",
    expect: 'Z1',
  },
  {
    name: 'save без try/catch',
    file: REL_ZM,
    from: '  try {\n    storage?.setItem(ZOOM_KEY, mode);\n  } catch {\n    // localStorage недоступен: просмотр не ломаем.\n  }',
    to: '  storage?.setItem(ZOOM_KEY, mode);',
    expect: 'Z3',
  },
  {
    name: 'load без try/catch',
    file: REL_ZM,
    from: '  try {\n    return parseZoomMode(storage?.getItem(ZOOM_KEY) ?? null);\n  } catch {\n    return DEFAULT_ZOOM;\n  }',
    to: '  return parseZoomMode(storage?.getItem(ZOOM_KEY) ?? null);',
    expect: 'Z3',
  },
  {
    name: 'нулевые входы без защиты',
    file: REL_ZM,
    from: 'if (!(natural.w > 0) || !(natural.h > 0) || !(stage.w > 0) || !(stage.h > 0)) {',
    to: 'if (false) {',
    expect: 'Z2',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
