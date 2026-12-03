#!/usr/bin/env node
// [check-link-no-channel-words] Гейт UPD-05 / D-14: клиент Link не упоминает каналы выпусков.
//
// Зачем: сотрудник не должен узнать, что у сборок есть «стабильный»/«тестовый» каналы:
// это внутренняя кухня администратора. Слова в клиентском тексте раскрыли бы её.
//
// Что сканируется:
//   (а) .rs в crates/link-app/src и crates/link-proto/src/update.rs: ТОЛЬКО содержимое
//       строковых литералов (обычных и raw) после снятия комментариев, поэтому идентификаторы
//       вроде `mpsc::channel` и комментарии нарушением не считаются;
//   (б) все .svelte/.ts/.scss/.html в link-ui/src целиком после снятия комментариев.
// Запрещено (без учёта регистра): «канал», «стабильн», «тестов», «beta», «channel» (только
// в Rust-литералах), суффикс версии «-test».
//
// Чего не видит: слова, собранные из кусков (`"кан" + "ал"`), и тексты вне перечисленных
// каталогов (сервер и админский UI могут говорить о каналах).
//
// Исключения: список ALLOW ниже (путь:слово -> причина). Сейчас пуст: нарушений нет.
//
// Self-test (`--selftest`): временная копия структуры каталогов с чистыми фикстурами и
// мутанты; мутатор требует РОВНО одно вхождение якоря. Каждый мутант обязан дать нарушение
// в своём файле, чистая база и допустимые конструкции (комментарий, mpsc::channel) - нет.
//
// Zero-dependency: node:fs, node:os, node:path, node:url.
//
// Usage:
//   node scripts/check-link-no-channel-words.mjs
//   node scripts/check-link-no-channel-words.mjs --selftest

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const REPO_ROOT = path.resolve(__dirname, '..');
const TAG = '[check-link-no-channel-words]';

/** Явные исключения: ключ `относительный/путь:слово`, значение - обоснование. */
const ALLOW = new Map();

const WORDS = [
  { re: /канал/i, label: 'канал', rustOnly: false },
  { re: /стабильн/i, label: 'стабильн', rustOnly: false },
  { re: /тестов/i, label: 'тестов', rustOnly: false },
  { re: /beta/i, label: 'beta', rustOnly: false },
  { re: /channel/i, label: 'channel', rustOnly: true },
  { re: /-test(?![A-Za-z0-9_-])/i, label: '-test', rustOnly: false },
];

const RS_DIRS = ['crates/link-app/src'];
const RS_FILES = ['crates/link-proto/src/update.rs'];
const UI_DIR = 'link-ui/src';
const UI_EXT = new Set(['.svelte', '.ts', '.scss', '.html']);

/** Литералы Rust: массив { text, line }. Комментарии пропускаются (вложенные блочные тоже). */
export function rustLiterals(src) {
  const out = [];
  let i = 0;
  let line = 1;
  const n = src.length;
  const adv = (k = 1) => {
    for (let j = 0; j < k; j++) if (src[i + j] === '\n') line++;
    i += k;
  };
  while (i < n) {
    const c = src[i];
    const d = src[i + 1];
    if (c === '/' && d === '/') {
      while (i < n && src[i] !== '\n') i++;
    } else if (c === '/' && d === '*') {
      let depth = 1;
      adv(2);
      while (i < n && depth > 0) {
        if (src[i] === '/' && src[i + 1] === '*') {
          depth++;
          adv(2);
        } else if (src[i] === '*' && src[i + 1] === '/') {
          depth--;
          adv(2);
        } else adv();
      }
    } else if (c === 'r' && (d === '"' || d === '#') && !/[A-Za-z0-9_]/.test(src[i - 1] ?? ' ')) {
      let j = i + 1;
      let hashes = 0;
      while (src[j] === '#') {
        hashes++;
        j++;
      }
      if (src[j] !== '"') {
        adv();
        continue;
      }
      const startLine = line;
      const close = '"' + '#'.repeat(hashes);
      const end = src.indexOf(close, j + 1);
      const stop = end === -1 ? n : end;
      out.push({ text: src.slice(j + 1, stop), line: startLine });
      adv(Math.min(stop + close.length, n) - i);
    } else if (c === '"') {
      const startLine = line;
      adv();
      let text = '';
      while (i < n && src[i] !== '"') {
        if (src[i] === '\\') {
          text += src[i + 1] ?? '';
          adv(2);
        } else {
          text += src[i];
          adv();
        }
      }
      adv();
      out.push({ text, line: startLine });
    } else if (c === "'") {
      // Символьный литерал ('"', '\n') пропускаем целиком, лайфтайм ('a) - один символ.
      if (d === '\\') {
        const end = src.indexOf("'", i + 2);
        adv((end === -1 ? i + 2 : end + 1) - i);
      } else if (src[i + 2] === "'") adv(3);
      else adv();
    } else adv();
  }
  return out;
}

/** Текст UI без комментариев: сохраняет нумерацию строк. */
export function stripUiComments(src) {
  const blank = (m) => m.replace(/[^\n]/g, ' ');
  return src
    .replace(/<!--[\s\S]*?-->/g, blank)
    .replace(/\/\*[\s\S]*?\*\//g, blank)
    .replace(/(^|[\s;{}(,])\/\/[^\n]*/g, (m, p) => p + ' '.repeat(m.length - p.length));
}

function walk(dir, exts, acc = []) {
  if (!fs.existsSync(dir)) return acc;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) {
      if (e.name === 'node_modules' || e.name === 'dist') continue;
      walk(p, exts, acc);
    } else if (exts.has(path.extname(e.name))) acc.push(p);
  }
  return acc;
}

