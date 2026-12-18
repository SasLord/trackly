#!/usr/bin/env node
// [check-link-proxy-errors] Поведенческий гейт кодов ошибок прокси Link (quick 261218-e2x; DLV-03, CHT-09, ALR-02).
//
// Зачем: общий sendWithRetry повторяет только NETWORK_ERROR и HTTP_502/503/504 (isNetworkFailure).
// Rust-прокси Link обязан отдавать именно такие коды, иначе автоповтор в Link молча не работает.
// svelte-check/build/clippy этого не видят.
//
// Исполняет НАСТОЯЩИЕ packages/transport/src/sendWithRetry.ts (isNetworkFailure) и
// link-ui/src/lib/proxyError.ts (toProxyError) на golden-таблице
// link-ui/scripts/fixtures/proxy-error-codes.json (её же сверяет Rust-юнит-тест api_proxy.rs).
//
// Правила:
//   [P1] для каждой записи таблицы isNetworkFailure({code, message}) == retryable;
//   [P2] toProxyError(null) и toProxyError('мусор') дают NETWORK_ERROR и он повторяется;
//   [P3] таблица согласована с литералами api_proxy.rs (без комментариев и без тестов);
//   [P4] любой из трёх файлов отсутствует — нарушение (не SKIP);
//   [P5] в таблице есть обязательные случаи (сеть, 502/503/504, 4xx, 401, 403, PIN, DECODE).
//
// Usage: node scripts/check-link-proxy-errors.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { Buffer } from 'node:buffer';
import { gateMain, installHarness, pkgUrl, UI, SRC } from './_rune-harness.mjs';

const TAG = '[check-link-proxy-errors]';
const ROOT = path.resolve(UI, '..');
const PROXY_TS_REL = '../../link-ui/src/lib/proxyError.ts';
const RS_REL = '../../crates/link-app/src/api_proxy.rs';
const FIX_REL = '../../link-ui/scripts/fixtures/proxy-error-codes.json';
const abs = (rel) => path.resolve(SRC, rel);

const REQUIRED = [
  'network',
  'status_502',
  'status_503',
  'status_504',
  'status_500',
  'status_400',
  'status_422',
  'status_400_body_code',
  'status_401',
  'status_403',
  'pin_mismatch',
  'decode',
];

/** Исходник с применением мутации (ровно одно вхождение якоря). */
function readSrc(rel, overrides) {
  const p = abs(rel);
  let s = fs.readFileSync(p, 'utf8');
  for (const [from, to] of overrides[p] ?? []) {
    const n = s.split(from).length - 1;
    if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в ${p}: ${from}`);
    s = s.replace(from, to);
  }
  return s;
}

async function runCases(overrides) {
  const bad = [];
  const expect = (code, cond, msg) => {
    if (!cond) bad.push(`[${code}] ${msg}`);
  };
  for (const rel of [PROXY_TS_REL, RS_REL, FIX_REL]) {
    if (!fs.existsSync(abs(rel))) {
      bad.push(`[P4] нет файла ${path.relative(ROOT, abs(rel))}`);
    }
  }
  if (bad.length > 0) return bad;

  installHarness({ overrides });
  const { isNetworkFailure } = await import(pkgUrl('transport', 'sendWithRetry.ts'));

  // proxyError.ts лежит вне корней стенда: транслируем сами (с той же мутацией).
  const ts = createRequire(path.join(UI, 'package.json'))('typescript');
  const js = ts.transpileModule(readSrc(PROXY_TS_REL, overrides), {
    compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext },
  }).outputText;
  const { toProxyError } = await import(
    'data:text/javascript;base64,' + Buffer.from(js).toString('base64')
  );

  const rows = JSON.parse(readSrc(FIX_REL, overrides));

  // P1
  for (const r of rows) {
    const got = isNetworkFailure({ code: r.code, message: 'x' });
    expect(
      'P1',
      got === r.retryable,
      `P1 «${r.case}» (${r.code}): повтор ${got}, ждали ${r.retryable}`,
    );
  }
  // P2
  for (const input of [null, 'мусор']) {
    const e = toProxyError(input);
    expect(
      'P2',
      e.code === 'NETWORK_ERROR' && isNetworkFailure(e),
      `P2 toProxyError(${JSON.stringify(input)}) дал «${e.code}»`,
    );
  }
  // P3
  let rs = readSrc(RS_REL, overrides);
  const cut = rs.indexOf('#[cfg(test)]');
  if (cut >= 0) rs = rs.slice(0, cut);
  rs = rs
    .split('\n')
    .map((l) => l.replace(/\/\/.*$/, ''))
    .join('\n');
  const literal = (c) => rs.includes(`"${c}"`);
  for (const r of rows) {
    if (/^HTTP_\d+$/.test(r.code)) {
      expect('P3', rs.includes('HTTP_{'), 'P3 в api_proxy.rs нет построения HTTP_{status}');
    } else if (r.input.body_code === undefined) {
      expect('P3', literal(r.code), `P3 в api_proxy.rs нет литерала «${r.code}» из таблицы`);
    }
  }
  expect(
    'P3',
    !literal('NETWORK') && !literal('SERVER_ERROR'),
    'P3 в api_proxy.rs остался код, неизвестный общему транспорту',
  );
  // P5
  const names = new Set(rows.map((r) => r.case));
  for (const n of REQUIRED)
    expect('P5', names.has(n), `P5 в таблице нет обязательного случая «${n}»`);
  return bad;
}

const MUTANTS = [
  {
    name: 'резервный код toProxyError снова NETWORK',
    file: PROXY_TS_REL,
    from: "code: 'NETWORK_ERROR'",
    to: "code: 'NETWORK'",
    expect: 'P2',
  },
  {
    name: 'Rust-прокси отдаёт NETWORK вместо NETWORK_ERROR',
    file: RS_REL,
    from: '"NETWORK_ERROR"',
    to: '"NETWORK"',
    expect: 'P3',
  },
  {
    name: 'из таблицы снят случай 503',
    file: FIX_REL,
    from: '"status_503"',
    to: '"status_503_removed"',
    expect: 'P5',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
