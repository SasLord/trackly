#!/usr/bin/env node
// [check-lk-icons] Гейт иконок ДС Link (Phase 57, DSN-17).
//
//   [IC1] packages/link-design/src/icons.ts совпадает с генерацией из папки icons/;
//   [IC2] папка не пуста и содержит printer, wrench, request (значки типов заявок);
//   [IC3] генератор отвергает опасный или неподходящий SVG: и файл в папке, и встроенные
//         образцы (если белый список генератора ослабнет, образец пройдёт и гейт покраснеет).
//
// Чинить: `node scripts/gen-lk-icons.mjs` из корня репозитория (packages/README.md).
//
// Usage:
//   node scripts/check-lk-icons.mjs [--icons=<папка>] [--out=<icons.ts>]
//   node scripts/check-lk-icons.mjs --selftest   # мутанты папки и icons.ts должны краснить гейт
// Нужен prettier из ui/node_modules (его зовёт генератор).

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import { ICONS_DIR, OUT, parseSvg, readIcons, renderIcons } from '../../scripts/gen-lk-icons.mjs';

const __filename = fileURLToPath(import.meta.url);
const TAG = '[check-lk-icons]';
const REQUIRED = ['printer', 'wrench', 'request'];

const svg = (body, attrs = 'viewBox="0 0 20 20"') =>
  `<svg xmlns="http://www.w3.org/2000/svg" ${attrs}>${body}</svg>`;
const OK = '<path d="M4 10h12"/>';
const GOOD = [
  svg(OK),
  svg('<path d="M4 10h12" fill="currentColor"></path><circle cx="10" cy="10" r=".5"/>'),
  svg('<rect x="3" y="3" width="14" height="14" rx="2"/>'),
];
const BAD = [
  ['script', svg(`<script>alert(1)</script>${OK}`)],
  // Пустой элемент: отвергнуть его может только белый список, а не текст внутри.
  ['пустой script', svg(`<script/>${OK}`)],
  ['пустой style', svg(`<style/>${OK}`)],
  ['style', svg(`<style>path{fill:red}</style>${OK}`)],
  ['обработчик на svg', svg(OK, 'viewBox="0 0 20 20" onload="alert(1)"')],
  ['обработчик на фигуре', svg('<path d="M4 10h12" onclick="alert(1)"/>')],
  ['ссылка', svg(`<a href="https://example.com">${OK}</a>`)],
  ['use', svg('<use href="#x"/>')],
  ['image', svg('<image href="https://example.com/x.png"/>')],
  ['группа', svg(`<g>${OK}</g>`)],
  ['вложенный элемент', svg('<path d="M4 10h12"><animate/></path>')],
  ['атрибут style', svg('<path d="M4 10h12" style="fill:red"/>')],
  ['stroke', svg('<path d="M4 10h12" stroke="red"/>')],
  ['fill цветом', svg('<path d="M4 10h12" fill="#ff0000"/>')],
  ['код в d', svg('<path d="M4 10\'); alert(1); (\'"/>')],
  ['не число', svg('<circle cx="10" cy="10" r="1+alert(1)"/>')],
  ['чужой viewBox', svg(OK, 'viewBox="0 0 24 24"')],
  ['без viewBox', svg(OK, '')],
  ['DOCTYPE', `<!DOCTYPE svg [<!ENTITY x "y">]>${svg(OK)}`],
  ['разметка после svg', `${svg(OK)}<script>alert(1)</script>`],
  ['без фигур', svg('')],
];

function check(iconsDir, outFile) {
  const errs = [];
  for (const text of GOOD) {
    try {
      parseSvg('образец', text);
    } catch (e) {
      errs.push(`[IC3] генератор отверг годный SVG: ${e.message}`);
    }
  }
  for (const [name, text] of BAD) {
    let passed = true;
    try {
      parseSvg('образец', text);
    } catch {
      passed = false;
    }
    if (passed) errs.push(`[IC3] генератор пропустил образец «${name}»`);
  }

  const files = fs.existsSync(iconsDir)
    ? fs.readdirSync(iconsDir).filter((f) => f.endsWith('.svg'))
    : [];
  if (files.length === 0) return [...errs, `[IC2] в папке ${iconsDir} нет SVG`];
  for (const name of REQUIRED)
    if (!files.includes(`${name}.svg`)) errs.push(`[IC2] в папке нет ${name}.svg`);

  try {
    readIcons(iconsDir);
  } catch (e) {
    return [...errs, ...e.message.split('\n').map((m) => `[IC3] ${m}`)];
  }
  const want = renderIcons(iconsDir).text;
  const have = fs.readFileSync(outFile, 'utf8').replace(/\r\n/g, '\n');
  if (want !== have) {
    const a = want.split('\n');
    const b = have.split('\n');
    const i = a.findIndex((line, n) => line !== b[n]);
    const at = i < 0 ? a.length : i;
    errs.push(
      `[IC1] icons.ts расходится с папкой, строка ${at + 1}: из папки «${(a[at] ?? '').trim()}», ` +
        `в файле «${(b[at] ?? '').trim()}». Запустите node scripts/gen-lk-icons.mjs`,
    );
  }
  return errs;
}

