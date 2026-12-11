#!/usr/bin/env node
// [check-attachments-viewer] Гейт окна просмотра вложений (Phase 49, план 27, G-7 и G-10).
// Настоящий packages/attachments/src/zoomMode.ts, данные вымышленные.
//   [Z1] parseZoomMode: белый список четырёх режимов, остальное даёт 'fit';
//   [Z2] fitSize: режимы fit/width/height/actual, увеличение, округление, нулевые входы;
//   [Z3] load/save с подменой хранилища, бросающее хранилище не ломает просмотр.
// Ограничение: вид и прокрутку на экране гейт не проверяет (подтверждает человек, план 49-28).
//
// Usage: node scripts/check-attachments-viewer.mjs [--selftest]

import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, PKGS } from './_rune-harness.mjs';

const TAG = '[check-attachments-viewer]';
const ZM = path.join(PKGS, 'attachments/src/zoomMode.ts');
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

  const fs = (mode, nw, nh, sw, sh) => m.fitSize(mode, { w: nw, h: nh }, { w: sw, h: sh });
  eq('Z2', 'fit увеличивает', fs('fit', 800, 600, 1600, 1200), { width: 1600, height: 1200 });
  eq('Z2', 'fit уменьшает', fs('fit', 1600, 1200, 800, 1000), { width: 800, height: 600 });
  eq('Z2', 'width', fs('width', 800, 600, 400, 1000), { width: 400, height: 300 });
  eq('Z2', 'width высокая', fs('width', 400, 2000, 400, 1000), { width: 400, height: 2000 });
  eq('Z2', 'height', fs('height', 800, 600, 1000, 300), { width: 400, height: 300 });
  eq('Z2', 'height широкая', fs('height', 2000, 400, 1000, 200), { width: 1000, height: 200 });
  eq('Z2', 'actual', fs('actual', 800, 600, 100, 100), { width: 800, height: 600 });
  eq('Z2', 'округление вниз', fs('fit', 3, 3, 10, 10), { width: 10, height: 10 });
  eq('Z2', 'округление дроби', fs('width', 3, 2, 10, 10), { width: 10, height: 6 });
  eq('Z2', 'минимум 1', fs('width', 1000, 1, 10, 10), { width: 10, height: 1 });
  eq('Z2', 'нулевая картинка', fs('fit', 0, 10, 10, 10), { width: 0, height: 0 });
  eq('Z2', 'нулевая сцена', fs('fit', 10, 10, 0, 10), { width: 0, height: 0 });
  eq('Z2', 'отрицательная сцена', fs('width', 10, 10, -5, 10), { width: 0, height: 0 });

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
  return bad;
}

const MUTANTS = [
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
