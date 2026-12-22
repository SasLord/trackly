#!/usr/bin/env node
// [audit-artifacts-privacy] Эвристический аудит приватности артефактов (фаза 52, план 21).
//
// Дополняет scripts/check-privacy.mjs (хэши заранее известных токенов): ищет то, чего
// хэш-гейт не видит, — ФИО-подобные строки вне вымышленного набора, IPv4 вне
// документационных диапазонов, FQDN вне *.example.local, 40-значные hex, SPN и имена ПК.
//
// Вывод — ТОЛЬКО «путь:строка — класс» (или счётчики в --report); найденное значение
// никогда не печатается. Цель, которую не удалось прочитать, — отказ (код 2, fail-closed).
//
// Режимы:
//   --scope phase52 [пути...]  БЛОКИРУЮЩИЙ: артефакты фазы (+ доп. пути). Код 1 при находках.
//   <пути...>                  БЛОКИРУЮЩИЙ по явным путям.
//   --report                   ОТЧЁТНЫЙ: всё дерево, только счётчики, код 0 (2 при нечитаемой цели).
//   --selftest                 проверка на синтетических строках (встроенный список допустимого).
//
// НЕ подключается в обязательный CI (эвристика ошибается); ручной рубеж перед сборками и
// после живой UAT. Обязательный гейт — check-privacy.mjs.
// Zero-dependency.

import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import { fileURLToPath } from 'node:url';
import { spawnSync } from 'node:child_process';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const REPO_ROOT = path.resolve(__dirname, '..');
const ALLOW_PATH = path.join(__dirname, 'audit-artifacts-privacy.allow.json');
const TAG = '[audit-artifacts-privacy]';

const TEXT_EXT = new Set([
  '.md', '.json', '.rs', '.ts', '.js', '.mjs', '.cjs', '.svelte', '.scss', '.css', '.html',
  '.toml', '.yml', '.yaml', '.txt', '.sql', '.sh', '.ps1', '.bat', '.nsi', '.nsh', '.tsx', '.jsx',
  '.xml', '.csv', '.cfg', '.ini', '.sha256',
]);
const SKIP_DIRS = new Set(['node_modules', 'target', '.git', 'dist', 'worktrees']);
const SKIP_FILES = new Set(['pnpm-lock.yaml', 'package-lock.json', 'Cargo.lock']);
const MAX_BYTES = 2 * 1024 * 1024;
const REPORT_ROOTS = ['.planning', 'docs', 'crates', 'packages', 'ui', 'link-ui', 'scripts'];

export const CLASSES = ['FIO', 'IPV4', 'FQDN', 'HEX40', 'SPN', 'HOST'];

// ---------------------------------------------------------------------------
// Детекторы
// ---------------------------------------------------------------------------

const CYR_UP = 'А-ЯЁ';
const CYR_LO = 'а-яё';
const FIO_SHORT_RE = new RegExp(`(?<![${CYR_UP}${CYR_LO}])[${CYR_UP}][${CYR_LO}]+\\s+[${CYR_UP}]\\.\\s?[${CYR_UP}]\\.`, 'g');
const FIO_SHORT_REV_RE = new RegExp(`(?<![${CYR_UP}])[${CYR_UP}]\\.\\s?[${CYR_UP}]\\.\\s+[${CYR_UP}][${CYR_LO}]{2,}`, 'g');
const FIO_FULL_RE = new RegExp(
  `(?<![${CYR_UP}${CYR_LO}])[${CYR_UP}][${CYR_LO}]+\\s+[${CYR_UP}][${CYR_LO}]+\\s+[${CYR_UP}][${CYR_LO}]+(?:вич|вна|ична|ьич|кызы|оглы)(?![${CYR_UP}${CYR_LO}])`,
  'g',
);
const NUM_CHAIN_RE = /(?<![\d.])\d+(?:\.\d+){3,}(?![\d]|\.\d)/g;
const HEX40_RE = /(?<![0-9a-fA-F])[0-9a-f]{40}(?![0-9a-fA-F])/g;
const TOKEN_RE = /[A-Za-z0-9][A-Za-z0-9-]*(?:\.[A-Za-z0-9-]+)+/g;
const SPN_RE = /\b(?:HTTP|HOST|LDAP|CIFS|TERMSRV|MSSQLSvc)\/([A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)+)/g;
const HOST_RE = /(?<![A-Za-z0-9_-])(?:PC|WS|SRV|DC|WIN)-[A-Za-z0-9-]+/g;

