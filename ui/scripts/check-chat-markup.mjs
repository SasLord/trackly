#!/usr/bin/env node
// [check-chat-markup] Гейт вложенных списков чата (Phase 49, план 20, G-3 / RTE-02).
//
// Поведение (стенд _rune-harness, настоящие packages/chat/src/doc/wireDoc.ts и
// policies/draftDoc.ts; данные — fixtures/chat-markup/nested-lists.json, тексты вымышленные):
//   [L1] путь редактор -> editorJsonToBody -> toWireDoc -> bodyToDoc не теряет и не переставляет
//        узлы вложенного списка: форма дерева (тип, порядок детей, start) до и после совпадает;
//        вложенный orderedList остаётся вторым ребёнком своего listItem.
// Ограничение: проверяется структура и текст исходников, не пиксели; вид ленты и редактора
// закрывает UAT плана 49-23.
//
// Usage: node scripts/check-chat-markup.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, PKGS, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-markup]';
const REL_W = '../../packages/chat/src/doc/wireDoc.ts';

/** Форма дерева: тип, start и порядок детей (без текстов). */
function shape(n) {
  if (n === null || typeof n !== 'object') return null;
  const out = { t: n.type };
  const start = n.attrs && n.attrs.start;
  if (typeof start === 'number' && start !== 1) out.s = start;
  if (Array.isArray(n.content) && n.type !== 'paragraph') out.c = n.content.map(shape);
  return out;
}

function depth(n) {
  if (!n || !Array.isArray(n.content)) return 0;
  const own = n.type === 'orderedList' || n.type === 'bulletList' ? 1 : 0;
  return own + Math.max(0, ...n.content.map(depth));
}

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const wire = await import(pathToFileURL(path.join(PKGS, 'chat/src/policies/draftDoc.ts')).href);
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-markup/nested-lists.json'), 'utf8'),
  );
  const bad = [];
  if (fx.cases.length < 5) bad.push('[L1] вакуум: в фикстуре меньше 5 case');
  if (Math.max(...fx.cases.map((c) => depth(c.doc))) < 3)
    bad.push('[L1] вакуум: нет case с глубиной вложенности 3');
  for (const c of fx.cases) {
    const r = wire.editorJsonToBody(c.doc);
    if (!r.ok) {
      bad.push(`[L1] ${c.name}: editorJsonToBody отказал (${r.reason})`);
      continue;
    }
    const want = JSON.stringify(shape(c.doc));
    const parsed = JSON.parse(r.body);
    const got = JSON.stringify(shape(parsed.doc));
    if (got !== want) bad.push(`[L1] ${c.name}: форма ${got} != ${want}`);
    const back = JSON.stringify(shape(wire.bodyToDoc(r.body)));
    if (back !== want) bad.push(`[L1] ${c.name} (bodyToDoc): форма ${back} != ${want}`);
  }
  return bad;
}

const MUTANTS = [
  {
    name: 'потеря вложенного orderedList',
    file: REL_W,
    from: 'if (n) children.push(n);',
    to: "if (n && !(type === 'listItem' && n.type === 'orderedList')) children.push(n);",
    expect: 'L1',
  },
  {
    name: 'перестановка детей listItem',
    file: REL_W,
    from: 'const merged = mergeText(children);',
    to: "const merged = mergeText(type === 'listItem' ? children.reverse() : children);",
    expect: 'L1',
  },
  {
    name: 'потеря атрибута start',
    file: REL_W,
    from: "orderedList: ['start'],",
    to: 'orderedList: [],',
    expect: 'L1',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
