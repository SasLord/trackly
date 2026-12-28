#!/usr/bin/env node
// [check-lk-tokens] Гейт паритета токенов ДС Link (Phase 48, LNK-13, CHT-07).
//
// Сверяет packages/link-design/src/styles/tokens.scss с блоком `@section: tokens`
// утверждённого прототипа Фазы 46 с поправками scripts/lk-token-overrides.mjs: множества селекторов, имён и значений должны
// совпасть точно (после нормализации пробелов, регистра и кавычек — prettier
// переписывает их в tokens.scss). Отдельно: `--lk-*` только в селекторах `.lk-root…`,
// никаких правил на :root, html, body (ДС §12, UI-SPEC §14.1).
//
// Usage:
//   node scripts/check-lk-tokens.mjs [--dir=<прототип>] [--tokens=<tokens.scss>]
//   node scripts/check-lk-tokens.mjs --selftest   # мутанты tokens.scss должны краснить гейт
// Zero-dependency, Node 20-совместимо.

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import { applyOverrides } from '../../scripts/lk-token-overrides.mjs';

const __filename = fileURLToPath(import.meta.url);
const REPO = path.resolve(path.dirname(__filename), '../..');
const DEFAULT_DIR = path.join(REPO, '.planning/phases/46-link-design-gate/prototype');
const DEFAULT_TOKENS = path.join(REPO, 'packages/link-design/src/styles/tokens.scss');
const TAG = '[check-lk-tokens]';

function parseArgs(argv) {
  const a = { dir: DEFAULT_DIR, tokens: DEFAULT_TOKENS, selftest: false };
  for (const x of argv) {
    if (x.startsWith('--dir=')) a.dir = path.resolve(process.cwd(), x.slice(6));
    else if (x.startsWith('--tokens=')) a.tokens = path.resolve(process.cwd(), x.slice(9));
    else if (x === '--selftest') a.selftest = true;
  }
  return a;
}

