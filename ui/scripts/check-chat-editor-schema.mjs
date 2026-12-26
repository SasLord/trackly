#!/usr/bin/env node
// [check-chat-editor-schema] Гейт враждебных входов `toWireDoc` (Phase 49, RTE-01..03, GWR-03).
//
// «Из коробки» `editor.getJSON()` выдаёт документы, которые сервер отклоняет целиком
// (`type: null` у списков, `target/rel/class` у ссылок, `indent: 0`, пустые text-узлы,
// `\r\n`, невидимые символы). `svelte-check` и `pnpm build` этого не видят: типы совпадают,
// вердикты разные. Гейт ИСПОЛНЯЮЩИЙ: прогоняет шумные документы TipTap-формата через
// `toWireDoc` и проверяет вердикт зеркала `validateDoc` и вид итогового JSON; плюс сверяет
// `plainProjection` с `validateDoc().plainText` на валидных кейсах golden-фикстуры
// scripts/fixtures/chat-doc/cases.json.
//
// Часть B: схема редактора (`getSchema(buildExtensions(...))` из packages/chat/src/editor/extensions)
// ОБЯЗАНА лежать внутри серверной схемы `im_doc.rs`: узлы, метки и атрибуты. Перечень берётся из
// Rust-исходника (`Kind::parse`, `allowed_attrs`, ветка меток), а не копируется в гейт.
//
// Usage:
//   node scripts/check-chat-editor-schema.mjs                # проверить репозиторий
//   node scripts/check-chat-editor-schema.mjs --impl=<path>  # проверить копию wireDoc.ts
//   node scripts/check-chat-editor-schema.mjs --selftest     # мутанты wireDoc.ts и extensions/*.ts краснят гейт
//   --ext-dir=<path>  # проверить копию каталога extensions (часть B)
//   --only=a|b|c      # только часть A (wireDoc), B (схема) или C (политика списка @)
//   --mention-impl=<path>  # проверить копию policies/mentionList.ts (часть C)
//   --toolbar-impl=<path>  # проверить копию policies/toolbarModel.ts (часть D: панель «Aa», ссылка)
//   --commands-impl=<path> # проверить копию editor/toolbarCommands.ts (часть B: доступность кнопок)
//
// Часть D проверяет модель (ступени overflowGroups) и ТЕКСТ Toolbar.svelte (перенос строки
// `flex-wrap: wrap`, вызов overflowGroups(width), пропуск группы style в «Ещё»). Реальная ширина
// и перенос кнопок в живом приложении гейтом не проверяются: их закрывает UAT плана 49-23.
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
const CHAT_ROOT = path.join(REPO_ROOT, 'packages/chat');
const EXT_DIR = path.join(CHAT_ROOT, 'src/editor/extensions');
const MENTION_LIST = path.join(CHAT_ROOT, 'src/policies/mentionList.ts');
const TOOLBAR_MODEL = path.join(CHAT_ROOT, 'src/policies/toolbarModel.ts');
const TOOLBAR_SVELTE = path.join(CHAT_ROOT, 'src/editor/Toolbar.svelte');
const TOOLBAR_COMMANDS = path.join(CHAT_ROOT, 'src/editor/toolbarCommands.ts');
const IM_DOC = path.join(REPO_ROOT, 'crates/trackly-core/src/domain/im_doc.rs');
const FIXTURE = path.join(REPO_ROOT, 'scripts/fixtures/chat-doc/cases.json');
const TAG = '[check-chat-editor-schema]';

