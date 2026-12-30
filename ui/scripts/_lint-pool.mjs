#!/usr/bin/env node
// Параллельный запуск шагов `pnpm lint` (имя с `_`: это обёртка, не гейт).
//
// ЗАЧЕМ. `scripts.lint` — около 300 шагов через `&&`; по одному они идут в CI 40+ минут,
// и job снимается по таймауту. Единственный источник списка — сам `scripts.lint` из
// package.json: своего списка шагов здесь нет, новый гейт добавляется только туда
// (это же держит check-lint-selftest-wiring).
//
// Гарантии:
//   - выполняются ВСЕ шаги, красный шаг не скрывает остальные;
//   - ненулевой код, сигнал или ошибка запуска любого шага — код 1 всего запуска;
//   - выполнено меньше шагов, чем в списке, — тоже код 1;
//   - EXCLUSIVE идут после пула строго по одному: они создают временные каталоги внутри
//     дерева исходников, и соседние шаги, обходящие дерево, увидели бы чужие файлы.
//
// Usage:
//   node scripts/_lint-pool.mjs [--jobs=N]   # по умолчанию 4, но не больше числа ядер
//   node scripts/_lint-pool.mjs --list       # только показать шаги и их число
//   node scripts/_lint-pool.mjs --selftest
//
// Zero-dependency: только node:*.

import { Buffer } from 'node:buffer';
import { spawn } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const TAG = '[lint-pool]';
const UI_ROOT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const EXCLUSIVE = [
  'check-chat-editor-schema.mjs',
  'check-chat-table.mjs',
  'check-act-delete-notices.mjs',
];

