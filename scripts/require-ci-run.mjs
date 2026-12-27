#!/usr/bin/env node
// Код 0 только если нужный запуск GitHub Actions зелёный; всё остальное — код 1 с причиной.
//
//   node scripts/require-ci-run.mjs <workflow.yml> [--job <подстрока>] [--since-paths]
//   node scripts/require-ci-run.mjs --selftest
//
// По умолчанию — последний запуск ровно на HEAD. --since-paths — последний завершённый запуск
// на предке HEAD (или на нём самом), который уже содержит последний коммит, менявший файлы из
// `paths` этого workflow. --job — важны только работы с подстрокой в имени (хотя бы одна);
// состояние остальных работ и всего запуска не учитывается.
import fs from 'node:fs';
import path from 'node:path';
import { execFileSync, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const REPO = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const TAG = '[require-ci-run]';

const no = (reason) => ({ ok: false, reason });

/**
 * Чистое решение.
 * runs — [{databaseId, headSha, status, conclusion}]; accepts(sha) — подходит ли коммит запуска;
 * skipUnfinished — незавершённый запуск пропустить, а не отклонить; job — подстрока имени работы;
 * jobsOf(id) — работы запуска [{name, status, conclusion}].
 */
export function decide({ runs, accepts, skipUnfinished = false, job = null, jobsOf }) {
  if (!runs.length) return no('у workflow нет запусков');
  const run = [...runs]
    .sort((a, b) => b.databaseId - a.databaseId)
    .filter((r) => job !== null || !skipUnfinished || r.status === 'completed')
    .find((r) => accepts(r.headSha));
  if (!run) return no('нет подходящего запуска для нужного коммита');
  const where = `запуск ${run.databaseId} (${run.headSha.slice(0, 8)})`;
  const state = (x) => (x.status === 'completed' ? x.conclusion || 'без итога' : x.status);
  const green = (x) => x.status === 'completed' && x.conclusion === 'success';

  if (job === null) return green(run) ? { ok: true, reason: where } : no(`${where}: ${state(run)}`);

  const jobs = jobsOf(run.databaseId).filter((j) => j.name.includes(job));
  if (!jobs.length) return no(`${where}: нет работы с «${job}» в имени`);
  const bad = jobs.filter((j) => !green(j));
  if (bad.length) return no(`${where}: ${bad.map((j) => `${j.name} — ${state(j)}`).join('; ')}`);
  return { ok: true, reason: `${where}: ${jobs.map((j) => j.name).join(', ')}` };
}

/** Список `paths` триггера push (элементы `- '...'` под первым ключом paths). */
export function workflowPaths(yaml) {
  const lines = yaml.split(/\r?\n/);
  const at = lines.findIndex((l) => /^\s+paths:\s*$/.test(l));
  const out = [];
  for (const line of at < 0 ? [] : lines.slice(at + 1)) {
    if (/^\s*(#.*)?$/.test(line)) continue;
    const item = /^\s+-\s+(['"]?)([^'"#]+?)\1\s*(#.*)?$/.exec(line);
    if (!item) break;
    out.push(item[2]);
  }
  return out;
}

const read = (cmd, args) => execFileSync(cmd, args, { cwd: REPO, encoding: 'utf8' }).trim();
const isAncestor = (a, b) =>
  spawnSync('git', ['merge-base', '--is-ancestor', a, b], { cwd: REPO, stdio: 'ignore' }).status ===
  0;

function requireRun(workflow, { job, sincePaths }) {
  const head = read('git', ['rev-parse', 'HEAD']);
  let accepts = (sha) => sha === head;
  if (sincePaths) {
    const file = path.join(REPO, '.github', 'workflows', workflow);
    const paths = workflowPaths(fs.readFileSync(file, 'utf8'));
    if (!paths.length) return no(`в ${workflow} нет списка paths`);
    const specs = paths.map((p) => `:(glob)${p}`);
    const changed = read('git', ['log', '-1', '--format=%H', '--', ...specs]);
    if (!changed) return no('нет коммита, менявшего paths');
    accepts = (sha) => isAncestor(sha, head) && isAncestor(changed, sha);
  }
  const fields = 'databaseId,headSha,status,conclusion';
  const list = ['run', 'list', '--workflow', workflow, '--limit', '100', '--json', fields];
  return decide({
    runs: JSON.parse(read('gh', list)),
    accepts,
    skipUnfinished: sincePaths,
    job,
    jobsOf: (id) => JSON.parse(read('gh', ['run', 'view', String(id), '--json', 'jobs'])).jobs,
  });
}

function selftest() {
  const HEAD = 'a'.repeat(40);
  const OTHER = 'b'.repeat(40);
  const item = (status, conclusion, extra) => ({ status, conclusion, ...extra });
  const run = (status, conclusion, headSha = HEAD, databaseId = 1) =>
    item(status, conclusion, { headSha, databaseId });
  const win = (status, conclusion) => item(status, conclusion, { name: 'matrix (windows-latest)' });
  const mac = win('completed', 'failure');
  mac.name = 'matrix (macos-latest)';
  const green = run('completed', 'success');
  const running = run('in_progress', '');
  const cancelled = run('completed', 'cancelled');
  const winOk = win('completed', 'success');

  const cases = [
    ['зелёный', true, [green]],
    ['красный', false, [run('completed', 'failure')]],
    ['отменённый', false, [cancelled]],
    ['пустой список', false, []],
    ['чужой SHA', false, [run('completed', 'success', OTHER)]],
    ['незавершённый', false, [running]],
    ['новый красный поверх зелёного', false, [green, run('completed', 'failure', HEAD, 2)]],
    ['новый незавершённый поверх зелёного', false, [green, run('queued', '', HEAD, 2)]],
    ['since-paths: незавершённый пропущен', true, [green, run('queued', '', HEAD, 2)], { skip: 1 }],
    ['since-paths: только незавершённый', false, [running], { skip: 1 }],
    ['нет подходящей работы', false, [green], { jobs: [mac] }],
    ['красная работа', false, [green], { jobs: [win('completed', 'failure')] }],
    ['работа ещё идёт', false, [running], { jobs: [win('in_progress', '')] }],
    ['одна из двух работ красная', false, [green], { jobs: [winOk, win('completed', 'failure')] }],
    ['зелёная работа, чужой SHA', false, [run('completed', 'success', OTHER)], { jobs: [winOk] }],
    ['зелёная работа в отменённом запуске', true, [cancelled], { jobs: [mac, winOk] }],
    ['зелёная работа в идущем запуске', true, [running], { jobs: [mac, winOk] }],
    ['то же с since-paths', true, [running], { jobs: [winOk], skip: 1 }],
  ];
  let failed = 0;
  const expect = (name, ok) => {
    if (!ok) failed += 1;
    console.log(`  ${ok ? 'ok  ' : 'FAIL'} ${name}`);
  };
  for (const [name, want, runs, { jobs, skip } = {}] of cases) {
    const got = decide({
      runs,
      accepts: (sha) => sha === HEAD,
      skipUnfinished: Boolean(skip),
      job: jobs ? 'windows' : null,
      jobsOf: () => jobs,
    });
    expect(name, got.ok === want && Boolean(got.reason));
  }
  const yaml = "on:\n  push:\n    paths:\n      - 'a/**'\n      # b\n      - c.yml\n\njobs:\n  - x\n";
  expect('разбор paths', workflowPaths(yaml).join() === 'a/**,c.yml');
  expect('нет paths', workflowPaths('on: push\n').length === 0);
  console.log(`${TAG} selftest: ${failed ? `провалено ${failed}` : 'OK'}`);
  return failed === 0;
}

function main(argv) {
  if (argv[0] === '--selftest') return selftest();
  const opts = { job: null, sincePaths: false };
  let workflow = null;
  for (let i = 0; i < argv.length; i += 1) {
    if (argv[i] === '--since-paths') opts.sincePaths = true;
    else if (argv[i] === '--job' && argv[i + 1]) opts.job = argv[(i += 1)];
    else if (!workflow && /^[\w.-]+\.ya?ml$/.test(argv[i])) workflow = argv[i];
    else throw new Error(`непонятный аргумент: ${argv[i]}`);
  }
  if (!workflow) throw new Error('не указан workflow');
  const r = requireRun(workflow, opts);
  console.log(`${TAG} ${r.ok ? 'PASS' : 'FAIL'} ${workflow}: ${r.reason}`);
  return r.ok;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  let ok = false;
  try {
    ok = main(process.argv.slice(2));
  } catch (e) {
    console.error(`${TAG} FAIL ${e.message}`);
  }
  process.exit(ok ? 0 : 1);
}
