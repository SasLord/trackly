#!/usr/bin/env node
// [check-chat-doc-parity] Гейт паритета Rust/JS схемы документа сообщения чата
// (Phase 47, RTE-09, D-17..D-21).
//
// Схема живёт в двух местах:
//   Rust — trackly_core::domain::im_doc::validate_doc / im_link::is_allowed_href
//          (боевая, единственная граница доверия);
//   JS   — packages/chat/src/doc/docSchema.ts (зеркало для редактора Фазы 49).
// `svelte-check` и `pnpm build` расхождения формул не ловят: типы совпадают, а
// вердикты разные. Гейт ИСПОЛНЯЮЩИЙ: вызывает зеркало на каждом кейсе общей
// golden-фикстуры scripts/fixtures/chat-doc/cases.json (её же с Rust-стороны читает
// `cargo test -p trackly-core --lib domain::im_`) и сверяет ok/reject и plainText.
//
// Формат `gen` (развёртка больших документов) описан в `_about` фикстуры.
//
// Usage:
//   node scripts/check-chat-doc-parity.mjs                # проверить репозиторий
//   node scripts/check-chat-doc-parity.mjs --impl=<path>  # проверить копию зеркала
//   node scripts/check-chat-doc-parity.mjs --selftest     # мутанты зеркала должны краснить гейт
//
// Node 20-совместимо: TS снимается через `typescript`, модуль грузится data:-URL.

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';
import { spawnSync } from 'node:child_process';
import { Buffer } from 'node:buffer';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const UI_ROOT = path.resolve(__dirname, '..');
const REPO_ROOT = path.resolve(UI_ROOT, '..');
const DEFAULT_IMPL = path.join(REPO_ROOT, 'packages/chat/src/doc/docSchema.ts');
const FIXTURE = path.join(REPO_ROOT, 'scripts/fixtures/chat-doc/cases.json');
const TAG = '[check-chat-doc-parity]';
const MIN_OK = 45;
const MIN_REJECT = 150;
const MIN_HREF = 111;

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

function transpileToEsm(tsSource, label) {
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

async function loadImpl(implPath) {
  let src;
  try {
    src = fs.readFileSync(implPath, 'utf8');
  } catch {
    fail(`не удалось прочитать ${implPath}`);
  }
  const js = transpileToEsm(src, path.basename(implPath));
  const mod = await import(
    `data:text/javascript;base64,${Buffer.from(js, 'utf8').toString('base64')}`
  );
  for (const name of ['validateDoc', 'isAllowedHref']) {
    if (typeof mod[name] !== 'function') {
      fail(
        `${path.relative(REPO_ROOT, implPath)} не экспортирует функцию ${name}: паритет с Rust ` +
          'больше никем не удерживается.',
      );
    }
  }
  return mod;
}

function loadFixture() {
  let parsed;
  try {
    parsed = JSON.parse(fs.readFileSync(FIXTURE, 'utf8'));
  } catch (e) {
    fail(`фикстура ${path.relative(REPO_ROOT, FIXTURE)} не читается: ${e.message}`);
  }
  const cases = Array.isArray(parsed.cases) ? parsed.cases : [];
  const hrefCases = Array.isArray(parsed.hrefCases) ? parsed.hrefCases : [];
  const okN = cases.filter((c) => c.expect === 'ok').length;
  const rjN = cases.filter((c) => c.expect === 'reject').length;
  if (okN < MIN_OK) fail(`валидных кейсов ${okN} < ${MIN_OK}: фикстуру урезали`);
  if (rjN < MIN_REJECT) fail(`отказных кейсов ${rjN} < ${MIN_REJECT}: фикстуру урезали`);
  if (hrefCases.length < MIN_HREF)
    fail(`hrefCases ${hrefCases.length} < ${MIN_HREF}: фикстуру урезали`);
  return { cases, hrefCases };
}

/** Развернуть `gen` в строку обёртки (формат — `_about` фикстуры). */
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
  if (typeof g.repeatChar === 'string') {
    return wrap({ type: 'paragraph', content: [{ type: 'text', text: g.repeatChar.repeat(n) }] });
  }
  if (g.repeatNode) {
    return wrap({ type: 'paragraph', content: Array.from({ length: n }, () => g.repeatNode) });
  }
  throw new Error(`неизвестный gen: ${JSON.stringify(g)}`);
}

