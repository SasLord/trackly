#!/usr/bin/env node
// [gen-link-sounds] Детерминированная генерация звуков уведомлений Link (Phase 51, D-27).
// Чистый Node без зависимостей и без Math.random: повторный запуск даёт побайтово те же файлы.
// Наборы (выбор в «Настройках» Link, notifSoundSet):
//  «Звонкие» (bright, умолчание):
//   message.wav — два тона (880 и 1175 Гц), 380 мс;
//   mention.wav — три восходящих тона (880, 1175, 1568 Гц), 570 мс, ещё громче.
//  «Мягкие» (soft) — прежние сигналы, те же ноты и затухание, поднята громкость:
//   soft-message.wav (660, 880 Гц), soft-mention.wav (660, 880, 1100 Гц);
//  «Колокольчик» (bell) — негармонические обертоны и долгий отзвук:
//   bell-message.wav — один удар, bell-mention.wav — два удара вверх.
// Громкость (замечание с Windows 2026-12-18): пик почти полный, обертоны, медленное затухание и
// частоты 1-3 кГц, где слух чувствительнее; tanh держит пик без жёсткого клиппинга.
// Формат: PCM 16 бит, моно, 22050 Гц.
//
// Usage: node scripts/gen-link-sounds.mjs [--check]

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const RATE = 22050;
const OUT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../packages/chat/src/sounds');

/** Один тон: основная частота и два обертона, атака 5 мс, затухание, мягкое ограничение. */
function tone(freq, ms, amp, drive) {
  const n = Math.round((RATE * ms) / 1000);
  const attack = Math.round(RATE * 0.005);
  const out = new Array(n);
  for (let i = 0; i < n; i++) {
    const t = i / RATE;
    const env = Math.min(1, i / attack) * Math.exp((-2.5 * i) / n);
    // Спад последних 8 мс до нуля: медленное затухание иначе щёлкает на стыке тонов.
    const rel = Math.min(1, (n - 1 - i) / (RATE * 0.008));
    const w = 2 * Math.PI * freq * t;
    const v = Math.sin(w) + 0.45 * Math.sin(2 * w) + 0.2 * Math.sin(3 * w);
    out[i] = (amp * Math.tanh(drive * env * rel * v)) / Math.tanh(drive * 1.5);
  }
  return out;
}

/** Мягкий тон первой версии: чистый синус, атака 5 мс, быстрое затухание. */
function softTone(freq, ms, amp) {
  const n = Math.round((RATE * ms) / 1000);
  const attack = Math.round(RATE * 0.005);
  return Array.from({ length: n }, (_, i) => {
    const env = Math.min(1, i / attack) * Math.exp((-6 * i) / n);
    return amp * env * Math.sin((2 * Math.PI * freq * i) / RATE);
  });
}

/** Удары колокольчика [частота, начало мс]: обертоны 1 / 2,76 / 5,4, верхние гаснут быстрее. */
function bell(strikes, ms, amp) {
  const n = Math.round((RATE * ms) / 1000);
  const out = new Array(n).fill(0);
  for (const [freq, at] of strikes) {
    const from = Math.round((RATE * at) / 1000);
    for (let i = from; i < n; i++) {
      const t = (i - from) / RATE;
      const w = 2 * Math.PI * freq * t;
      const v =
        Math.exp(-5 * t) * Math.sin(w) +
        0.5 * Math.exp(-9 * t) * Math.sin(2.76 * w) +
        0.25 * Math.exp(-16 * t) * Math.sin(5.4 * w);
      out[i] += Math.min(1, t / 0.003) * v;
    }
  }
  // Спад последних 60 мс до нуля: отзвук не обрывается щелчком.
  return out.map((v, i) => amp * Math.tanh(1.3 * v) * Math.min(1, (n - 1 - i) / (RATE * 0.06)));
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
  'message.wav': wav([...tone(880, 190, 0.85, 1.2), ...tone(1175, 190, 0.85, 1.2)]),
  'mention.wav': wav([
    ...tone(880, 190, 0.97, 2),
    ...tone(1175, 190, 0.97, 2),
    ...tone(1568, 190, 0.97, 2),
  ]),
  'soft-message.wav': wav([...softTone(660, 170, 0.95), ...softTone(880, 170, 0.95)]),
  'soft-mention.wav': wav([
    ...softTone(660, 180, 1.12),
    ...softTone(880, 180, 1.12),
    ...softTone(1100, 180, 1.12),
  ]),
  'bell-message.wav': wav(bell([[1047, 0]], 600, 0.9)),
  'bell-mention.wav': wav(
    bell(
      [
        [1047, 0],
        [1397, 220],
      ],
      880,
      0.98,
    ),
  ),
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
