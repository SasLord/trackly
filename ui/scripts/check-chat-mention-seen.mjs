#!/usr/bin/env node
// [check-chat-mention-seen] Поведенческий гейт сигнала «увидел упоминание от правки»
// (фаза 52, план 26; R-WR-04, D-18; угрозы T-52-26-01 подделка, T-52-26-02 спам сигналами).
// Исполняет НАСТОЯЩИЕ mentionSeen.svelte.ts + readTracker.svelte.ts + сторы чата через
// _rune-harness; заглушены только @trackly/transport/ws и host.call. Подтверждённые просмотры
// приходят от настоящего readTracker (setConfirmedListener), как в Feed.svelte.
//
//   [K1] подтверждённый просмотр сообщения с mentionUnseen шлёт ровно один im_mentions_seen на беседу;
//   [K2] просмотр обычного сообщения, неподтверждённый просмотр и рост курсора запрос не шлют;
//   [K3] повтор без нового подтверждения (и повторное подтверждение того же состояния) не шлёт;
//   [K4] смена пользователя сбрасывает учёт отправленного;
//   [K5] ошибка сети не теряет сигнал: следующее подтверждение шлёт снова;
//   [K6] смена беседы сбрасывает учёт: то же состояние в другой беседе сообщается;
//   [K7] Feed.svelte держит ОДНОГО слушателя подтверждений и передаёт seq в noteMentionConfirmed.
// Там же стор пометок об отсутствующих упомянутых (фаза 55.1, план 17; G2, T-55.1-40):
//   [N1] ответ прежней беседы отброшен; [N2] «Скрыть» убирает пометку сразу и шлёт команду;
//   [N3] ответ списка, начатый до «Скрыть», пометку не возвращает; [N4] ошибка скрытия возвращает
//   пометку; [N5] смена пользователя очищает пометки и отбрасывает ответ в пути; [N6] кадры
//   беседы объединяются в одно перечитывание, чужие и посторонние scope запроса не дают.
// Ограничение: IntersectionObserver и реальная видимость — только в приложении (UNVERIFIED до UAT).
//
// Usage: node scripts/check-chat-mention-seen.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-mention-seen]';
const MSN = '../../packages/chat/src/stores/mentionSeen.svelte.ts';
const MNT = '../../packages/chat/src/stores/mentionNotice.svelte.ts';
const FEED = path.join(UI, '../packages/chat/src/components/Feed.svelte');

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { globalThis.__h.ws.add(h); return () => globalThis.__h.ws.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};

const msg = (m, fx) => ({
  id: 100 + m.seq,
  conversationId: fx.conversation.id,
  seq: m.seq,
  rev: 2,
  kind: 'text',
  authorUserId: fx.peer,
  clientMsgId: null,
  isOwn: false,
  bodyJson: '{}',
  bodyText: 'Текст ' + m.seq,
  createdAtUtc: 1000 + m.seq,
  // Упоминание от правки только у seq 5.
  mentionUnseen: m.seq === 5,
});

