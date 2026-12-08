#!/usr/bin/env node
// [check-chat-messages] Поведенческий гейт ленты открытой беседы (фаза 48, план 16; CHT-08, D-06,
// ADR 0003 §6-§7). Исполняет НАСТОЯЩИЕ merge.ts (и messages.svelte.ts) через _rune-harness.
// Данные — fixtures/chat-messages/cases.json (вымышленные).
//
// Кейсы политик:
//   [M1] слияние по id: больший rev побеждает, сортировка по seq;
//   [M2] эхо с тем же clientMsgId вытесняет временную запись (без дубля);
//   [M3] потолок: обрезка старых только у низа; maxRev/lowestSeq/highestSeq.
// Кейсы стора (messages.svelte.ts, host.call и WS заглушены):
//   [S1] открытие с непрочитанным: im_history aroundSeq = lastReadSeq + 1, readSeqAtOpen, hasOlder/
//        hasNewer с сервера, await завершается после загрузки;
//   [S2] без непрочитанного (в т.ч. остались только свои сообщения) — последняя страница;
//   [S3] loadOlder/loadNewer: beforeSeq/afterSeq, повтор в полёте — нет-оп, hasOlder=false — нет-оп;
//   [S4] im_changed: im_sync с rev и conversationIds=[id]; hasNewer=true дельту не пишет, сводку
//        обновляет; чужая беседа не синхронизируется; rev кадра не сравнивается;
//   [S5] reload заменяет окно; пустой reload не затирает;
//   [S6] потолок 500 у низа, hasOlder=true;
//   [S7] закрытие/смена беседы/смена пользователя очищают ленту, поздний ответ отбрасывается;
//   [S8] сетевая ошибка оставляет ленту и ставит error; [S9] ingestLocal сливает по clientMsgId.
//
// Usage: node scripts/check-chat-messages.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, until, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-messages]';
const MERGE_REL = '../../packages/chat/src/policies/merge.ts';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};

const conv = (id, lastSeq, lastReadSeq, unreadCount) => ({
  id,
  kind: 'dialog',
  title: null,
  lastSeq,
  lastReadSeq,
  readOnly: false,
  leftSeq: null,
  unreadCount,
  memberNames: ['Иванов И.И.', 'Петров П.П.'],
});
const seqs = (a, b, extra = {}) =>
  Array.from({ length: b - a + 1 }, (_, i) => msg({ id: a + i, seq: a + i, rev: 1, ...extra }));

const msg = (o) => ({
  conversationId: 1,
  kind: 'text',
  authorUserId: 2,
  clientMsgId: null,
  isOwn: false,
  bodyJson: '{}',
  bodyText: '',
  createdAtUtc: 0,
  ...o,
});

