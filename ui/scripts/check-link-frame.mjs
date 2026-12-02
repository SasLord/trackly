#!/usr/bin/env node
// [check-link-frame] Гейт соответствия JS-построителя кадра загрузки Link формату Rust
// (services/link_build_frame, Phase 45-12). svelte-check и build не видят расхождения
// формата: golden-вектор фиксирует байты. Вектор: descriptor «AB», signature «CD»,
// installer 4D 5A -> 0000000241420000000243444d5a.
//
// Usage:
//   node scripts/check-link-frame.mjs
//   node scripts/check-link-frame.mjs --selftest   (мутанты исходника обязаны краснеть)

import { Buffer } from 'node:buffer';
import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const TAG = '[check-link-frame]';
const TARGET = path.resolve(__dirname, '../src/features/link/buildFrame.ts');
const GOLDEN = '0000000241420000000243444d5a';

// Node 20 в CI не импортирует .ts напрямую: снимаем типы через typescript.
async function load(source) {
  const ts = createRequire(import.meta.url)('typescript');
  const js = ts.transpileModule(source, {
    compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.ESNext },
    fileName: 'buildFrame.ts',
    reportDiagnostics: false,
  }).outputText;
  return import(`data:text/javascript;base64,${Buffer.from(js, 'utf8').toString('base64')}`);
}

async function frameHex(source) {
  const { buildUploadFrame } = await load(source);
  const out = buildUploadFrame(
    Uint8Array.from([0x41, 0x42]),
    Uint8Array.from([0x43, 0x44]),
    Uint8Array.from([0x4d, 0x5a]),
  );
  return Buffer.from(out).toString('hex');
}

const MUTANTS = [
  [
    'little-endian вместо big-endian',
    'new DataView(out.buffer).setUint32(0, n, false)',
    'new DataView(out.buffer).setUint32(0, n, true)',
  ],
  [
    'поменян порядок полей',
    '    u32be(descriptor.length),\n    descriptor,\n    u32be(signature.length),\n    signature,\n',
    '    u32be(signature.length),\n    signature,\n    u32be(descriptor.length),\n    descriptor,\n',
  ],
  ['убрана длина подписи', '    u32be(signature.length),\n', ''],
];

async function main() {
  const src = fs.readFileSync(TARGET, 'utf8');
  const got = await frameHex(src);
  if (got !== GOLDEN) {
    console.error(`${TAG} FAIL: ${got} != golden ${GOLDEN}`);
    process.exit(1);
  }
  if (!process.argv.includes('--selftest')) {
    console.log(`${TAG} OK`);
    return;
  }
  let bad = 0;
  for (const [label, from, to] of MUTANTS) {
    const n = src.split(from).length - 1;
    if (n !== 1) {
      console.error(`${TAG} SELFTEST FAIL - якорь «${label}» встречается ${n} раз, нужен ровно 1`);
      process.exit(1);
    }
    let hex;
    try {
      hex = await frameHex(src.replace(from, () => to));
    } catch {
      hex = 'error';
    }
    if (hex === GOLDEN) {
      console.error(`${TAG} SELFTEST FAIL - мутант «${label}» не пойман`);
      bad++;
    } else console.log(`${TAG} мутант «${label}»: краснеет (OK)`);
  }
  if (bad) process.exit(1);
  console.log(`${TAG} SELFTEST PASS (${MUTANTS.length} мутантов)`);
}

main();
