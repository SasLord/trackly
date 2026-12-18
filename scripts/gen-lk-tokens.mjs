#!/usr/bin/env node
// [gen-lk-tokens] Генератор токенов --lk-* из утверждённого прототипа Фазы 46.
// Берёт блок `@section: tokens`, оставляет только правила `.lk-root…` и пишет
// packages/link-design/src/styles/tokens.scss (значения дословно, форматирует prettier).
// Usage: node scripts/gen-lk-tokens.mjs [путь к каталогу прототипа или index.html]
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';
import { applyOverrides } from './lk-token-overrides.mjs';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const DEFAULT_DIR = path.join(REPO, '.planning/phases/46-link-design-gate/prototype');
const OUT = path.join(REPO, 'packages/link-design/src/styles/tokens.scss');

export function extractRules(html) {
  const m = html.match(/<!-- @section: tokens -->([\s\S]*?)<!-- @endsection: tokens -->/);
  if (!m) throw new Error('блок @section: tokens не найден');
  const css = applyOverrides(m[1])
    .replace(/<\/?style>/g, '')
    .replace(/\/\*[\s\S]*?\*\//g, '');
  const rules = [];
  const re = /([^{}]+)\{([^{}]*)\}/g;
  let r;
  while ((r = re.exec(css))) {
    const sel = r[1].trim();
    if (sel.startsWith('.lk-root')) rules.push(`${sel}{${r[2].trim()}}`);
  }
  if (rules.length < 9) throw new Error(`найдено правил .lk-root: ${rules.length} (< 9)`);
  return rules;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const arg = process.argv[2] ? path.resolve(process.argv[2]) : DEFAULT_DIR;
  const file = arg.endsWith('.html') ? arg : path.join(arg, 'index.html');
  const rules = extractRules(fs.readFileSync(file, 'utf8'));
  const raw =
    '// СГЕНЕРИРОВАНО scripts/gen-lk-tokens.mjs, не править вручную.\n' +
    '// Источник: прототип Фазы 46 (@section: tokens) + scripts/lk-token-overrides.mjs.\n' +
    rules.join('\n') + '\n';
  const p = spawnSync(
    'pnpm',
    ['--dir', path.join(REPO, 'ui'), 'exec', 'prettier', '--stdin-filepath', OUT],
    { input: raw, encoding: 'utf8' },
  );
  if (p.status !== 0) {
    console.error(p.stderr);
    process.exit(1);
  }
  fs.writeFileSync(OUT, p.stdout);
  console.log(`[gen-lk-tokens] записано правил: ${rules.length} -> ${path.relative(REPO, OUT)}`);
}