/** Шаги цепочки `a && b && c`. Другой синтаксис оболочки не поддержан: это ошибка, не пропуск. */
function parseSteps(lint) {
  if (typeof lint !== 'string' || lint.trim() === '') throw new Error('scripts.lint пуст');
  const steps = lint.split('&&').map((s) => s.trim());
  for (const s of steps) {
    if (s === '') throw new Error('пустой шаг в scripts.lint');
    if (/[&|;<>`$()\n]/.test(s)) throw new Error(`неподдержанный синтаксис в шаге: ${s}`);
  }
  return steps;
}

/** Делит шаги на пул и одиночные; имя из exclusive без единого шага — ошибка (список устарел). */
function partition(steps, exclusive) {
  const owner = (s) => exclusive.find((f) => s.split(/[\s/]+/).includes(f));
  for (const f of exclusive) {
    if (!steps.some((s) => owner(s) === f)) throw new Error(`в scripts.lint нет шага с ${f}`);
  }
  return { pooled: steps.filter((s) => !owner(s)), alone: steps.filter((s) => owner(s)) };
}

function runStep(step, cwd) {
  const started = Date.now();
  const bin = path.join(cwd, 'node_modules', '.bin');
  const env = { ...process.env, PATH: `${bin}${path.delimiter}${process.env.PATH ?? ''}` };
  return new Promise((resolve) => {
    const chunks = [];
    const child = spawn(step, { cwd, env, shell: true, stdio: ['ignore', 'pipe', 'pipe'] });
    child.stdout.on('data', (c) => chunks.push(c));
    child.stderr.on('data', (c) => chunks.push(c));
    const done = (ok, how) => {
      const output = Buffer.concat(chunks).toString('utf8');
      resolve({ step, ok, how, output, started, ended: Date.now() });
    };
    child.on('error', (e) => done(false, e.message));
    child.on('close', (code, signal) => done(code === 0, signal ?? `код ${code}`));
  });
}

async function runAll({ pooled, alone }, { jobs, cwd, onResult = () => {} }) {
  const results = [];
  const take = async (step) => {
    const r = await runStep(step, cwd);
    results.push(r);
    onResult(r, results.length);
  };
  const queue = [...pooled];
  const worker = async () => {
    while (queue.length > 0) await take(queue.shift());
  };
  await Promise.all(Array.from({ length: jobs }, worker));
  for (const step of alone) await take(step);
  return results;
}

const isGreen = (results, total) =>
  total > 0 && results.length === total && results.every((r) => r.ok);

async function selftest() {
  let failed = 0;
  const expect = (name, ok) => {
    if (!ok) failed += 1;
    console.log(`${TAG} [selftest] ${ok ? 'PASS' : 'FAIL'} — ${name}`);
  };
  const throws = (fn) => {
    try {
      fn();
      return false;
    } catch {
      return true;
    }
  };
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'lint-pool-'));
  try {
    fs.writeFileSync(path.join(tmp, 'ok.mjs'), 'setTimeout(() => console.log("готово"), 150);\n');
    fs.writeFileSync(path.join(tmp, 'solo.mjs'), 'setTimeout(() => {}, 150);\n');
    fs.writeFileSync(path.join(tmp, 'bad.mjs'), 'console.error("сломан"); process.exit(3);\n');
    fs.writeFileSync(path.join(tmp, 'throw.mjs'), 'throw new Error("исключение");\n');
    fs.writeFileSync(path.join(tmp, 'kill.mjs'), 'process.kill(process.pid, "SIGKILL");\n');
    const go = async (chain, exclusive = []) => {
      const steps = parseSteps(chain);
      const results = await runAll(partition(steps, exclusive), { jobs: 4, cwd: tmp });
      return { results, green: isGreen(results, steps.length) };
    };
    const ok = Array.from({ length: 6 }, (_, i) => `node ok.mjs ${i}`).join(' && ');

    const clean = await go(ok);
    expect('все шаги зелёные — код 0, выполнены все 6', clean.green && clean.results.length === 6);
    for (const bad of ['bad.mjs', 'throw.mjs', 'kill.mjs', 'no-such-file.mjs']) {
      const r = await go(`node ${bad} && ${ok}`);
      const red = r.results.filter((x) => !x.ok);
      expect(
        `${bad} роняет запуск, остальные шаги выполнены`,
        !r.green && r.results.length === 7 && red.length === 1 && red[0].step.includes(bad),
      );
    }
    const soloBad = await go(`${ok} && node bad.mjs`, ['bad.mjs']);
    expect('красный одиночный шаг роняет запуск', !soloBad.green);

    const solo = await go(`node solo.mjs a && ${ok} && node solo.mjs b`, ['solo.mjs']);
    const alone = solo.results.filter((r) => r.step.includes('solo.mjs'));
    const overlap = alone.some((a) =>
      solo.results.some((r) => r !== a && r.started < a.ended && a.started < r.ended),
    );
    expect('одиночные шаги ни с кем не пересекаются', alone.length === 2 && !overlap);

    expect('неполный запуск не зелёный', !isGreen(clean.results.slice(1), 6));
    expect('пустой запуск не зелёный', !isGreen([], 0));
    expect(
      'пустой lint — ошибка',
      throws(() => parseSteps(' ')),
    );
    expect(
      'обход кода возврата (`||`, `;`) — ошибка',
      throws(() => parseSteps('a || true')) && throws(() => parseSteps('a; b')),
    );
    expect(
      'устаревшее имя в EXCLUSIVE — ошибка',
      throws(() => partition(['a'], ['x.mjs'])),
    );
  } finally {
    fs.rmSync(tmp, { recursive: true, force: true });
  }
  return failed === 0;
}

async function main(argv) {
  if (argv.includes('--selftest')) return selftest();
  const pkg = JSON.parse(fs.readFileSync(path.join(UI_ROOT, 'package.json'), 'utf8'));
  const steps = parseSteps(pkg.scripts?.lint);
  const parts = partition(steps, EXCLUSIVE);
  const total = steps.length;
  if (argv.includes('--list')) {
    console.log(steps.join('\n'));
    console.log(`${TAG} шагов: ${total}`);
    return true;
  }
  const jobsArg = argv.find((a) => a.startsWith('--jobs='));
  const jobs = jobsArg
    ? Number(jobsArg.slice('--jobs='.length))
    : Math.min(4, os.availableParallelism());
  if (!Number.isInteger(jobs) || jobs < 1) throw new Error(`неверное значение ${jobsArg}`);
  console.log(
    `${TAG} шагов в scripts.lint: ${total} (пул из ${jobs}: ${parts.pooled.length}, по одному: ${parts.alone.length})`,
  );

  const began = Date.now();
  const sec = (ms) => `${(ms / 1000).toFixed(1)}с`;
  const results = await runAll(parts, {
    jobs,
    cwd: UI_ROOT,
    onResult: (r, n) => {
      const mark = r.ok ? 'ok' : `FAIL (${r.how})`;
      console.log(`${TAG} [${n}/${total}] ${mark} ${sec(r.ended - r.started)} ${r.step}`);
      if (r.output.trim()) console.log(r.output.trimEnd());
    },
  });

  const red = results.filter((r) => !r.ok);
  const green = isGreen(results, total);
  // Вывод красных шагов повторяется в конце: в длинном логе пула его иначе не найти.
  for (const r of red) console.error(`\n${TAG} FAIL ${r.step} (${r.how})\n${r.output.trimEnd()}`);
  console.log(
    `${TAG} ${green ? 'OK' : 'FAIL'} — выполнено ${results.length} из ${total}, красных ${red.length}, ${sec(Date.now() - began)}`,
  );
  return green;
}

let ok = false;
try {
  ok = await main(process.argv.slice(2));
} catch (e) {
  console.error(`${TAG} FAIL ${e.message}`);
}
process.exitCode = ok ? 0 : 1;
