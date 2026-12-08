#!/usr/bin/env node
// [check-lk-island] Гейт изоляции острова .lk-root (Phase 48, CHT-07, CHT-11, LNK-13; ДС §12).
//
// Структурные правила (скан packages/link-design/src и packages/chat/src, если есть):
//   [A] --lk-* объявляются только в селекторах с .lk-root;
//   [B] --lk-* не объявляются на :root / html / body;
//   [C] LkRoot.svelte не импортирует @trackly/kit / тему и не содержит portal;
//   [D] нет --tr-* и @trackly/kit/components/ (ДС Trackly не протекает в остров);
//   [E] нет добавления узлов в document.body (модалки живут внутри острова).
// Поведение (стенд _rune-harness): islandAttrs — перенос трёх проверок assertIsolation прототипа:
//   [I1] контракт значений; [I2] смена только linkWindow не меняет результат;
//   [I3] смена только dir меняет только data-dir; [I4] dir вне A|B|V -> A;
//   [I5] смена trackly меняет data-theme (положительный контроль).
//
// Ограничение: это скан исходников и чистая функция, не рендер (jsdom в проекте нет);
// реальная изоляция в WKWebView/WebView2 проверяется глазами.
//
// Usage: node scripts/check-lk-island.mjs [--selftest]

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { stripComments } from './_strip.mjs';
import { gateMain, installHarness, PKGS } from './_rune-harness.mjs';

const TAG = '[check-lk-island]';
const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', '..');
const ISLAND = 'packages/link-design/src/islandAttrs.ts';
const EXTS = new Set(['.scss', '.css', '.svelte', '.ts']);

function walk(dir, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const f = path.join(dir, e.name);
    if (e.isDirectory()) walk(f, out);
    else if (EXTS.has(path.extname(e.name))) out.push(f);
  }
  return out;
}

