#!/usr/bin/env node
// [check-chat-editor-schema] Гейт враждебных входов `toWireDoc` (Phase 49, RTE-01..03, GWR-03).
//
// «Из коробки» `editor.getJSON()` выдаёт документы, которые сервер отклоняет целиком
// (`type: null` у списков, `target/rel/class` у ссылок, `indent: 0`, пустые text-узлы,
// `\r\n`, невидимые символы). `svelte-check` и `pnpm build` этого не видят: типы совпадают,
// вердикты разные. Гейт ИСПОЛНЯЮЩИЙ: прогоняет шумные документы TipTap-формата через
// `toWireDoc` и проверяет вердикт зеркала `validateDoc` и вид итогового JSON; плюс сверяет
// `plainProjection` с `validateDoc().plainText` на валидных кейсах golden-фикстуры
// scripts/fixtures/chat-doc/cases.json. Часть B (с самим TipTap) добавит план 07.
//
// Usage:
//   node scripts/check-chat-editor-schema.mjs                # проверить репозиторий
//   node scripts/check-chat-editor-schema.mjs --impl=<path>  # проверить копию wireDoc.ts
//   node scripts/check-chat-editor-schema.mjs --selftest     # мутанты wireDoc.ts должны краснить гейт
//
// Node 20-совместимо: TS снимается через `typescript`, модули грузятся из mkdtemp (file:-URL).

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { createRequire } from 'node:module';
import { spawnSync } from 'node:child_process';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const UI_ROOT = path.resolve(__dirname, '..');
const REPO_ROOT = path.resolve(UI_ROOT, '..');
const DOC_DIR = path.join(REPO_ROOT, 'packages/chat/src/doc');
const DEFAULT_IMPL = path.join(DOC_DIR, 'wireDoc.ts');
const FIXTURE = path.join(REPO_ROOT, 'scripts/fixtures/chat-doc/cases.json');
const TAG = '[check-chat-editor-schema]';

function parseArgs(argv) {
  const args = { impl: DEFAULT_IMPL, selftest: false };
  for (const arg of argv) {
    if (arg.startsWith('--impl=')) args.impl = path.resolve(process.cwd(), arg.slice(7));
    else if (arg === '--selftest') args.selftest = true;
  }
  return args;
}

function fail(msg) {
  console.error(`${TAG} FAIL — ${msg}`);
  process.exit(1);
}

function transpile(tsSource, label) {
  const require = createRequire(import.meta.url);
  let ts;
  try {
    ts = require('typescript');
  } catch {
    fail(
      'не разрешается пакет `typescript` (devDependency ui/package.json); запусти `pnpm install`.',
    );
  }
  return ts.transpileModule(tsSource, {
    compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext },
    fileName: label,
    reportDiagnostics: false,
  }).outputText;
}

