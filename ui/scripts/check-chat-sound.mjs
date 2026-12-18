#!/usr/bin/env node
// [check-chat-sound] Гейт звуков уведомлений Link (Phase 51, план 07; D-25/D-26/D-27).
//
//   [S1] WAV всех наборов: RIFF/WAVE, PCM 16 бит, моно; длина и размер < 50 КБ; не тише
//        -20 dBFS RMS (замечание «слишком тихие»);
//   [S2] детерминизм: scripts/gen-link-sounds.mjs --check;
//   [S4] набор звуков: играет выбранный, неизвестный — умолчание, запасному пути уходит он же;
//   [S3] поведение проигрывателя (настоящий soundPlayer.ts в стенде): enabled, антидребезг 3 с,
//        «зовут» не гасится ранним обычным, предпросмотр без антидребезга, без URL — тишина,
//        запасной нативный путь при отказе play() (один раз; не при enabled=false/антидребезге).
// Мутации: удалено enabled; ПЕРЕСТАВЛЕН антидребезг после play; удалён вызов запасного пути;
// удалено enabled у предпросмотра.
// Ограничение: сам звук слышен только в приложении; здесь — логика и формат файлов.
//
// Usage: node scripts/check-chat-sound.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { spawnSync } from 'node:child_process';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, PKGS, SRC, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-sound]';
const PLAYER = path.join(PKGS, 'chat/src/soundPlayer.ts');
const REL = '../../packages/chat/src/soundPlayer.ts';
const SOUNDS = path.join(PKGS, 'chat/src/sounds');
const GEN = path.resolve(UI, '..', 'scripts/gen-link-sounds.mjs');

function wavInfo(buf) {
  if (buf.toString('ascii', 0, 4) !== 'RIFF' || buf.toString('ascii', 8, 12) !== 'WAVE')
    return null;
  const fmt = buf.readUInt16LE(20);
  const ch = buf.readUInt16LE(22);
  const rate = buf.readUInt32LE(24);
  const bits = buf.readUInt16LE(34);
  const dataLen = buf.readUInt32LE(40);
  return { fmt, ch, rate, bits, seconds: dataLen / (rate * ch * (bits / 8)) };
}

