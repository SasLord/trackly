#!/usr/bin/env node
// [check-lk-avatar] Гейт аватаров ДС Link (Phase 48, план 12, CHT-07, LNK-13).
//
// Поведение (стенд _rune-harness, настоящий packages/link-design/src/avatar.ts):
//   [A1] initials: «Иванов Иван Иванович» -> ИИ, «Петров П.П.» -> ПП, «Склад» -> С, «» -> ?;
//   [A2] roomLetter('  бухгалтерия') = Б, пустое -> ?;
//   [A3] avatarColorIndex детерминирован, в 1..AVATAR_COUNT, покрывает весь диапазон;
//   [A4] AVATAR_COUNT равен числу токенов --lk-avatar-N в tokens.scss и номера идут 1..N.
//   [A5] D-19: каждый --tr-avatar-N (packages/design) равен --lk-avatar-N во всех темах Link;
// Структура: [S1] три варианта значка в LinkMark.svelte, умолчание 3; [S2] нет {@html};
//   [S3] LkModal: initialFocus читается до запасного первого элемента FOCUSABLE.
// Ограничение: чистые функции и скан исходников, не рендер (проверка глазами в приложении).
//
// Usage: node scripts/check-lk-avatar.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, PKGS, SRC } from './_rune-harness.mjs';
import { stripComments } from './_strip.mjs';
import { pathToFileURL } from 'node:url';

const TAG = '[check-lk-avatar]';
const LD = path.join(PKGS, 'link-design/src');
const REL = '../../packages/link-design/src/avatar.ts';
const TR_TOKENS = '../../packages/design/src/styles/_tokens.scss';
const LK_TOKENS = '../../packages/link-design/src/styles/tokens.scss';
const MODAL = '../../packages/link-design/src/LkModal.svelte';