/** Снять TS с wireDoc (из `implPath`) и его соседей, сложить в mkdtemp и импортировать. */
async function loadAll(implPath) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'chat-editor-schema-'));
  try {
    const files = {
      'docSchema.mjs': path.join(DOC_DIR, 'docSchema.ts'),
      'wireDoc.mjs': implPath,
      'plainProjection.mjs': path.join(DOC_DIR, 'plainProjection.ts'),
      'textToDoc.mjs': path.join(DOC_DIR, 'textToDoc.ts'),
    };
    for (const [out, src] of Object.entries(files)) {
      let text;
      try {
        text = fs.readFileSync(src, 'utf8');
      } catch {
        fail(`не удалось прочитать ${src}`);
      }
      const js = transpile(text, path.basename(src)).replace(
        /from\s+['"]\.\/docSchema['"]/g,
        "from './docSchema.mjs'",
      );
      fs.writeFileSync(path.join(dir, out), js);
    }
    const imp = (n) => import(pathToFileURL(path.join(dir, n)).href);
    const [wire, plain, t2d, schema] = await Promise.all([
      imp('wireDoc.mjs'),
      imp('plainProjection.mjs'),
      imp('textToDoc.mjs'),
      imp('docSchema.mjs'),
    ]);
    for (const [mod, name, label] of [
      [wire, 'toWireDoc', 'wireDoc.ts'],
      [plain, 'plainProjection', 'plainProjection.ts'],
      [t2d, 'textToDoc', 'textToDoc.ts'],
      [schema, 'validateDoc', 'docSchema.ts'],
    ]) {
      if (typeof mod[name] !== 'function') fail(`${label} не экспортирует функцию ${name}`);
    }
    return {
      toWireDoc: wire.toWireDoc,
      plainProjection: plain.plainProjection,
      textToDoc: t2d.textToDoc,
      validateDoc: schema.validateDoc,
    };
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

// ---------------------------------------------------------------- враждебные входы

const t = (text, marks) => (marks ? { type: 'text', text, marks } : { type: 'text', text });
const p = (...content) => ({ type: 'paragraph', content });
const doc = (...content) => ({ type: 'doc', content });
const HREF = 'https://example.org/a';

/** Проверки вида итогового JSON, общие для каждого ok-кейса. */
const INVISIBLE_RE = new RegExp('[\\u202a-\\u202e\\u200b\\u3164]');

function commonWireChecks(wire) {
  const bad = [];
  if (wire.includes('null')) bad.push('в wire остался null');
  if (wire.includes('\\r')) bad.push('в wire остался \\r');
  if (INVISIBLE_RE.test(wire)) bad.push('в wire остались невидимые символы');
  if (wire.includes('"indent":0')) bad.push('indent:0 записан');
  if (wire.includes('"textAlign":"left"') || wire.includes('justify'))
    bad.push('textAlign left/justify записан');
  return bad;
}

const CASES = [
  {
    id: 'orderedList type:null',
    json: doc({
      type: 'orderedList',
      attrs: { start: 1, type: null },
      content: [{ type: 'listItem', content: [p(t('x'))] }],
    }),
    ok: true,
    wireIncludes: ['"orderedList"'],
    wireExcludes: ['"type":null'],
  },
  {
    id: 'link с лишними атрибутами',
    json: doc(
      p(
        t('s', [
          {
            type: 'link',
            attrs: { href: HREF, target: '_blank', rel: 'noopener', class: null, title: null },
          },
        ]),
      ),
    ),
    ok: true,
    wireIncludes: [`"attrs":{"href":"${HREF}"}`],
    wireExcludes: ['target', 'noopener'],
  },
  {
    id: 'horizontalRule',
    json: doc(p(t('x')), { type: 'horizontalRule' }),
    ok: false,
    reason: 'unknown_node',
  },
  {
    id: 'CRLF в тексте',
    json: doc(p(t('a\r\nb'))),
    ok: true,
    plainText: 'a\nb',
  },
  { id: 'U+202A в тексте', json: doc(p(t('a\u202ab'))), ok: true, plainText: 'ab' },
  { id: 'U+3164 в тексте', json: doc(p(t('a\u3164b'))), ok: true, plainText: 'ab' },
  {
    id: 'U+200B в метке упоминания',
    json: doc(
      p({
        type: 'mention',
        attrs: { kind: 'user', userId: 3, label: 'Ив\u200bанов И.И.', id: 'x' },
      }),
    ),
    ok: true,
    plainText: '@Иванов И.И.',
  },
  {
    id: 'пустой text-узел между соседями',
    json: doc(p(t('a'), t(''), t('b'))),
    ok: true,
    plainText: 'ab',
    check: (w) => (w.doc.content[0].content.length === 1 ? null : 'соседние text не слиты'),
  },
  {
    id: 'пустой text-узел между разными метками',
    json: doc(p(t('a', [{ type: 'bold' }]), t(''), t('b', [{ type: 'italic' }]))),
    ok: true,
    plainText: 'ab',
    check: (w) => (w.doc.content[0].content.length === 2 ? null : 'пустой text не удалён'),
  },
  {
    id: 'text из одних невидимых соседствует с текстом',
    json: doc(p(t('a'), t('\u200b'), t('b'))),
    ok: true,
    plainText: 'ab',
    check: (w) => (w.doc.content[0].content.length === 1 ? null : 'соседние text не слиты'),
  },
  {
    id: 'одинаковые метки в разном порядке сливаются',
    json: doc(
      p(
        t('a', [{ type: 'bold' }, { type: 'italic' }]),
        t('b', [{ type: 'italic' }, { type: 'bold' }]),
      ),
    ),
    ok: true,
    plainText: 'ab',
    check: (w) => (w.doc.content[0].content.length === 1 ? null : 'соседние text не слиты'),
  },
  {
    id: 'indent 0 и textAlign left',
    json: doc({ type: 'paragraph', attrs: { textAlign: 'left', indent: 0 }, content: [t('x')] }),
    ok: true,
    wireExcludes: ['textAlign', 'indent'],
  },
  {
    id: 'textAlign null',
    json: doc({ type: 'paragraph', attrs: { textAlign: null, indent: null }, content: [t('x')] }),
    ok: true,
    wireExcludes: ['textAlign', 'indent'],
  },
  {
    id: 'textAlign justify отбрасывается',
    json: doc({ type: 'paragraph', attrs: { textAlign: 'justify' }, content: [t('x')] }),
    ok: true,
    wireExcludes: ['justify', 'textAlign'],
  },
  {
    id: 'textAlign center сохраняется',
    json: doc({ type: 'paragraph', attrs: { textAlign: 'center', indent: 2 }, content: [t('x')] }),
    ok: true,
    wireIncludes: ['"textAlign":"center"', '"indent":2'],
  },
  {
    id: 'heading level 7',
    json: doc({ type: 'heading', attrs: { level: 7 }, content: [t('x')] }),
    ok: false,
    reason: 'bad_level',
  },
  {
    id: 'heading без level',
    json: doc({ type: 'heading', attrs: { level: null }, content: [t('x')] }),
    ok: false,
    reason: 'bad_level',
  },
  {
    id: 'codeBlock language null',
    json: doc({ type: 'codeBlock', attrs: { language: null }, content: [t('x = 1')] }),
    ok: true,
  },
  {
    id: 'неизвестная метка',
    json: doc(p(t('x', [{ type: 'highlight' }]))),
    ok: false,
    reason: 'unknown_mark',
  },
  {
    id: 'link без href снимается',
    json: doc(p(t('x', [{ type: 'link', attrs: { href: null } }]))),
    ok: true,
    wireExcludes: ['link'],
  },
  {
    id: 'file-чипы дописываются, дубль image пропущен',
    json: doc(p(t('x')), { type: 'image', attrs: { attachmentId: 7 } }),
    opts: { attachmentIds: [5, 7] },
    ok: true,
    attachmentIds: [7, 5],
  },
  {
    id: 'лишний атрибут paragraph',
    json: doc({ type: 'paragraph', attrs: { foo: 1 }, content: [t('x')] }),
    ok: true,
    wireExcludes: ['foo'],
  },
  { id: 'не doc', json: p(t('x')), ok: false, reason: 'wrapper' },
  {
    id: 'content не массив',
    json: doc({ type: 'paragraph', content: 'x' }),
    ok: false,
    reason: 'content_type',
  },
  {
    id: 'документ из одного пустого абзаца',
    json: doc({ type: 'paragraph' }),
    ok: false,
    reason: 'empty_doc',
  },
];

function runCases(mod) {
  const bad = [];
  for (const c of CASES) {
    let r;
    try {
      r = mod.toWireDoc(JSON.parse(JSON.stringify(c.json)), c.opts);
    } catch (e) {
      bad.push(`кейс «${c.id}»: исключение ${e.message}`);
      continue;
    }
    if (!c.ok) {
      if (r.ok) bad.push(`кейс «${c.id}»: ожидали отказ, документ принят`);
      else if (c.reason && r.reason !== c.reason)
        bad.push(`кейс «${c.id}»: причина «${r.reason}», ожидали «${c.reason}»`);
      continue;
    }
    if (!r.ok) {
      bad.push(`кейс «${c.id}»: ожидали ok, отказ (${r.reason})`);
      continue;
    }
    for (const m of commonWireChecks(r.wire)) bad.push(`кейс «${c.id}»: ${m}`);
    for (const s of c.wireIncludes ?? [])
      if (!r.wire.includes(s)) bad.push(`кейс «${c.id}»: в wire нет ${s}`);
    for (const s of c.wireExcludes ?? [])
      if (r.wire.includes(s)) bad.push(`кейс «${c.id}»: в wire есть ${s}`);
    if (c.plainText !== undefined && r.plainText !== c.plainText)
      bad.push(
        `кейс «${c.id}»: plainText ${JSON.stringify(r.plainText)} != ${JSON.stringify(c.plainText)}`,
      );
    if (c.attachmentIds && JSON.stringify(r.attachmentIds) !== JSON.stringify(c.attachmentIds))
      bad.push(
        `кейс «${c.id}»: attachmentIds ${JSON.stringify(r.attachmentIds)} != ${JSON.stringify(c.attachmentIds)}`,
      );
    // Зеркало на выходе обязано согласиться ещё раз (инвариант «на сервер уходит только валидное»).
    const again = mod.validateDoc(r.wire);
    if (!again.ok) bad.push(`кейс «${c.id}»: wire не проходит зеркало (${again.reason})`);
    if (c.check) {
      const msg = c.check(JSON.parse(r.wire));
      if (msg) bad.push(`кейс «${c.id}»: ${msg}`);
    }
  }
  // Черновик Фазы 48 (format text) -> валидный документ.
  for (const [text, plain] of [
    ['привет', 'привет'],
    ['a\nb\n\nc', 'a\nb\nc'],
    ['a\r\nb', 'a\nb'],
  ]) {
    const r = mod.toWireDoc(mod.textToDoc(text));
    if (!r.ok) bad.push(`textToDoc(${JSON.stringify(text)}): отказ (${r.reason})`);
    else if (r.plainText !== plain)
      bad.push(
        `textToDoc(${JSON.stringify(text)}): plainText ${JSON.stringify(r.plainText)} != ${JSON.stringify(plain)}`,
      );
  }
  return bad;
}

/** Развернуть `gen` фикстуры (формат — `_about` фикстуры паритета). */
function expand(g) {
  const wrap = (node) => JSON.stringify({ v: 1, doc: { type: 'doc', content: [node] } });
  if (typeof g.nestBlockquote === 'number') {
    let node = { type: 'paragraph', content: [{ type: 'text', text: 'x' }] };
    for (let i = 0; i < g.nestBlockquote; i++) node = { type: 'blockquote', content: [node] };
    return wrap(node);
  }
  const n = g.times ?? 0;
  if (typeof g.repeatChar === 'string')
    return wrap({ type: 'paragraph', content: [{ type: 'text', text: g.repeatChar.repeat(n) }] });
  if (g.repeatNode)
    return wrap({ type: 'paragraph', content: Array.from({ length: n }, () => g.repeatNode) });
  throw new Error(`неизвестный gen: ${JSON.stringify(g)}`);
}

function runProjection(mod) {
  let parsed;
  try {
    parsed = JSON.parse(fs.readFileSync(FIXTURE, 'utf8'));
  } catch (e) {
    fail(`фикстура ${path.relative(REPO_ROOT, FIXTURE)} не читается: ${e.message}`);
  }
  const ok = (parsed.cases ?? []).filter((c) => c.expect === 'ok');
  if (ok.length < 45) fail(`валидных кейсов ${ok.length} < 45: фикстуру урезали`);
  const bad = [];
  for (const c of ok) {
    const raw = c.doc !== undefined ? c.doc : expand(c.gen);
    const res = mod.validateDoc(raw);
    if (!res.ok) continue; // паритет вердикта стережёт check-chat-doc-parity
    const got = mod.plainProjection(raw);
    if (got !== res.plainText)
      bad.push(
        `проекция кейса ${c.id}: ${JSON.stringify(got)} != ${JSON.stringify(res.plainText)}`,
      );
  }
  return { bad, n: ok.length };
}

// ---------------------------------------------------------------- мутанты

/** Якорь обязан встречаться РОВНО один раз (иначе мутация снимает гейт у соседа). */
const MUTANTS = [
  {
    name: 'whitelist attrs снят (берутся все ключи)',
    anchor: '  for (const k of allowed) {\n',
    to: '  for (const k of Object.keys(raw)) {\n',
  },
  {
    name: 'null-атрибуты остаются',
    anchor: '    if (v === null || v === undefined) continue;\n',
    to: '',
  },
  {
    name: 'невидимые символы не чистятся',
    anchor: "return stripSpoofing(s.replace(/\\r\\n?/g, '\\n'));",
    to: "return s.replace(/\\r\\n?/g, '\\n');",
  },
  {
    name: 'CRLF не нормализуется',
    anchor: "s.replace(/\\r\\n?/g, '\\n')",
    to: 's',
  },
  {
    name: 'зеркало на выходе не вызывается',
    anchor: '    const res = validateDoc(wire);\n',
    to: "    const res = { ok: true, plainText: '', attachmentIds: [] };\n",
  },
  {
    name: 'пустые text-узлы остаются',
    anchor: "    if (text === '') return null;\n",
    to: '',
  },
  {
    name: 'соседние text не сливаются',
    anchor: '    const merged = mergeText(children);\n',
    to: '    const merged = children;\n',
  },
  {
    name: 'неизвестный узел молча отбрасывается',
    anchor: "if (!(type in NODE_ATTRS)) return reject('unknown_node');",
    to: 'if (!(type in NODE_ATTRS)) return null;',
  },
  {
    name: 'indent:0 записывается',
    anchor: "    if (k === 'indent' && v === 0) continue;\n",
    to: '',
  },
  {
    name: 'textAlign justify не отбрасывается',
    anchor: "    if (k === 'textAlign' && v !== 'center' && v !== 'right') continue;\n",
    to: '',
  },
  {
    name: 'перестановка: id пушится до проверки на дубль',
    anchor: '      if (seen.media.includes(id)) continue;\n      seen.media.push(id);\n',
    to: '      seen.media.push(id);\n      if (seen.media.includes(id)) continue;\n',
  },
];

function selftest(implPath) {
  const src = fs.readFileSync(implPath, 'utf8');
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'chat-editor-schema-mut-'));
  let failed = false;
  const self = fileURLToPath(import.meta.url);
  try {
    const base = path.join(dir, 'base.ts');
    fs.writeFileSync(base, src);
    const r0 = spawnSync(process.execPath, [self, `--impl=${base}`], { encoding: 'utf8' });
    if (r0.status !== 0) {
      console.error(`${TAG} selftest: немутированная копия не зелёная\n${r0.stderr}`);
      failed = true;
    }
    for (const m of MUTANTS) {
      const count = src.split(m.anchor).length - 1;
      if (count !== 1) {
        console.error(
          `${TAG} selftest: якорь мутанта «${m.name}» встречается ${count} раз, нужен ровно 1`,
        );
        failed = true;
        continue;
      }
      const file = path.join(dir, 'mutant.ts');
      fs.writeFileSync(
        file,
        src.replace(m.anchor, () => m.to),
      );
      const r = spawnSync(process.execPath, [self, `--impl=${file}`], { encoding: 'utf8' });
      if (r.status === 0) {
        console.error(`${TAG} selftest: мутант «${m.name}» НЕ покраснил гейт — гейт не несущий`);
        failed = true;
      } else {
        console.error(`${TAG} selftest: мутант «${m.name}» краснит гейт (ок)`);
      }
    }
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
  if (failed) fail('самотест гейта не пройден');
  console.error(`${TAG} SELFTEST PASS — ${MUTANTS.length} мутантов краснят гейт`);
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.selftest) {
    selftest(DEFAULT_IMPL);
    return;
  }
  const mod = await loadAll(args.impl);
  const bad = runCases(mod);
  const proj = runProjection(mod);
  bad.push(...proj.bad);
  const label = path.relative(REPO_ROOT, args.impl);
  for (const b of bad.slice(0, 20)) console.error(`${TAG} ${label} — ${b}`);
  if (bad.length > 0)
    fail(
      `${bad.length} нарушений: документ из редактора не должен уходить на сервер в таком виде.`,
    );
  console.error(
    `${TAG} PASS — ${CASES.length} враждебных входов, проекция сверена на ${proj.n} кейсах, 0 расхождений`,
  );
}

main();
