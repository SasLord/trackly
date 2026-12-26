#!/usr/bin/env node
// [check-chat-render-safety] Греп-гейт безопасности рендера сообщений чата (Phase 49, план 13,
// T-49-13-1, T-49-13-2, T-49-13-5, IN-01).
//
// Правила по packages/chat/src (комментарии отбрасываются, чтобы проза не ломала гейт):
//   [R1] нигде нет {@html}, innerHTML, outerHTML, insertAdjacentHTML, document.write;
//   [R2] в render/DocView.svelte ветка role="link" (UNC/file) БЕЗ атрибута href;
//   [R3] у каждого target="_blank" в том же теге есть rel="noopener noreferrer";
//   [R5] «Сообщение удалено» (D-06, D-04) рисуется в MessageGroup и ReplyQuote текстовым узлом по
//        явному полю deleted (не по разбору body_json) и без разметки из данных (см. R1).
//   [R4] ПОРЯДОК: ссылка с href стоит только в ветке `{#if}` по условию web/mail, а ветка
//        role="link" — сразу за ней в `{:else}`. Условие не должно упоминать unc/file/`!==`.
//   [R6] таблица (RTE-15): в DocView есть ветка kind === 'table' с TableView; TableView рисует
//        tbody и th scope="col". Строки разметки в TableView ловит R1.
//   [R7] неизвестный узел (RTE-16): последняя ветка цепочки типов DocView — `{:else}` с
//        unknownText и плашкой; в DocView есть оба текста плашки (Link и браузер).
// Ограничение: текстовый разбор, не рендер; поведение ссылок проверяет живая UAT.
//
// Usage: node scripts/check-chat-render-safety.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const TAG = '[check-chat-render-safety]';
const HERE = path.dirname(fileURLToPath(import.meta.url));
const SRC = path.resolve(HERE, '../../packages/chat/src');
const DOCVIEW = 'render/DocView.svelte';
const TABLEVIEW = 'render/TableView.svelte';

function walk(dir, out = []) {
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) walk(p, out);
    else if (/\.(ts|svelte)$/.test(e.name)) out.push(p);
  }
  return out;
}

