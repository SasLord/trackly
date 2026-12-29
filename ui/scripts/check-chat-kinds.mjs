#!/usr/bin/env node
// [check-chat-kinds] Гейт различителя вида беседы (Phase 55.1, план 12; ROOM-03, D-14,
// UI-SPEC §1.3, T-55.1-29).
//
// ЗАЧЕМ. Вид `everyone` (комната «для всех») — тоже комната. Сравнение `kind === 'room'`
// напрямую молча принимает её за диалог, и ни svelte-check, ни eslint этого не видят.
// Комнаты различаются только через policies/kinds.ts (isRoomLike / isEveryone), чат заявки — через
// isRequest оттуда же (Phase 56).
//
// ПРАВИЛО: в .ts и .svelte под packages/chat/src и packages/chatmod/src (после вырезания
// комментариев) нет сравнения `===` / `!==` (а также `==` / `!=`) идентификатора `kind`
// (в том числе `.kind`, `?.kind`) с 'room' или 'request' в любом порядке операндов и с любыми кавычками.
// Белый список: только packages/chat/src/policies/kinds.ts.
//
// ТАБЛИЦА: настоящий kinds.ts исполняется, каждый вид проверяется каждой из трёх функций.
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
import { Buffer } from 'node:buffer';
import { createRequire } from 'node:module';
import { REPO, walk } from './_roots.mjs';
import { stripComments } from './_strip.mjs';

const TAG = '[check-chat-kinds]';
const ROOTS = ['packages/chat/src', 'packages/chatmod/src'];
const KINDS_FILE = 'packages/chat/src/policies/kinds.ts';
const ALLOWED = new Set([KINDS_FILE]);

const OP = String.raw`[!=]==?`;
const ROOM = String.raw`(['"\x60])(room|request)\1`;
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
        `${relPath}:${line}: сравнение вида с '${m[2]}' (${m[0].replace(/\s+/g, ' ')}) — ` +
          `используйте ${m[2] === 'room' ? 'isRoomLike / isEveryone' : 'isRequest'} из policies/kinds`,
      );
    }
  }
  return found;
}

/** Вид -> [isRoomLike, isEveryone, isRequest]. */
const TABLE = {
  dialog: [false, false, false],
  room: [true, false, false],
  everyone: [true, true, false],
  request: [false, false, true],
};

/** Исполняет исходник kinds.ts и сверяет таблицу. */
async function checkTable(src) {
  const ts = createRequire(path.join(REPO, 'ui/package.json'))('typescript');
  const js = ts.transpileModule(src, {
    compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext },
  }).outputText;
  const mod = await import('data:text/javascript;base64,' + Buffer.from(js).toString('base64'));
  const bad = [];
  for (const [kind, want] of Object.entries(TABLE)) {
    ['isRoomLike', 'isEveryone', 'isRequest'].forEach((fn, i) => {
      const got = mod[fn](kind);
      if (got !== want[i]) bad.push(`${KINDS_FILE}: ${fn}('${kind}') = ${got}, нужно ${want[i]}`);
    });
  }
  return bad;
}

const TABLE_MUTANTS = [
  ['заявка принята за комнату', "kind === 'room' ||", "kind === 'room' || kind === 'request' ||"],
  ['заявкой считается всё, кроме диалога', "kind === 'request'", "kind !== 'dialog'"],
  ['заявка не узнаётся', "return kind === 'request';", 'return false;'],
];

async function selftest() {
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
    ["kind === 'request'", F, "if (conv.kind === 'request') x();", 1],
    ["обратный порядок с 'request'", F, "const a = 'request' !== conv?.kind;", 1],
    ["parentKind === 'request' (другой признак)", F, "const a = parentKind === 'request';", 0],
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
  const real = fs.readFileSync(path.join(REPO, KINDS_FILE), 'utf8');
  for (const [name, from, to] of TABLE_MUTANTS) {
    const anchors = real.split(from).length - 1;
    const caught = anchors === 1 && (await checkTable(real.replace(from, to))).length > 0;
    if (!caught) {
      failed++;
      console.error(`${TAG} [selftest] FAIL — мутант «${name}» не пойман (якорей: ${anchors})`);
    }
  }
  if (failed > 0) process.exit(1);
  console.log(
    `${TAG} selftest OK — ${cases.length} фикстур, ${TABLE_MUTANTS.length} мутантов таблицы`,
  );
}

async function main() {
  if (process.argv.includes('--selftest')) return selftest();
  const files = walk({ exts: ['.ts', '.svelte'], roots: ROOTS.map((r) => path.join(REPO, r)) });
  const rels = files.map((f) => path.relative(REPO, f).split(path.sep).join('/'));
  const empty = ROOTS.filter((root) => !rels.some((r) => r.startsWith(`${root}/`)));
  if (empty.length > 0) {
    console.error(`${TAG} FAIL — просканировано 0 файлов в: ${empty.join(', ')}`);
    process.exit(1);
  }
  const violations = files.flatMap((f, i) => scanSource(rels[i], fs.readFileSync(f, 'utf8')));
  violations.push(...(await checkTable(fs.readFileSync(path.join(REPO, KINDS_FILE), 'utf8'))));
  if (violations.length > 0) {
    for (const v of violations) console.error(`${TAG} ${v}`);
    console.error(`${TAG} FAIL — ${violations.length} нарушений`);
    process.exit(1);
  }
  console.log(`${TAG} OK — 0 нарушений (файлов: ${files.length})`);
}

await main();
