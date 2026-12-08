#!/usr/bin/env node
// [check-lk-avatar] Гейт аватаров ДС Link (Phase 48, план 12, CHT-07, LNK-13).
//
// Поведение (стенд _rune-harness, настоящий packages/link-design/src/avatar.ts):
//   [A1] initials: «Иванов Иван Иванович» -> ИИ, «Петров П.П.» -> ПП, «Склад» -> С, «» -> ?;
//   [A2] roomLetter('  бухгалтерия') = Б, пустое -> ?;
//   [A3] avatarColorIndex детерминирован, в 1..AVATAR_COUNT, покрывает весь диапазон;
//   [A4] AVATAR_COUNT равен числу токенов --lk-avatar-N в tokens.scss и номера идут 1..N.
// Структура: [S1] три варианта значка в LinkMark.svelte, умолчание 3; [S2] нет {@html}.
// Ограничение: чистые функции и скан исходников, не рендер (проверка глазами в приложении).
//
// Usage: node scripts/check-lk-avatar.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, PKGS } from './_rune-harness.mjs';
import { pathToFileURL } from 'node:url';

const TAG = '[check-lk-avatar]';
const LD = path.join(PKGS, 'link-design/src');
const REL = '../../packages/link-design/src/avatar.ts';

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
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