/** Исходник без комментариев с наложенной мутацией; якорь обязан встречаться ровно раз. */
function read(rel, overrides) {
  const abs = path.join(SRC, rel);
  let src = fs.readFileSync(abs, 'utf8');
  for (const [from, to] of overrides[abs] ?? []) {
    const n = src.split(from).length - 1;
    if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в ${rel}: ${from}`);
    src = src.replace(from, () => to);
  }
  return stripComments(src);
}

/** Значения токенов «prefix-N» по номерам: Map(N -> [значения во всех блоках]). */
function avatarTokens(src, prefix) {
  const out = new Map();
  for (const m of src.matchAll(new RegExp(`${prefix}-(\\d+):\\s*([^;]+);`, 'g')))
    out.set(Number(m[1]), [...(out.get(Number(m[1])) ?? []), m[2].trim().toLowerCase()]);
  return out;
}

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const mod = await import(pathToFileURL(path.join(LD, 'avatar.ts')).href);
  const bad = [];
  const eq = (code, name, got, want) => {
    if (got !== want)
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  eq('A1', 'три слова', mod.initials('Иванов Иван Иванович'), 'ИИ');
  eq('A1', 'с точками', mod.initials('Петров П.П.'), 'ПП');
  eq('A1', 'одно слово', mod.initials('Склад'), 'С');
  eq('A1', 'пусто', mod.initials(''), '?');
  eq('A1', 'пробелы', mod.initials('   '), '?');
  eq('A2', 'комната', mod.roomLetter('  бухгалтерия'), 'Б');
  eq('A2', 'комната пусто', mod.roomLetter(''), '?');
  const seen = new Set();
  for (let i = 0; i < 200; i++) {
    const a = mod.avatarColorIndex(i);
    const b = mod.avatarColorIndex(i);
    if (a !== b) bad.push(`[A3] недетерминирован для ${i}`);
    if (!(a >= 1 && a <= mod.AVATAR_COUNT)) bad.push(`[A3] вне диапазона: ${a}`);
    seen.add(a);
  }
  eq('A3', 'покрытие числовых id', seen.size, mod.AVATAR_COUNT);
  const sseen = new Set();
  for (const s of [
    'a',
    'b',
    'room-1',
    'room-2',
    'u-17',
    'u-18',
    'x',
    'yy',
    'zzz',
    'q1',
    'q2',
    'q3',
    'q4',
    'q5',
    'q6',
    'q7',
    'q8',
    'q9',
  ])
    sseen.add(mod.avatarColorIndex(s));
  if (sseen.size < 3) bad.push('[A3] строковые id почти не различаются');
  const tok = fs.readFileSync(path.join(LD, 'styles/tokens.scss'), 'utf8');
  const nums = new Set([...tok.matchAll(/--lk-avatar-(\d+):/g)].map((m) => Number(m[1])));
  eq('A4', 'число токенов', nums.size, mod.AVATAR_COUNT);
  for (let i = 1; i <= mod.AVATAR_COUNT; i++)
    if (!nums.has(i)) bad.push(`[A4] нет токена --lk-avatar-${i}`);
  const lk = avatarTokens(read(LK_TOKENS, overrides), '--lk-avatar');
  const tr = avatarTokens(read(TR_TOKENS, overrides), '--tr-avatar');
  eq('A5', 'число --tr-avatar-N', tr.size, 8);
  for (let i = 1; i <= 8; i++) {
    const all = [...(lk.get(i) ?? ['нет в Link']), ...(tr.get(i) ?? ['нет в Trackly'])];
    if (new Set(all).size !== 1) bad.push(`[A5] цвет ${i} расходится: ${all.join(', ')}`);
  }
  const modal = read(MODAL, overrides).replace(/\s+/g, ' ');
  if (
    !modal.includes(
      'const preferred = initialFocus ? dialogEl?.querySelector<HTMLElement>(initialFocus) : null; ' +
        'const first = preferred ?? dialogEl?.querySelector<HTMLElement>(FOCUSABLE);',
    )
  )
    bad.push('[S3] LkModal: initialFocus не читается до запасного FOCUSABLE');
  const mark = fs.readFileSync(path.join(LD, 'LinkMark.svelte'), 'utf8');
  if (!/variant\s*=\s*3/.test(mark)) bad.push('[S1] значок по умолчанию не 3');
  for (const n of [1, 2])
    if (!new RegExp(`v === ${n}`).test(mark)) bad.push(`[S1] нет варианта ${n}`);
  if (!/mask=/.test(mark)) bad.push('[S1] нет маски значка 3');
  for (const f of fs.readdirSync(LD))
    if (/\.(svelte|ts)$/.test(f) && /\{@html/.test(fs.readFileSync(path.join(LD, f), 'utf8')))
      bad.push(`[S2] {@html} в ${f}`);
  return bad;
}

const MUTANTS = [
  {
    name: 'инициалы только первое слово',
    file: REL,
    from: 'if (glyphs.length === 2) break;',
    to: 'if (glyphs.length === 1) break;',
    expect: 'A1',
  },
  {
    name: 'пустое имя не «?»',
    file: REL,
    from: "return glyphs.length ? glyphs.join('') : '?';",
    to: "return glyphs.join('');",
    expect: 'A1',
  },
  {
    name: 'буква комнаты без заглавной',
    file: REL,
    from: "return firstGlyph((title ?? '').trim()) || '?';",
    to: "return (title ?? '').trim().slice(0, 1) || '?';",
    expect: 'A2',
  },
  {
    name: 'индекс цвета с нуля',
    file: REL,
    from: 'return (h % AVATAR_COUNT) + 1;',
    to: 'return h % AVATAR_COUNT;',
    expect: 'A3',
  },
  {
    name: 'число цветов расходится с токенами',
    file: REL,
    from: 'export const AVATAR_COUNT = 8;',
    to: 'export const AVATAR_COUNT = 6;',
    expect: 'A4',
  },
  {
    name: 'D-19: один цвет Trackly чужой',
    file: TR_TOKENS,
    from: '--tr-avatar-5: #5e6b1e;',
    to: '--tr-avatar-5: #5e6b1f;',
    expect: 'A5',
  },
  {
    name: 'LkModal не читает initialFocus',
    file: MODAL,
    from: 'preferred ?? dialogEl',
    to: 'dialogEl',
    expect: 'S3',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
