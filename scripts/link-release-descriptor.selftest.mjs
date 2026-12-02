#!/usr/bin/env node
// Selftest link-release-descriptor.mjs.
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import crypto from 'node:crypto';
import { buildDescriptor } from './link-release-descriptor.mjs';

let failed = 0;
const ok = (name, cond) => {
  console.log(`${cond ? 'ok  ' : 'FAIL'} ${name}`);
  if (!cond) failed++;
};
const rejects = async (p) => {
  try {
    await p;
    return false;
  } catch {
    return true;
  }
};

const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'link-desc-'));
const f = path.join(dir, 'setup.exe');
const content = Buffer.from('trackly-link-test-content');
fs.writeFileSync(f, content);

const d = await buildDescriptor('0.0.2', f);
ok('sha256', d.sha256 === crypto.createHash('sha256').update(content).digest('hex'));
ok('size', d.size === content.length);
ok('file', d.file === 'setup.exe' && d.version === '0.0.2');
ok('порядок ключей', Object.keys(d).join(',') === 'version,file,sha256,size');
for (const v of ['1.2', '0.0.2-test', 'v0.0.2']) {
  ok(`отказ для версии ${v}`, await rejects(buildDescriptor(v, f)));
}
ok('отказ для несуществующего файла', await rejects(buildDescriptor('0.0.2', path.join(dir, 'none.exe'))));
fs.rmSync(dir, { recursive: true, force: true });
if (failed) process.exit(1);
console.log('[link-release-descriptor] selftest: PASS');