async function runCases(overrides) {
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-read-tracker/cases.json'), 'utf8'),
  );
  const H = { calls: [], failMentions: false, resync: new Set(), ws: new Set() };
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  hostMod.setChatHost({
    userId: () => fx.me,
    now: () => 2000,
    call: async (name, args) => {
      H.calls.push({ name, args });
      if (name.startsWith('im_mention_notice')) return H.notice(name, args);
      if (name === 'im_mentions_seen') {
        if (H.failMentions) throw { code: 'NETWORK_ERROR', message: 'нет связи' };
        return {};
      }
      if (name === 'im_list') return { conversations: [{ ...fx.conversation }] };
      return { ...fx.conversation, lastReadSeq: args.upToSeq, unreadCount: 6 - args.upToSeq };
    },
  });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const conv = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const mess = await import(pkgUrl('chat', 'stores/messages.svelte.ts'));
  const t = await import(pkgUrl('chat', 'stores/readTracker.svelte.ts'));
  const ms = await import(pkgUrl('chat', 'stores/mentionSeen.svelte.ts'));
  const mn = await import(pkgUrl('chat', 'stores/mentionNotice.svelte.ts'));
  const rt = await import(pkgUrl('chat', 'stores/realtime.svelte.ts'));

  const bad = [];
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };
  const seen = () => H.calls.filter((c) => c.name === 'im_mentions_seen');
  const wait = (ms2) => new Promise((r) => setTimeout(r, ms2));
  const FG = { visible: true, focused: true };
  const open = (id = fx.conversation.id, fresh = true) => {
    if (fresh) scoped.resetUserScoped();
    H.calls = [];
    H.failMentions = false;
    conv.chatConversations.list = [
      { ...fx.conversation },
      { ...fx.conversation, id: fx.conversation.id + 1 },
    ];
    mess.chatMessages.items = fx.messages.map((m) => msg(m, fx));
    t.setForeground(FG);
    t.startTracking(id, fx.readSeqAtOpen);
    t.setConfirmedListener(ms.noteMentionConfirmed);
  };
  const view = (seq, from) => {
    t.noteHidden(seq);
    t.noteVisible(seq, 1, from);
    t.evaluate(from + 400);
  };
  const close = () => {
    t.setConfirmedListener(null);
    t.stopTracking();
  };

  // K2: обычное сообщение, неподтверждённый просмотр
  open();
  view(4, 0);
  await wait(20);
  expect('K2', seen().length === 0, `обычное сообщение: запросов ${seen().length}`);
  t.noteVisible(5, 1, 0);
  t.evaluate(100);
  await wait(20);
  expect('K2', seen().length === 0, `просмотр до 300 мс: запросов ${seen().length}`);
  t.setForeground({ visible: false, focused: true });
  t.noteVisible(5, 1, 1000);
  t.evaluate(2000);
  await wait(20);
  expect('K2', seen().length === 0, `просмотр в фоне: запросов ${seen().length}`);
  close();

  // K1, K3
  open();
  view(5, 0);
  await wait(20);
  expect('K1', seen().length === 1, `запросов im_mentions_seen: ${seen().length}`);
  expect(
    'K1',
    JSON.stringify(seen()[0]?.args) === JSON.stringify({ conversationId: fx.conversation.id }),
    `аргументы: ${JSON.stringify(seen()[0]?.args)}`,
  );
  t.evaluate(5000);
  view(6, 6000);
  await wait(20);
  expect('K3', seen().length === 1, `рост курсора дал запрос: ${seen().length}`);
  view(5, 7000);
  await wait(20);
  expect('K3', seen().length === 1, `повторное подтверждение дало запрос: ${seen().length}`);
  close();

  // K4: смена пользователя
  open();
  view(5, 0);
  await wait(20);
  open();
  H.calls = [];
  view(5, 0);
  await wait(20);
  expect('K4', seen().length === 1, `после смены пользователя запросов: ${seen().length}`);
  close();

  // K5: ошибка сети
  open();
  H.failMentions = true;
  view(5, 0);
  await wait(20);
  H.failMentions = false;
  view(5, 1000);
  await wait(20);
  expect('K5', seen().length === 2, `повтор после ошибки: запросов ${seen().length}`);
  close();

  // K6: смена беседы
  open();
  view(5, 0);
  await wait(20);
  close();
  open(fx.conversation.id + 1, false);
  H.calls = [];
  view(5, 0);
  await wait(20);
  expect(
    'K6',
    seen().length === 1 && seen()[0].args.conversationId === fx.conversation.id + 1,
    `другая беседа: ${JSON.stringify(seen().map((c) => c.args))}`,
  );
  close();

  // N1-N6: стор пометок. Ответы списка отдаются вручную, чтобы управлять порядком.
  const pendingLists = [];
  let failHide = false;
  let holdHide = null;
  H.notice = (name, args) => {
    if (name === 'im_mention_notices')
      return new Promise((resolve) =>
        pendingLists.push({ id: args.conversationId, resolve: (n) => resolve({ notices: n }) }),
      );
    if (failHide) return Promise.reject({ code: 'NETWORK_ERROR' });
    return holdHide ?? Promise.resolve({});
  };
  const note = (messageId) => ({ messageId, fullNames: ['Иванов И.И.'] });
  const shown = () => Object.keys(mn.mentionNotices.byMessage).join(',');
  const lists = () => H.calls.filter((c) => c.name === 'im_mention_notices').length;
  const start = async (id, notices) => {
    scoped.resetUserScoped();
    pendingLists.length = 0;
    failHide = false;
    holdHide = null;
    const off = mn.watchMentionNotices(id);
    pendingLists.shift().resolve(notices);
    await wait(10);
    H.calls = [];
    return off;
  };

  rt.startChatRealtime();
  scoped.resetUserScoped();
  pendingLists.length = 0;
  mn.watchMentionNotices(1);
  mn.watchMentionNotices(2);
  const [first, second] = pendingLists.splice(0);
  second.resolve([note(20)]);
  await wait(10);
  first.resolve([note(10)]);
  await wait(10);
  expect('N1', shown() === '20', `после ответа прежней беседы показано: ${shown()}`);

  await start(1, [note(10), note(11)]);
  let release;
  holdHide = new Promise((r) => (release = r));
  const hidden = mn.hideMentionNotice(10);
  expect('N2', shown() === '11', `сразу после «Скрыть» показано: ${shown()}`);
  expect(
    'N2',
    JSON.stringify(H.calls.map((c) => [c.name, c.args])) ===
      JSON.stringify([['im_mention_notice_hide', { conversationId: 1, messageId: 10 }]]),
    `вызовы: ${JSON.stringify(H.calls)}`,
  );
  // Перечитывание по кадру, пока скрытие не подтверждено: сервер ещё отдаёт пометку.
  H.ws.forEach((h) => h({ type: 'im_changed', conversationId: 1, rev: 3 }));
  await wait(350);
  pendingLists.shift()?.resolve([note(10), note(11)]);
  await wait(10);
  expect(
    'N3',
    H.calls.some((c) => c.name === 'im_mention_notices'),
    'кадр не дал перечитывания',
  );
  expect('N3', shown() === '11', `ответ до подтверждения вернул пометку: ${shown()}`);
  release({});
  await wait(10);
  pendingLists.shift()?.resolve([note(11)]);
  await hidden;

  await start(1, [note(10)]);
  H.ws.forEach((h) => h({ type: 'im_changed', conversationId: 1, rev: 4 }));
  await wait(350);
  const stale = pendingLists.shift();
  const done = mn.hideMentionNotice(10);
  await wait(10);
  const fresh = pendingLists.shift();
  fresh?.resolve([]);
  await done;
  stale?.resolve([note(10)]);
  await wait(10);
  expect('N3', shown() === '', `запоздалый ответ вернул пометку: ${shown()}`);

  await start(1, [note(10)]);
  failHide = true;
  const failed = mn.hideMentionNotice(10);
  await wait(10);
  pendingLists.shift()?.resolve([note(10)]);
  await failed;
  expect('N4', shown() === '10', `после ошибки скрытия показано: ${shown()}`);

  await start(1, [note(10)]);
  H.ws.forEach((h) => h({ type: 'im_changed', conversationId: 1, rev: 5 }));
  await wait(350);
  const inFlight = pendingLists.shift();
  scoped.resetUserScoped();
  expect('N5', shown() === '', `после смены пользователя показано: ${shown()}`);
  inFlight?.resolve([note(10)]);
  await wait(10);
  expect('N5', shown() === '', `ответ прежнего пользователя применён: ${shown()}`);

  const off = await start(1, []);
  const frame = (f) => H.ws.forEach((h) => h(f));
  frame({ type: 'im_changed', conversationId: 2, rev: 1 });
  frame({ type: 'im_state_changed', conversationId: 1, scope: 'reaction' });
  await wait(350);
  expect('N6', lists() === 0, `чужие кадры дали запросов: ${lists()}`);
  frame({ type: 'im_changed', conversationId: 1, rev: 6 });
  frame({ type: 'im_state_changed', conversationId: 1, scope: 'mention_notice' });
  H.resync.forEach((h) => h());
  await wait(350);
  expect('N6', lists() === 1, `серия сигналов дала запросов: ${lists()}`);
  off();
  H.calls = [];
  frame({ type: 'im_changed', conversationId: 1, rev: 7 });
  await wait(350);
  expect('N6', lists() === 0, `после отписки запросов: ${lists()}`);
  rt.stopChatRealtime();

  // K7: Feed.svelte
  const feed = fs.readFileSync(FEED, 'utf8');
  const listeners = feed.match(/setConfirmedListener\(/g) ?? [];
  expect(
    'K7',
    listeners.length === 2 && /noteMentionConfirmed\(seqs\)/.test(feed),
    `Feed: вызовов setConfirmedListener( ${listeners.length} (снятие и установка), noteMentionConfirmed(seqs) ${/noteMentionConfirmed\(seqs\)/.test(feed)}`,
  );
  return bad;
}

