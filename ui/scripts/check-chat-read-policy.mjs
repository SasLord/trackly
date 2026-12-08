#!/usr/bin/env node
// [check-chat-read-policy] Гейт решения «прочитано» и пакетирования отметок
// (Phase 48, план 14, CHT-08, D-05; угрозы T-48-14-01 ложное «прочитано», T-48-14-02 шторм).
//
// Поведение (стенд _rune-harness, настоящий packages/chat/src/policies/readDecision.ts,
// данные — fixtures/chat-read/cases.json; таймеры и отправка поддельные, секунд не ждём):
//   [R1] readDecision: доля ≥ 0.6, удержание ≥ 300 мс, вкладка visible И окно в фокусе;
//   [R2] nextReadMark: только строго больше уже отправленного, назад не откатывает;
//   [R3] createReadBatcher: дебаунс 500 мс, максимум серии, без повторов, ошибка не двигает sent;
//        сетевая ошибка повторяется сама, уход из беседы отправляет накопленное (WR-04);
//   [R4] shownRatio: сообщение выше области ленты засчитывается по заполнению области (CR-05).
// Ограничение: логика без IntersectionObserver и DOM; реальную видимость сообщений в окне
// проверять в приложении.
//
// Usage: node scripts/check-chat-read-policy.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { setImmediate } from 'node:timers';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, PKGS, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-read-policy]';
const POL = path.join(PKGS, 'chat/src/policies');
const REL_R = '../../packages/chat/src/policies/readDecision.ts';
const flush = () => new Promise((r) => setImmediate(r));

async function scenario(mod, c) {
  let now = 0;
  let nextId = 1;
  const timers = new Map();
  const sends = [];
  let sendNo = 0;
  const b = mod.createReadBatcher({
    initialSent: c.initial,
    setTimer: (fn, ms) => {
      const id = nextId++;
      timers.set(id, { at: now + ms, fn });
      return id;
    },
    isRetryable: () => c.retry === true,
    clearTimer: (id) => timers.delete(id),
    send: async (seq) => {
      sends.push(seq);
      const fail = c.fails[sendNo++] === true;
      if (c.slow) await flush();
      if (fail) throw new Error('send failed');
    },
  });
  for (const [op, v] of c.steps) {
    if (op === 'mark') b.mark(v);
    else if (op !== 'adv') b[op]();
    else {
      now += v;
      for (const [id, t] of [...timers].sort((x, y) => x[1].at - y[1].at)) {
        if (t.at <= now) {
          timers.delete(id);
          t.fn();
        }
      }
      for (let i = 0; i < 5; i++) await flush();
    }
  }
  return sends;
}

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const mod = await import(pathToFileURL(path.join(POL, 'readDecision.ts')).href);
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-read/cases.json'), 'utf8'),
  );
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  for (const c of fx.decision)
    eq(
      'R1',
      `readDecision(${c.r}, ${c.d}, ${c.v}, ${c.f})`,
      mod.readDecision(c.r, c.d, c.v, c.f),
      c.want,
    );
  for (const c of fx.next)
    eq('R2', `nextReadMark(${c.max}, ${c.sent})`, mod.nextReadMark(c.max, c.sent), c.want);
  eq('R3', 'константы', [mod.READ_RATIO, mod.READ_DWELL_MS, mod.READ_DEBOUNCE_MS], [0.6, 300, 500]);
  for (const c of fx.batcher) eq('R3', c.name, await scenario(mod, c), c.want);
  for (const c of fx.shown) eq('R4', c.name, mod.shownRatio(...c.in), c.want);
  return bad;
}

const MUTANTS = [
  {
    name: 'порог видимости 0.6 -> 0.5',
    file: REL_R,
    from: 'export const READ_RATIO = 0.6;',
    to: 'export const READ_RATIO = 0.5;',
    expect: 'R1',
  },
  {
    name: 'фокус окна игнорируется',
    file: REL_R,
    from: '&& visible && focused;',
    to: '&& visible;',
    expect: 'R1',
  },
  {
    name: 'вкладка visible игнорируется',
    file: REL_R,
    from: '&& visible && focused;',
    to: '&& focused;',
    expect: 'R1',
  },
  {
    name: 'удержание 300 -> 200',
    file: REL_R,
    from: 'export const READ_DWELL_MS = 300;',
    to: 'export const READ_DWELL_MS = 200;',
    expect: 'R1',
  },
  {
    name: 'курсор откатывается назад',
    file: REL_R,
    from: 'return maxVisibleSeq > sentSeq ? maxVisibleSeq : null;',
    to: 'return maxVisibleSeq !== sentSeq ? maxVisibleSeq : null;',
    expect: 'R2',
  },
  {
    name: 'шлёт при равном значении',
    file: REL_R,
    from: 'return maxVisibleSeq > sentSeq ? maxVisibleSeq : null;',
    to: 'return maxVisibleSeq >= sentSeq ? maxVisibleSeq : null;',
    expect: 'R2',
  },
  {
    name: 'ошибка отправки двигает sent',
    file: REL_R,
    from: '      await opts.send(seq);\n      sent = seq;\n',
    to: '      sent = seq;\n      await opts.send(seq);\n',
    expect: 'R3',
  },
  {
    name: 'дебаунс 500 -> 0 (шторм)',
    file: REL_R,
    from: 'ms: number = READ_DEBOUNCE_MS',
    to: 'ms: number = 0',
    expect: 'R3',
  },
  {
    name: 'нет повтора после ошибки (WR-04)',
    file: REL_R,
    from: '        arm(READ_RETRY_MS);\n',
    to: '',
    expect: 'R3',
  },
  {
    name: 'уход из беседы теряет накопленное (WR-04)',
    file: REL_R,
    from: '      if (!inFlight) void fire();\n    },\n    cancel',
    to: '    },\n    cancel',
    expect: 'R3',
  },
  {
    name: 'доля только от сообщения (CR-05)',
    file: REL_R,
    from: 'Math.max(ofItem, ofViewport)',
    to: 'ofItem',
    expect: 'R4',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
