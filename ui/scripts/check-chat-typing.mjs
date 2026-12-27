#!/usr/bin/env node
// [check-chat-typing] Гейт набора сообщения (Фаза 55.2, план 06; ONL-02, ONL-04, D-14..D-20).
// Исполняет НАСТОЯЩИЕ policies/typingLine.ts, stores/realtime.svelte.ts и потребителей кадров
// через _rune-harness; заглушены только @trackly/transport/ws и host.call. Данные -
// fixtures/chat-typing/cases.json (вымышленные).
//
//   [T1] shortName по таблице UI-SPEC §3.5;
//   [T2] typingLine: личная и комната, склонение, «и ещё N», пусто - null (D-19, D-20);
//   [T3] parseImFrame: im_presence, im_typing, ws_lost; битые поля;
//   [T4] кадры набора, присутствия и обрыва не перечитывают список бесед и пометки упоминаний.
//   [T5] стор набора: TTL 6 с от последнего кадра (не раньше), stop сразу, порядок по началу;
//   [T6] стор набора: ws_lost и ресинк гасят всё; смена пользователя и остановка очищают.
// Ограничение: рантайм WebView не проверяется (UNVERIFIED до живой проверки).
//
// Usage: node scripts/check-chat-typing.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, UI } from './_rune-harness.mjs';
import { installFakeClock } from './_fake-clock.mjs';

const TAG = '[check-chat-typing]';
const CHAT = '../../packages/chat/src';
const LINE = `${CHAT}/policies/typingLine.ts`;
const RT = `${CHAT}/stores/realtime.svelte.ts`;
const TYPING = `${CHAT}/stores/typing.svelte.ts`;
const CONVS = `${CHAT}/stores/conversations.svelte.ts`;
const NOTICE = `${CHAT}/stores/mentionNotice.svelte.ts`;

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function runCases(overrides) {
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-typing/cases.json'), 'utf8'),
  );
  const H = { ws: new Set(), resync: new Set(), calls: [] };
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  hostMod.setChatHost({
    call: async (n, a) => {
      H.calls.push({ n, a });
      if (n === 'im_list') return { conversations: [] };
      if (n === 'im_mention_notices') return { notices: [] };
      return {};
    },
    userId: () => 1,
    now: () => 0,
  });
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const emit = (ev) => {
    for (const h of [...H.ws]) h(ev);
  };
  const count = (n) => H.calls.filter((c) => c.n === n).length;

  const line = await import(pkgUrl('chat', 'policies/typingLine.ts'));
  for (const c of fx.shortName) eq('T1', `«${c.name}»`, line.shortName(c.name), c.want);
  for (const c of fx.typingLine) eq('T2', c.name, line.typingLine(c.entries, c.isRoom), c.want);

  const rt = await import(pkgUrl('chat', 'stores/realtime.svelte.ts'));
  for (const c of fx.frames) eq('T3', c.name, rt.parseImFrame(c.frame), c.want);

  const convs = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const notice = await import(pkgUrl('chat', 'stores/mentionNotice.svelte.ts'));
  const stop = convs.startChatConversations();
  const unwatch = notice.watchMentionNotices(7);
  await sleep(50);
  H.calls = [];
  for (const c of fx.frames) if (c.want) emit(c.frame);
  await sleep(700);
  eq('T4', 'im_list после кадров набора и присутствия', count('im_list'), 0);
  eq('T4', 'im_mention_notices после кадров набора и присутствия', count('im_mention_notices'), 0);
  // Контроль против вакуума: сигнал беседы те же вызовы делает.
  emit({ type: 'im_changed', conversationId: 7, rev: 1 });
  await sleep(700);
  eq('T4', 'контроль im_list', count('im_list'), 1);
  eq('T4', 'контроль im_mention_notices', count('im_mention_notices'), 1);
  unwatch();
  stop();

  // ---- приём набора ----
  const clock = installFakeClock();
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const ty = await import(pkgUrl('chat', 'stores/typing.svelte.ts'));
  const ids = (c = 7) => ty.typingEntries(c).map((e) => e.userId);
  const sig = (userId, state = 'typing', conversationId = 7) =>
    emit({ type: 'im_typing', conversationId, userId, userName: 'Иванов И.И.', state });

  const stopTyping = ty.startChatTyping();
  sig(2);
  await clock.advance(5999);
  eq('T5', 'за 1 мс до TTL', ids(), [2]);
  await clock.advance(1);
  eq('T5', 'на 6 с', ids(), []);
  sig(2);
  await clock.advance(4000);
  sig(2);
  await clock.advance(5999);
  eq('T5', 'TTL считается от последнего кадра', ids(), [2]);
  sig(2, 'stop');
  eq('T5', 'stop гасит сразу', ids(), []);
  sig(2);
  sig(3);
  sig(4);
  sig(2, 'sticker');
  eq('T5', 'повтор не меняет позицию', ids(), [2, 3, 4]);
  eq('T5', 'повтор меняет состояние', ty.typingEntries(7)[0]?.state, 'sticker');
  sig(3, 'stop');
  eq('T5', 'порядок после ухода среднего', ids(), [2, 4]);
  sig(3);
  eq('T5', 'вернувшийся встаёт в конец', ids(), [2, 4, 3]);
  sig(5, 'typing', 8);
  eq('T5', 'беседы не смешиваются', [ids(7), ids(8)], [[2, 4, 3], [5]]);

  emit({ type: 'ws_lost' });
  eq('T6', 'ws_lost', [ids(7), ids(8)], [[], []]);
  sig(2);
  for (const h of [...H.resync]) h();
  eq('T6', 'ресинк', ids(), []);
  sig(2);
  scoped.resetUserScoped();
  eq('T6', 'смена пользователя', ids(), []);
  const stopSecond = ty.startChatTyping();
  stopSecond();
  stopSecond();
  sig(2);
  eq('T6', 'повторная остановка не снимает чужую подписку', ids(), [2]);
  stopTyping();
  eq('T6', 'остановка очищает', ids(), []);
  sig(2);
  eq('T6', 'после остановки кадры не принимаются', ids(), []);

  return bad;
}

