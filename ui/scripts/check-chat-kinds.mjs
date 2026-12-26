#!/usr/bin/env node
// [check-chat-kinds] Гейт различителя вида беседы (Phase 55.1, план 12; ROOM-03, D-14,
// UI-SPEC §1.3, T-55.1-29).
//
// ЗАЧЕМ. Вид `everyone` (комната «для всех») — тоже комната. Сравнение `kind === 'room'`
// напрямую молча принимает её за диалог, и ни svelte-check, ни eslint этого не видят.
// Комнаты различаются только через policies/kinds.ts (isRoomLike / isEveryone).
//
// ПРАВИЛО: в .ts и .svelte под packages/chat/src и packages/chatmod/src (после вырезания
// комментариев) нет сравнения `===` / `!==` (а также `==` / `!=`) идентификатора `kind`
// (в том числе `.kind`, `?.kind`) с 'room' в любом порядке операндов и с любыми кавычками.
// Белый список: только packages/chat/src/policies/kinds.ts.
//
// Чего гейт НЕ видит (честно): `switch (kind) { case 'room': }`, `['room'].includes(kind)`,
// `conv['kind']`, `(kind as string) === 'room'`, вид, переложенный в переменную с другим
// именем (`const k = conv.kind; k === 'room'`, `convKind`), и ошибку в обратную сторону:
// ветку `kind === 'dialog' ? … : …`, где «не диалог» неверно для какого-то вида.
//
// Usage:
//   node scripts/check-chat-kinds.mjs
//   node scripts/check-chat-kinds.mjs --selftest   # фикстуры в памяти

import fs from 'node:fs';
import path from 'node:path';
import { REPO, walk } from './_roots.mjs';
import { stripComments } from './_strip.mjs';

const TAG = '[check-chat-kinds]';
const ROOTS = ['packages/chat/src', 'packages/chatmod/src'];
const ALLOWED = new Set(['packages/chat/src/policies/kinds.ts']);

const OP = String.raw`[!=]==?`;
const ROOM = String.raw`(['"\x60])room\1`;
const PATTERNS = [
  // kind === 'room', conv.kind !== "room", conv?.kind! === 'room'
  new RegExp(String.raw`\bkind!?\s*${OP}\s*${ROOM}`, 'g'),
  // 'room' === kind, "room" !== row.conv?.kind
  new RegExp(String.raw`${ROOM}\s*${OP}\s*(?:[\w$]+(?:\?\.|!\.|\.))*kind\b`, 'g'),
];

function scanSource(relPath, rawSrc) {
  if (ALLOWED.has(relPath)) return [];
  const src = stripComments(rawSrc); // длина и переводы строк сохраняются
  const found = [];
  for (const re of PATTERNS) {
    for (const m of src.matchAll(re)) {
      const line = src.slice(0, m.index).split('\n').length;
      found.push(
        `${relPath}:${line}: сравнение вида с 'room' (${m[0].replace(/\s+/g, ' ')}) — ` +
          `используйте isRoomLike / isEveryone из policies/kinds`,
      );
    }
  }
  return found;
}

function selftest() {
  const F = 'packages/chat/src/fixture.ts';
  const cases = [
    ["kind === 'room'", F, "if (kind === 'room') x();", 1],
    ["conv.kind !== 'room'", F, "if (conv.kind !== 'room') return;", 1],
    ['двойные кавычки', F, 'const a = c?.kind === "room";', 1],
    ['шаблонная строка', F, 'const a = c.kind === `room`;', 1],
    ['обратный порядок', F, "const a = 'room' === conv?.kind;", 1],
    ['обратный порядок без объекта', F, 'const a = "room" !== kind;', 1],
    ['перенос строки', F, "const a = conv.kind ===\n  'room';", 1],
    ['нестрогое сравнение', F, "const a = conv.kind == 'room';", 1],
    ['разметка Svelte', 'packages/chatmod/src/F.svelte', "{#if conv.kind === 'room'}{/if}", 1],
    ["convKind === 'room' (другой признак)", F, "const a = it.convKind === 'room';", 0],
    ["st.mode === 'room' (режим окна)", F, "if (st.mode === 'room') x();", 0],
    ["kind === 'dialog'", F, "const a = c.kind === 'dialog';", 0],
    ["kind === 'rooms'", F, "const a = kind === 'rooms';", 0],
    ['присваивание, не сравнение', F, "const c = { kind: 'room' };", 0],
    ['комментарий', F, "// раньше было conv.kind === 'room'\nconst x = 1;", 0],
    [
      'kinds.ts в белом списке',
      'packages/chat/src/policies/kinds.ts',
      "return kind === 'room' || kind === 'everyone';",
      0,
    ],
  ];
  let failed = 0;
  for (const [name, rel, src, want] of cases) {
    const got = scanSource(rel, src).length;
    if (got !== want) {
      failed++;
      console.error(`${TAG} [selftest] FAIL — ${name}: ожидалось ${want}, получено ${got}`);
    }
  }
  if (failed > 0) process.exit(1);
  console.log(`${TAG} selftest OK — ${cases.length} фикстур`);
}

function main() {
  if (process.argv.includes('--selftest')) return selftest();
  const files = walk({ exts: ['.ts', '.svelte'], roots: ROOTS.map((r) => path.join(REPO, r)) });
  const rels = files.map((f) => path.relative(REPO, f).split(path.sep).join('/'));
  const empty = ROOTS.filter((root) => !rels.some((r) => r.startsWith(`${root}/`)));
  if (empty.length > 0) {
    console.error(`${TAG} FAIL — просканировано 0 файлов в: ${empty.join(', ')}`);
    process.exit(1);
  }
  const violations = files.flatMap((f, i) => scanSource(rels[i], fs.readFileSync(f, 'utf8')));
  if (violations.length > 0) {
    for (const v of violations) console.error(`${TAG} ${v}`);
    console.error(`${TAG} FAIL — ${violations.length} нарушений`);
    process.exit(1);
  }
  console.log(`${TAG} OK — 0 нарушений (файлов: ${files.length})`);
}

main();