function parseArgs(argv) {
  const args = {
    impl: DEFAULT_IMPL,
    extDir: EXT_DIR,
    mention: MENTION_LIST,
    toolbar: TOOLBAR_MODEL,
    commands: TOOLBAR_COMMANDS,
    only: 'abcd',
    selftest: false,
  };
  for (const arg of argv) {
    if (arg.startsWith('--impl=')) args.impl = path.resolve(process.cwd(), arg.slice(7));
    else if (arg.startsWith('--ext-dir=')) args.extDir = path.resolve(process.cwd(), arg.slice(10));
    else if (arg === '--only=a') args.only = 'a';
    else if (arg === '--only=b') args.only = 'b';
    else if (arg === '--only=c') args.only = 'c';
    else if (arg === '--only=d') args.only = 'd';
    else if (arg.startsWith('--commands-impl='))
      args.commands = path.resolve(process.cwd(), arg.slice(16));
    else if (arg.startsWith('--toolbar-impl='))
      args.toolbar = path.resolve(process.cwd(), arg.slice(15));
    else if (arg.startsWith('--mention-impl='))
      args.mention = path.resolve(process.cwd(), arg.slice(15));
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
  {
    id: 'одиночный CR — перевод строки, а не вычищенный управляющий',
    json: doc(p(t('a\rb'))),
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
    id: 'G-12: копия картинки внутри поля — оба узла image остаются',
    json: doc(
      p(t('a'), { type: 'image', attrs: { attachmentId: 9 } }),
      p({ type: 'image', attrs: { attachmentId: 9 } }, t('b')),
    ),
    ok: true,
    attachmentIds: [9],
    plainText: 'a\nb',
    check: (w) => {
      const n = JSON.stringify(w).split('"type":"image"').length - 1;
      return n === 2 ? null : `узлов image ${n}, ожидалось 2`;
    },
  },
  {
    id: 'G-12: 51 узел image — отказ too_many_media',
    json: doc(
      ...Array.from({ length: 51 }, () => p({ type: 'image', attrs: { attachmentId: 9 } })),
    ),
    ok: false,
    reason: 'too_many_media',
  },
  {
    id: 'CR-02: управляющие \\v \\f \\x01 из Word вычищаются, табуляция остаётся',
    json: doc(p(t('a\u000bb\u000cc\u0001d\te'))),
    ok: true,
    plainText: 'abcd\te',
  },
  {
    id: 'WR-07: language чужого редактора с заглавными снимается',
    json: doc({ type: 'codeBlock', attrs: { language: 'Python' }, content: [t('x = 1')] }),
    ok: true,
    wireExcludes: ['language'],
  },
  {
    id: 'WR-07: orderedList start 0 снимается',
    json: doc({
      type: 'orderedList',
      attrs: { start: 0 },
      content: [{ type: 'listItem', content: [p(t('x'))] }],
    }),
    ok: true,
    wireExcludes: ['"start"'],
  },
  {
    id: 'orderedList start 3 сохраняется',
    json: doc({
      type: 'orderedList',
      attrs: { start: 3 },
      content: [{ type: 'listItem', content: [p(t('x'))] }],
    }),
    ok: true,
    wireIncludes: ['"start":3'],
  },
  {
    id: 'лишний атрибут paragraph',
    json: doc({ type: 'paragraph', attrs: { foo: 1 }, content: [t('x')] }),
    ok: true,
    wireExcludes: ['foo'],
  },
  {
    id: 'таблица: colwidth, align и span=1 не передаются, пустой абзац после неё срезан',
    json: doc(
      {
        type: 'table',
        content: [
          {
            type: 'tableRow',
            content: [
              {
                type: 'tableHeader',
                attrs: { colspan: 2, rowspan: 1, colwidth: null, align: null },
                content: [p(t('Кабинет 101'))],
              },
            ],
          },
          {
            type: 'tableRow',
            content: [
              {
                type: 'tableCell',
                attrs: { colspan: 1, rowspan: 1, colwidth: [120], align: 'left' },
                content: [p(t('а'))],
              },
              {
                type: 'tableCell',
                attrs: { colspan: 1, rowspan: 1 },
                content: [{ type: 'paragraph' }],
              },
            ],
          },
        ],
      },
      { type: 'paragraph', attrs: { textAlign: null, indent: 0 } },
      { type: 'paragraph' },
    ),
    opts: { attachmentIds: [5] },
    ok: true,
    attachmentIds: [5],
    plainText: 'Кабинет 101\nа\t\n',
    wireIncludes: ['"attrs":{"colspan":2}'],
    wireExcludes: ['colwidth', 'align', 'rowspan', '"colspan":1'],
    check: (w) => {
      const types = w.doc.content.map((n) => n.type).join(',');
      return types === 'table,attachment' ? null : `узлы doc: ${types}`;
    },
  },
  {
    id: 'пустой абзац после обычного текста не срезается',
    json: doc(p(t('x')), { type: 'paragraph' }),
    ok: true,
    check: (w) => (w.doc.content.length === 2 ? null : 'пустой абзац срезан без таблицы'),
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
  if (Array.isArray(g.tables)) {
    const cell = { type: 'tableCell', content: [{ type: 'paragraph' }] };
    const content = g.tables.map(([rows, cols]) => ({
      type: 'table',
      content: Array.from({ length: rows }, () => ({
        type: 'tableRow',
        content: Array.from({ length: cols }, () => cell),
      })),
    }));
    return JSON.stringify({ v: 1, doc: { type: 'doc', content } });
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

// ---------------------------------------------------------------- часть B: схема редактора ⊆ серверной

function sliceBetween(src, from, to) {
  const i = src.indexOf(from);
  if (i < 0) fail(`im_doc.rs: не найден маркер «${from}»; гейт устарел относительно сервера`);
  const j = src.indexOf(to, i + from.length);
  if (j < 0) fail(`im_doc.rs: не найден маркер «${to}»; гейт устарел относительно сервера`);
  return src.slice(i + from.length, j);
}

/** Перечень узлов/меток/атрибутов сервера — прямо из im_doc.rs (источник истины). */
function readServerSchema() {
  let src;
  try {
    src = fs.readFileSync(IM_DOC, 'utf8');
  } catch {
    fail(`не удалось прочитать ${path.relative(REPO_ROOT, IM_DOC)}`);
  }
  const kindBody = sliceBetween(src, 'fn parse(t: &str) -> Option<Kind>', '_ => return None');
  const kindToName = {};
  for (const m of kindBody.matchAll(/"(\w+)"\s*=>\s*Kind::(\w+)/g)) kindToName[m[2]] = m[1];
  const nodes = new Set(Object.values(kindToName));
  const attrBody = sliceBetween(src, 'let allowed_attrs: &[&str] = match kind {', '};');
  const nodeAttrs = {};
  for (const m of attrBody.matchAll(/((?:Kind::\w+\s*\|?\s*)+)=>\s*&\[([^\]]*)\]/g)) {
    const attrs = [...m[2].matchAll(/"(\w+)"/g)].map((x) => x[1]);
    for (const k of m[1].matchAll(/Kind::(\w+)/g)) nodeAttrs[kindToName[k[1]]] = attrs;
  }
  const markBody = sliceBetween(src, 'match t {\n            "bold"', 'other =>');
  const markSrc = `"bold"${markBody}`;
  const marks = new Set();
  for (const m of markSrc.matchAll(/((?:"\w+"\s*\|?\s*)+)=>/g))
    for (const x of m[1].matchAll(/"(\w+)"/g)) marks.add(x[1]);
  const linkAt = markSrc.indexOf('"link" =>');
  const linkBody = linkAt < 0 ? '' : markSrc.slice(linkAt);
  const linkAttrs = [...linkBody.matchAll(/a\.get\("(\w+)"\)/g)].map((x) => x[1]);
  if (nodes.size < 14 || marks.size < 8 || !nodeAttrs.heading || linkAttrs.length === 0)
    fail('разбор im_doc.rs дал неполный перечень (узлов<14, меток<8 или нет attrs): гейт устарел');
  return { nodes, marks, nodeAttrs, linkAttrs: [...new Set(linkAttrs)] };
}

/** Снять TS с extensions/*.ts (+ docSchema) в каталог ВНУТРИ packages/chat и импортировать schema. */
async function loadExtensions(extDir, commandsImpl) {
  const dir = fs.mkdtempSync(path.join(CHAT_ROOT, `.gate-tmp-${process.pid}-`));
  try {
    const rewrite = (js) => js.replace(/(from\s+['"])(\.{1,2}\/[^'"]+)(['"])/g, '$1$2.mjs$3');
    const put = (srcFile, outFile) => {
      let text;
      try {
        text = fs.readFileSync(srcFile, 'utf8');
      } catch {
        fail(`не удалось прочитать ${srcFile}`);
      }
      fs.mkdirSync(path.dirname(outFile), { recursive: true });
      fs.writeFileSync(outFile, rewrite(transpile(text, path.basename(srcFile))));
    };
    // Файлы берутся по графу импортов от schema.ts (каталог не перечисляется): логический
    // корень `editor/extensions/` -> extDir, `doc/` -> packages/chat/src/doc.
    const toSrc = (logical) => {
      if (logical === 'editor/toolbarCommands') return commandsImpl.replace(/\.ts$/, '');
      if (logical.startsWith('editor/extensions/'))
        return path.join(extDir, logical.slice('editor/extensions/'.length));
      if (logical.startsWith('doc/')) return path.join(DOC_DIR, logical.slice('doc/'.length));
      return fail(`импорт вне editor/extensions и doc: ${logical}`);
    };
    const queue = ['editor/extensions/schema', 'editor/toolbarCommands'];
    const done = new Set();
    while (queue.length > 0) {
      const logical = queue.pop();
      if (done.has(logical)) continue;
      done.add(logical);
      const srcFile = `${toSrc(logical)}.ts`;
      put(srcFile, path.join(dir, `${logical}.mjs`));
      const text = fs.readFileSync(srcFile, 'utf8');
      for (const m of text.matchAll(/from\s+['"](\.{1,2}\/[^'"]+)['"]/g))
        queue.push(path.posix.join(path.posix.dirname(logical), m[1]));
    }
    fs.writeFileSync(
      path.join(dir, 'core.mjs'),
      "export * from '@tiptap/core';\nexport { NodeSelection, TextSelection } from '@tiptap/pm/state';\n",
    );
    const imp = (p) => import(pathToFileURL(path.join(dir, p)).href);
    const [schemaMod, core, commands] = await Promise.all([
      imp('editor/extensions/schema.mjs'),
      imp('core.mjs'),
      imp('editor/toolbarCommands.mjs'),
    ]);
    if (typeof schemaMod.buildExtensions !== 'function')
      fail('schema.ts не экспортирует buildExtensions');
    return {
      buildExtensions: schemaMod.buildExtensions,
      core,
      readToolbarState: commands.readToolbarState,
    };
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

const OK_ALIGN = ['left', 'center', 'right'];

function checkSchema({ buildExtensions, core }, server) {
  const bad = [];
  for (const isRoom of [true, false]) {
    const tag = `isRoom=${isRoom}`;
    let exts, schema, flat;
    try {
      exts = buildExtensions({ isRoom });
      flat = core.flattenExtensions(exts);
      schema = core.getSchema(exts);
    } catch (e) {
      bad.push(`${tag}: схема не собирается: ${e.message}`);
      continue;
    }
    const seen = new Set();
    for (const e of flat) {
      if (seen.has(e.name)) bad.push(`${tag}: расширение «${e.name}» подключено дважды`);
      seen.add(e.name);
    }
    for (const [name, nt] of Object.entries(schema.nodes)) {
      if (!server.nodes.has(name)) {
        bad.push(`${tag}: узел «${name}» не входит в серверную схему`);
        continue;
      }
      const allowed = server.nodeAttrs[name] ?? [];
      for (const k of Object.keys(nt.spec.attrs ?? {}))
        if (!allowed.includes(k))
          bad.push(`${tag}: узел «${name}»: атрибут «${k}» не разрешён сервером`);
      for (const rule of nt.spec.parseDOM ?? []) {
        const tagSel = String(rule.tag ?? '');
        if (/^img/.test(tagSel) && !/\[data-(attachment-id|emoji)/.test(tagSel))
          bad.push(`${tag}: узел «${name}» разбирает внешний <img> («${tagSel}»), D-05`);
      }
    }
    for (const [name, mt] of Object.entries(schema.marks)) {
      if (!server.marks.has(name)) {
        bad.push(`${tag}: метка «${name}» не входит в серверную схему`);
        continue;
      }
      const allowed = name === 'link' ? server.linkAttrs : [];
      for (const k of Object.keys(mt.spec.attrs ?? {}))
        if (!allowed.includes(k))
          bad.push(`${tag}: метка «${name}»: атрибут «${k}» не разрешён сервером`);
    }
    if (schema.nodes.horizontalRule) bad.push(`${tag}: horizontalRule в схеме`);
    // Обязательные узлы: серверный перечень не должен «терять» узлы у редактора.
    for (const need of [
      'paragraph',
      'heading',
      'blockquote',
      'bulletList',
      'orderedList',
      'listItem',
      'codeBlock',
      'hardBreak',
      'mention',
      'emoji',
      'image',
      'attachment',
      'table',
      'tableRow',
      'tableCell',
      'tableHeader',
    ])
      if (!schema.nodes[need]) bad.push(`${tag}: в редакторе нет узла «${need}»`);
    // Атомы и их место.
    const atom = (n, inline) => {
      const nt = schema.nodes[n];
      if (nt && (!nt.isAtom || nt.isInline !== inline))
        bad.push(`${tag}: «${n}» должен быть ${inline ? 'inline' : 'block'}-атомом`);
    };
    atom('mention', true);
    atom('emoji', true);
    atom('image', true);
    atom('attachment', false);
    // D-10: language остаётся в схеме; отступ и выравнивание на месте.
    if (schema.nodes.codeBlock && !('language' in (schema.nodes.codeBlock.spec.attrs ?? {})))
      bad.push(`${tag}: у codeBlock нет атрибута language (D-10)`);
    for (const n of ['paragraph', 'heading']) {
      const a = schema.nodes[n]?.spec.attrs ?? {};
      if (!('indent' in a) || a.indent.default !== 0)
        bad.push(`${tag}: «${n}»: indent с default 0 обязателен`);
      if (!('textAlign' in a)) bad.push(`${tag}: «${n}»: нет textAlign`);
    }
    const ol = Object.keys(schema.nodes.orderedList?.spec.attrs ?? {});
    if (ol.length !== 1 || ol[0] !== 'start')
      bad.push(`${tag}: у orderedList только start, найдено ${JSON.stringify(ol)}`);
    // sub/sup взаимоисключающие в обе стороны.
    for (const [a, b] of [
      ['subscript', 'superscript'],
      ['superscript', 'subscript'],
    ]) {
      const mt = schema.marks[a];
      if (
        mt &&
        !String(mt.spec.excludes ?? '')
          .split(/\s+/)
          .includes(b)
      )
        bad.push(`${tag}: «${a}» не исключает «${b}»`);
    }
    // TextAlign: только left/center/right.
    const ta = flat.find((e) => e.name === 'textAlign');
    const al = ta?.options?.alignments;
    if (!Array.isArray(al) || al.some((v) => !OK_ALIGN.includes(v)))
      bad.push(`${tag}: TextAlign.alignments ${JSON.stringify(al)} шире left/center/right`);
    // Ссылка: грамматика D-19, без автоссылок/открытия по клику.
    const link = flat.find((e) => e.name === 'link');
    const o = link?.options ?? {};
    const uri = o.isAllowedUri;
    if (typeof uri !== 'function') bad.push(`${tag}: у link нет isAllowedUri`);
    else {
      for (const u of [
        'ftp://h/x',
        'tel:123',
        'sms:123',
        'javascript:alert(1)',
        '/rel',
        'data:text/html,x',
      ])
        if (uri(u, {})) bad.push(`${tag}: link принимает «${u}»`);
      if (!uri('https://example.org/a', {})) bad.push(`${tag}: link отвергает https-ссылку`);
    }
    for (const k of ['openOnClick', 'autolink', 'linkOnPaste'])
      if (o[k] !== false) bad.push(`${tag}: link.${k} должен быть false`);
  }
  return bad;
}

// ---------------------------------------------------------------- таблицы (Phase 54)

const emptyP = { type: 'paragraph' };
const li = (...content) => ({ type: 'listItem', content });

/** Редактор без DOM (`element: null`): настоящие команды, keymap и input rules расширений. */
function makeEditor({ buildExtensions, core }, content) {
  // В Node 20 (CI) нет `navigator`, а keymap ядра TipTap спрашивает у него платформу.
  if (!globalThis.navigator) globalThis.navigator = { platform: '', userAgent: '' };
  return new core.Editor({
    element: null,
    extensions: buildExtensions({ isRoom: true }),
    content,
  });
}

/** Позиция внутри n-го (с нуля) текстового блока документа. */
function textblockPos(ed, n) {
  const found = [];
  ed.state.doc.descendants((node, pos) => {
    if (node.isTextblock) found.push(pos + 1 + node.content.size);
    return true;
  });
  return found[n];
}

function caretAt(ed, core, pos) {
  ed.view.dispatch(ed.state.tr.setSelection(core.TextSelection.create(ed.state.doc, pos)));
}

const topTypes = (ed) =>
  ed
    .getJSON()
    .content.map((n) => n.type)
    .join(',');

function checkTableSchema(ext, toWireDoc) {
  const bad = [];
  const { core } = ext;
  const probe = makeEditor(ext, doc(emptyP));
  const { schema } = probe;
  const flat = probe.extensionManager.extensions;
  probe.destroy();
  const { nodes } = schema;
  if (!nodes.table || !nodes.tableCell || !nodes.tableHeader) return ['в редакторе нет таблиц'];
  if (nodes.table.isInGroup('block')) bad.push('table входит в группу block');
  if (!nodes.doc.contentMatch.matchType(nodes.table)) bad.push('doc не принимает table');
  for (const holder of ['blockquote', 'listItem', 'tableCell', 'tableHeader']) {
    if (nodes[holder].contentMatch.matchType(nodes.table))
      bad.push(`${holder} принимает table первым ребёнком`);
  }
  for (const name of ['tableCell', 'tableHeader']) {
    const attrs = Object.keys(nodes[name].spec.attrs ?? {}).join(',');
    if (attrs !== 'colspan,rowspan') bad.push(`${name}: атрибуты «${attrs}», не colspan,rowspan`);
    for (const inner of ['heading', 'codeBlock', 'blockquote', 'attachment', 'table'])
      if (nodes[name].contentMatch.matchType(nodes[inner])) bad.push(`${name} принимает ${inner}`);
  }
  const tableExt = flat.find((e) => e.name === 'table');
  if (tableExt?.options?.resizable !== false) bad.push('table.resizable должен быть false');

  // insertChatTable: куда встаёт таблица и что уходит на сервер.
  const INSERT = [
    { id: 'пустой абзац заменяется', content: [emptyP], block: 0, top: 'table' },
    { id: 'после абзаца с текстом', content: [p(t('а'))], block: 0, top: 'paragraph,table' },
    {
      id: 'курсор в списке: после списка',
      content: [{ type: 'bulletList', content: [li(p(t('а')))] }],
      block: 0,
      top: 'bulletList,table',
    },
    {
      id: 'пустой абзац в цитате не заменяется',
      content: [{ type: 'blockquote', content: [emptyP] }],
      block: 0,
      top: 'blockquote,table',
    },
  ];
  for (const c of INSERT) {
    const ed = makeEditor(ext, doc(...c.content));
    caretAt(ed, core, textblockPos(ed, c.block));
    if (!ed.commands.insertChatTable?.({ cols: 3, rows: 2 })) {
      bad.push(`insertChatTable «${c.id}»: команда не выполнилась`);
      ed.destroy();
      continue;
    }
    // trailingNode дописывает пустой абзац за таблицей; в wire его нет.
    const top = topTypes(ed).replace(/,paragraph$/, '');
    if (top !== c.top) bad.push(`insertChatTable «${c.id}»: узлы doc «${top}», ожидали «${c.top}»`);
    const made = ed.getJSON().content.find((n) => n.type === 'table');
    const shape = (made?.content ?? [])
      .map((r) => r.content.map((x) => x.type).join('+'))
      .join(' / ');
    const th = 'tableHeader+tableHeader+tableHeader';
    const td = 'tableCell+tableCell+tableCell';
    if (shape !== `${th} / ${td}`) bad.push(`insertChatTable «${c.id}»: сетка «${shape}»`);
    const { $from } = ed.state.selection;
    if ($from.node($from.depth - 1).type.name !== 'tableHeader' || $from.index(-2) !== 0)
      bad.push(`insertChatTable «${c.id}»: курсор не в первой ячейке`);
    const w = toWireDoc(ed.getJSON());
    if (!w.ok) bad.push(`insertChatTable «${c.id}»: toWireDoc отказал (${w.reason})`);
    const before = JSON.stringify(ed.getJSON());
    if (ed.commands.insertChatTable({ cols: 2, rows: 2 }) !== false)
      bad.push(`insertChatTable «${c.id}»: внутри таблицы не вернула false`);
    if (JSON.stringify(ed.getJSON()) !== before)
      bad.push(`insertChatTable «${c.id}»: внутри таблицы документ изменился`);
    ed.destroy();
  }
  // Выделен блок-атом верхнего уровня (глубина 0).
  const ed = makeEditor(ext, doc({ type: 'attachment', attrs: { attachmentId: 1 } }));
  ed.view.dispatch(ed.state.tr.setSelection(core.NodeSelection.create(ed.state.doc, 0)));
  ed.commands.insertChatTable?.({ cols: 1, rows: 1 });
  if (!topTypes(ed).startsWith('attachment,table'))
    bad.push(`insertChatTable при выделенном файле: узлы doc «${topTypes(ed)}»`);
  ed.destroy();
  return bad;
}

// Клавиши и markdown-сокращения в таблице (D-04).

/** Нажатие Tab / Shift+Tab по всей цепочке keymap редактора в порядке приоритетов. */
/** D-01, D-07: доступность «Таблицы» и кнопок, запрещённых в ячейке (настоящий readToolbarState). */
function checkTableToolbar(ext) {
  const bad = [];
  const { core, readToolbarState } = ext;
  // У редактора без DOM `isDestroyed` истинно, поэтому панели отдаётся обёртка над ним.
  const read = (content, block) => {
    const ed = makeEditor(ext, doc(...content));
    caretAt(ed, core, textblockPos(ed, block));
    const st = readToolbarState({
      isDestroyed: false,
      state: ed.state,
      isActive: (...a) => ed.isActive(...a),
      can: () => ed.can(),
    });
    ed.destroy();
    return st;
  };
  const grid = (cols, rows) =>
    table(
      ...Array.from({ length: rows }, () =>
        row(...Array.from({ length: cols }, () => cell(emptyP))),
      ),
    );
  const CELL_IDS = ['blockquote', 'codeBlock', 'h1', 'h2', 'h3', 'h4', 'h5', 'h6'];
  const CELL_NAMES = ['Цитата', 'Блок кода', ...[1, 2, 3, 4, 5, 6].map((l) => `Заголовок ${l}`)];
  const eq = (tag, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(
        `панель «${tag}»: ожидалось ${JSON.stringify(want)}, получено ${JSON.stringify(got)}`,
      );
  };
  const free = read([emptyP], 0);
  eq('вне таблицы: причин нет', free.reason, {});
  eq('вне таблицы: таблица активна', free.disabled.table === true, false);

  const inCell = read([emptyP, grid(2, 2)], 1);
  eq('в ячейке: таблица', inCell.reason.table, 'Таблица внутри таблицы не вставляется');
  CELL_IDS.forEach((id, i) => {
    eq(`в ячейке: ${id}`, inCell.reason[id], `${CELL_NAMES[i]} — в ячейке таблицы недоступно`);
    eq(`в ячейке: ${id} неактивна`, inCell.disabled[id], true);
  });
  eq('в ячейке: таблица неактивна', inCell.disabled.table, true);
  eq('в ячейке: счётчик ячеек', inCell.tableCells, 4);

  const tables = (n) => [emptyP, ...Array.from({ length: n }, () => grid(1, 2))];
  eq('4 таблицы', read(tables(4), 0).reason, {});
  const five = read(tables(5), 0);
  eq('5 таблиц', five.reason, { table: 'Не больше 5 таблиц в сообщении' });
  eq('5 таблиц: неактивна', five.disabled.table, true);

  eq('498 ячеек', read([emptyP, grid(6, 83)], 0).reason, {});
  const full = read([emptyP, grid(5, 100)], 0);
  eq('500 ячеек', full.reason, { table: 'Не больше 500 ячеек в сообщении' });
  eq('500 ячеек: неактивна', full.disabled.table, true);
  eq('499 ячеек', read([emptyP, grid(5, 99), grid(2, 2)], 0).reason, {
    table: 'Не больше 500 ячеек в сообщении',
  });
  return bad;
}

const COMMAND_MUTANTS = [
  {
    name: 'B: таблица в таблице разрешена',
    anchor: "if (inTable) return 'Таблица внутри таблицы не вставляется';",
    to: '',
  },
  {
    name: 'B: шестая таблица разрешена',
    anchor: 'if (tables >= MAX_TABLES)',
    to: 'if (tables > MAX_TABLES)',
  },
  {
    name: 'B: место под 1×2 не проверяется',
    anchor: 'if (cells + 2 > MAX_TABLE_CELLS)',
    to: 'if (cells > MAX_TABLE_CELLS)',
  },
  {
    name: 'B: в ячейке кнопки активны',
    anchor: 'for (const id of Object.keys(reason)) disabled[id] = true;',
    to: '',
  },
  {
    name: 'B: «Цитата» в ячейке доступна',
    anchor: "  ['blockquote', 'Цитата'],\n",
    to: '',
  },
];

function selftestCommands() {
  let failed = false;
  const self = fileURLToPath(import.meta.url);
  const src = fs.readFileSync(TOOLBAR_COMMANDS, 'utf8');
  // Копия лежит в каталоге с тем же именем файла: логический корень берётся из loadExtensions.
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'chat-commands-mut-'));
  try {
    const file = path.join(dir, 'toolbarCommands.ts');
    const run = () =>
      spawnSync(process.execPath, [self, `--commands-impl=${file}`, '--only=b'], {
        encoding: 'utf8',
      });
    fs.writeFileSync(file, src);
    const r0 = run();
    if (r0.status !== 0) {
      console.error(`${TAG} selftest: немутированный toolbarCommands не зелёный\n${r0.stderr}`);
      failed = true;
    }
    for (const m of COMMAND_MUTANTS) {
      const count = src.split(m.anchor).length - 1;
      if (count !== 1) {
        console.error(
          `${TAG} selftest: якорь мутанта «${m.name}» встречается ${count} раз, нужен ровно 1`,
        );
        failed = true;
        continue;
      }
      fs.writeFileSync(
        file,
        src.replace(m.anchor, () => m.to),
      );
      const r = run();
      if (r.status === 0 || !r.stderr.includes('панель «')) {
        console.error(`${TAG} selftest: мутант «${m.name}» НЕ покраснил гейт — гейт не несущий`);
        failed = true;
      } else {
        console.error(`${TAG} selftest: мутант «${m.name}» краснит гейт (ок)`);
      }
    }
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
  return failed;
}

function pressTab(ed, shift = false) {
  const event = {
    key: 'Tab',
    keyCode: 9,
    shiftKey: shift,
    ctrlKey: false,
    altKey: false,
    metaKey: false,
    preventDefault() {},
  };
  const view = fakeView(ed);
  return ed.extensionManager.plugins.some((pl) => pl.props.handleKeyDown?.call(pl, view, event));
}

function fakeView(ed) {
  return {
    get state() {
      return ed.state;
    },
    dispatch: (tr) => ed.view.dispatch(tr),
    endOfTextblock: () => false,
    composing: false,
  };
}

/** Набор по одному символу через input rules; несработавший символ вставляется как есть. */
function typeText(ed, text) {
  for (const ch of text) {
    const { from } = ed.state.selection;
    const view = fakeView(ed);
    const insert = () => ed.state.tr.insertText(ch, from, from);
    const handled = ed.extensionManager.plugins.some((pl) =>
      pl.props.handleTextInput?.call(pl, view, from, from, ch, insert),
    );
    if (!handled) ed.view.dispatch(insert());
  }
}

const table = (...rows) => ({ type: 'table', content: rows });
const row = (...cells) => ({ type: 'tableRow', content: cells });
const cell = (...content) => ({ type: 'tableCell', content });

/** Номер ячейки с курсором (по порядку в документе), -1 — курсор вне таблицы. */
function cellIndex(ed) {
  const { from } = ed.state.selection;
  let i = -1;
  let found = -1;
  ed.state.doc.descendants((node, pos) => {
    if (node.type.name !== 'tableCell' && node.type.name !== 'tableHeader') return true;
    i++;
    if (from > pos && from < pos + node.nodeSize) found = i;
    return false;
  });
  return found;
}

function checkTableKeys(ext) {
  const bad = [];
  const { core } = ext;
  const bullets = { type: 'bulletList', content: [li(p(t('а'))), li(p(t('б')))] };
  const grid = () =>
    doc(table(row(cell(p(t('в'))), cell(bullets)), row(cell(emptyP), cell(emptyP))));
  // Текстовые блоки сетки по порядку: 0 «в», 1 «а», 2 «б», 3 и 4 — пустые ячейки второй строки.
  const run = (block, check) => {
    const ed = makeEditor(ext, grid());
    caretAt(ed, core, textblockPos(ed, block));
    check(ed, JSON.stringify(ed.getJSON().content[0]));
    ed.destroy();
  };
  const tableJson = (ed) => JSON.stringify(ed.getJSON().content[0]);
  const same = (id, ed, before) => {
    if (tableJson(ed) !== before) bad.push(`${id}: таблица изменилась`);
  };
  run(0, (ed, before) => {
    if (!pressTab(ed)) bad.push('Tab в ячейке не обработан');
    if (cellIndex(ed) !== 1) bad.push(`Tab в ячейке: курсор в ячейке ${cellIndex(ed)}, не в 1`);
    same('Tab в ячейке', ed, before);
  });
  // Второй пункт списка: без уступки таблице Tab вложил бы его в первый.
  run(2, (ed, before) => {
    if (!pressTab(ed)) bad.push('Tab в списке ячейки не обработан');
    if (cellIndex(ed) !== 2)
      bad.push(`Tab в списке ячейки: курсор в ячейке ${cellIndex(ed)}, не в 2`);
    same('Tab в списке ячейки', ed, before);
  });
  run(3, (ed, before) => {
    if (!pressTab(ed, true)) bad.push('Shift+Tab в ячейке не обработан');
    if (cellIndex(ed) !== 1) bad.push(`Shift+Tab: курсор в ячейке ${cellIndex(ed)}, не в 1`);
    same('Shift+Tab', ed, before);
  });
  run(0, (ed, before) => {
    const from = ed.state.selection.from;
    // Необработанный Shift+Tab увёл бы фокус из поля.
    if (!pressTab(ed, true)) bad.push('Shift+Tab в первой ячейке отдан браузеру');
    if (ed.state.selection.from !== from) bad.push('Shift+Tab в первой ячейке сдвинул курсор');
    same('Shift+Tab в первой ячейке', ed, before);
  });
  run(4, (ed) => {
    if (!pressTab(ed)) bad.push('Tab в последней ячейке не обработан');
    const rows = ed.getJSON().content[0].content.length;
    if (rows !== 3) bad.push(`Tab в последней ячейке: строк ${rows}, не 3`);
    if (cellIndex(ed) !== 4) bad.push(`Tab в последней ячейке: курсор в ячейке ${cellIndex(ed)}`);
  });
  // Вне таблицы поведение Indent прежнее.
  const out = makeEditor(ext, doc(p(t('а'))));
  caretAt(out, core, textblockPos(out, 0));
  const indent = () => out.getJSON().content[0].attrs?.indent;
  if (!pressTab(out) || indent() !== 1) bad.push('Tab вне таблицы не дал отступ 1');
  if (!pressTab(out, true) || indent() !== 0) bad.push('Shift+Tab вне таблицы не снял отступ');
  out.destroy();
  // Контроль: набор действительно проходит через input rules.
  const control = makeEditor(ext, doc(emptyP));
  caretAt(control, core, 1);
  typeText(control, '# ');
  if (control.getJSON().content[0].type !== 'heading')
    bad.push('контроль: «# » вне таблицы не дал заголовок, набор не проходит input rules');
  control.destroy();
  for (const shortcut of ['# ', '> ', '``` ']) {
    run(3, (ed) => {
      typeText(ed, shortcut);
      const cells = ed.getJSON().content[0].content[1].content;
      const got = JSON.stringify(cells[0].content.map((n) => [n.type, n.content?.[0]?.text]));
      if (cells.length !== 2 || got !== JSON.stringify([['paragraph', shortcut]]))
        bad.push(`«${shortcut}» в ячейке: ${got}`);
    });
  }
  return bad;
}

const EXT_MUTANTS = [
  {
    name: 'B: Indent перехватывает Tab в таблице',
    file: 'indent.ts',
    anchor:
      "Tab: () => {\n        if (this.editor.isActive('table')) return false;\n        if (this.editor.isActive('listItem')) return false;\n        this.editor.commands.indent();",
    to: "Tab: () => {\n        if (this.editor.isActive('listItem')) return false;\n        this.editor.commands.indent();",
  },
  {
    name: 'B: Indent перехватывает Shift+Tab в таблице',
    file: 'indent.ts',
    anchor: "'Shift-Tab': () => {\n        if (this.editor.isActive('table')) return false;\n",
    to: "'Shift-Tab': () => {\n",
  },
  {
    name: 'B: Shift+Tab в первой ячейке отдан дальше по цепочке',
    file: 'table.ts',
    anchor: '        this.editor.commands.goToPreviousCell();\n        return true;\n',
    to: '        return this.editor.commands.goToPreviousCell();\n',
  },
  {
    name: 'B: table возвращена в группу block',
    file: 'table.ts',
    anchor: "  group: '',\n",
    to: "  group: 'block',\n",
  },
  {
    name: 'B: ячейка держит colwidth и align',
    file: 'table.ts',
    anchor: 'return { colspan: parent.colspan, rowspan: parent.rowspan };',
    to: 'return parent;',
  },
  {
    name: 'B: первая строка без заголовка',
    file: 'table.ts',
    anchor: "r === 0 ? 'tableHeader' : 'tableCell'",
    to: "'tableCell'",
  },
  {
    name: 'B: таблица встаёт на место курсора, а не после блока',
    file: 'table.ts',
    anchor: '$from.depth > 0 ? $from.after(1) : to',
    to: '$from.depth > 0 ? $from.pos : to',
  },
  {
    name: 'B: insertChatTable работает внутри таблицы',
    file: 'table.ts',
    anchor: "if ($from.node(d).type.name === 'table') return false;",
    to: '',
  },
  {
    name: 'B: horizontalRule возвращён',
    file: 'schema.ts',
    anchor: '      horizontalRule: false,\n',
    to: '',
  },
  {
    name: 'B: orderedList держит type',
    file: 'schema.ts',
    anchor: 'return { start: { default: 1 } };',
    to: 'return { start: { default: 1 }, type: { default: null } };',
  },
  {
    name: 'B: штатный Link вместо SafeLink',
    file: 'schema.ts',
    anchor: "import { SafeLink } from './safeLink';",
    to: "import Link from '@tiptap/extension-link';\nconst SafeLink = Link;",
  },
  {
    name: 'B: TextAlign расширен до justify',
    file: 'schema.ts',
    anchor: "alignments: ['left', 'center', 'right']",
    to: "alignments: ['left', 'center', 'right', 'justify']",
  },
  {
    name: 'B: image разбирает любой <img>',
    file: 'image.ts',
    anchor: "tag: 'img[data-attachment-id]'",
    to: "tag: 'img'",
  },
  {
    name: 'B: перестановка — link:false снят, штатный Link стоит ДО SafeLink (дубль имени)',
    file: 'schema.ts',
    anchor: '      link: false,\n',
    to: '',
  },
  {
    name: 'B: subscript не исключает superscript',
    file: 'schema.ts',
    anchor: "Subscript.extend({ excludes: 'subscript superscript' })",
    to: 'Subscript',
  },
  {
    name: 'B: лишний атрибут у mention',
    file: 'mention.ts',
    anchor: '      label: {\n',
    to: '      id: { default: null },\n      label: {\n',
  },
  {
    name: 'B: SafeLink без isAllowedUri',
    file: 'safeLink.ts',
    anchor: '  isAllowedUri: (url: string) => isAllowedHref(url),\n',
    to: '',
  },
];

function selftestExt() {
  let failed = false;
  const self = fileURLToPath(import.meta.url);
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'chat-editor-schema-ext-'));
  try {
    const copy = path.join(dir, 'extensions');
    fs.cpSync(EXT_DIR, copy, { recursive: true });
    const run = () =>
      spawnSync(process.execPath, [self, `--ext-dir=${copy}`, '--only=b'], { encoding: 'utf8' });
    const r0 = run();
    if (r0.status !== 0) {
      console.error(`${TAG} selftest: немутированная копия extensions не зелёная\n${r0.stderr}`);
      failed = true;
    }
    for (const m of EXT_MUTANTS) {
      const file = path.join(EXT_DIR, m.file);
      const src = fs.readFileSync(file, 'utf8');
      const count = src.split(m.anchor).length - 1;
      if (count !== 1) {
        console.error(
          `${TAG} selftest: якорь мутанта «${m.name}» встречается ${count} раз, нужен ровно 1`,
        );
        failed = true;
        continue;
      }
      fs.writeFileSync(
        path.join(copy, m.file),
        src.replace(m.anchor, () => m.to),
      );
      const r = run();
      fs.writeFileSync(path.join(copy, m.file), src);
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
  return failed;
}

// ---------------------------------------------------------------- часть C: список выбора @ (D-21, D-22)

async function loadMentionList(implPath) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'chat-mention-list-'));
  try {
    const file = path.join(dir, 'mentionList.mjs');
    fs.writeFileSync(file, transpile(fs.readFileSync(implPath, 'utf8'), 'mentionList.ts'));
    return await import(pathToFileURL(file).href);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

/** Кейсы filterMentionItems: только текущие активные участники, @все по праву, лимит 6. */
function runMentionCases(mod) {
  const bad = [];
  const f = mod.filterMentionItems;
  if (typeof f !== 'function') return ['C: mentionList.ts не экспортирует filterMentionItems'];
  const names = (items) => items.map((i) => (i.kind === 'all' ? '@все' : i.label));
  const eq = (tag, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`C: ${tag}: ожидалось ${JSON.stringify(want)}, получено ${JSON.stringify(got)}`);
  };
  const team = [
    { userId: 1, fullName: 'Иванов И.И.' },
    { userId: 2, fullName: 'Петров П.П.' },
    { userId: 3, fullName: 'Фёдоров Ф.Ф.', left: true },
    { userId: 4, fullName: 'Сидоров С.С.', disabled: true },
    { userId: 5, fullName: 'Пестов П.П.' },
  ];
  eq('ушедший и отключённый не в списке', names(f(team, '', { canMentionAll: false })), [
    'Иванов И.И.',
    'Петров П.П.',
    'Пестов П.П.',
  ]);
  eq('без права нет @все', names(f(team, '', { canMentionAll: false })).includes('@все'), false);
  eq('с правом @все первой строкой', names(f(team, '', { canMentionAll: true }))[0], '@все');
  eq('@все по префиксу «вс»', names(f(team, 'вс', { canMentionAll: true })), ['@все']);
  eq('@все скрыт, когда запрос не его', names(f(team, 'пет', { canMentionAll: true })), [
    'Петров П.П.',
  ]);
  eq('подстрока без учёта регистра', names(f(team, 'ПЕТ', { canMentionAll: false })), [
    'Петров П.П.',
  ]);
  eq(
    'ё=е: ушедший «Фёдоров» не возвращается',
    names(f(team, 'федо', { canMentionAll: false })),
    [],
  );
  const live = [{ userId: 9, fullName: 'Фёдоров Ф.Ф.' }];
  eq('ё=е в запросе', names(f(live, 'федо', { canMentionAll: false })), ['Фёдоров Ф.Ф.']);
  eq('пустой результат', f(team, 'яяя', { canMentionAll: false }), []);
  if (mod.MENTION_EMPTY_TEXT !== 'Нет такого участника')
    bad.push('C: MENTION_EMPTY_TEXT должен быть «Нет такого участника»');
  const many = [{ userId: 100, fullName: 'Аааа Ушёл', left: true }];
  for (let i = 1; i <= 8; i += 1) many.push({ userId: i, fullName: `Аникин ${i}` });
  const got = f(many, 'ани', { canMentionAll: false });
  eq('лимит 6 после фильтра', got.length, 6);
  eq(
    'ушедший не занимает место в лимите',
    got.some((i) => i.userId === 100),
    false,
  );
  const ids = f(team, 'пет', { canMentionAll: false }).map((i) => i.userId);
  eq('userId у участника', ids, [2]);
  // WR-09: право на «@все» — Автор или администратор, как на сервере.
  const can = mod.canMentionAllFor;
  if (typeof can !== 'function')
    return [...bad, 'C: mentionList.ts не экспортирует canMentionAllFor'];
  const roles = [
    { userId: 1, role: 'creator' },
    { userId: 2, role: 'member' },
  ];
  eq('Автор вправе', can(roles, 1, false), true);
  eq('участник не вправе', can(roles, 2, false), false);
  eq('администратор-участник вправе', can(roles, 2, true), true);
  eq('до входа не вправе', can(roles, null, false), false);
  const edSrc = fs.readFileSync(path.join(CHAT_ROOT, 'src/editor/Editor.svelte'), 'utf8');
  if (
    !/canAll = canMentionAllFor\(list, me, getChatHost\(\)\.isAdmin\?\.\(\) === true\);/.test(edSrc)
  )
    bad.push('C: Editor не берёт право «@все» из canMentionAllFor с ролью хоста (WR-09)');
  bad.push(...checkEditorIdsSource(edSrc));
  return bad;
}

const MENTION_MUTANTS = [
  {
    name: 'C: WR-09 администратор не вправе писать @все',
    anchor: '  if (isAdmin) return true;\n',
    to: '',
  },
  {
    name: 'C: WR-09 любой участник вправе писать @все',
    anchor: "members.some((m) => m.userId === me && m.role === 'creator')",
    to: 'members.some((m) => m.userId === me)',
  },
  {
    name: 'C: фильтр активности снят',
    anchor: '    if (m.left === true || m.disabled === true) continue;\n',
    to: '',
  },
  {
    name: 'C: @все показывается без canMentionAll',
    anchor: 'if (opts.canMentionAll && (q',
    to: 'if (true && (q',
  },
  {
    name: 'C: @все при чужом запросе',
    anchor: 'MENTION_ALL_LABEL.startsWith(q)',
    to: 'true',
  },
  {
    name: 'C: перестановка — лимит до фильтра',
    anchor: '  for (const m of members) {\n',
    to: '  for (const m of members.slice(0, MENTION_LIMIT)) {\n',
  },
  {
    name: 'C: лимит снят',
    anchor: 'users.slice(0, MENTION_LIMIT)',
    to: 'users',
  },
  {
    name: 'C: ё не приравнивается к е',
    anchor: ".replaceAll('ё', 'е')",
    to: '',
  },
];

function selftestMention() {
  let failed = false;
  const self = fileURLToPath(import.meta.url);
  const src = fs.readFileSync(MENTION_LIST, 'utf8');
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'chat-mention-mut-'));
  try {
    const file = path.join(dir, 'mentionList.ts');
    const run = () =>
      spawnSync(process.execPath, [self, `--mention-impl=${file}`, '--only=c'], {
        encoding: 'utf8',
      });
    fs.writeFileSync(file, src);
    const r0 = run();
    if (r0.status !== 0) {
      console.error(`${TAG} selftest: немутированный mentionList не зелёный\n${r0.stderr}`);
      failed = true;
    }
    for (const m of MENTION_MUTANTS) {
      const count = src.split(m.anchor).length - 1;
      if (count !== 1) {
        console.error(
          `${TAG} selftest: якорь мутанта «${m.name}» встречается ${count} раз, нужен ровно 1`,
        );
        failed = true;
        continue;
      }
      fs.writeFileSync(
        file,
        src.replace(m.anchor, () => m.to),
      );
      const r = run();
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
  return failed;
}

// ---------------------------------------------------------------- часть D: панель «Aa» и ссылка (§9.2-§9.4)

async function loadToolbar(implPath) {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'chat-toolbar-'));
  try {
    fs.writeFileSync(
      path.join(dir, 'docSchema.mjs'),
      transpile(fs.readFileSync(path.join(DOC_DIR, 'docSchema.ts'), 'utf8'), 'docSchema.ts'),
    );
    const js = transpile(fs.readFileSync(implPath, 'utf8'), 'toolbarModel.ts').replace(
      /from\s+['"]\.\.\/doc\/docSchema['"]/g,
      "from './docSchema.mjs'",
    );
    const file = path.join(dir, 'toolbarModel.mjs');
    fs.writeFileSync(file, js);
    return await import(pathToFileURL(file).href);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
}

const LINK_ERROR_WANT =
  'Такую ссылку вставить нельзя: подходят адреса http://, https://, mailto:, file://сервер/папка и \\\\сервер\\папка.';

/** Кейсы панели: порядок групп и кнопок, title по платформе, ошибка ссылки, порог «Ещё». */
function runToolbarCases(mod) {
  const bad = [];
  for (const n of ['toolbarGroups', 'linkError', 'overflowGroups']) {
    if (typeof mod[n] !== 'function') return [`D: toolbarModel.ts не экспортирует функцию ${n}`];
  }
  const eq = (tag, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`D: ${tag}: ожидалось ${JSON.stringify(want)}, получено ${JSON.stringify(got)}`);
  };
  const win = mod.toolbarGroups(false);
  const mac = mod.toolbarGroups(true);
  eq(
    'порядок групп',
    win.map((g) => g.id),
    ['style', 'marks', 'blocks', 'insert'],
  );
  eq(
    'кнопки по группам',
    win.map((g) => g.buttons.map((b) => b.id)),
    [
      ['style'],
      ['bold', 'italic', 'underline', 'strike', 'superscript', 'subscript'],
      ['bulletList', 'orderedList', 'blockquote', 'outdent', 'indent', 'align'],
      ['link', 'code', 'codeBlock', 'table'],
    ],
  );
  eq(
    'названия кнопок',
    win.flatMap((g) => g.buttons.map((b) => b.label)),
    [
      'Обычный текст',
      'Жирный',
      'Курсив',
      'Подчёркнутый',
      'Зачёркнутый',
      'Верхний индекс',
      'Нижний индекс',
      'Маркированный список',
      'Нумерованный список',
      'Цитата',
      'Уменьшить отступ',
      'Увеличить отступ',
      'Выравнивание',
      'Ссылка',
      'Код',
      'Блок кода',
      'Таблица',
    ],
  );
  const ids = win.flatMap((g) => g.buttons.map((b) => b.id));
  eq('id уникальны', new Set(ids).size, ids.length);
  const title = (groups, id) => groups.flatMap((g) => g.buttons).find((b) => b.id === id)?.title;
  eq('title Windows', title(win, 'bold'), 'Жирный · Ctrl+B');
  eq('title macOS', title(mac, 'bold'), 'Жирный · ⌘B');
  eq('title ссылки', title(win, 'link'), 'Ссылка · Ctrl+K');
  eq('title без сочетания', title(win, 'strike'), 'Зачёркнутый');
  eq('title таблицы', title(win, 'table'), 'Таблица');
  eq('title курсива macOS', title(mac, 'italic'), 'Курсив · ⌘I');
  eq(
    'меню-кнопки',
    win.flatMap((g) => g.buttons.filter((b) => b.menu).map((b) => b.id)),
    ['style', 'align', 'table'],
  );
  eq(
    'стили текста',
    (mod.headingOptions ?? []).map((o) => [o.label, o.level]),
    [
      ['Обычный текст', 0],
      ['Заголовок 1', 1],
      ['Заголовок 2', 2],
      ['Заголовок 3', 3],
      ['Заголовок 4', 4],
      ['Заголовок 5', 5],
      ['Заголовок 6', 6],
    ],
  );
  eq(
    'выравнивание',
    (mod.alignOptions ?? []).map((o) => o.id),
    ['left', 'center', 'right'],
  );
  for (const href of ['javascript:alert(1)', 'ftp://example.org/a', 'data:text/html,x', '']) {
    eq(`linkError(${JSON.stringify(href)})`, mod.linkError(href), LINK_ERROR_WANT);
  }
  for (const href of [
    'https://example.org/a',
    'http://example.org',
    'mailto:ivanov@example.org',
    '\\\\server01\\share',
  ]) {
    eq(`linkError(${JSON.stringify(href)}) допустим`, mod.linkError(href), null);
  }
  eq('плавающее меню', mod.FLOATING_IDS, ['bold', 'italic', 'link', 'code']);
  eq('OVERFLOW_WIDTH', mod.OVERFLOW_WIDTH, 560);
  eq('ширина 559', mod.overflowGroups(559), {
    inline: ['style', 'marks'],
    overflow: ['blocks', 'insert'],
  });
  eq('ширина 560', mod.overflowGroups(560), {
    inline: ['style', 'marks', 'blocks', 'insert'],
    overflow: [],
  });
  eq('ширина 720', mod.overflowGroups(720).overflow, []);
  eq('NARROW_WIDTH', mod.NARROW_WIDTH, 400);
  if (!(mod.NARROW_WIDTH < mod.OVERFLOW_WIDTH)) {
    bad.push('D: NARROW_WIDTH должен быть меньше OVERFLOW_WIDTH');
  }
  eq('ширина 400', mod.overflowGroups(400), {
    inline: ['style', 'marks'],
    overflow: ['blocks', 'insert'],
  });
  eq('ширина 399', mod.overflowGroups(399), {
    inline: ['style'],
    overflow: ['marks', 'blocks', 'insert'],
  });
  eq('ширина 0', mod.overflowGroups(0), {
    inline: ['style'],
    overflow: ['marks', 'blocks', 'insert'],
  });
  const ALL = ['style', 'marks', 'blocks', 'insert'];
  for (let w = 0; w <= 800; w++) {
    const r = mod.overflowGroups(w);
    const joined = [...r.inline, ...r.overflow];
    if (JSON.stringify(joined) !== JSON.stringify(ALL)) {
      bad.push(`D: ширина ${w}: группы потеряны, повторены или переставлены`);
      break;
    }
  }
  return bad;
}

const TOOLBAR_MUTANTS = [
  {
    name: 'D: linkError пропускает любую схему',
    anchor: 'return isAllowedHref(href) ? null : LINK_ERROR_TEXT;',
    to: 'return null;',
  },
  {
    name: 'D: порог «Ещё» <= вместо <',
    anchor: 'if (width < OVERFLOW_WIDTH) {',
    to: 'if (width <= OVERFLOW_WIDTH) {',
  },
  {
    name: 'D: порог NARROW_WIDTH <= вместо <',
    anchor: 'if (width < NARROW_WIDTH) {',
    to: 'if (width <= NARROW_WIDTH) {',
  },
  {
    name: 'D: узкая ступень оставляет «Начертание» в ленте',
    anchor: "return { inline: ['style'], overflow: ['marks', 'blocks', 'insert'] };",
    to: "return { inline: ['style', 'marks'], overflow: ['blocks', 'insert'] };",
  },
  {
    name: 'D: inline и overflow переставлены на средней ступени',
    anchor: "    return { inline: ['style', 'marks'], overflow: ['blocks', 'insert'] };",
    to: "    return { overflow: ['style', 'marks'], inline: ['blocks', 'insert'] };",
  },
  {
    name: 'D: перестановка групп 3 и 4',
    anchor: "      id: 'blocks',\n",
    to: "      id: 'insert',\n",
  },
  {
    name: 'D: Заголовок 6 потерян',
    anchor: "  { id: 'h6', label: 'Заголовок 6', level: 6 },\n",
    to: '',
  },
  {
    name: 'D: на macOS показан Ctrl',
    anchor: 'return isMac ? `⌘${letter}` : `Ctrl+${letter}`;',
    to: 'return `Ctrl+${letter}`;',
  },
  {
    name: 'D: у ссылки нет сочетания',
    anchor: "key: 'K', icon: 'link'",
    to: "icon: 'link'",
  },
];

/** Текстовая проверка Toolbar.svelte (комментарии отбрасываются). */
function checkToolbarSource(raw) {
  const src = raw.replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '');
  const bad = [];
  const bar = /\.bar\s*\{[^}]*\}/.exec(src);
  if (!bar || !/flex-wrap:\s*wrap/.test(bar[0]))
    bad.push('Toolbar.svelte: .bar без flex-wrap: wrap');
  if (!src.includes('overflowGroups(width)')) bad.push('Toolbar.svelte: нет overflowGroups(width)');
  if (!/g\.id === 'style'\) continue;/.test(src))
    bad.push("Toolbar.svelte: moreItems не пропускает группу 'style'");
  return bad;
}