function selftest() {
  const base = check(ICONS_DIR, OUT);
  if (base.length) {
    console.error(`${TAG} selftest: эталон не зелёный:\n  ${base.join('\n  ')}`);
    return 1;
  }
  // Каждый мутант правит копии папки и icons.ts; третий элемент — метка, которая обязана сработать.
  const mutants = [
    [
      'контур изменён в icons.ts',
      ({ out }) => {
        const s = fs.readFileSync(out, 'utf8');
        const anchor = 'M10 4v12M5 11l5 5 5-5';
        if (s.split(anchor).length !== 2) throw new Error(`якорь «${anchor}» не единственный`);
        fs.writeFileSync(out, s.replace(anchor, 'M10 4v12M5 11l5 6 5-6'));
      },
      '[IC1]',
    ],
    [
      'лишний файл в папке',
      ({ icons }) => fs.writeFileSync(path.join(icons, 'zz-extra.svg'), svg(OK)),
      '[IC1]',
    ],
    ['файл удалён из папки', ({ icons }) => fs.rmSync(path.join(icons, 'moon.svg')), '[IC1]'],
    [
      'нет иконки типа заявки',
      ({ icons }) => fs.rmSync(path.join(icons, 'printer.svg')),
      '[IC2] в папке нет printer.svg',
    ],
    [
      'папка пуста',
      ({ icons }) => {
        for (const f of fs.readdirSync(icons)) fs.rmSync(path.join(icons, f));
      },
      '[IC2]',
    ],
    [
      'SVG со script',
      ({ icons }) =>
        fs.writeFileSync(path.join(icons, 'moon.svg'), svg(`<script>alert(1)</script>${OK}`)),
      '[IC3] moon.svg: элемент <script>',
    ],
    [
      'чужой viewBox',
      ({ icons }) => fs.writeFileSync(path.join(icons, 'moon.svg'), svg(OK, 'viewBox="0 0 24 24"')),
      '[IC3] moon.svg: viewBox',
    ],
    [
      'недопустимое имя файла',
      ({ icons }) => fs.writeFileSync(path.join(icons, "x'y.svg"), svg(OK)),
      "[IC3] x'y.svg: имя файла",
    ],
  ];
  let bad = 0;
  for (const [name, mutate, marker] of mutants) {
    const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'lk-icons-'));
    try {
      const icons = path.join(tmp, 'icons');
      const out = path.join(tmp, 'icons.ts');
      fs.cpSync(ICONS_DIR, icons, { recursive: true });
      fs.copyFileSync(OUT, out);
      mutate({ icons, out });
      const r = spawnSync(process.execPath, [__filename, `--icons=${icons}`, `--out=${out}`], {
        encoding: 'utf8',
      });
      if (r.status === 1 && r.stderr.includes(marker))
        console.log(`${TAG} selftest: мутант «${name}» покраснел — OK`);
      else {
        console.error(
          `${TAG} selftest: мутант «${name}» НЕ покраснел меткой ${marker} (код ${r.status})\n${r.stderr}`,
        );
        bad++;
      }
    } finally {
      fs.rmSync(tmp, { recursive: true, force: true });
    }
  }
  return bad ? 1 : 0;
}

const argv = process.argv.slice(2);
if (argv.includes('--selftest')) process.exit(selftest());
const opt = (name, def) => {
  const a = argv.find((x) => x.startsWith(`--${name}=`));
  return a ? path.resolve(process.cwd(), a.slice(name.length + 3)) : def;
};
const errs = check(opt('icons', ICONS_DIR), opt('out', OUT));
if (errs.length) {
  console.error(`${TAG} FAIL`);
  for (const e of errs) console.error(`  - ${e}`);
  process.exit(1);
}
console.log(`${TAG} PASS — icons.ts совпадает с папкой иконок`);