function check(mod, { cases, hrefCases }) {
  const bad = [];
  for (const c of cases) {
    let res;
    try {
      const raw = c.doc !== undefined ? c.doc : expand(c.gen);
      res = mod.validateDoc(raw);
    } catch (e) {
      bad.push(`кейс ${c.id}: исключение ${e.message}`);
      continue;
    }
    if (c.expect === 'ok') {
      if (!res.ok) {
        bad.push(`кейс ${c.id}: ожидали ok, отказ (${res.reason})`);
        continue;
      }
      if (c.plainText !== undefined && res.plainText !== c.plainText) {
        bad.push(
          `кейс ${c.id}: plainText ${JSON.stringify(res.plainText)} != ${JSON.stringify(c.plainText)}`,
        );
      }
      if (
        c.attachmentIds !== undefined &&
        JSON.stringify(res.attachmentIds) !== JSON.stringify(c.attachmentIds)
      ) {
        bad.push(
          `кейс ${c.id}: attachmentIds ${JSON.stringify(res.attachmentIds)} != ${JSON.stringify(c.attachmentIds)}`,
        );
      }
      if (c.plainLength !== undefined && [...res.plainText].length !== c.plainLength) {
        bad.push(`кейс ${c.id}: plainLength ${[...res.plainText].length} != ${c.plainLength}`);
      }
    } else if (res.ok) {
      bad.push(`кейс ${c.id}: ожидали reject, документ принят`);
    } else if (c.reason !== undefined && res.reason.split(' ')[0] !== c.reason) {
      bad.push(`кейс ${c.id}: причина «${res.reason}», ожидали «${c.reason}»`);
    }
  }
  for (const c of hrefCases) {
    const got = mod.isAllowedHref(c.href);
    if (got !== (c.expect === 'ok')) {
      bad.push(`href ${c.id}: ${JSON.stringify(c.href)} -> ${got}, ожидали ${c.expect}`);
    }
  }
  return bad;
}

