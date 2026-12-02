#!/usr/bin/env node
// [link-release-descriptor] JSON-дескриптор сборки Link: {version,file,sha256,size}.
// Версия только вида X.Y.Z без суффиксов (D-13).
// Usage: node scripts/link-release-descriptor.mjs <version> <installer>
import fs from 'node:fs';
import path from 'node:path';
import crypto from 'node:crypto';
import { fileURLToPath } from 'node:url';

export async function buildDescriptor(version, file) {
  if (!/^\d+\.\d+\.\d+$/.test(version)) {
    throw new Error(`недопустимая версия «${version}»: нужен вид X.Y.Z`);
  }
  const size = fs.statSync(file).size;
  const hash = crypto.createHash('sha256');
  await new Promise((resolve, reject) => {
    fs.createReadStream(file)
      .on('data', (c) => hash.update(c))
      .on('end', resolve)
      .on('error', reject);
  });
  return { version, file: path.basename(file), sha256: hash.digest('hex'), size };
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [version, file] = process.argv.slice(2);
  if (!version || !file) {
    console.error('usage: link-release-descriptor.mjs <version> <installer>');
    process.exit(2);
  }
  try {
    process.stdout.write(JSON.stringify(await buildDescriptor(version, file)) + '\n');
  } catch (e) {
    console.error(`[link-release-descriptor] ${e.message}`);
    process.exit(1);
  }
}
