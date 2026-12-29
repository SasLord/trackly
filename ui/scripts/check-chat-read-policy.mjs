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
// События ветки (Фаза 56, план 22, D-04, D-09; T-56-22-01, T-56-22-02), настоящие readObserver,
// readTracker, threadEvents и messages на поддельных DOM и host.call:
//   [R5] номер события не попадает в курсор сообщений (событие 500), номер сообщения - в курсор
//        событий; правило то же: доля >= 0.6 и удержание 300 мс;
//   [R6] при неактивном окне onreadevents не зовётся; после возврата - один раз, с максимумом; назад
//        и повторно не идёт, уход из ветки отправляет просмотренное, смена пользователя - нет;
//   [R7] разделитель событий: первое чужое непрочитанное, при чтении стоит на месте, после фона
//        переставляется; события другой беседы не учитываются;
//   [R8] jumpToEvent: событие вне окна догружается страницами, окно меняется разом; сбой - false и
//        окно прежнее; ответ после смены беседы не применяется.
// Ограничение: логика без IntersectionObserver и DOM; реальную видимость сообщений в окне
// проверять в приложении.
//
// Usage: node scripts/check-chat-read-policy.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { setImmediate } from 'node:timers';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, pkgUrl, PKGS, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-read-policy]';
const POL = path.join(PKGS, 'chat/src/policies');
const REL_R = '../../packages/chat/src/policies/readDecision.ts';
const TRK = '../../packages/chat/src/stores/readTracker.svelte.ts';
const OBS = '../../packages/chat/src/readObserver.ts';
const EVT = '../../packages/chat/src/stores/threadEvents.svelte.ts';
const MSG = '../../packages/chat/src/stores/messages.svelte.ts';
const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent() { return () => {}; }
  export function onWsResync() { return () => {}; }`,
};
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

const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const message = (conversationId, seq) => ({
  id: conversationId * 1000 + seq,
  conversationId,
  seq,
  rev: seq,
  kind: 'text',
  authorUserId: 2,
  clientMsgId: null,
  isOwn: false,
  bodyJson: '{}',
  bodyText: 'Текст',
  createdAtUtc: 1000 + seq * 10,
});
const event = (auditId, atUtc, own = false) => ({ key: `evt:${auditId}`, auditId, atUtc, own });

/** Прочтение событий: наблюдатель, трекер, переход. */
async function eventCases(eq) {
  const H = { fail: false, history: null, calls: [] };
  const host = await import(pkgUrl('chat', 'host.ts'));
  host.setChatHost({
    userId: () => 1,
    now: () => 0,
    call: async (n, a) => {
      H.calls.push({ n, a });
      if (n === 'im_history') return H.history(a);
      if (n === 'im_sync') return { conversations: [] };
      return { id: a.conversationId, kind: 'request', lastReadSeq: a.upToSeq, unreadCount: 0 };
    },
  });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const ms = await import(pkgUrl('chat', 'stores/messages.svelte.ts'));
  const te = await import(pkgUrl('chat', 'stores/threadEvents.svelte.ts'));
  const t = await import(pkgUrl('chat', 'stores/readTracker.svelte.ts'));
  const ro = await import(pkgUrl('chat', 'readObserver.ts'));
  const R = t.chatRead;
  const FG = { visible: true, focused: true };
  const BG = { visible: true, focused: false };
  const reads = [];
  const onreadevents = (id) => void reads.push(id);
  const open = (events, readAuditId, fg = FG) => {
    reads.length = 0;
    H.calls.length = 0;
    te.clearThreadEvents();
    te.setThreadEvents(50, events, readAuditId);
    ms.chatMessages.items = [1, 2, 3].map((s) => message(50, s));
    t.setForeground(fg);
    t.startTracking(50, 1, { onreadevents });
  };
  const list = [event(490, 1005), event(500, 1015), event(510, 1025), event(520, 1026, true)];

  // R5: поддельный DOM, строки сообщения 2 и события 500.
  let ioCb;
  const noop = () => {};
  globalThis.HTMLElement = class {};
  globalThis.IntersectionObserver = class {
    constructor(cb) {
      ioCb = cb;
    }
    observe() {}
    disconnect() {}
  };
  globalThis.MutationObserver = class {
    observe() {}
    disconnect() {}
  };
  globalThis.document = {
    visibilityState: 'visible',
    hasFocus: () => true,
    addEventListener: noop,
    removeEventListener: noop,
  };
  globalThis.window = { addEventListener: noop, removeEventListener: noop };
  const node = (dataset, height) => {
    const el = new globalThis.HTMLElement();
    el.dataset = dataset;
    el.getBoundingClientRect = () => ({ top: 0, height, bottom: height });
    return el;
  };
  const show = (el, px) =>
    ioCb([
      {
        target: el,
        isIntersecting: px > 0,
        intersectionRect: { height: px },
        boundingClientRect: { height: el.getBoundingClientRect().height },
      },
    ]);
  const root = node({}, 500);
  root.clientHeight = 500;
  root.querySelectorAll = () => [];
  open(list, 0);
  let clock = 0;
  const detach = ro.attachReadObserver(root, t.readTrackerApi, { tickMs: 5, now: () => clock });
  const eventRow = node({ auditId: '500' }, 20);
  const messageRow = node({ seq: '2' }, 20);
  show(eventRow, 5);
  await wait(30);
  clock = 1000;
  await wait(30);
  eq('R5', 'событие видно на четверть', R.maxVisibleAuditId, 0);
  show(eventRow, 20);
  await wait(30);
  clock = 1200;
  await wait(30);
  eq('R5', 'событие 500 до 300 мс', R.maxVisibleAuditId, 0);
  clock = 1400;
  await wait(30);
  eq('R5', 'событие 500 просмотрено', R.maxVisibleAuditId, 500);
  eq('R5', 'курсор сообщений на месте', R.maxVisibleSeq, 1);
  show(messageRow, 20);
  await wait(30);
  clock = 2000;
  await wait(30);
  eq('R5', 'сообщение 2 просмотрено', [R.maxVisibleSeq, R.maxVisibleAuditId], [2, 500]);
  await wait(650);
  const marks = () => H.calls.filter((c) => c.n === 'im_mark_read').map((c) => c.a.upToSeq);
  eq('R5', 'серверу ушло', [marks(), reads], [[2], [500]]);
  detach();
  t.stopTracking();

  // R6
  open(list, 0, BG);
  t.noteEventVisible(500, 1, 0);
  t.noteEventVisible(510, 1, 0);
  t.evaluate(5000);
  await wait(650);
  eq('R6', 'неактивное окно', reads, []);
  t.setForeground(FG);
  t.evaluate(5100);
  t.evaluate(5500);
  await wait(650);
  eq('R6', 'окно активировано', reads, [510]);
  t.noteEventVisible(490, 1, 6000);
  t.noteEventVisible(510, 1, 6000);
  t.evaluate(7000);
  await wait(650);
  eq('R6', 'назад и повторно не идёт', reads, [510]);
  t.noteEventVisible(520, 1, 8000);
  t.noteEventVisible(530, 1, 8000);
  t.noteEventHidden(530);
  t.evaluate(8400);
  t.stopTracking();
  eq('R6', 'уход из ветки; ушедшее с экрана не читается', reads, [510, 520]);
  open(list, 0);
  t.noteEventVisible(500, 1, 0);
  t.evaluate(400);
  scoped.resetUserScoped();
  await wait(650);
  eq('R6', 'смена пользователя', [reads, te.threadEvents.items], [[], []]);

  // R7
  open(list, 490);
  eq('R7', 'первое непрочитанное', R.dividerAuditId, 500);
  t.noteEventVisible(510, 1, 0);
  t.evaluate(400);
  eq('R7', 'при чтении на месте', R.dividerAuditId, 500);
  t.setForeground(BG);
  t.setForeground(FG);
  eq('R7', 'возврат без новых', R.dividerAuditId, 500);
  t.setForeground(BG);
  te.setThreadEvents(50, [...list, event(530, 1040)], 400);
  eq('R7', 'курсор сервера назад не идёт', te.threadEvents.readAuditId, 490);
  t.setForeground(FG);
  eq('R7', 'возврат с новым событием', [R.dividerAuditId, R.dividerSeq], [530, 2]);
  t.stopTracking();
  te.setThreadEvents(51, list, 0);
  t.startTracking(50, 1, { onreadevents });
  eq('R7', 'события другой беседы', R.dividerAuditId, null);
  t.stopTracking();

  // R8: 60 сообщений страницами по 10, открыты 31-40.
  const page = (from, to) => ({
    messages: Array.from({ length: to - from + 1 }, (_, i) => message(50, from + i)),
    hasOlder: from > 1,
    hasNewer: to < 60,
  });
  const pages = (a) => {
    if (a.beforeSeq !== undefined) return page(Math.max(1, a.beforeSeq - 10), a.beforeSeq - 1);
    if (a.afterSeq !== undefined) return page(a.afterSeq + 1, Math.min(60, a.afterSeq + 10));
    return page(31, 40);
  };
  const M = ms.chatMessages;
  const span = () => [M.items[0]?.seq, M.items.at(-1)?.seq, M.items.length, M.hasOlder, M.hasNewer];
  // Время события: сразу после сообщения 15, 35 и 55.
  const jumps = [event(601, 1155), event(602, 1355), event(603, 1555)];
  const start = async () => {
    te.clearThreadEvents();
    te.setThreadEvents(50, jumps, 0);
    H.history = pages;
    await ms.openConversation(50);
    H.calls.length = 0;
  };
  const opened = [31, 40, 10, true, true];
  await start();
  eq('R8', 'в окне', [await te.jumpToEvent('evt:602'), span(), H.calls.length], [true, opened, 0]);
  eq('R8', 'просьба ленте', te.threadEvents.focusReq?.key, 'evt:602');
  eq(
    'R8',
    'выше окна',
    [await te.jumpToEvent('evt:601'), span()],
    [true, [11, 40, 30, true, true]],
  );
  eq(
    'R8',
    'ниже окна',
    [await te.jumpToEvent('evt:603'), span()],
    [true, [11, 60, 50, true, false]],
  );
  eq('R8', 'хвост помечен догруженным', M.extendedSeq, 60);
  eq('R8', 'нет такого события', await te.jumpToEvent('evt:999'), false);
  await start();
  let n = 0;
  H.history = (a) => {
    n += 1;
    if (n === 2) throw new Error('boom');
    return pages(a);
  };
  eq('R8', 'сбой второй страницы', [await te.jumpToEvent('evt:601'), span()], [false, opened]);
  eq('R8', 'после сбоя просьбы нет', te.threadEvents.focusReq, null);
  await start();
  let release;
  const gate = new Promise((r) => (release = r));
  H.history = async (a) => {
    await gate;
    return pages(a);
  };
  const late = te.jumpToEvent('evt:601');
  ms.closeConversation();
  release();
  eq('R8', 'беседу закрыли', [await late, M.items.length], [false, 0]);
  scoped.resetUserScoped();
}

async function runCases(overrides) {
  installHarness({ stubs: STUBS, overrides });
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
  await eventCases(eq);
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
  {
    name: 'номер события принят за seq (T-56-22-01)',
    file: OBS,
    from: 'track: seq !== undefined ? messages : events, id',
    to: 'track: messages, id',
    expect: 'R5',
  },
  {
    name: 'удержание события копится при малой доле',
    file: TRK,
    from: 'since: ratio >= READ_RATIO ? start : null });',
    to: 'since: start });',
    expect: 'R5',
  },
  {
    name: 'удержание события копится в фоне',
    file: TRK,
    edits: [
      ['(chatRead.foreground ? nowMs : null);\n  eventCandidates', 'nowMs;\n  eventCandidates'],
      ['  for (const c of eventCandidates.values()) c.since = null;\n', ''],
      ['return readDecision(c.ratio, dwell, visibleFlag, focusedFlag);', 'return dwell >= 300;'],
    ],
    expect: 'R6',
  },
  {
    name: 'запрос на каждое событие (T-56-22-02)',
    file: TRK,
    from: '  eventBatcher?.mark(max);\n',
    to: '  for (const e of eventsOf(chatRead.conversationId)) eventBatcher?.mark(e.auditId ?? 0);\n  eventBatcher?.retryNow();\n',
    expect: 'R6',
  },
  {
    name: 'уход из ветки теряет просмотренные события',
    file: TRK,
    from: '  if (flush) eventBatcher?.flush();',
    to: '  if (flush) eventBatcher?.cancel();',
    expect: 'R6',
  },
  {
    name: 'смена пользователя не отбрасывает просмотренное',
    file: TRK,
    from: '  else eventBatcher?.cancel();',
    to: '  else eventBatcher?.flush();',
    expect: 'R6',
  },
  {
    name: 'ушедшее с экрана событие читается',
    file: TRK,
    from: 'export function noteEventHidden(auditId: number): void {\n  eventCandidates.delete(auditId);',
    to: 'export function noteEventHidden(auditId: number): void {\n  void auditId;',
    expect: 'R6',
  },
  {
    name: 'после фона новое событие не переставляет разделитель',
    file: TRK,
    from: '      events.some((e) => isUnreadEvent(e, auditAtHide));',
    to: '      events.length < 0;',
    expect: 'R7',
  },
  {
    name: 'курсор событий откатывается',
    file: EVT,
    from: 'Math.max(threadEvents.readAuditId, readAuditId)',
    to: 'readAuditId',
    expect: 'R7',
  },
  {
    name: 'события не привязаны к беседе',
    file: EVT,
    from: 'conversationId !== null && threadEvents.conversationId === conversationId',
    to: 'conversationId !== null',
    expect: 'R7',
  },
  {
    name: 'событие вне окна не догружается',
    file: EVT,
    from: '  if (!(await extendToTime(event.atUtc))) return false;\n',
    to: '',
    expect: 'R8',
  },
  {
    name: 'догружается только одна страница',
    file: MSG,
    from: '      (got.length === 0 || !reached(got, { hasOlder: older && more, hasNewer: !older && more }))',
    to: '      got.length === 0',
    expect: 'R8',
  },
  {
    name: 'страницы вливаются по одной: сбой меняет окно',
    file: MSG,
    from: '      got = mergeMessages(got, res.messages);\n',
    to: '      got = mergeMessages(got, res.messages);\n      chatMessages.items = mergeMessages(chatMessages.items, got);\n',
    expect: 'R8',
  },
  {
    name: 'ответ прежней беседы применяется',
    file: MSG,
    edits: [
      [
        'if (mine !== token || g !== gen || !res) return false;\n      got',
        'if (!res) return false;\n      got',
      ],
      [
        '  if (now === null || (older ? now > start : now < start)) return false;\n',
        '  if (now === -1) return false;\n',
      ],
    ],
    expect: 'R8',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