/** Блоки стилей файла: для .svelte — содержимое <style>, для scss/css — весь текст. */
function styleText(file, text) {
  const ext = path.extname(file);
  if (ext === '.scss' || ext === '.css') return text;
  if (ext !== '.svelte') return '';
  return [...text.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map((m) => m[1]).join('\n');
}

/** Для каждого объявления --lk-*: цепочка селекторов вложенности. */
function lkDeclarations(css) {
  const out = [];
  const stack = [];
  let buf = '';
  for (let i = 0; i < css.length; i++) {
    const c = css[i];
    if (c === '{') {
      stack.push(buf.trim());
      buf = '';
    } else if (c === '}') {
      stack.pop();
      buf = '';
    } else if (c === ';') {
      const m = /^\s*(--lk-[\w-]+)\s*:/.exec(buf);
      if (m) out.push({ name: m[1], chain: [...stack] });
      buf = '';
    } else buf += c;
  }
  const m = /^\s*(--lk-[\w-]+)\s*:/.exec(buf);
  if (m) out.push({ name: m[1], chain: [...stack] });
  return out;
}

export function scan(root) {
  const v = [];
  const dirs = ['packages/link-design/src', 'packages/chat/src'].map((d) => path.join(root, d));
  let files = 0;
  for (const dir of dirs) {
    for (const file of walk(dir)) {
      files++;
      const rel = path.relative(root, file).split(path.sep).join('/');
      const raw = fs.readFileSync(file, 'utf8');
      const text = stripComments(raw);
      for (const d of lkDeclarations(stripComments(styleText(file, raw)))) {
        const last = d.chain[d.chain.length - 1] ?? '';
        const inRoot = d.chain.some((s) => s.includes('.lk-root'));
        if (/(^|[\s,])(:root|html|body)(?![\w-])/.test(last) && !inRoot) {
          v.push(`[B] ${rel}: ${d.name} объявлен на :root/html/body`);
        } else if (!inRoot) {
          v.push(`[A] ${rel}: ${d.name} объявлен вне .lk-root (селектор «${last}»)`);
        }
      }
      if (/--tr-/.test(text)) v.push(`[D] ${rel}: токен ДС Trackly --tr-*`);
      if (/@trackly\/kit\/components\//.test(text))
        v.push(`[D] ${rel}: импорт @trackly/kit/components/`);
      if (/document\s*\.\s*body\s*\.\s*(append|appendChild|prepend|insertAdjacent)/.test(text))
        v.push(`[E] ${rel}: добавление узла в document.body`);
      if (/appendChild\(\s*document\s*\.\s*body/.test(text))
        v.push(`[E] ${rel}: добавление узла в document.body`);
      if (path.basename(file) === 'LkRoot.svelte') {
        if (/@trackly\/kit/.test(text) || /theme\.svelte/.test(text))
          v.push(`[C] ${rel}: LkRoot читает темы kit`);
        if (/portal/i.test(text)) v.push(`[C] ${rel}: portal в корне острова`);
      }
    }
  }
  if (!fs.existsSync(path.join(root, 'packages/link-design/src/LkRoot.svelte')))
    v.push('[C] packages/link-design/src/LkRoot.svelte отсутствует');
  if (files === 0) v.push('[A] скан пуст — вакуум недопустим');
  return v;
}

function copyTree(src, dst) {
  if (!fs.existsSync(src)) return;
  fs.mkdirSync(dst, { recursive: true });
  for (const e of fs.readdirSync(src, { withFileTypes: true })) {
    if (e.name === 'node_modules') continue;
    const s = path.join(src, e.name);
    const d = path.join(dst, e.name);
    if (e.isDirectory()) copyTree(s, d);
    else fs.copyFileSync(s, d);
  }
}

function structuralSelftest() {
  const add = (rel, text) => (r) => {
    const f = path.join(r, rel);
    fs.mkdirSync(path.dirname(f), { recursive: true });
    fs.appendFileSync(f, text);
  };
  const LD = 'packages/link-design/src/';
  const cases = [
    ['контроль (реальное дерево)', () => {}, null],
    ['--lk-* вне .lk-root [A]', add(LD + 'm1.scss', '.foo { --lk-x: 1; }\n'), 'A'],
    ['--lk-* на :root [B]', add(LD + 'm2.scss', ':root { --lk-x: 1; }\n'), 'B'],
    [
      '--lk-* в <style> .svelte вне острова [A]',
      add(LD + 'm3.svelte', '<style>\n.b { --lk-y: 2; }\n</style>\n'),
      'A',
    ],
    [
      '--tr-* внутри пакета [D]',
      add(LD + 'm4.scss', '.lk-root .a { color: var(--tr-text); }\n'),
      'D',
    ],
    [
      'kit/components внутри пакета [D]',
      add(LD + 'm5.ts', "import B from '@trackly/kit/components/Button.svelte';\n"),
      'D',
    ],
    [
      'портал/kit в LkRoot [C]',
      add(
        LD + 'LkRoot.svelte',
        "\n<!-- -->\n<script>import { t } from '@trackly/kit/stores/theme.svelte';</script>\n",
      ),
      'C',
    ],
    [
      'portal в LkRoot [C]',
      add(LD + 'LkRoot.svelte', '\n<script>const portal = 1;</script>\n'),
      'C',
    ],
    [
      'append в body [E]',
      add(LD + 'm6.ts', 'document.body.append(document.createElement("div"));\n'),
      'E',
    ],
    [
      'комментарий не считается',
      add(LD + 'm7.ts', '// var(--tr-x) document.body.append(x)\n'),
      null,
    ],
    [
      '--lk-* внутри вложенного .lk-root допустимо',
      add(LD + 'm8.scss', '.lk-root { .a { --lk-z: 1; } }\n'),
      null,
    ],
  ];
  let failed = 0;
  for (const [name, mutate, expect] of cases) {
    const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'lki-'));
    try {
      copyTree(path.join(REPO, 'packages/link-design'), path.join(tmp, 'packages/link-design'));
      copyTree(path.join(REPO, 'packages/chat'), path.join(tmp, 'packages/chat'));
      mutate(tmp);
      const v = scan(tmp);
      const codes = new Set(v.map((x) => /^\[(\w)\]/.exec(x)?.[1]));
      const ok = expect === null ? v.length === 0 : codes.has(expect);
      console.log(
        `${TAG} [selftest] ${ok ? 'OK ' : 'FAIL'} ${name}${expect ? ` -> ${expect}` : ''}`,
      );
      if (!ok) {
        failed++;
        for (const x of v) console.log(`    ${x}`);
      }
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  }
  if (failed) {
    console.error(`${TAG} структурный selftest FAIL — ${failed} из ${cases.length}`);
    process.exit(1);
  }
  console.log(`${TAG} структурный selftest OK — ${cases.length} случаев`);
}

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const mod = await import(
    (await import('node:url')).pathToFileURL(path.join(PKGS, 'link-design/src/islandAttrs.ts')).href
  );
  const bad = [];
  const expect = (code, cond, msg) => {
    if (!cond) bad.push(`[${code}] ${msg}`);
  };
  const f = mod.islandAttrs;
  const base = f({ trackly: 'dark', linkWindow: 'light', dir: 'B' });
  expect(
    'I1',
    base['data-theme'] === 'dark' && base['data-dir'] === 'B' && Object.keys(base).length === 2,
    `I1: ${JSON.stringify(base)}`,
  );
  const lw = f({ trackly: 'dark', linkWindow: 'dark', dir: 'B' });
  expect(
    'I2',
    JSON.stringify(lw) === JSON.stringify(base),
    `I2: смена linkWindow изменила ${JSON.stringify(lw)}`,
  );
  const d = f({ trackly: 'dark', linkWindow: 'light', dir: 'V' });
  expect(
    'I3',
    d['data-theme'] === base['data-theme'] && d['data-dir'] === 'V' && base['data-dir'] === 'B',
    `I3: ${JSON.stringify(d)}`,
  );
  expect(
    'I4',
    f({ trackly: 'light', dir: 'Z' })['data-dir'] === 'A',
    'I4: dir вне A|B|V не привёл к A',
  );
  expect('I4', f({ trackly: 'light' })['data-dir'] === 'A', 'I4: dir по умолчанию не A');
  const t = f({ trackly: 'light', linkWindow: 'light', dir: 'B' });
  expect(
    'I5',
    t['data-theme'] === 'light' && t['data-theme'] !== base['data-theme'],
    `I5: ${JSON.stringify(t)}`,
  );
  return bad;
}

const REL = '../../' + ISLAND;
const MUTANTS = [
  {
    name: 'islandAttrs читает linkWindow',
    file: REL,
    from: "'data-theme': input.trackly === 'dark' ? 'dark' : 'light',",
    to: "'data-theme': (input.linkWindow ?? input.trackly) === 'dark' ? 'dark' : 'light',",
    expect: 'I2',
  },
  {
    name: 'dir не нормализуется',
    file: REL,
    from: "return dir === 'B' || dir === 'V' ? dir : DEFAULT_DIR;",
    to: 'return (dir ?? DEFAULT_DIR) as Dir;',
    expect: 'I4',
  },
  {
    name: 'тема острова не зависит от trackly',
    file: REL,
    from: "'data-theme': input.trackly === 'dark' ? 'dark' : 'light',",
    to: "'data-theme': 'light',",
    expect: 'I1',
  },
  {
    name: 'dir влияет на тему',
    file: REL,
    from: "'data-dir': normalizeDir(input.dir),",
    to: "'data-dir': normalizeDir(input.dir), ...(input.dir === 'V' ? { 'data-theme': 'light' } : {}),",
    expect: 'I3',
  },
];

if (!process.env.RUNE_HARNESS_CHILD) {
  const v = scan(REPO);
  if (v.length > 0) {
    for (const x of v) console.error(`${TAG} FAIL — ${x}`);
    process.exit(1);
  }
  if (process.argv.includes('--selftest')) structuralSelftest();
}

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