/** Мутанты зеркала: якорь обязан встречаться РОВНО один раз (иначе гейт снимается у соседа). */
const MUTANTS = [
  {
    name: 'схема javascript разрешена',
    anchor: "    case 'mailto':\n",
    to: "    case 'javascript':\n    case 'mailto':\n",
  },
  { name: 'userinfo @ в authority разрешён', anchor: "ch === '@' || ", to: '' },
  { name: 'MAX_DEPTH поднят до 99', anchor: 'const MAX_DEPTH = 12;', to: 'const MAX_DEPTH = 99;' },
  {
    name: 'длина по .length вместо code point',
    anchor: 'return [...s].length;',
    to: 'return s.length;',
  },
  {
    name: 'file:/// (пустой хост) разрешён',
    anchor: "if (host === '' || isLoopbackHost(host)) return false;",
    to: 'if (isLoopbackHost(host)) return false;',
  },
  {
    name: 'кавычки и скобки в пути http(s) разрешены',
    anchor: 'return !hasForbidden(rest, false) && !hasBreaksAttr(after, true);',
    to: 'return !hasForbidden(rest, false);',
  },
  {
    name: 'bidi/невидимые символы в тексте разрешены',
    anchor: '  if (hasSpoofing(s)) reject(`${what}: control_char`);\n',
    to: '',
  },
  {
    name: 'невидимые символы в эмодзи разрешены',
    anchor: "      if (hasSpoofing(ch)) reject('bad_emoji');\n",
    to: '',
  },
  {
    name: 'U+3164 снят из набора скрытых символов',
    anchor: '    u === 0x3164 ||\n',
    to: '',
  },
  {
    name: 'лимит MAX_MEDIA снят',
    anchor: "          if (ctx.attachmentIds.length >= MAX_MEDIA) reject('too_many_media');\n",
    to: '',
  },
  {
    name: 'потолок медиа-узлов снят',
    anchor: "        if (ctx.mediaNodes >= MAX_MEDIA_NODES) reject('too_many_media');\n",
    to: '',
  },
  {
    name: 'повтор image считается новым вложением',
    anchor: '        if (seen < 0) {\n',
    to: '        if (true) {\n',
  },
  {
    name: 'повтор attachment-блока разрешён',
    anchor: "kind === 'image' && ctx.attachmentKinds[seen] === 'image'",
    to: 'kind === ctx.attachmentKinds[seen]',
  },
  {
    name: 'смесь image+attachment с одним id разрешена',
    anchor: "kind === 'image' && ctx.attachmentKinds[seen] === 'image'",
    to: "(kind === 'image' || ctx.attachmentKinds[seen] === 'image')",
  },
  {
    name: 'проверка повтора стоит после push id',
    anchor: '        const seen = ctx.attachmentIds.indexOf(id);\n',
    to: '        ctx.attachmentIds.push(id);\n        const seen = ctx.attachmentIds.indexOf(id);\n',
  },
  {
    name: 'одиночный ZWJ разрешён',
    anchor:
      'return !(p >= 0 && n < cps.length && isPictographicCp(cps[p]!) && isPictographicCp(cps[n]!));',
    to: 'return false;',
  },
  {
    name: 'ZWJ U+200D добавлен в набор невидимых',
    anchor: '    u === 0x200b ||\n',
    to: '    u === 0x200b ||\n    u === 0x200d ||\n',
  },
  {
    name: 'проверка наложения ячеек снята',
    anchor: "        if ((occupied[y]! & mask) !== 0) reject('table_overlap');\n",
    to: '',
  },
  {
    name: 'проверка прямоугольности таблицы снята',
    anchor: "  if (occupied.some((m) => m !== full)) reject('table_ragged');\n",
    to: '',
  },
  {
    name: 'лимит площади таблиц снят',
    anchor: "  if (ctx.tableCells > MAX_TABLE_CELLS) reject('table_too_many_cells');\n",
    to: '',
  },
  {
    name: 'хвостовая точка хоста не срезается',
    anchor: ".replace(/\\.+$/, '')",
    to: '',
  },
];

function selftest(implPath) {
  const src = fs.readFileSync(implPath, 'utf8');
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'chat-doc-parity-'));
  let failed = false;
  try {
    const base = path.join(dir, 'base.ts');
    fs.writeFileSync(base, src);
    const r0 = spawnSync(process.execPath, [fileURLToPath(import.meta.url), `--impl=${base}`], {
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
      const r = spawnSync(process.execPath, [fileURLToPath(import.meta.url), `--impl=${file}`], {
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
  if (failed) fail('самотест гейта не пройден');
  console.error(`${TAG} SELFTEST PASS — ${MUTANTS.length} мутантов краснят гейт`);
}

async function main() {
  const args = parseArgs(process.argv.slice(2));
  if (args.selftest) {
    selftest(DEFAULT_IMPL);
    return;
  }
  const fixture = loadFixture();
  const mod = await loadImpl(args.impl);
  const bad = check(mod, fixture);
  const label = path.relative(REPO_ROOT, args.impl);
  for (const b of bad.slice(0, 20)) console.error(`${TAG} ${label} — ${b}`);
  if (bad.length > 0) {
    fail(
      `${bad.length} расхождений с golden-фикстурой. Правь зеркало, а не фикстуру: ` +
        'фикстуру стережёт `cargo test -p trackly-core --lib domain::im_`.',
    );
  }
  console.error(
    `${TAG} PASS — ${fixture.cases.length} кейсов документа и ${fixture.hrefCases.length} кейсов ссылок, 0 расхождений`,
  );
}

main();