function normFio(s) {
  return s.replace(/\s+/g, ' ').replace(/\.\s/g, '.').trim().toLowerCase();
}

function inRange(a, b, c, d, nets) {
  const n = ((a << 24) | (b << 16) | (c << 8) | d) >>> 0;
  return nets.some(([base, bits]) => {
    const mask = bits === 0 ? 0 : (~0 << (32 - bits)) >>> 0;
    return ((n & mask) >>> 0) === ((base & mask) >>> 0);
  });
}
const ip = (a, b, c, d) => ((a << 24) | (b << 16) | (c << 8) | d) >>> 0;
const DOC_NETS = [
  [ip(192, 0, 2, 0), 24],
  [ip(198, 51, 100, 0), 24],
  [ip(203, 0, 113, 0), 24],
  [ip(127, 0, 0, 0), 8],
];

/** Возвращает Set классов, найденных в строке. cfg — допустимое. */
export function analyzeLine(line, cfg, disabled = new Set()) {
  const found = new Set();
  const on = (c) => !disabled.has(c);

  if (on('FIO')) {
    // допустимые вымышленные имена вырезаем заранее, чтобы хвост «А.В. Слово» не давал ложного обратного совпадения
    for (const re0 of [FIO_SHORT_RE, FIO_FULL_RE]) {
      re0.lastIndex = 0;
      line = line.replace(re0, (m) => (cfg.fio.has(normFio(m)) ? ' ' : m));
    }
    for (const re of [FIO_SHORT_RE, FIO_SHORT_REV_RE, FIO_FULL_RE]) {
      re.lastIndex = 0;
      for (const m of line.matchAll(re)) {
        if (!cfg.fio.has(normFio(m[0]))) found.add('FIO');
      }
    }
  }

  const gitCtx = cfg.gitMarkers.some((w) => line.toLowerCase().includes(w));
  if (on('HEX40') && !gitCtx && HEX40_RE.test(line)) found.add('HEX40');
  HEX40_RE.lastIndex = 0;

  if (on('IPV4')) {
    NUM_CHAIN_RE.lastIndex = 0;
    for (const m of line.matchAll(NUM_CHAIN_RE)) {
      const parts = m[0].split('.');
      if (parts.length >= 5) continue; // OID-подобная цепочка
      if (m[0].startsWith('1.3.6.')) continue;
      const o = parts.map(Number);
      if (o.some((x) => x > 255 || parts.some((p) => p.length > 3))) continue;
      if (o[0] === 0) continue; // 0.0.0.0, версии вида 0.x.y.z
      if (o.every((x) => x === 255)) continue;
      if (inRange(o[0], o[1], o[2], o[3], DOC_NETS)) continue;
      found.add('IPV4');
    }
  }

  const hostOk = (host) => {
    const h = host.toLowerCase();
    if (h === cfg.allowedDomain || h.endsWith('.' + cfg.allowedDomain)) return true;
    return cfg.docDomains.some((d) => h === d || h.endsWith('.' + d));
  };
  const isFqdn = (tok) => {
    const segs = tok.split('.');
    const last = segs[segs.length - 1].toLowerCase();
    if (!cfg.suffixes.has(last)) return false;
    if (cfg.fileExt.has(last)) return false;
    if (!/[A-Za-z]/.test(segs[0])) return false;
    return true;
  };

  if (on('FQDN')) {
    TOKEN_RE.lastIndex = 0;
    for (const m of line.matchAll(TOKEN_RE)) {
      const tok = m[0];
      if (!isFqdn(tok)) continue;
      if (hostOk(tok)) continue;
      const low = tok.toLowerCase();
      if (cfg.publicHosts.some((h) => low === h || low.endsWith('.' + h))) continue;
      found.add('FQDN');
    }
  }

  if (on('SPN')) {
    SPN_RE.lastIndex = 0;
    for (const m of line.matchAll(SPN_RE)) {
      if (!isFqdn(m[1])) continue;
      if (hostOk(m[1])) continue;
      found.add('SPN');
    }
  }

  if (on('HOST')) {
    HOST_RE.lastIndex = 0;
    for (const m of line.matchAll(HOST_RE)) {
      if (m[0].startsWith('PC-EXAMPLE-')) continue;
      found.add('HOST');
    }
  }
  return found;
}