async function runCases(overrides) {
  const cases = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-messages/cases.json'), 'utf8'),
  );
  const H = { ws: new Set(), resync: new Set(), calls: [], handlers: {} };
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  hostMod.setChatHost({
    call: async (n, a) => {
      H.calls.push({ n, a });
      const h = H.handlers[n];
      if (!h) throw new Error('нет обработчика ' + n);
      return h(a);
    },
    userId: () => 1,
    now: () => 0,
  });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const cs = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const ms = await import(pkgUrl('chat', 'stores/messages.svelte.ts'));
  const mg = await import(pkgUrl('chat', 'policies/merge.ts'));
  const st = ms.chatMessages;

  const bad = [];
  const expect = (code, cond, msg_) => {
    if (!cond) bad.push(`[${code}] ${msg_}`);
  };

  for (const k of cases.merge) {
    const out = mg.mergeMessages(k.existing.map(msg), k.incoming.map(msg));
    const code = k.name.includes('clientMsgId') ? 'M2' : 'M1';
    expect(code, out.length === k.expect.length, `${k.name}: длина ${out.length}`);
    k.expect.forEach((e, i) => {
      for (const key of Object.keys(e)) {
        expect(code, out[i] && out[i][key] === e[key], `${k.name}: [${i}].${key}`);
      }
    });
  }
  for (const k of cases.trim) {
    const items = Array.from({ length: k.count }, (_, i) => msg({ id: i + 1, seq: i + 1, rev: 1 }));
    const r = mg.trimToCeiling(items, 500, k.atBottom);
    expect('M3', r.trimmedOlder === k.trimmed, `${k.name}: trimmedOlder ${r.trimmedOlder}`);
    expect('M3', r.items.length === k.len, `${k.name}: длина ${r.items.length}`);
    expect('M3', r.items[0].seq === k.firstSeq, `${k.name}: первый seq ${r.items[0].seq}`);
  }
  const some = [msg({ id: 4, seq: 8, rev: 2 }), msg({ id: 5, seq: 3, rev: 7 })];
  expect('M3', mg.maxRev(some) === 7, 'maxRev');
  expect('M3', mg.lowestSeq(some) === 3 && mg.highestSeq(some) === 8, 'lowestSeq/highestSeq');
  expect('M3', mg.lowestSeq([]) === null && mg.highestSeq([]) === null, 'пустое окно');

  // ---- стор ----
  const emit = (ev) => {
    for (const h of [...H.ws]) h(ev);
  };
  const callsOf = (n) => H.calls.filter((c) => c.n === n);
  const reset = () => {
    scoped.resetUserScoped();
    H.calls = [];
    H.handlers = {};
  };
  const page = (messages, hasOlder = false, hasNewer = false) => ({ messages, hasOlder, hasNewer });
  const syncRes = (conversation, messages, reload = false) => ({
    conversations: [{ conversation, messages, reload }],
  });

  // S1
  reset();
  cs.upsertConversation(conv(1, 20, 10, 3));
  H.handlers.im_history = () => page(seqs(1, 15), true, true);
  const ok1 = await ms.openConversation(1);
  expect('S1', ok1 === true, 'openConversation не вернул true');
  const h1 = callsOf('im_history');
  expect(
    'S1',
    h1.length === 1 && h1[0].a.aroundSeq === 11,
    `args: ${JSON.stringify(h1.map((c) => c.a))}`,
  );
  expect(
    'S1',
    h1[0].a.beforeSeq === undefined && h1[0].a.afterSeq === undefined,
    'лишние указатели',
  );
  expect('S1', st.readSeqAtOpen === 10, `readSeqAtOpen ${st.readSeqAtOpen}`);
  expect(
    'S1',
    st.items.length === 15 && st.hasOlder === true && st.hasNewer === true,
    'окно/флаги',
  );
  expect('S1', st.loading === false && st.conversationId === 1, 'loading/conversationId');

  // S2
  for (const [name, c] of [
    ['нет непрочитанного', conv(2, 20, 20, 0)],
    ['остались свои', conv(2, 20, 12, 0)],
  ]) {
    reset();
    cs.upsertConversation(c);
    H.handlers.im_history = () => page(seqs(6, 20), true, false);
    await ms.openConversation(2);
    const a = callsOf('im_history')[0].a;
    expect(
      'S2',
      a.aroundSeq === undefined && a.beforeSeq === undefined && a.afterSeq === undefined,
      `${name}: ${JSON.stringify(a)}`,
    );
    expect('S2', st.readSeqAtOpen === c.lastReadSeq, `${name}: readSeqAtOpen ${st.readSeqAtOpen}`);
    expect('S2', st.hasNewer === false, `${name}: hasNewer`);
  }

  // S3
  reset();
  cs.upsertConversation(conv(1, 40, 40, 0));
  H.handlers.im_history = () => page(seqs(21, 40), true, true);
  await ms.openConversation(1);
  let release;
  const gate = new Promise((r) => (release = r));
  H.handlers.im_history = async () => {
    await gate;
    return page(seqs(11, 20), false, true);
  };
  const p1 = ms.loadOlder();
  const p2 = ms.loadOlder();
  release();
  await Promise.all([p1, p2]);
  const older = callsOf('im_history').slice(1);
  expect('S3', older.length === 1, `loadOlder в полёте: запросов ${older.length}`);
  expect(
    'S3',
    older[0] && older[0].a.beforeSeq === 21,
    `beforeSeq ${older[0] && older[0].a.beforeSeq}`,
  );
  expect('S3', st.items.length === 30 && st.items[0].seq === 11, 'старая страница не слита');
  expect('S3', st.hasOlder === false, 'hasOlder не из ответа');
  const n0 = callsOf('im_history').length;
  await ms.loadOlder();
  expect('S3', callsOf('im_history').length === n0, 'loadOlder при hasOlder=false послал запрос');
  H.handlers.im_history = () => page(seqs(41, 45), false, false);
  await ms.loadNewer();
  const nw = callsOf('im_history').at(-1);
  expect('S3', nw.a.afterSeq === 40, `afterSeq ${nw.a.afterSeq}`);
  expect('S3', st.hasNewer === false && st.items.at(-1).seq === 45, 'loadNewer не слит');
  const n1 = callsOf('im_history').length;
  await ms.loadNewer();
  expect('S3', callsOf('im_history').length === n1, 'loadNewer при hasNewer=false послал запрос');

  // S4
  reset();
  cs.upsertConversation(conv(1, 30, 30, 0));
  H.handlers.im_history = () =>
    page([...seqs(1, 29), msg({ id: 30, seq: 30, rev: 4 })], false, false);
  await ms.openConversation(1);
  H.handlers.im_sync = () => syncRes({ ...conv(1, 32, 30, 2) }, seqs(31, 32, { rev: 5 }));
  emit({ type: 'im_changed', conversationId: 7, rev: 99 });
  await new Promise((r) => setTimeout(r, 60));
  expect('S4', callsOf('im_sync').length === 0, 'чужая беседа вызвала im_sync');
  emit({ type: 'im_changed', conversationId: 1, rev: 0 });
  await until(() => callsOf('im_sync').length > 0 && st.items.length === 32);
  const sy = callsOf('im_sync')[0];
  expect(
    'S4',
    sy &&
      JSON.stringify(sy.a) ===
        JSON.stringify({ cursors: [{ conversationId: 1, rev: 4 }], conversationIds: [1] }),
    `args: ${JSON.stringify(sy && sy.a)}`,
  );
  expect('S4', st.items.length === 32 && st.items.at(-1).seq === 32, 'дельта не дописана');
  // hasNewer = true: дельта не пишется, сводка обновляется
  reset();
  cs.upsertConversation(conv(1, 30, 5, 4));
  H.handlers.im_history = () => page(seqs(1, 10), false, true);
  await ms.openConversation(1);
  H.handlers.im_sync = () => syncRes({ ...conv(1, 33, 5, 5) }, seqs(31, 33));
  emit({ type: 'im_changed', conversationId: 1, rev: 1 });
  await until(() => cs.chatConversations.list.find((c) => c.id === 1).lastSeq === 33);
  expect('S4', st.items.length === 10, `при hasNewer=true лента выросла до ${st.items.length}`);
  expect(
    'S4',
    cs.chatConversations.list.find((c) => c.id === 1).lastSeq === 33,
    'сводка не обновлена',
  );

  // S5
  reset();
  cs.upsertConversation(conv(1, 300, 300, 0));
  H.handlers.im_history = () => page(seqs(1, 5), false, false);
  await ms.openConversation(1);
  H.handlers.im_sync = () => syncRes(conv(1, 300, 300, 0), seqs(251, 300), true);
  await ms.syncOpen();
  expect('S5', st.items.length === 50 && st.items[0].seq === 251, `reload: ${st.items.length}`);
  expect('S5', st.hasOlder === true && st.hasNewer === false, 'флаги после reload');
  H.handlers.im_sync = () => syncRes(conv(1, 300, 300, 0), [], true);
  await ms.syncOpen();
  expect('S5', st.items.length === 50, 'пустой reload затёр окно');

  // S6
  reset();
  cs.upsertConversation(conv(1, 500, 500, 0));
  H.handlers.im_history = () => page(seqs(1, 500), false, false);
  await ms.openConversation(1);
  st.atBottom = true;
  H.handlers.im_sync = () => syncRes(conv(1, 503, 500, 0), seqs(501, 503, { rev: 2 }));
  await ms.syncOpen();
  expect(
    'S6',
    st.items.length === 500 && st.items[0].seq === 4,
    `потолок: ${st.items.length}/${st.items[0].seq}`,
  );
  expect('S6', st.hasOlder === true, 'hasOlder не выставлен после обрезки');
  ms.setAtBottom(false);
  H.handlers.im_sync = () => syncRes(conv(1, 505, 500, 0), seqs(504, 505, { rev: 3 }));
  await ms.syncOpen();
  expect('S6', st.items.length === 502, `вне низа не должно обрезать: ${st.items.length}`);

  // S7
  reset();
  cs.upsertConversation(conv(1, 10, 10, 0));
  cs.upsertConversation(conv(2, 10, 10, 0));
  H.handlers.im_history = () => page(seqs(1, 10), false, false);
  await ms.openConversation(1);
  expect('S7', H.ws.size === 1 && H.resync.size === 1, `подписок ${H.ws.size}/${H.resync.size}`);
  ms.closeConversation();
  expect(
    'S7',
    st.items.length === 0 && st.conversationId === null && st.readSeqAtOpen === 0,
    'close не очистил',
  );
  expect('S7', H.ws.size === 0 && H.resync.size === 0, 'close не снял подписки');
  let late;
  H.handlers.im_history = (a) =>
    new Promise((res) => {
      if (a.conversationId === 1) late = () => res(page(seqs(1, 3), false, false));
      else res(page(seqs(100, 102), false, false));
    });
  const pa = ms.openConversation(1);
  const okB = await ms.openConversation(2);
  late();
  const okA = await pa;
  expect('S7', okB === true && okA === false, `open B ${okB}, поздний A ${okA}`);
  expect(
    'S7',
    st.conversationId === 2 && st.items.length === 3 && st.items[0].seq === 100,
    'ответ чужой беседы попал в ленту',
  );
  scoped.resetUserScoped();
  expect(
    'S7',
    st.items.length === 0 && st.conversationId === null,
    'смена пользователя не очистила ленту',
  );
  expect('S7', H.ws.size === 0, 'смена пользователя не сняла подписки');
  H.handlers.im_history = () =>
    new Promise((res) => {
      late = () => res(page(seqs(1, 3), false, false));
    });
  const pu = ms.openConversation(1);
  scoped.resetUserScoped();
  late();
  await pu;
  expect('S7', st.items.length === 0, 'запоздавший ответ прежнего пользователя попал в ленту');

  // S8
  reset();
  cs.upsertConversation(conv(1, 10, 10, 0));
  H.handlers.im_history = () => page(seqs(1, 10), false, false);
  await ms.openConversation(1);
  H.handlers.im_sync = () => {
    throw new TypeError('Failed to fetch');
  };
  await ms.syncOpen();
  expect(
    'S8',
    st.items.length === 10 && st.error === true,
    `items ${st.items.length}, error ${st.error}`,
  );
  H.handlers.im_sync = () => ({ conversations: 'мусор' });
  await ms.syncOpen();
  expect('S8', st.items.length === 10, 'битый ответ затёр ленту');
  H.handlers.im_history = () => {
    throw new TypeError('Failed to fetch');
  };
  const okE = await ms.openConversation(1);
  expect('S8', okE === false && st.error === true, 'ошибка открытия');

  // S9
  reset();
  cs.upsertConversation(conv(1, 10, 10, 0));
  H.handlers.im_history = () => page(seqs(1, 10), false, false);
  await ms.openConversation(1);
  ms.ingestLocal(msg({ id: -1, seq: 11, rev: 1, clientMsgId: 'c-ivanov-1', isOwn: true }));
  ms.ingestLocal(msg({ id: 77, seq: 11, rev: 1, clientMsgId: 'c-ivanov-1', isOwn: true }));
  expect(
    'S9',
    st.items.length === 11 && st.items.at(-1).id === 77,
    `ingestLocal: ${st.items.length}`,
  );
  reset();
  return bad;
}