const normSel = (s) => s.replace(/\s+/g, '').replace(/'/g, '"');
const normVal = (v) =>
  v
    .replace(/'/g, '"')
    .replace(/(^|[^\d])\.(\d)/g, '$10.$2')
    .replace(/\s+/g, ' ')
    .replace(/\s*,\s*/g, ',')
    .trim()
    .toLowerCase();

// Разбор CSS/SCSS без вложенности: список {sel, decls:{имя:значение}} + все селекторы с --lk-.
function parseRules(css) {
  const clean = css.replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '');
  const rules = [];
  const re = /([^{}]+)\{([^{}]*)\}/g;
  let m;
  while ((m = re.exec(clean))) {
    const decls = {};
    const dups = [];
    for (const d of m[2].split(';')) {
      const i = d.indexOf(':');
      if (i < 0) continue;
      const name = d.slice(0, i).trim();
      if (!name) continue;
      if (name in decls) dups.push(name);
      decls[name] = normVal(d.slice(i + 1));
    }
    rules.push({ sel: normSel(m[1]), decls, dups });
  }
  return rules;
}

function protoRules(dir) {
  const file = dir.endsWith('.html') ? dir : path.join(dir, 'index.html');
  const html = fs.readFileSync(file, 'utf8');
  const sec = html.match(/<!-- @section: tokens -->([\s\S]*?)<!-- @endsection: tokens -->/);
  if (!sec) return { error: 'в прототипе нет блока @section: tokens' };
  return {
    rules: parseRules(applyOverrides(sec[1]).replace(/<\/?style>/g, '')).filter((r) =>
      r.sel.startsWith('.lk-root'),
    ),
  };
}

// Присутствие (Фаза 55.2, D-08, UI-SPEC §1.4): три токена в каждом из шести блоков и контраст
// нетекстового элемента (WCAG 1.4.11) к фону, видному сквозь вырез аватара. Контраст текста
// тонов событий (Фаза 56) считает check-contrast.mjs, раздел R5.
const PRESENCE = ['--lk-presence-online', '--lk-presence-away', '--lk-presence-offline'];
const PRESENCE_BGS = [
  '--lk-bg',
  '--lk-surface',
  '--lk-side',
  '--lk-side-hover',
  '--lk-side-selected',
  '--lk-sunken', // фон чипа PeoplePicker
];
// Тона событий и статусов (Фаза 56, DSN-04): новые токены есть в каждом из шести блоков, и ни один
// тон не совпадает с акцентом направления.
const STATUS_NEW = ['--lk-info-text', '--lk-success-text'];
const STATUS_ALL = [...STATUS_NEW, '--lk-warning-text', '--lk-danger-text', '--lk-text-2'];
const ACCENTS = ['--lk-accent', '--lk-accent-text'];
const BLOCKS = ['A', 'B', 'V'].flatMap((d) => ['light', 'dark'].map((t) => [d, t]));

// Единственное исключение из 3:1: серое кольцо на выбранной строке сайдбара направления А
// (2.90-2.91). Допущено UI-SPEC §1.4: состояние дублируют форма кольца, подсказка и aria-label.
const contrastFloor = (dir, token, bg) =>
  dir === 'A' && token === '--lk-presence-offline' && bg === '--lk-side-selected' ? 2.85 : 3.0;

function luminance(hex) {
  const [r, g, b] = [1, 3, 5]
    .map((i) => parseInt(hex.slice(i, i + 2), 16) / 255)
    .map((c) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
}

const contrast = (a, b) => {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
};

function checkPresenceAndStatus(rules) {
  const errs = [];
  const hex = /^#[0-9a-f]{6}$/;
  for (const [dir, theme] of BLOCKS) {
    const where = `${dir}/${theme}`;
    // Токены блока: собственные объявления плюс общие правила направления.
    const own = `[data-dir="${dir}"]`;
    const decls = {};
    for (const r of rules)
      for (const sel of r.sel.split(',')) {
        const d = /\[data-dir="(\w)"\]/.exec(sel)?.[1];
        const t = /\[data-theme="(\w+)"\]/.exec(sel)?.[1];
        if (sel.includes(own) || (!d && t)) if (!t || t === theme) Object.assign(decls, r.decls);
      }
    const block = rules.find(
      (r) => r.sel === `.lk-root[data-dir="${dir}"][data-theme="${theme}"]`,
    )?.decls;
    for (const token of STATUS_NEW)
      if (!block?.[token]) errs.push(`[status] ${where}: нет токена ${token}`);
    for (const token of STATUS_ALL)
      for (const acc of ACCENTS)
        if (decls[token] && decls[token] === decls[acc])
          errs.push(`[status] ${where}: ${token} совпадает с ${acc} (${decls[acc]})`);
    for (const token of PRESENCE) {
      const fg = decls[token];
      if (!fg) {
        errs.push(`[presence] ${where}: нет токена ${token}`);
        continue;
      }
      for (const bg of PRESENCE_BGS) {
        const back = decls[bg];
        if (!hex.test(fg) || !hex.test(back ?? '')) {
          errs.push(`[contrast] ${where}: не hex-цвет: ${token}=${fg}, ${bg}=${back}`);
          continue;
        }
        const ratio = contrast(fg, back);
        const floor = contrastFloor(dir, token, bg);
        if (ratio < floor)
          errs.push(`[contrast] ${where}: ${token} на ${bg}: ${ratio.toFixed(2)} < ${floor}`);
      }
    }
  }
  return errs;
}

function check(dir, tokensFile) {
  const errs = [];
  const p = protoRules(dir);
  if (p.error) return [p.error];
  const t = parseRules(fs.readFileSync(tokensFile, 'utf8'));
  if (p.rules.length < 9)
    errs.push(`в прототипе правил .lk-root: ${p.rules.length} (< 9) — вакуум`);

  for (const r of t) {
    if (!r.sel.startsWith('.lk-root')) errs.push(`правило вне .lk-root: «${r.sel}»`);
    if (/(^|[^\w-])(:root|html|body)\b/.test(r.sel))
      errs.push(`токены на корне документа: «${r.sel}»`);
    for (const d of r.dups) errs.push(`дубль токена ${d} в «${r.sel}»`);
  }
  const key = (rules) => {
    const m = new Map();
    for (const r of rules) {
      if (m.has(r.sel)) errs.push(`селектор повторён: «${r.sel}»`);
      m.set(r.sel, r.decls);
    }
    return m;
  };
  const pm = key(p.rules);
  const tm = key(t);
  for (const [sel, decls] of pm) {
    const td = tm.get(sel);
    if (!td) {
      errs.push(`в tokens.scss нет селектора «${sel}»`);
      continue;
    }
    for (const [n, v] of Object.entries(decls)) {
      if (!(n in td)) errs.push(`«${sel}»: нет токена ${n}`);
      else if (td[n] !== v) errs.push(`«${sel}»: ${n}: прототип «${v}», tokens.scss «${td[n]}»`);
    }
    for (const n of Object.keys(td)) if (!(n in decls)) errs.push(`«${sel}»: лишний токен ${n}`);
  }
  for (const sel of tm.keys())
    if (!pm.has(sel)) errs.push(`в tokens.scss лишний селектор «${sel}»`);
  errs.push(...checkPresenceAndStatus(t));
  return errs;
}

function selftest(dir, tokensFile) {
  const base = fs.readFileSync(tokensFile, 'utf8');
  const baseErrs = check(dir, tokensFile);
  if (baseErrs.length) {
    console.error(`${TAG} selftest: эталон не зелёный:\n  ${baseErrs.join('\n  ')}`);
    return 1;
  }
  const once = (src, anchor) => {
    const n = src.split(anchor).length - 1;
    if (n !== 1) throw new Error(`якорь «${anchor}» встречается ${n} раз (нужно 1)`);
  };
  const mutants = [
    [
      'значение изменено',
      (s) => (
        once(s, '--lk-mention-bar: #c98a00;'),
        s.replace('--lk-mention-bar: #c98a00;', '--lk-mention-bar: #c98a01;')
      ),
    ],
    [
      'токен удалён',
      (s) => (once(s, '  --lk-space-3: 12px;\n'), s.replace('  --lk-space-3: 12px;\n', '')),
    ],
    [
      'токен на :root',
      (s) => (
        once(s, ".lk-root[data-dir='V'][data-theme='light'] {"),
        s.replace(
          ".lk-root[data-dir='V'][data-theme='light'] {",
          ":root {\n  --lk-leak: 1px;\n}\n.lk-root[data-dir='V'][data-theme='light'] {",
        )
      ),
    ],
    [
      'направление удалено',
      (s) => {
        const a = ".lk-root[data-dir='B'][data-theme='dark'] {";
        once(s, a);
        const i = s.indexOf(a);
        return s.slice(0, i) + s.slice(s.indexOf('}\n', i) + 2);
      },
    ],
    // Третий элемент - метка проверки, которая обязана сработать (паритет краснит и без неё).
    [
      'токен присутствия удалён из одного блока',
      (s) => (
        once(s, '  --lk-presence-offline: #817e94;\n'),
        s.replace('  --lk-presence-offline: #817e94;\n', '')
      ),
      '[presence] V/light',
    ],
    [
      'значение присутствия ниже 3:1',
      (s) => (
        once(s, '--lk-presence-offline: #8c7b6a;'),
        s.replace('--lk-presence-offline: #8c7b6a;', '--lk-presence-offline: #c8c0b8;')
      ),
      '[contrast] B/light',
    ],
    [
      'токен статуса удалён из одного блока',
      (s) => {
        const at = s.indexOf(".lk-root[data-dir='B'][data-theme='dark'] {");
        const i = s.indexOf('  --lk-info-text: #7db0f5;\n', at);
        if (at < 0 || i < 0 || i > s.indexOf('}', at))
          throw new Error('нет токена статуса в B/dark');
        return s.slice(0, i) + s.slice(s.indexOf('\n', i) + 1);
      },
      '[status] B/dark: нет токена --lk-info-text',
    ],
    [
      'тон статуса равен акценту',
      (s) => {
        const at = s.indexOf(".lk-root[data-dir='V'][data-theme='light'] {");
        const a = '--lk-info-text: #2a63b8;';
        const i = s.indexOf(a, at);
        if (at < 0 || i < 0 || i > s.indexOf('}', at))
          throw new Error('нет токена статуса в V/light');
        return `${s.slice(0, i)}--lk-info-text: #a82d66;${s.slice(i + a.length)}`;
      },
      '[status] V/light: --lk-info-text совпадает с --lk-accent',
    ],
  ];
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'lk-tokens-'));
  let bad = 0;
  try {
    for (const [name, fn, marker] of mutants) {
      const f = path.join(tmp, 'tokens.scss');
      fs.writeFileSync(f, fn(base));
      const r = spawnSync(process.execPath, [__filename, `--dir=${dir}`, `--tokens=${f}`], {
        encoding: 'utf8',
      });
      if (r.status === 1 && (!marker || r.stderr.includes(marker)))
        console.log(`${TAG} selftest: мутант «${name}» покраснел — OK`);
      else {
        console.error(`${TAG} selftest: мутант «${name}» НЕ покраснел (код ${r.status})`);
        bad++;
      }
    }
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
  return bad ? 1 : 0;
}

const args = parseArgs(process.argv.slice(2));
if (args.selftest) process.exit(selftest(args.dir, args.tokens));
const errs = check(args.dir, args.tokens);
if (errs.length) {
  console.error(`${TAG} FAIL`);
  for (const e of errs) console.error(`  - ${e}`);
  process.exit(1);
}
console.log(`${TAG} PASS — токены tokens.scss совпадают с прототипом и поправками`);