// ---------------------------------------------------------------------------
// Конфиг
// ---------------------------------------------------------------------------

function buildCfg(raw) {
  return {
    fio: new Set(raw.fictional_fio.map(normFio)),
    allowedDomain: raw.allowed_domain,
    docDomains: raw.doc_domains,
    suffixes: new Set(raw.domain_suffixes),
    fileExt: new Set(raw.file_extensions),
    gitMarkers: raw.git_markers.map((s) => s.toLowerCase()),
    publicHosts: raw.public_hosts.map((s) => s.toLowerCase()),
  };
}

const BUILTIN_RAW = {
  fictional_fio: ['Иванов И.И.', 'Петров П.П.'],
  allowed_domain: 'example.local',
  doc_domains: ['example.com'],
  domain_suffixes: ['local', 'lan', 'corp', 'test', 'ru', 'com'],
  file_extensions: ['rs', 'ts', 'md', 'json'],
  git_markers: ['commit', 'коммит', 'sha', 'git'],
  public_hosts: ['github.com'],
};

function loadCfg() {
  let raw;
  try {
    raw = JSON.parse(fs.readFileSync(ALLOW_PATH, 'utf8'));
  } catch {
    console.error(`${TAG} FAIL: не удалось прочитать allow.json`);
    process.exit(2);
  }
  return buildCfg(raw);
}

// ---------------------------------------------------------------------------
// Обход файлов
// ---------------------------------------------------------------------------

class Unreadable extends Error {}

function walk(p, out) {
  let st;
  try {
    st = fs.statSync(p);
  } catch {
    throw new Unreadable();
  }
  if (st.isDirectory()) {
    let names;
    try {
      names = fs.readdirSync(p);
    } catch {
      throw new Unreadable();
    }
    for (const n of names) {
      if (SKIP_DIRS.has(n)) continue;
      walk(path.join(p, n), out);
    }
  } else if (st.isFile()) {
    out.push(p);
  }
}

function collect(targets, explicit) {
  const files = [];
  for (const t of targets) {
    const abs = path.resolve(t);
    if (!fs.existsSync(abs)) {
      if (explicit) throw new Unreadable();
      continue;
    }
    walk(abs, files);
  }
  return files.filter((f) => {
    const base = path.basename(f);
    if (SKIP_FILES.has(base)) return false;
    return TEXT_EXT.has(path.extname(f).toLowerCase());
  });
}

function scanFile(file, cfg, disabled) {
  let st;
  try {
    st = fs.statSync(file);
  } catch {
    throw new Unreadable();
  }
  if (st.size > MAX_BYTES) return [];
  let text;
  try {
    text = fs.readFileSync(file, 'utf8');
  } catch {
    throw new Unreadable();
  }
  const hits = [];
  const lines = text.split(/\r?\n/);
  for (let i = 0; i < lines.length; i++) {
    for (const c of analyzeLine(lines[i], cfg, disabled)) hits.push([i + 1, c]);
  }
  return hits;
}