function findWords(text, rust) {
  const hits = [];
  for (const w of WORDS) {
    if (w.rustOnly && !rust) continue;
    if (w.re.test(text)) hits.push(w.label);
  }
  return hits;
}

/** Сканирование корня `root`; возвращает массив нарушений { file, line, word }. */
export function scan(root) {
  const violations = [];
  const push = (rel, line, word) => {
    if (ALLOW.has(`${rel}:${word}`)) return;
    violations.push({ file: rel, line, word });
  };

  const rsFiles = [];
  for (const d of RS_DIRS) walk(path.join(root, d), new Set(['.rs']), rsFiles);
  for (const f of RS_FILES) {
    const p = path.join(root, f);
    if (fs.existsSync(p)) rsFiles.push(p);
  }
  for (const f of rsFiles) {
    const rel = path.relative(root, f).split(path.sep).join('/');
    for (const lit of rustLiterals(fs.readFileSync(f, 'utf8'))) {
      for (const w of findWords(lit.text, true)) push(rel, lit.line, w);
    }
  }

  for (const f of walk(path.join(root, UI_DIR), UI_EXT)) {
    const rel = path.relative(root, f).split(path.sep).join('/');
    const lines = stripUiComments(fs.readFileSync(f, 'utf8')).split('\n');
    lines.forEach((l, idx) => {
      for (const w of findWords(l, false)) push(rel, idx + 1, w);
    });
  }
  return violations;
}

function report(violations) {
  for (const v of violations) {
    console.error(`${TAG} ${v.file}:${v.line}: запрещённое слово «${v.word}» (UPD-05)`);
  }
}

// ---------- selftest ----------

const CLEAN = {
  'crates/link-app/src/a.rs': [
    '//! Документация может говорить о канале выпуска: это комментарий.',
    'use std::sync::mpsc;',
    'fn f() {',
    '    // тестовый канал в комментарии не считается',
    '    let (tx, rx) = mpsc::channel::<u8>();',
    '    /* beta: тоже комментарий */',
    '    let c = \'"\';',
    '    println!("обычная строка");',
    '}',
    '',
  ].join('\n'),
  'crates/link-proto/src/update.rs': 'pub const X: &str = "ok";\n',
  'link-ui/src/App.svelte': [
    '<!-- Стабильный: комментарий разметки -->',
    '<script lang="ts">',
    '  // тестовый канал: комментарий',
    '  let a = 1;',
    '</script>',
    '<p>Всё хорошо</p>',
    '<style lang="scss">',
    '  /* beta */',
    '  p { color: red; }',
    '</style>',
    '',
  ].join('\n'),
  'link-ui/src/lib.ts': 'export const url = "https://example.local/x";\n',
};

const MUTANTS = [
  { name: 'rs: тестовый канал', file: 'crates/link-app/src/a.rs', anchor: '"обычная строка"', to: '"тестовый канал"' },
  { name: 'rs: beta', file: 'crates/link-app/src/a.rs', anchor: '"обычная строка"', to: '"beta build"' },
  { name: 'rs: channel в литерале', file: 'crates/link-app/src/a.rs', anchor: '"обычная строка"', to: '"update channel"' },
  { name: 'rs: raw-строка', file: 'crates/link-app/src/a.rs', anchor: '"обычная строка"', to: 'r#"стабильная"#' },
  { name: 'proto: суффикс -test', file: 'crates/link-proto/src/update.rs', anchor: '"ok"', to: '"1.2.3-test"' },
  { name: 'ui: Стабильный', file: 'link-ui/src/App.svelte', anchor: '<p>Всё хорошо</p>', to: '<p>Стабильный</p>' },
  { name: 'ui: Тестовый канал в ts', file: 'link-ui/src/lib.ts', anchor: '"https://example.local/x"', to: '"Тестовый канал"' },
];

function selftest() {
  let failed = 0;
  const fail = (m) => {
    failed++;
    console.error(`${TAG} SELFTEST FAIL: ${m}`);
  };
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'link-words-'));
  const write = (root, files) => {
    for (const [rel, text] of Object.entries(files)) {
      const p = path.join(root, rel);
      fs.mkdirSync(path.dirname(p), { recursive: true });
      fs.writeFileSync(p, text);
    }
  };
  try {
    const base = path.join(tmp, 'base');
    write(base, CLEAN);
    const baseHits = scan(base);
    if (baseHits.length) fail(`чистая база дала нарушения: ${JSON.stringify(baseHits)}`);

    MUTANTS.forEach((m, idx) => {
      const src = CLEAN[m.file];
      const count = src.split(m.anchor).length - 1;
      if (count !== 1) return fail(`${m.name}: якорь встречается ${count} раз, нужно ровно 1`);
      const root = path.join(tmp, `m${idx}`);
      write(root, { ...CLEAN, [m.file]: src.replace(m.anchor, m.to) });
      const hits = scan(root);
      if (!hits.some((h) => h.file === m.file)) fail(`${m.name}: мутант не пойман`);
    });
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
  if (failed) {
    console.error(`${TAG} selftest: ${failed} провал(ов)`);
    process.exit(1);
  }
  console.log(`${TAG} selftest PASS (${MUTANTS.length} мутантов, 3 допустимые конструкции)`);
}

if (process.argv.includes('--selftest')) {
  selftest();
} else {
  const v = scan(REPO_ROOT);
  if (v.length) {
    report(v);
    console.error(`${TAG} FAIL: ${v.length} нарушений`);
    process.exit(1);
  }
  console.log(`${TAG} PASS — упоминаний каналов нет`);
}