/** Без комментариев: строки с `//` в начале, блоки слэш-звёздочка и html-комментарии. */
function stripComments(src) {
  return src
    .replace(/<!--[\s\S]*?-->/g, '')
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .split('\n')
    .filter((l) => !/^\s*\/\//.test(l))
    .join('\n');
}

/** Атрибут href: `href=…` или шорткат `{href}` (prettier-plugin-svelte сворачивает `href={href}`). */
const HREF_ATTR = /\bhref\s*=|(?<![=\w])\{\s*href\s*\}/;

const FORBIDDEN = [
  ['{@html', /\{@html\b/],
  ['innerHTML', /\binnerHTML\b/],
  ['outerHTML', /\bouterHTML\b/],
  ['insertAdjacentHTML', /\binsertAdjacentHTML\b/],
  ['document.write', /\bdocument\.write\b/],
];

/** files: Map относительный путь -> исходник. Возвращает список нарушений. */
export function check(files) {
  const bad = [];
  for (const [rel, raw] of files) {
    const src = stripComments(raw);
    for (const [name, re] of FORBIDDEN) if (re.test(src)) bad.push(`[R1] ${rel}: ${name}`);
    for (const m of src.matchAll(/<[a-zA-Z][^<>]*?target="_blank"[^<>]*?>/gs)) {
      if (!/rel="noopener noreferrer"/.test(m[0])) bad.push(`[R3] ${rel}: target=_blank без rel`);
    }
  }
  for (const [rel, field] of [
    ['components/MessageGroup.svelte', 'm.deleted'],
    ['components/ReplyQuote.svelte', 'reply.deleted'],
  ]) {
    const f = files.get(rel);
    if (f === undefined) {
      bad.push(`[R5] нет ${rel}`);
      continue;
    }
    const code = stripComments(f);
    if (!new RegExp(`\\{#if\\s+${field.replace('.', '\\.')}\\}`).test(code))
      bad.push(`[R5] ${rel}: нет ветки {#if ${field}}`);
    if (!/>\s*Сообщение удалено\s*</.test(code))
      bad.push(`[R5] ${rel}: «Сообщение удалено» не текстовым узлом`);
  }
  const raw = files.get(DOCVIEW);
  if (raw === undefined) return [...bad, `[R2] нет ${DOCVIEW}`];
  const src = stripComments(raw);
  if (!/\{:else if kind === 'table'\}\s*<TableView\b/.test(src))
    bad.push('[R6] в DocView нет ветки таблицы с TableView');
  const tv = stripComments(files.get(TABLEVIEW) ?? '');
  if (!/<tbody\b/.test(tv)) bad.push('[R6] TableView без tbody');
  if (!/<th\s+scope="col"/.test(tv)) bad.push('[R6] TableView без th scope="col"');
  const chain = src.slice(src.indexOf("{:else if kind === 'image'}"), src.indexOf('{#if root}\n'));
  if (
    !/\/>\s*\{:else\}\s*\{@const body = unknownText\([\s\S]*\{@render noticeBox\(\)\}/.test(chain)
  )
    bad.push('[R7] в DocView нет последней ветки неизвестного узла с текстом и плашкой');
  for (const host of ['обновите Trackly Link', 'обновите страницу'])
    if (!src.includes(`'Часть сообщения не показана — ${host}'`))
      bad.push(`[R7] в DocView нет текста плашки «${host}»`);
  const span = src.indexOf('role="link"');
  if (span < 0) return [...bad, '[R2] в DocView нет ветки role="link"'];
  const elseAt = src.lastIndexOf('{:else}', span);
  const endAt = src.indexOf('{/if}', span);
  if (elseAt < 0 || endAt < 0) return [...bad, '[R4] ветка role="link" не внутри {:else}…{/if}'];
  const spanSeg = src.slice(elseAt, endAt);
  if (HREF_ATTR.test(spanSeg)) bad.push('[R2] у ветки role="link" есть href');
  const ifAt = src.lastIndexOf('{#if', elseAt);
  const anchorSeg = ifAt >= 0 ? src.slice(ifAt, elseAt) : '';
  const cond = (/^\{#if\s+([^}]*)\}/.exec(anchorSeg) ?? [])[1] ?? '';
  if (!HREF_ATTR.test(anchorSeg)) bad.push('[R4] ветка перед {:else} не содержит ссылку с href');
  if (
    !/'web'/.test(cond) ||
    !/'mail'/.test(cond) ||
    /unc|file|bad|!==/.test(cond) ||
    /anchor|<a\b/.test(spanSeg)
  )
    bad.push(`[R4] условие ветки с href не «только web/mail»: «${cond}»`);
  if (!/<a\b/.test(anchorSeg))
    bad.push('[R4] ссылка с href должна быть тегом <a> в ветке web/mail');
  return bad;
}

function load() {
  const files = new Map();
  for (const p of walk(SRC))
    files.set(path.relative(SRC, p).split(path.sep).join('/'), fs.readFileSync(p, 'utf8'));
  return files;
}

function mutate(files, rel, fn) {
  const m = new Map(files);
  const before = m.get(rel);
  const after = fn(before);
  if (after === before) throw new Error(`мутант не применился к ${rel}`);
  m.set(rel, after);
  return m;
}

const COND = "linkKind === 'web' || linkKind === 'mail'";

const MUTANTS = [
  [
    'удалённое: {@html в MessageGroup',
    'R1',
    (f) =>
      mutate(f, 'components/MessageGroup.svelte', (s) =>
        s.replace('>Сообщение удалено<', '>{@html m.bodyText}<'),
      ),
  ],
  [
    'удалённое без ветки в ReplyQuote',
    'R5',
    (f) =>
      mutate(f, 'components/ReplyQuote.svelte', (s) =>
        s.replace('{#if reply.deleted}', '{#if false}'),
      ),
  ],
  [
    'удалённое в MessageGroup по разбору тела',
    'R5',
    (f) =>
      mutate(f, 'components/MessageGroup.svelte', (s) =>
        s.replace('{#if m.deleted}', '{#if doc === null}'),
      ),
  ],
  [
    'нет ветки неизвестного узла',
    'R7',
    (f) => mutate(f, DOCVIEW, (s) => s.replace('unknownText(node, !inline)', "''")),
  ],
  [
    'неизвестный узел без плашки',
    'R7',
    (f) =>
      mutate(f, DOCVIEW, (s) =>
        s.replace('{#if node === ctx.noticeAt}{@render noticeBox()}{/if}', ''),
      ),
  ],
  [
    'нет текста плашки для Link',
    'R7',
    (f) => mutate(f, DOCVIEW, (s) => s.replace('обновите Trackly Link', 'обновите')),
  ],
  [
    'нет ветки таблицы',
    'R6',
    (f) => mutate(f, DOCVIEW, (s) => s.replace("kind === 'table'}", "kind === 'grid'}")),
  ],
  [
    'заголовок таблицы без scope',
    'R6',
    (f) => mutate(f, TABLEVIEW, (s) => s.replace('<th scope="col"', '<th')),
  ],
  [
    '{@html в таблице',
    'R1',
    (f) => mutate(f, TABLEVIEW, (s) => s.replace('<tbody>', '<tbody>{@html node}')),
  ],
  [
    '{@html в рендер',
    'R1',
    (f) =>
      mutate(f, DOCVIEW, (s) => s.replace('<div class="doc">', '<div class="doc">{@html text}')),
  ],
  [
    'innerHTML в copyText',
    'R1',
    (f) =>
      mutate(f, 'render/copyText.ts', (s) =>
        s.replace('ta.value = text;', 'ta.value = text; ta.innerHTML = text;'),
      ),
  ],
  [
    'href у ветки UNC/file',
    'R2',
    (f) => mutate(f, DOCVIEW, (s) => s.replace('role="link"', 'role="link" href={href}')),
  ],
  [
    'нет rel у target=_blank',
    'R3',
    (f) => mutate(f, DOCVIEW, (s) => s.replace('rel="noopener noreferrer"', 'rel="noreferrer"')),
  ],
  [
    'условие href расширено на все адреса',
    'R4',
    (f) => mutate(f, DOCVIEW, (s) => s.replace(COND, "linkKind !== 'bad'")),
  ],
  [
    'перестановка: ветки <a href> и role=link поменялись местами',
    'R4',
    (f) =>
      mutate(f, DOCVIEW, (s) => {
        const a = s.indexOf(`{#if ${COND}}`);
        const head = `{#if ${COND}}`;
        const e = s.indexOf('{:else}', a);
        const z = s.indexOf('{/if}', e);
        return (
          s.slice(0, a) +
          head +
          s.slice(e + 7, z) +
          '{:else}' +
          s.slice(a + head.length, e) +
          s.slice(z)
        );
      }),
  ],
];

function main() {
  const files = load();
  const real = check(files);
  if (real.length > 0) {
    for (const b of real) console.error(`${TAG} FAIL — ${b}`);
    process.exit(1);
  }
  if (!process.argv.includes('--selftest')) {
    console.log(`${TAG} OK`);
    return;
  }
  let missed = 0;
  for (const [name, code, make] of MUTANTS) {
    const got = check(make(files));
    const hit = got.some((b) => b.startsWith(`[${code}]`));
    console.log(`${TAG} мутант «${name}»: ${hit ? `обнаружен [${code}]` : 'НЕ ОБНАРУЖЕН'}`);
    if (!hit) {
      missed += 1;
      console.log(`${TAG}   нарушения: ${JSON.stringify(got)}`);
    }
  }
  if (missed > 0) {
    console.error(`${TAG} SELFTEST FAIL — ${missed} мутант(ов) не пойман(о)`);
    process.exit(1);
  }
  console.log(`${TAG} SELFTEST PASS — реальные файлы зелёные, ${MUTANTS.length} мутантов красные`);
}

main();