function phase52Preset() {
  const t = [];
  const planning = path.join(REPO_ROOT, '.planning/phases');
  if (fs.existsSync(planning)) {
    for (const n of fs.readdirSync(planning)) if (n.startsWith('52-')) t.push(path.join(planning, n));
  }
  t.push(path.join(REPO_ROOT, '.planning/v1.5-WINDOWS-UAT'));
  const tests = path.join(REPO_ROOT, 'crates/trackly-app/tests');
  if (fs.existsSync(tests)) {
    for (const n of fs.readdirSync(tests)) {
      if (/^chatmod_.*\.rs$/.test(n) || n === 'stand_moderation.rs' || n === 'chatmod_load.rs') t.push(path.join(tests, n));
    }
  }
  t.push(path.join(REPO_ROOT, 'ui/scripts/fixtures/chat-moderation'));
  return t;
}

// ---------------------------------------------------------------------------
// Режимы
// ---------------------------------------------------------------------------

function runBlocking(targets, explicit, cfg) {
  let files;
  let total = 0;
  try {
    files = collect(targets, explicit);
    for (const f of files) {
      const rel = path.relative(REPO_ROOT, f);
      for (const [ln, c] of scanFile(f, cfg, new Set())) {
        console.log(`${rel}:${ln} — ${c}`);
        total++;
      }
    }
  } catch (e) {
    if (e instanceof Unreadable) {
      console.error(`${TAG} FAIL: цель не удалось прочитать (fail-closed)`);
      return 2;
    }
    throw e;
  }
  if (total > 0) {
    console.error(`${TAG} находок: ${total}`);
    return 1;
  }
  console.error(`${TAG} OK: ${files.length} файлов, находок нет`);
  return 0;
}

function runReport(targets, cfg) {
  const counts = new Map(); // `${dir}\t${class}` -> n
  const byClass = new Map();
  let files;
  try {
    files = collect(targets, false);
    for (const f of files) {
      const rel = path.relative(REPO_ROOT, f);
      const top = rel.split(path.sep)[0];
      for (const [, c] of scanFile(f, cfg, new Set())) {
        const k = `${top}\t${c}`;
        counts.set(k, (counts.get(k) || 0) + 1);
        byClass.set(c, (byClass.get(c) || 0) + 1);
      }
    }
  } catch (e) {
    if (e instanceof Unreadable) {
      console.error(`${TAG} FAIL: цель не удалось прочитать (fail-closed)`);
      return 2;
    }
    throw e;
  }
  console.log(`${TAG} отчёт: ${files.length} файлов (не блокирует)`);
  for (const c of CLASSES) console.log(`  класс ${c}: ${byClass.get(c) || 0}`);
  for (const [k, n] of [...counts.entries()].sort()) {
    const [d, c] = k.split('\t');
    console.log(`  ${d} / ${c}: ${n}`);
  }
  return 0;
}

// ---------------------------------------------------------------------------
// Selftest
// ---------------------------------------------------------------------------