const TOOLBAR_SVELTE_MUTANTS = [
  { name: 'D: .bar без flex-wrap', anchor: '    flex-wrap: wrap;\n', to: '' },
  {
    name: "D: moreItems не пропускает 'style'",
    anchor: "      if (g.id === 'style') continue;\n",
    to: '',
  },
];

function selftestToolbarSvelte() {
  let failed = false;
  const src = fs.readFileSync(TOOLBAR_SVELTE, 'utf8');
  if (checkToolbarSource(src).length) {
    console.error(`${TAG} selftest: немутированный Toolbar.svelte не зелёный`);
    failed = true;
  }
  for (const m of TOOLBAR_SVELTE_MUTANTS) {
    const count = src.split(m.anchor).length - 1;
    if (count !== 1) {
      console.error(`${TAG} selftest: якорь «${m.name}» встречается ${count} раз, нужен ровно 1`);
      failed = true;
      continue;
    }
    if (checkToolbarSource(src.replace(m.anchor, () => m.to)).length === 0) {
      console.error(`${TAG} selftest: мутант «${m.name}» НЕ покраснил гейт — гейт не несущий`);
      failed = true;
    } else {
      console.error(`${TAG} selftest: мутант «${m.name}» краснит гейт (ок)`);
    }
  }
  return failed;
}

