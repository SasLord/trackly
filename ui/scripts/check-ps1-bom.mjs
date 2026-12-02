#!/usr/bin/env node
// [check-ps1-bom] Гейт BOM для скриптов пилота (*.ps1).
// Windows PowerShell 5.1 читает .ps1 без BOM как cp1251: кириллица превращается в мусор,
// скрипт падает на парсинге (найдено пилотом DST-06, 2026-12-02).
//
// Кейсы:
//   [B0] набор *.ps1 пуст — провал (не вакуумный проход);
//   [B1] файл не начинается с байтов EF BB BF — провал с путём.
//
// Usage: node scripts/check-ps1-bom.mjs [--selftest]

import { readdirSync, openSync, readSync, closeSync } from 'node:fs';
import { join, relative, resolve, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { Buffer } from 'node:buffer';

const TAG = '[check-ps1-bom]';
const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '..', '..');
const SKIP = new Set(['node_modules', 'target', '.git', 'dist', '.worktrees']);
const BOM = [0xef, 0xbb, 0xbf];

export function check(files) {
  const bad = [];
  if (files.length === 0) bad.push('[B0] не найдено ни одного .ps1 (пустой набор)');
  for (const f of files) {
    const ok = BOM.every((b, i) => f.head[i] === b);
    if (!ok) bad.push(`[B1] ${f.path}: нет BOM EF BB BF в начале файла`);
  }
  return bad;
}

function walk(dir, out) {
  for (const e of readdirSync(dir, { withFileTypes: true })) {
    if (SKIP.has(e.name)) continue;
    const p = join(dir, e.name);
    if (e.isDirectory()) walk(p, out);
    else if (e.isFile() && e.name.toLowerCase().endsWith('.ps1')) out.push(p);
  }
  return out;
}

function readHead(p) {
  const fd = openSync(p, 'r');
  try {
    const buf = Buffer.alloc(3);
    readSync(fd, buf, 0, 3, 0);
    return buf;
  } finally {
    closeSync(fd);
  }
}

function selftest() {
  const withBom = { path: 'a.ps1', head: Buffer.from([0xef, 0xbb, 0xbf]) };
  const noBom = { path: 'b.ps1', head: Buffer.from('<#\n') };
  const shifted = { path: 'c.ps1', head: Buffer.from([0x20, 0xef, 0xbb]) };
  const fails = [];
  if (check([withBom]).length !== 0) fails.push('OK-кейс (с BOM) дал провал');
  if (!check([withBom, noBom]).some((m) => m.startsWith('[B1]')))
    fails.push('мутант «без BOM» не пойман [B1]');
  if (!check([]).some((m) => m.startsWith('[B0]')))
    fails.push('мутант «пустой набор» не пойман [B0]');
  if (!check([shifted]).some((m) => m.startsWith('[B1]')))
    fails.push('мутант «BOM не в начале» не пойман [B1]');
  return fails;
}

if (process.argv.includes('--selftest')) {
  const fails = selftest();
  if (fails.length) {
    console.error(`${TAG} selftest FAIL:\n  ${fails.join('\n  ')}`);
    process.exit(1);
  }
  console.log(`${TAG} selftest OK`);
} else {
  const files = walk(ROOT, []).map((p) => ({ path: relative(ROOT, p), head: readHead(p) }));
  const bad = check(files);
  if (bad.length) {
    console.error(`${TAG} FAIL:\n  ${bad.join('\n  ')}`);
    process.exit(1);
  }
  console.log(`${TAG} OK (${files.length} файл(ов) .ps1)`);
}
