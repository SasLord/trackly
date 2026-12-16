#!/usr/bin/env node
// [gen-link-sounds] Детерминированная генерация звуков уведомлений Link (Phase 51, D-27).
// Чистый Node без зависимостей и без Math.random: повторный запуск даёт побайтово те же файлы.
//   message.wav — два мягких тона (660 и 880 Гц), 340 мс;
//   mention.wav — три восходящих тона (660, 880, 1100 Гц), 540 мс, громче, без клиппинга.
// Формат: PCM 16 бит, моно, 22050 Гц.
//
// Usage: node scripts/gen-link-sounds.mjs [--check]

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const RATE = 22050;
const OUT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../packages/chat/src/sounds');

/** Один тон: синус, атака 5 мс, экспоненциальное затухание. */
function tone(freq, ms, amp) {
  const n = Math.round((RATE * ms) / 1000);
  const attack = Math.round(RATE * 0.005);
  const out = new Array(n);
  for (let i = 0; i < n; i++) {
    const t = i / RATE;
    const env = Math.min(1, i / attack) * Math.exp((-6 * i) / n);
    out[i] = amp * env * Math.sin(2 * Math.PI * freq * t);
  }
  return out;
}

function wav(samples) {
  const data = Buffer.alloc(samples.length * 2);
  samples.forEach((s, i) => data.writeInt16LE(Math.round(Math.max(-1, Math.min(1, s)) * 32767), i * 2));
  const h = Buffer.alloc(44);
  h.write('RIFF', 0, 'ascii');
  h.writeUInt32LE(36 + data.length, 4);
  h.write('WAVE', 8, 'ascii');
  h.write('fmt ', 12, 'ascii');
  h.writeUInt32LE(16, 16);
  h.writeUInt16LE(1, 20);
  h.writeUInt16LE(1, 22);
  h.writeUInt32LE(RATE, 24);
  h.writeUInt32LE(RATE * 2, 28);
  h.writeUInt16LE(2, 32);
  h.writeUInt16LE(16, 34);
  h.write('data', 36, 'ascii');
  h.writeUInt32LE(data.length, 40);
  return Buffer.concat([h, data]);
}

const FILES = {
  'message.wav': wav([...tone(660, 170, 0.4), ...tone(880, 170, 0.4)]),
  'mention.wav': wav([...tone(660, 180, 0.7), ...tone(880, 180, 0.7), ...tone(1100, 180, 0.7)]),
};

if (process.argv.includes('--check')) {
  let bad = 0;
  for (const [name, buf] of Object.entries(FILES)) {
    const p = path.join(OUT, name);
    if (!fs.existsSync(p) || !fs.readFileSync(p).equals(buf)) {
      console.error(`[gen-link-sounds] расхождение: ${name}`);
      bad++;
    }
  }
  if (bad) process.exit(1);
  console.log('[gen-link-sounds] OK');
} else {
  fs.mkdirSync(OUT, { recursive: true });
  for (const [name, buf] of Object.entries(FILES)) fs.writeFileSync(path.join(OUT, name), buf);
  console.log('[gen-link-sounds] записано');
}