/** G-12: insertedIds Editor.svelte не содержит дублей при нескольких копиях одной картинки. */
function checkEditorIdsSource(src) {
  const bad = [];
  if (!/if \(id && !ids\.includes\(id\)\) ids\.push\(id\);/.test(src))
    bad.push('G-12: Editor.publish() собирает insertedIds с дублями');
  return bad;
}

const EDITOR_IDS_MUTANTS = [
  {
    name: 'G-12: ids.push без проверки повтора',
    anchor: 'if (id && !ids.includes(id)) ids.push(id);',
    to: 'if (id) ids.push(id);',
  },
];

function selftestEditorIds() {
  let failed = false;
  const src = fs.readFileSync(path.join(CHAT_ROOT, 'src/editor/Editor.svelte'), 'utf8');
  if (checkEditorIdsSource(src).length) {
    console.error(`${TAG} selftest: немутированный Editor.svelte не зелёный`);
    failed = true;
  }
  for (const m of EDITOR_IDS_MUTANTS) {
    const count = src.split(m.anchor).length - 1;
    if (count !== 1) {
      console.error(`${TAG} selftest: якорь «${m.name}» встречается ${count} раз, нужен ровно 1`);
      failed = true;
      continue;
    }
    if (checkEditorIdsSource(src.replace(m.anchor, () => m.to)).length === 0) {
      console.error(`${TAG} selftest: мутант «${m.name}» НЕ покраснил гейт — гейт не несущий`);
      failed = true;
    } else {
      console.error(`${TAG} selftest: мутант «${m.name}» краснит гейт (ок)`);
    }
  }
  return failed;
}