const MUTANTS = [
  {
    name: 'короткое имя без инициала',
    file: LINE,
    from: 'return second ? `${first} ${[...second][0]}.` : first;',
    to: 'return first;',
    expect: 'T1',
  },
  {
    name: 'в личной беседе стикер не различается',
    file: LINE,
    from: "verb: last.state === 'sticker' ? 'выбирает стикер' : 'печатает'",
    to: "verb: 'печатает'",
    expect: 'T2',
  },
  {
    name: 'трое и больше перечисляются как двое',
    file: LINE,
    from: 'if (names.length === 2)',
    to: 'if (names.length >= 2)',
    expect: 'T2',
  },
  {
    name: 'неизвестное состояние набора проходит',
    file: RT,
    from: "if (s !== 'typing' && s !== 'sticker' && s !== 'stop') return null;",
    to: '',
    expect: 'T3',
  },
  {
    name: 'ws_lost не разбирается',
    file: RT,
    from: "if (r.type === 'ws_lost') return { type: 'ws_lost' };",
    to: '',
    expect: 'T3',
  },
  {
    name: 'пометки перечитываются на кадр набора',
    file: NOTICE,
    from: 'if (!relevant) return;',
    to: "if (f.type === 'im_state_changed' && f.scope !== 'mention_notice') return;",
    expect: 'T4',
  },
  {
    name: 'список бесед перечитывается на кадр набора',
    file: CONVS,
    from: "if (frame.type !== 'im_state_changed') return;",
    to: "if (frame.type !== 'im_state_changed') {\n    scheduleRefresh();\n    return;\n  }",
    expect: 'T4',
  },
  {
    name: 'без TTL',
    file: TYPING,
    from: 'setTimeout(() => remove(conversationId, userId), TYPING_TTL_MS),',
    to: '0 as never,',
    expect: 'T5',
  },
  {
    name: 'TTL 5 с вместо 6',
    file: TYPING,
    from: 'export const TYPING_TTL_MS = 6000;',
    to: 'export const TYPING_TTL_MS = 5000;',
    expect: 'T5',
  },
  {
    name: 'повтор переставляет в конец',
    file: TYPING,
    from: 'i < 0 ? [...list, entry] : list.map((e, n) => (n === i ? entry : e))',
    to: '[...list.filter((e) => e.userId !== userId), entry]',
    expect: 'T5',
  },
  {
    name: 'набор переживает обрыв',
    file: TYPING,
    from: "if (frame.type === 'ws_lost') clearAll();",
    to: '',
    expect: 'T6',
  },
  {
    name: 'набор переживает смену пользователя',
    file: TYPING,
    from: 'registerUserScopedReset(clearAll);',
    to: '',
    expect: 'T6',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
