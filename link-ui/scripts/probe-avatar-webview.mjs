#!/usr/bin/env node
// Проба показа фото и окна кадрирования в настоящем webview Link (фаза 55.3): собирает
// link-ui/probe во временный каталог и запускает пример avatar_webview_probe. Нужен экран, поэтому в lint не входит.
//   --mutate — две проверки самой пробы (успех, только если упала именно названная, код 1):
//     W1 — подменён ожидаемый угол; W10 — окно кадрирования собрано с поворотом против часовой.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const LINK_UI = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const REPO = path.resolve(LINK_UI, '..');
const mutate = process.argv.includes('--mutate');

function run(cmd, args, options = {}) {
  const r = spawnSync(cmd, args, { cwd: REPO, stdio: 'inherit', ...options });
  if (r.error) throw r.error;
  return r;
}

/** Собрать страницу и открыть её. `mutant` - { env, flag, expect } либо null. */
function probe(tmp, mutant) {
  const page = path.join(tmp, 'page');
  const vite = path.join(LINK_UI, 'node_modules', 'vite', 'bin', 'vite.js');
  const config = path.join(LINK_UI, 'probe', 'vite.config.ts');
  const built = run(process.execPath, [vite, 'build', '--config', config, '--outDir', page], {
    env: { ...process.env, ...mutant?.env },
  });
  if (built.status !== 0) return 1;

  // generate_context! требует каталог frontendDist; его содержимое проба подменяет своим.
  fs.mkdirSync(path.join(LINK_UI, 'dist'), { recursive: true });

  const cargo = ['--locked', '-p', 'link-app', '--features', 'tauri/custom-protocol'];
  const example = ['--example', 'avatar_webview_probe'];
  // Сборка отдельно: её отказ тоже даёт ненулевой код и не должен сойти за красную пробу.
  if (run('cargo', ['build', ...cargo, ...example]).status !== 0) return 1;
  const args = [page, path.join(tmp, 'webview'), ...(mutant?.flag ? [mutant.flag] : [])];
  const r = run('cargo', ['run', '--quiet', ...cargo, ...example, '--', ...args], {
    stdio: ['ignore', 'pipe', 'inherit'],
    encoding: 'utf8',
  });
  process.stdout.write(r.stdout);
  if (!mutant) return r.status ?? 1;

  const failed = [...r.stdout.matchAll(/^\[(W\w+)\] FAIL/gm)].map((m) => m[1]);
  const caught = r.status === 1 && failed.join() === mutant.expect;
  console.log(
    caught
      ? `[probe-avatar-webview] мутация поймана: код 1, упала только ${mutant.expect}`
      : `[probe-avatar-webview] мутация НЕ поймана: код ${r.status}, упали [${failed}]`,
  );
  return caught ? 0 : 1;
}

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'trackly-avatar-probe-'));
let code;
try {
  code = 0;
  const mutants = [
    { flag: '--mutate', expect: 'W1' },
    { env: { PROBE_MUTATE: 'rotate' }, expect: 'W10' },
  ];
  for (const m of mutate ? mutants : [null]) code ||= probe(tmp, m);
} finally {
  try {
    fs.rmSync(tmp, { recursive: true, force: true, maxRetries: 10, retryDelay: 300 });
  } catch (e) {
    // Процессы WebView2 могут ещё держать каталог данных; на итог пробы это не влияет.
    console.warn(`[probe-avatar-webview] временный каталог не удалён: ${e.code}`);
  }
}
process.exit(code);
