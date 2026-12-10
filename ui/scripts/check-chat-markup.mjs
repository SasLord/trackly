#!/usr/bin/env node
// [check-chat-markup] Гейт вложенных списков чата (Phase 49, план 20, G-3 / RTE-02).
//
// Поведение (стенд _rune-harness, настоящие packages/chat/src/doc/wireDoc.ts и
// policies/draftDoc.ts; данные — fixtures/chat-markup/nested-lists.json, тексты вымышленные):
//   [L1] путь редактор -> editorJsonToBody -> toWireDoc -> bodyToDoc не теряет и не переставляет
//        узлы вложенного списка: форма дерева (тип, порядок детей, start) до и после совпадает;
//        вложенный orderedList остаётся вторым ребёнком своего listItem.
//   [L2] CSS-контракт нумерации в DocView.svelte (текст исходника без комментариев):
//        counters(list-item, ".") на li::before, list-style: none у ol, у li display: list-item
//        (block/flex/inline* обнуляют счётчик list-item), ни одного {@html}.
//   [L3] Editor.svelte: плейсхолдер .ph лежит внутри .surface, у .surface position: relative,
//        Toolbar стоит в шаблоне ДО .surface (G-1).
//   [L4] Editor.svelte: нумерация как в ленте: counters(list-item, "."), list-style: none у ol,
//        у ol > li нет display кроме list-item, отступ ol совпадает с DocView.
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
const REL_DV = '../../packages/chat/src/render/DocView.svelte';
const REL_ED = '../../packages/chat/src/editor/Editor.svelte';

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
  bad.push(...docViewCases(overrides));
  bad.push(...editorCases(overrides));
  return bad;
}