function rmsDb(buf) {
  let sum = 0;
  let n = 0;
  for (let i = 44; i + 1 < buf.length; i += 2, n++) sum += (buf.readInt16LE(i) / 32768) ** 2;
  return 10 * Math.log10(sum / n);
}

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };

  for (const [name, maxSec] of [
    ['message.wav', 0.4],
    ['mention.wav', 0.6],
    ['soft-message.wav', 0.4],
    ['soft-mention.wav', 0.6],
    ['bell-message.wav', 0.65],
    ['bell-mention.wav', 0.9],
  ]) {
    const buf = fs.readFileSync(path.join(SOUNDS, name));
    const w = wavInfo(buf);
    if (!w) {
      bad.push(`[S1] ${name}: не RIFF/WAVE`);
      continue;
    }
    if (w.fmt !== 1 || w.bits !== 16 || w.ch !== 1) bad.push(`[S1] ${name}: не PCM16 моно`);
    if (w.seconds > maxSec) bad.push(`[S1] ${name}: ${w.seconds} с > ${maxSec} с`);
    const rms = rmsDb(buf);
    if (rms < -20) bad.push(`[S1] ${name}: тихо, ${rms.toFixed(1)} dBFS RMS`);
    if (buf.length >= 50 * 1024) bad.push(`[S1] ${name}: ${buf.length} байт ≥ 50 КБ`);
  }

  const gen = spawnSync(process.execPath, [GEN, '--check'], { encoding: 'utf8' });
  if (gen.status !== 0) bad.push(`[S2] файлы расходятся с генератором: ${gen.stderr.trim()}`);

  const load = async (tag) => import(pathToFileURL(PLAYER).href + `?${tag}`);
  const urls = {
    bright: { normal: 'n.wav', call: 'c.wav' },
    bell: { normal: 'bn.wav', call: 'bc.wav' },
  };
  const rec = (opts = {}) => {
    const played = [];
    const createAudio = (url) => ({
      play: () => {
        played.push(url);
        if (opts.reject) return Promise.reject(new Error('NotAllowedError'));
        return Promise.resolve();
      },
    });
    return { played, createAudio };
  };

  {
    // Антидребезг и «зовут».
    const p = await load('a');
    p.setSoundUrls(urls);
    const r = rec();
    const go = (kind, now) =>
      p.playNotifySound(kind, { enabled: true, now, createAudio: r.createAudio });
    const out = [
      await go('normal', 10000),
      await go('normal', 11000),
      await go('call', 12000),
      await go('normal', 13000),
      await go('normal', 16000),
    ];
    eq(
      'S3',
      'антидребезг',
      [out, r.played],
      [
        [true, false, true, false, true],
        ['n.wav', 'c.wav', 'n.wav'],
      ],
    );
  }
  {
    const p = await load('b');
    p.setSoundUrls(urls);
    const r = rec();
    const res = await p.playNotifySound('normal', {
      enabled: false,
      now: 1,
      createAudio: r.createAudio,
    });
    eq('S3', 'выключено — тишина', [res, r.played], [false, []]);
    // выключенный не расходует интервал
    const res2 = await p.playNotifySound('normal', {
      enabled: true,
      now: 2,
      createAudio: r.createAudio,
    });
    eq('S3', 'выключенный не занимает интервал', [res2, r.played], [true, ['n.wav']]);
  }
  {
    const p = await load('c');
    const r = rec();
    const res = await p.playNotifySound('call', {
      enabled: true,
      now: 1,
      createAudio: r.createAudio,
    });
    eq('S3', 'без URL — тишина', [res, r.played], [false, []]);
    const pv = await p.previewSound('call', { enabled: true, createAudio: r.createAudio });
    eq('S3', 'предпросмотр без URL', [pv, r.played], [false, []]);
  }
  {
    const p = await load('d');
    p.setSoundUrls(urls);
    const r = rec();
    const a = await p.previewSound('normal', { enabled: true, createAudio: r.createAudio });
    const b = await p.previewSound('normal', { enabled: true, createAudio: r.createAudio });
    const c = await p.previewSound('normal', { enabled: false, createAudio: r.createAudio });
    eq('S3', 'предпросмотр', [a, b, c, r.played], [true, true, false, ['n.wav', 'n.wav']]);
  }
  {
    // Запасной путь.
    const p = await load('e');
    p.setSoundUrls(urls);
    const calls = [];
    p.setNativeFallback(async (kind) => {
      calls.push(kind);
      return true;
    });
    const r = rec({ reject: true });
    const res = await p.playNotifySound('call', {
      enabled: true,
      now: 100000,
      createAudio: r.createAudio,
    });
    eq('S3', 'запасной при отказе play', [res, calls], [true, ['call']]);
    const again = await p.playNotifySound('call', {
      enabled: true,
      now: 100500,
      createAudio: r.createAudio,
    });
    eq('S3', 'запасной не обходит антидребезг', [again, calls], [false, ['call']]);
    const off = await p.playNotifySound('normal', {
      enabled: false,
      now: 200000,
      createAudio: r.createAudio,
    });
    eq('S3', 'запасной не обходит enabled', [off, calls], [false, ['call']]);
    const pv = await p.previewSound('normal', { enabled: true, createAudio: r.createAudio });
    eq('S3', 'запасной в предпросмотре', [pv, calls], [true, ['call', 'normal']]);
    p.setNativeFallback(() => {
      throw new Error('нативная ошибка');
    });
    let thrown = false;
    let res2;
    try {
      res2 = await p.playNotifySound('call', {
        enabled: true,
        now: 300000,
        createAudio: r.createAudio,
      });
    } catch {
      thrown = true;
    }
    eq('S3', 'ошибка запасного глотается', [thrown, res2], [false, false]);
    p.setNativeFallback(null);
    let thrown2 = false;
    let res3;
    try {
      res3 = await p.playNotifySound('call', {
        enabled: true,
        now: 400000,
        createAudio: r.createAudio,
      });
    } catch {
      thrown2 = true;
    }
    eq('S3', 'без запасного — false без исключения', [thrown2, res3], [false, false]);
  }

  {
    // Набор звуков: выбранный, неизвестный плееру — умолчание, запасному пути уходит тот же набор.
    const p = await load('f');
    p.setSoundUrls(urls);
    const r = rec();
    const play = (set, now) =>
      p.playNotifySound('call', { enabled: true, set, now, createAudio: r.createAudio });
    await play('bell', 10000);
    await play('soft', 20000);
    await play(undefined, 30000);
    await p.previewSound('normal', { enabled: true, set: 'bell', createAudio: r.createAudio });
    eq('S4', 'набор звуков', r.played, ['bc.wav', 'c.wav', 'c.wav', 'bn.wav']);
    const got = [];
    p.setNativeFallback((kind, set) => {
      got.push([kind, set]);
      return true;
    });
    const bad2 = rec({ reject: true });
    const o = { enabled: true, set: 'bell', createAudio: bad2.createAudio };
    await p.previewSound('normal', o);
    await p.playNotifySound('call', { ...o, now: 40000 });
    eq('S4', 'набор уходит запасному пути', got, [
      ['normal', 'bell'],
      ['call', 'bell'],
    ]);
  }

  // Якоря мутаций уникальны.
  for (const [file, edits] of Object.entries(overrides)) {
    const src = fs.readFileSync(path.resolve(SRC, path.relative(SRC, file)), 'utf8');
    for (const [from] of edits) {
      const n = src.split(from).length - 1;
      if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз: ${from}`);
    }
  }
  return bad;
}

const THROTTLE =
  '  const r = nextSound(state, kind, opts.now ?? Date.now());\n  if (!r.play) return false;\n  state = r.state;\n';

const MUTANTS = [
  {
    name: 'набор звуков не учитывается',
    file: REL,
    from: 'urls?.[set] ?? urls?.[DEFAULT_SOUND_SET]',
    to: 'urls?.[DEFAULT_SOUND_SET]',
    expect: 'S4',
  },
  {
    name: 'удалено S-ENABLED',
    file: REL,
    from: '  // [S-ENABLED]\n  if (!opts.enabled) return false;\n',
    to: '',
    expect: 'S3',
  },
  {
    name: 'перестановка: антидребезг после play',
    file: REL,
    edits: [
      [THROTTLE, ''],
      [
        '  return attempt(kind, set, url, opts.createAudio ?? defaultAudio);\n}\n\n/** Кнопки',
        '  const ok = await attempt(kind, set, url, opts.createAudio ?? defaultAudio);\n  const r = nextSound(state, kind, opts.now ?? Date.now());\n  if (r.play) state = r.state;\n  return ok;\n}\n\n/** Кнопки',
      ],
    ],
    expect: 'S3',
  },
  {
    name: 'удалён вызов запасного пути',
    file: REL,
    from: '    return runFallback(kind, set);\n',
    to: '    return false;\n',
    expect: 'S3',
  },
  {
    name: 'удалено S-PREVIEW-ENABLED',
    file: REL,
    from: '  // [S-PREVIEW-ENABLED]\n  if (!opts.enabled) return false;\n',
    to: '',
    expect: 'S3',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
