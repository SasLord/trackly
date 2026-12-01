#!/usr/bin/env node
// [check-page-body] Гейт единого тела страницы (фаза 44, план 24, G-6).
//
// Стандарт: каждая страница раздела (features/**/*Page.svelte) кладёт содержимое
// в <PageBody> (единый внешний отступ xl/2xl), а не объявляет свой .page-content.
// Инвентарь страниц берётся ОТ репозитория через walk(), не вкомпилированным списком.
//
//   [P0] найдено >= 10 страниц, PageBody.svelte читается, каждая запись EXEMPT существует;
//   [P1] ни в одном feature-файле нет правила `.page-content` в <style>;
//   [P2] каждая страница вне EXEMPT содержит <PageBody;
//   [P3] PageBody.svelte держит padding `var(--tr-space-xl) var(--tr-space-2xl)`;
//   [P4] в LinkPage.svelte <Tabs стоит внутри <PageBody ...> ... </PageBody>.
//
// EXEMPT закрыт: страницы без тела раздела (экран входа и витрина компонентов).
// DashboardPage и Reports в EXEMPT НЕ входят: у обеих есть тело, они на PageBody.
//
// Usage: node scripts/check-page-body.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { walk, UI_ROOT } from './_roots.mjs';
import { stripComments } from './_strip.mjs';

const TAG = '[check-page-body]';
const FEATURES = path.join(UI_ROOT, 'src', 'features') + path.sep;
const BODY_FILE = path.join(UI_ROOT, 'src/lib/components/PageBody.svelte');
const MIN_PAGES = 10;

const EXEMPT = new Map([
  ['LoginPage.svelte', 'экран входа: нет шапки и тела раздела, форма по центру окна'],
  ['ShowcasePage.svelte', 'витрина компонентов для разработчика, не раздел приложения'],
]);

function styleOf(src) {
  const out = [];
  const re = /<style[^>]*>([\s\S]*?)<\/style>/g;
  let m;
  while ((m = re.exec(src))) out.push(m[1]);
  return out.join('\n');
}

/** files: Map<абс. путь, исходник>; bodySrc: исходник PageBody.svelte или null. */
function check(files, bodySrc) {
  const v = [];
  const pages = [...files.keys()].filter((f) => f.endsWith('Page.svelte'));
  if (pages.length < MIN_PAGES)
    v.push(`[P0] найдено страниц ${pages.length}, нужно >= ${MIN_PAGES}`);
  if (bodySrc === null) v.push('[P0] PageBody.svelte не читается');
  const names = new Set(pages.map((f) => path.basename(f)));
  for (const name of EXEMPT.keys()) {
    if (!names.has(name)) v.push(`[P0] запись EXEMPT ${name} не существует`);
  }
  for (const [f, src] of files) {
    if (/\.page-content\b/.test(stripComments(styleOf(src)))) {
      v.push(`[P1] ${path.basename(f)}: собственное правило .page-content в <style>`);
    }
  }
  for (const f of pages) {
    const name = path.basename(f);
    if (EXEMPT.has(name)) continue;
    if (!/<PageBody[\s>]/.test(stripComments(files.get(f)))) {
      v.push(`[P2] ${name}: нет <PageBody`);
    }
  }
  if (bodySrc !== null) {
    const main = stripComments(bodySrc).match(/\.page-body\s*\{[^}]*\}/);
    if (!main || !main[0].includes('padding: var(--tr-space-xl) var(--tr-space-2xl);')) {
      v.push('[P3] PageBody.svelte: основное правило без padding xl/2xl');
    }
  }
  const link = pages.find((f) => path.basename(f) === 'LinkPage.svelte');
  if (link) {
    const s = stripComments(files.get(link));
    const open = s.search(/<PageBody[\s>]/);
    const close = s.indexOf('</PageBody>');
    const tabs = s.indexOf('<Tabs');
    if (open < 0 || close < 0 || tabs < open || tabs > close) {
      v.push('[P4] LinkPage.svelte: <Tabs вне <PageBody>');
    }
  }
  return v;
}

function load() {
  const files = new Map();
  for (const f of walk({ exts: ['.svelte'] })) {
    if (f.startsWith(FEATURES)) files.set(f, fs.readFileSync(f, 'utf8'));
  }
  const bodySrc = fs.existsSync(BODY_FILE) ? fs.readFileSync(BODY_FILE, 'utf8') : null;
  return { files, bodySrc };
}

function mutate(src, anchor, replacement, label) {
  const n = src.split(anchor).length - 1;
  if (n !== 1) {
    console.error(`${TAG} FAIL - якорь мутанта «${label}» встречается ${n} раз, нужен ровно 1`);
    process.exit(1);
  }
  return src.replace(anchor, replacement);
}

function selftest() {
  const { files, bodySrc } = load();
  let bad = 0;
  const expect = (name, viol, code) => {
    const hit = viol.some((x) => x.startsWith(code));
    console.log(`${TAG} selftest ${name}: ${hit ? 'OK (покраснел)' : 'FAIL (остался зелёным)'}`);
    if (!hit) bad++;
  };
  const base = check(files, bodySrc);
  if (base.length) {
    console.error(`${TAG} selftest: оригинал не зелёный:\n` + base.join('\n'));
    process.exit(1);
  }
  const pick = (name) => [...files.keys()].find((f) => path.basename(f) === name);
  const withFile = (name, fn) => {
    const m = new Map(files);
    m.set(pick(name), fn(files.get(pick(name))));
    return m;
  };
  expect(
    'P1 собственный .page-content',
    check(
      withFile('PlacesPage.svelte', (s) =>
        mutate(s, '</style>', '.page-content { padding: 8px; }\n</style>', 'P1'),
      ),
      bodySrc,
    ),
    '[P1]',
  );
  expect(
    'P2 нет PageBody',
    check(
      withFile('GroupsPage.svelte', (s) => mutate(s, '<PageBody>', '<div>', 'P2')),
      bodySrc,
    ),
    '[P2]',
  );
  expect(
    'P3 иной padding',
    check(
      files,
      mutate(bodySrc, 'padding: var(--tr-space-xl) var(--tr-space-2xl);', 'padding: 0;', 'P3'),
    ),
    '[P3]',
  );
  expect(
    'P4 Tabs до PageBody',
    check(
      withFile('LinkPage.svelte', (s) => {
        const t = s.match(/<Tabs[\s\S]*?\/>/)[0];
        return mutate(
          s.replace(t, ''),
          '<PageHeader title="Link">',
          `${t}\n<PageHeader title="Link">`,
          'P4',
        );
      }),
      bodySrc,
    ),
    '[P4]',
  );
  expect('P0 пустой инвентарь', check(new Map(), bodySrc), '[P0]');
  if (bad) {
    console.error(`${TAG} selftest FAIL: ${bad}`);
    process.exit(1);
  }
  console.log(`${TAG} selftest PASS`);
}

if (process.argv.includes('--selftest')) {
  selftest();
} else {
  const { files, bodySrc } = load();
  const v = check(files, bodySrc);
  if (v.length) {
    console.error(`${TAG} FAIL - ${v.length} нарушений:\n` + v.join('\n'));
    process.exit(1);
  }
  console.log(`${TAG} PASS`);
}