const MUTANTS = [
  {
    name: 'отправка без подтверждённого просмотра (любой seq)',
    file: MSN,
    from: 'm.mentionUnseen !== true || !seen.has(m.seq)',
    to: 'm.mentionUnseen !== true',
    expect: 'K2',
  },
  {
    name: 'отправка по любому подтверждению, без признака mentionUnseen',
    file: MSN,
    from: 'm.mentionUnseen !== true || !seen.has(m.seq)',
    to: '!seen.has(m.seq)',
    expect: 'K2',
  },
  {
    name: 'повторная отправка того же состояния',
    file: MSN,
    from: '    if (sent.has(key)) continue;\n',
    to: '',
    expect: 'K3',
  },
  {
    name: 'пропуск смены беседы',
    file: MSN,
    from: '  if (trackedConversation !== conversationId) {\n    reset();\n',
    to: '  if (trackedConversation !== conversationId) {\n',
    expect: 'K6',
  },
  {
    name: 'пропуск сброса при смене пользователя',
    file: MSN,
    from: 'registerUserScopedReset(reset);',
    to: '',
    expect: 'K4',
  },
  {
    name: 'ошибка сети теряет сигнал',
    file: MSN,
    from: '        for (const k of keys) sent.delete(k);\n',
    to: '',
    expect: 'K5',
  },
  {
    name: 'ответ прежней беседы применяется',
    file: MNT,
    from: '    if (mine !== token) return;\n',
    to: '',
    expect: 'N1',
  },
  {
    name: '«Скрыть» не шлёт команду',
    file: MNT,
    from: "await getChatHost().call('im_mention_notice_hide', { conversationId, messageId });",
    to: '',
    expect: 'N2',
  },
  {
    name: 'скрываемая пометка возвращается ответом списка',
    file: MNT,
    from: ' && !hiding.has(n.messageId)',
    to: '',
    expect: 'N3',
  },
  {
    name: 'после ошибки скрытия список не перечитывается',
    file: MNT,
    from: '  await fetchNotices(conversationId);\n}',
    to: '}',
    expect: 'N4',
  },
  {
    name: 'стор пометок переживает смену пользователя',
    file: MNT,
    from: 'registerUserScopedReset(reset);',
    to: '',
    expect: 'N5',
  },
  {
    name: 'сигналы не объединяются',
    file: MNT,
    from: '  if (timer !== null) return;\n',
    to: '',
    expect: 'N6',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