/** [L2] Текстовый разбор DocView.svelte: мутант подменяется через overrides (якорь уникален). */
function docViewCases(overrides) {
  const bad = [];
  let src = fs.readFileSync(path.join(PKGS, 'chat/src/render/DocView.svelte'), 'utf8');
  for (const [from, to] of overrides[path.join(UI, 'src', REL_DV)] ?? []) {
    if (src.split(from).length - 1 !== 1) bad.push(`[CRASH] якорь L2 не уникален: ${from}`);
    src = src.replace(from, to);
  }
  const code = src
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .split('\n')
    .filter((l) => !/^\s*\/\//.test(l))
    .join('\n');
  const count = (re) => (code.match(re) ?? []).length;
  if (count(/counters\(list-item,\s*["']\.["']\)/g) !== 1)
    bad.push('[L2] нет ровно одного counters(list-item, ".")');
  if (count(/\{@html/g) !== 0) bad.push('[L2] в DocView есть {@html}');
  const style = code.slice(code.indexOf('<style'));
  const rules = [...style.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({
    sel: m[1].trim(),
    body: m[2],
  }));
  const olRules = rules.filter((r) => /\bol\b/.test(r.sel) && !/\bli\b/.test(r.sel));
  if (!olRules.some((r) => /list-style:\s*none/.test(r.body)))
    bad.push('[L2] у ol нет list-style: none');
  const liRules = rules.filter((r) => /\bli\b/.test(r.sel) && !/::before/.test(r.sel));
  if (!liRules.some((r) => /display:\s*list-item\s*;/.test(r.body)))
    bad.push('[L2] у li нет display: list-item');
  for (const r of liRules) {
    const d = /display:\s*([a-z-]+)/.exec(r.body);
    if (d && d[1] !== 'list-item') bad.push(`[L2] у «${r.sel}» display: ${d[1]} вместо list-item`);
  }
  return bad;
}

/** Код без комментариев: блочные и построчные. */
function stripComments(src) {
  return src
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .split('\n')
    .filter((l) => !/^\s*\/\//.test(l))
    .join('\n');
}

function rulesOf(code) {
  const style = code.slice(code.indexOf('<style'));
  return [...style.matchAll(/([^{}]+)\{([^{}]*)\}/g)].map((m) => ({
    sel: m[1].trim(),
    body: m[2],
  }));
}

/** [L3] и [L4] — текстовый разбор Editor.svelte. */
function editorCases(overrides) {
  const bad = [];
  let src = fs.readFileSync(path.join(PKGS, 'chat/src/editor/Editor.svelte'), 'utf8');
  for (const [from, to] of overrides[path.join(UI, 'src', REL_ED)] ?? []) {
    if (src.split(from).length - 1 !== 1) bad.push(`[CRASH] якорь L3/L4 не уникален: ${from}`);
    src = src.replace(from, to);
  }
  const code = stripComments(src);
  const tpl = code.slice(0, code.indexOf('<style'));
  const sIdx = tpl.indexOf('<div class="surface">');
  const phIdx = tpl.indexOf('<span class="ph"');
  const fmIdx = tpl.indexOf('<FloatingMenu');
  const tbIdx = tpl.indexOf('<Toolbar');
  if (sIdx < 0) bad.push('[L3] нет <div class="surface">');
  else {
    const close = tpl.slice(0, fmIdx).lastIndexOf('</div>');
    if (!(phIdx > sIdx && phIdx < close)) bad.push('[L3] .ph вне .surface');
    if (!(tbIdx >= 0 && tbIdx < sIdx)) bad.push('[L3] Toolbar не стоит до .surface');
  }
  const rules = rulesOf(code);
  const surf = rules.filter((r) => /^\.surface$/.test(r.sel));
  if (!surf.some((r) => /position:\s*relative/.test(r.body)))
    bad.push('[L3] у .surface нет position: relative');

  const count = (re) => (code.match(re) ?? []).length;
  if (count(/counters\(list-item,\s*["']\.["']\)/g) !== 1)
    bad.push('[L4] нет ровно одного counters(list-item, ".")');
  const olRules = rules.filter((r) => /ProseMirror ol\)?$/.test(r.sel));
  if (!olRules.some((r) => /list-style:\s*none/.test(r.body)))
    bad.push('[L4] у ol нет list-style: none');
  const liRules = rules.filter((r) => /ol > li\)?$/.test(r.sel));
  if (!liRules.some((r) => /display:\s*list-item\s*;/.test(r.body)))
    bad.push('[L4] у ol > li нет display: list-item');
  for (const r of liRules) {
    const d = /display:\s*([a-z-]+)/.exec(r.body);
    if (d && d[1] !== 'list-item') bad.push(`[L4] у «${r.sel}» display: ${d[1]} вместо list-item`);
  }
  // Отступ ol совпадает с лентой.
  const pad = (rs) => {
    for (const r of rs) {
      const m = /padding-left:\s*([^;]+);/.exec(r.body);
      if (m) return m[1].trim();
    }
    return null;
  };
  const dv = stripComments(
    fs.readFileSync(path.join(PKGS, 'chat/src/render/DocView.svelte'), 'utf8'),
  );
  const dvPad = pad(rulesOf(dv).filter((r) => /ol\.list\)?$/.test(r.sel)));
  const edPad = pad(olRules);
  if (!dvPad || dvPad !== edPad) bad.push(`[L4] отступ ol: редактор ${edPad} != лента ${dvPad}`);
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
  {
    name: 'counters -> counter (нет многоуровневости)',
    file: REL_DV,
    from: "counters(list-item, '.')",
    to: "counter(list-item, '.')",
    expect: 'L2',
  },
  {
    name: 'ol без list-style: none',
    file: REL_DV,
    from: 'padding-left: 32px;\n    list-style: none;',
    to: 'padding-left: 32px;',
    expect: 'L2',
  },
  {
    name: 'li получает display: block',
    file: REL_DV,
    from: 'display: list-item;',
    to: 'display: block;',
    expect: 'L2',
  },
  {
    name: '.ph вынесен за .surface',
    file: REL_ED,
    from: '    {#if empty}\n      <span class="ph" aria-hidden="true">{placeholder}</span>\n    {/if}\n  </div>',
    to: '  </div>\n    {#if empty}\n      <span class="ph" aria-hidden="true">{placeholder}</span>\n    {/if}',
    expect: 'L3',
  },
  {
    name: '.surface без position: relative',
    file: REL_ED,
    from: '.surface {\n    position: relative;',
    to: '.surface {\n    position: static;',
    expect: 'L3',
  },
  {
    name: 'редактор: counters -> counter',
    file: REL_ED,
    from: "counters(list-item, '.')",
    to: "counter(list-item, '.')",
    expect: 'L4',
  },
  {
    name: 'редактор: ol без list-style: none',
    file: REL_ED,
    from: 'padding-left: 32px;\n    list-style: none;\n  }\n\n  .host :global(.ProseMirror ol > li)',
    to: 'padding-left: 32px;\n  }\n\n  .host :global(.ProseMirror ol > li)',
    expect: 'L4',
  },
  {
    name: 'редактор: расхождение отступа',
    file: REL_ED,
    from: 'padding-left: 32px;\n    list-style: none;\n  }\n\n  .host :global(.ProseMirror ol > li)',
    to: 'padding-left: 28px;\n    list-style: none;\n  }\n\n  .host :global(.ProseMirror ol > li)',
    expect: 'L4',
  },
  {
    name: 'редактор: li получает display: block',
    file: REL_ED,
    from: 'display: list-item;',
    to: 'display: block;',
    expect: 'L4',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