const MS_REL = '../../packages/chat/src/stores/messages.svelte.ts';
const MUTANTS = [
  {
    name: 'побеждает меньший rev',
    file: MERGE_REL,
    from: 'if (!prev || m.rev >= prev.rev) byId.set(m.id, m);',
    to: 'if (!prev || m.rev <= prev.rev) byId.set(m.id, m);',
    expect: 'M1',
  },
  {
    name: 'дубль по clientMsgId',
    file: MERGE_REL,
    from: 'if (e.clientMsgId === m.clientMsgId && id !== m.id) byId.delete(id);',
    to: '',
    expect: 'M2',
  },
  {
    name: 'обрезка при atBottom=false',
    file: MERGE_REL,
    from: 'if (!atBottom || items.length <= ceiling)',
    to: 'if (items.length <= ceiling)',
    expect: 'M3',
  },
  {
    name: 'пропуск aroundSeq',
    file: MS_REL,
    from: 'args.aroundSeq = summary.lastReadSeq + 1;',
    to: 'void 0;',
    expect: 'S1',
  },
  {
    name: 'окно вокруг при unreadCount=0',
    file: MS_REL,
    from: 'summary && summary.unreadCount > 0',
    to: 'summary && summary.lastReadSeq < summary.lastSeq',
    expect: 'S2',
  },
  {
    name: 'повтор loadOlder в полёте',
    file: MS_REL,
    from: 'if (id === null || busy || chatMessages.loading) return;',
    to: 'if (id === null || chatMessages.loading) return;',
    expect: 'S3',
  },
  {
    name: 'sync без conversationIds',
    file: MS_REL,
    from: '        conversationIds: [id],\n',
    to: '',
    expect: 'S4',
  },
  {
    name: 'дельта дописывается при hasNewer',
    file: MS_REL,
    from: '} else if (!chatMessages.hasNewer && msgs.length > 0) {',
    to: '} else if (msgs.length > 0) {',
    expect: 'S4',
  },
  {
    name: 'reload игнорируется',
    file: MS_REL,
    from: 'if (entry.reload === true) {',
    to: 'if (entry.reload === 12345) {',
    expect: 'S5',
  },
  {
    name: 'нет пометки hasOlder после обрезки',
    file: MS_REL,
    from: 'if (t.trimmedOlder) chatMessages.hasOlder = true;',
    to: '',
    expect: 'S6',
  },
  {
    name: 'забыта проверка токена при открытии',
    file: MS_REL,
    from: '    if (mine !== token) return false;\n    if (!page) {',
    to: '    if (!page) {',
    expect: 'S7',
  },
  {
    name: 'пропуск сброса при смене пользователя',
    file: MS_REL,
    from: 'registerUserScopedReset(() => {\n  const wasOpen = offs.length > 0;\n  clear();',
    to: 'registerUserScopedReset(() => {\n  const wasOpen = offs.length > 0;',
    expect: 'S7',
  },
  {
    name: 'ошибка сети затирает ленту',
    file: MS_REL,
    from: '    chatMessages.error = true;\n  } finally {\n    if (mine === token) syncing = false;',
    to: '    chatMessages.items = [];\n    chatMessages.error = true;\n  } finally {\n    if (mine === token) syncing = false;',
    expect: 'S8',
  },
  {
    name: 'нет слияния по clientMsgId в ingestLocal',
    file: MS_REL,
    from: 'applyTrim(mergeMessages(chatMessages.items, [message]));',
    to: 'applyTrim([...chatMessages.items, message]);',
    expect: 'S9',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