function selftest() {
  const cfg = buildCfg(BUILTIN_RAW);
  const hex = 'a1b2c3d4e5'.repeat(4);
  const cases = [
    // [строка, ожидаемый набор классов]
    ['Исполнитель: Иванов И.И. подписал', []],
    ['Исполнитель: Тестов Т.Т. подписал', ['FIO']],
    ['Тестова Анна Тестовна принята', ['FIO']],
    ['сервер 10.20.30.40 доступен', ['IPV4']],
    ['сервер 192.0.2.10 доступен', []],
    ['петля 127.0.0.1 порт', []],
    ['слушает 0.0.0.0:8443', []],
    ['OID 1.3.6.1.2.1.43.11.1.1.9.1.1 значение', []],
    ['коммит ' + hex, []],
    ['значение ' + hex, ['HEX40']],
    ['см. https://github.com/org/repo', []],
    ['хост node1.sample.corp открыт', ['FQDN']],
    ['хост node1.example.local открыт', []],
    ['файл src/main.rs и docs/a.md', []],
    ['SPN HTTP/web1.sample.lan задан', ['FQDN', 'SPN']],
    ['SPN HTTP/web1.example.local задан', []],
    ['машина PC-0042 в сети', ['HOST']],
    ['машина PC-EXAMPLE-01 в сети', []],
  ];
  let bad = 0;
  for (const [line, want] of cases) {
    const got = [...analyzeLine(line, cfg)].sort();
    const w = [...want].sort();
    if (JSON.stringify(got) !== JSON.stringify(w)) {
      console.error(`${TAG} selftest FAIL: ожидалось [${w}], получено [${got}] (кейс ${cases.indexOf(cases.find((c) => c[0] === line)) + 1})`);
      bad++;
    }
  }
  // Каждый класс обнаруживается; без класса — не обнаруживается (мутационная проверка)
  const probe = { FIO: 'Тестов Т.Т.', IPV4: '10.20.30.40', FQDN: 'a1.sample.corp', HEX40: hex, SPN: 'HTTP/a1.sample.lan', HOST: 'PC-0042' };
  for (const c of CLASSES) {
    if (!analyzeLine(probe[c], cfg).has(c)) {
      console.error(`${TAG} selftest FAIL: класс ${c} не обнаружен`);
      bad++;
    }
    if (analyzeLine(probe[c], cfg, new Set([c])).has(c)) {
      console.error(`${TAG} selftest FAIL: класс ${c} не отключается`);
      bad++;
    }
  }
  // Вывод без значений + режимы и коды выхода
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'aap-'));
  try {
    const secret = '10.99.88.77';
    fs.writeFileSync(path.join(dir, 'a.md'), `строка\nадрес ${secret} тут\n`);
    const run = (...args) => spawnSync(process.execPath, [__filename, ...args], { encoding: 'utf8' });
    const r = run(dir);
    const out = (r.stdout || '') + (r.stderr || '');
    if (r.status !== 1) { console.error(`${TAG} selftest FAIL: блокирующий режим дал код ${r.status}`); bad++; }
    if (!/a\.md:2 — IPV4/.test(out)) { console.error(`${TAG} selftest FAIL: нет «путь:строка — класс»`); bad++; }
    if (out.includes(secret) || out.includes('10.99')) { console.error(`${TAG} selftest FAIL: значение попало в вывод`); bad++; }
    const rr = run('--report');
    if (rr.status !== 0) { console.error(`${TAG} selftest FAIL: --report дал код ${rr.status}`); bad++; }
    const missing = run(path.join(dir, 'нет-такого'));
    if (missing.status !== 2) { console.error(`${TAG} selftest FAIL: нечитаемая цель дала код ${missing.status}`); bad++; }
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
  if (bad) {
    console.error(`${TAG} selftest FAIL (${bad})`);
    return 1;
  }
  console.log(`${TAG} selftest OK`);
  return 0;
}

// ---------------------------------------------------------------------------

function main() {
  const args = process.argv.slice(2);
  if (args.includes('--selftest')) process.exit(selftest());
  const report = args.includes('--report');
  const si = args.indexOf('--scope');
  let scope = null;
  const rest = [];
  for (let i = 0; i < args.length; i++) {
    if (args[i] === '--report' || args[i] === '--selftest') continue;
    if (args[i] === '--scope') { scope = args[i + 1]; i++; continue; }
    rest.push(args[i]);
  }
  void si;
  const cfg = loadCfg();
  if (scope !== null && scope !== 'phase52') {
    console.error(`${TAG} неизвестный scope`);
    process.exit(2);
  }
  if (report) {
    const t = rest.length ? rest : REPORT_ROOTS.map((d) => path.join(REPO_ROOT, d));
    process.exit(runReport(t, cfg));
  }
  if (scope === 'phase52') {
    const explicitExtra = rest;
    const targets = [...phase52Preset(), ...explicitExtra];
    // пресет — мягко (отсутствующие пропускаются); явные пути — строго
    for (const e of explicitExtra) if (!fs.existsSync(path.resolve(e))) { console.error(`${TAG} FAIL: цель не найдена`); process.exit(2); }
    process.exit(runBlocking(targets, false, cfg));
  }
  if (rest.length) process.exit(runBlocking(rest, true, cfg));
  const t = REPORT_ROOTS.map((d) => path.join(REPO_ROOT, d));
  process.exit(runReport(t, cfg));
}

if (process.argv[1] && path.resolve(process.argv[1]) === __filename) main();