function selftestToolbar() {
  let failed = false;
  const self = fileURLToPath(import.meta.url);
  const src = fs.readFileSync(TOOLBAR_MODEL, 'utf8');
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'chat-toolbar-mut-'));
  try {
    const file = path.join(dir, 'toolbarModel.ts');
    const run = () =>
      spawnSync(process.execPath, [self, `--toolbar-impl=${file}`, '--only=d'], {
        encoding: 'utf8',
      });
    fs.writeFileSync(file, src);
    const r0 = run();
    if (r0.status !== 0) {
      console.error(`${TAG} selftest: немутированный toolbarModel не зелёный\n${r0.stderr}`);
      failed = true;
    }
    for (const m of TOOLBAR_MUTANTS) {
      const count = src.split(m.anchor).length - 1;
      if (count !== 1) {
        console.error(
          `${TAG} selftest: якорь мутанта «${m.name}» встречается ${count} раз, нужен ровно 1`,
        );
        failed = true;
        continue;
      }
      fs.writeFileSync(
        file,
        src.replace(m.anchor, () => m.to),
      );
      const r = run();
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
  return failed;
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
    anchor: "return stripSpoofing(dropControl(s.replace(/\\r\\n?/g, '\\n')));",
    to: "return dropControl(s.replace(/\\r\\n?/g, '\\n'));",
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
    name: 'CR-02: управляющие символы не чистятся',
    anchor: "return stripSpoofing(dropControl(s.replace(/\\r\\n?/g, '\\n')));",
    to: "return stripSpoofing(s.replace(/\\r\\n?/g, '\\n'));",
  },
  {
    name: 'G-12: повторный image снова снимается',
    anchor:
      "    if (!seen.media.includes(attrs['attachmentId'])) seen.media.push(attrs['attachmentId']);\n",
    to: "    if (seen.media.includes(attrs['attachmentId'])) return null;\n    seen.media.push(attrs['attachmentId']);\n",
  },
  {
    name: 'G-12: id чипа дописывается второй раз',
    anchor: '      if (seen.media.includes(id)) continue;\n',
    to: '',
  },
  {
    name: 'WR-07: language чужого редактора остаётся',
    anchor: "    if (k === 'language') continue;\n",
    to: '',
  },
  {
    name: 'WR-07: start 0 остаётся',
    anchor:
      "    if (k === 'start' && !(typeof v === 'number' && Number.isInteger(v) && v >= 1)) continue;\n",
    to: '',
  },
  {
    name: 'WR-07: start отбрасывается всегда',
    anchor:
      "    if (k === 'start' && !(typeof v === 'number' && Number.isInteger(v) && v >= 1)) continue;\n",
    to: "    if (k === 'start') continue;\n",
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
    const r0 = spawnSync(process.execPath, [self, `--impl=${base}`, '--only=a'], {
      encoding: 'utf8',
    });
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
      const r = spawnSync(process.execPath, [self, `--impl=${file}`, '--only=a'], {
        encoding: 'utf8',
      });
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
  if (selftestExt()) failed = true;
  if (selftestCommands()) failed = true;
  if (selftestMention()) failed = true;
  if (selftestToolbar()) failed = true;
  if (selftestToolbarSvelte()) failed = true;
  if (selftestEditorIds()) failed = true;
  if (failed) fail('самотест гейта не пройден');
  console.error(
    `${TAG} SELFTEST PASS — ${MUTANTS.length + EXT_MUTANTS.length + COMMAND_MUTANTS.length + MENTION_MUTANTS.length + TOOLBAR_MUTANTS.length + TOOLBAR_SVELTE_MUTANTS.length + EDITOR_IDS_MUTANTS.length} мутантов краснят гейт (A: ${MUTANTS.length}, B: ${EXT_MUTANTS.length + COMMAND_MUTANTS.length}, C: ${MENTION_MUTANTS.length}, D: ${TOOLBAR_MUTANTS.length + TOOLBAR_SVELTE_MUTANTS.length}, G-12: ${EDITOR_IDS_MUTANTS.length})`,
  );
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.selftest) {
    selftest(DEFAULT_IMPL);
    return;
  }
  const bad = [];
  let proj = { n: 0 };
  if (args.only.includes('a')) {
    const mod = await loadAll(args.impl);
    bad.push(...runCases(mod));
    proj = runProjection(mod);
    bad.push(...proj.bad);
  }
  let mentionNote = '';
  if (args.only.includes('c')) {
    bad.push(...runMentionCases(await loadMentionList(args.mention)));
    mentionNote = ', список @ (политика) сверен';
  }
  let toolbarNote = '';
  if (args.only.includes('d')) {
    bad.push(...runToolbarCases(await loadToolbar(args.toolbar)));
    bad.push(...checkToolbarSource(fs.readFileSync(TOOLBAR_SVELTE, 'utf8')));
    toolbarNote = ', панель «Aa» и ошибка ссылки сверены';
  }
  let schemaNote = '';
  if (args.only.includes('b')) {
    const server = readServerSchema();
    const ext = await loadExtensions(args.extDir, args.commands);
    bad.push(...checkSchema(ext, server));
    const { toWireDoc } = await loadAll(args.impl);
    bad.push(...checkTableSchema(ext, toWireDoc));
    bad.push(...checkTableKeys(ext));
    bad.push(...checkTableToolbar(ext));
    schemaNote = `, схема редактора ⊆ серверной (${server.nodes.size} узлов, ${server.marks.size} меток из im_doc.rs)`;
  }
  const label = path.relative(
    REPO_ROOT,
    args.only.includes('a')
      ? args.impl
      : args.only === 'c'
        ? args.mention
        : args.only === 'd'
          ? args.toolbar
          : args.extDir,
  );
  for (const b of bad.slice(0, 20)) console.error(`${TAG} ${label} — ${b}`);
  if (bad.length > 0)
    fail(
      `${bad.length} нарушений: документ из редактора не должен уходить на сервер в таком виде.`,
    );
  console.error(
    `${TAG} PASS — ${args.only.includes('a') ? `${CASES.length} враждебных входов, проекция сверена на ${proj.n} кейсах` : 'часть A пропущена'}${schemaNote}${mentionNote}${toolbarNote}, 0 расхождений`,
  );
}

main();
