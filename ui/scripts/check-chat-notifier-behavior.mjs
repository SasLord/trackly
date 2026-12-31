#!/usr/bin/env node
// [check-chat-notifier-behavior] Поведенческий гейт уведомителя чата (фаза 51, план 15;
// ALR-01, ALR-02, ALR-05, ALR-06, ALR-08, ALR-10, ALR-11; D-05, D-06, D-10, D-12, D-13, D-17,
// D-18, D-25, D-31). Исполняет НАСТОЯЩИЕ notifier.svelte.ts + conversations.svelte.ts +
// realtime.svelte.ts + notifyPolicy/notifyCards через _rune-harness. Заглушены: WS и host.call
// (im_sync, im_list, im_reactions_unread). Имена вымышленные.
//
// Кейсы:
//   [K1]  первая загрузка (в т.ч. непрочитанная реакция и правка старого сообщения) — тишина;
//   [K2]  новое чужое сообщение закрытой беседы — карточка и звук normal; без фокуса и kind
//         system — системное уведомление, в стопку не кладётся;
//   [K3]  заглушённая беседа — ничего;  [K4] упоминание в заглушённой — карточка, звук call;
//   [K5]  рост lastReadSeq снимает карточку (D-12);  [K6] удаление снимает (D-13);
//   [K7]  правка обновляет текст без звука;
//   [K8]  правка с attentionRev больше курсора — edit_mention, без — нет;
//   [K9]  новая беседа: «добавили» + чужое после курсора прочтения (упоминание, первое
//         сообщение нового диалога); история до входа — нет (U-CR-01);
//   [K10] реакция: карточка с эмодзи; заглушённая — нет; reactions=false — карточки нет, но счёт
//         бесед считает (D-31); пропавшая реакция снимает карточку;
//   [K11] ресинк: 5 сообщений в 2 беседах + упоминание → одна сводка {5,2} и карточка упоминания,
//         ровно один звук;
//   [K12] свои сообщения, открытая беседа в фокусе, enabled=false — ничего;
//   [K13] три сообщения подряд одной беседы — одна карточка со счётчиком 3;
//   [K14] ошибка im_sync не бросает и не оставляет catchingUp;
//   [K15] после сна прочитанное в другом месте не даёт ни карточки, ни строки сводки; сводка
//         пересчитывается по прочтению и удалению, при нуле снимается (U-CR-04);
//   [K18] authorUserId - id автора (у реакции - поставившего), а не беседы (Фаза 55.3, D-14);
//   [K16] два ресинка подряд не перекрываются — всё в сводки, без шквала карточек (U-WR-01);
//   [K17] устаревший полный снимок реакций не снимает свежую карточку (U-WR-02).
//
// Usage: node scripts/check-chat-notifier-behavior.mjs [--selftest]

import { gateMain, installHarness, pkgUrl } from './_rune-harness.mjs';

const TAG = '[check-chat-notifier-behavior]';
const NF = '../../packages/chat/src/stores/notifier.svelte.ts';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};

const conv = (id, o = {}) => ({
  id,
  kind: 'room',
  title: `Группа ${id}`,
  lastSeq: 5,
  lastRev: 5,
  lastReadSeq: 5,
  readOnly: false,
  leftSeq: null,
  unreadCount: 0,
  memberNames: ['Иванов И.И.', 'Петров П.П.'],
  ...o,
});
const msg = (id, o = {}) => ({
  id,
  conversationId: 1,
  seq: id,
  rev: id,
  kind: 'text',
  authorUserId: 2,
  clientMsgId: null,
  isOwn: false,
  bodyJson: '{}',
  bodyText: `Текст ${id}`,
  createdAtUtc: 0,
  authorFullName: 'Петров П.П.',
  attention: null,
  ...o,
});

const PREFS = {
  enabled: true,
  kind: 'own',
  mode: 'timed',
  sound: true,
  chat: { messages: true, mentions: true, reactions: true },
  requests: {
    messages: true,
    mentions: true,
    reactions: true,
    created: true,
    status: true,
    other: true,
  },
};

const settle = () => new Promise((r) => setTimeout(r, 25));

async function runCases(overrides) {
  const H = {
    ws: new Set(),
    resync: new Set(),
    calls: [],
    sys: [],
    sounds: [],
    badges: [],
    focused: true,
    prefs: PREFS,
    reactions: [],
    fullReactionsDelay: 0,
    syncImpl: async () => ({ conversations: [] }),
    listImpl: async () => ({ conversations: [] }),
  };
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  hostMod.setChatHost({
    call: async (n, a) => {
      H.calls.push({ n, a });
      if (n === 'im_sync') return H.syncImpl(a);
      if (n === 'im_list') return H.listImpl(a);
      if (n === 'im_reactions_unread') {
        const id = a.conversationId;
        // Снимок берётся в момент запроса; полный ответ может прийти позже (K17).
        const items = H.reactions.filter((r) => id === undefined || r.conversationId === id);
        if (id === undefined && H.fullReactionsDelay > 0)
          await new Promise((r) => setTimeout(r, H.fullReactionsDelay));
        return { items };
      }
      throw new Error('нет обработчика ' + n);
    },
    userId: () => 1,
    now: () => 0,
  });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const cs = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const nf = await import(pkgUrl('chat', 'stores/notifier.svelte.ts'));

  const bad = [];
  const expect = (code, cond, m) => {
    if (!cond) bad.push(`[${code}] ${m}`);
  };
  const emit = (ev) => {
    for (const h of [...H.ws]) h(ev);
  };
  const changed = (id, rev = 99) => emit({ type: 'im_changed', conversationId: id, rev });
  const stack = () => nf.getNotifyStack();
  const syncReply = (c, messages) => ({
    conversations: [{ conversation: c, messages, reload: false }],
  });
  const quiet = () => {
    H.calls.length = 0;
    H.sys.length = 0;
    H.sounds.length = 0;
  };
  const fresh = async (list, { keep = false } = {}) => {
    H.focused = true;
    H.prefs = PREFS;
    H.syncImpl = async () => ({ conversations: [] });
    quiet();
    scoped.resetUserScoped();
    cs.chatConversations.openId = null;
    cs.chatConversations.list = list;
    cs.chatConversations.loaded = true;
    await settle();
    if (!keep) quiet();
  };

  const stop = nf.startNotifier({
    getPrefs: () => H.prefs,
    windowFocused: () => H.focused,
    now: () => 0,
    sinks: {
      onStack: () => {},
      onSystem: (it) => H.sys.push(it),
      onSound: (k) => H.sounds.push(k),
      onBadge: (n) => H.badges.push(n),
    },
  });
  // Повторный запуск идемпотентен: второй вызов не плодит подписок.
  const stop2 = nf.startNotifier({
    getPrefs: () => H.prefs,
    windowFocused: () => H.focused,
    now: () => 0,
    sinks: { onStack() {}, onSystem() {}, onSound() {}, onBadge() {} },
  });
  stop2();

  // K1: первая загрузка ничего не показывает.
  H.reactions = [
    {
      messageId: 40,
      conversationId: 1,
      seq: 4,
      reactorUserId: 2,
      reactorFullName: 'Петров П.П.',
      emoji: '👍',
      createdAtUtc: 0,
      messagePreview: 'Старое',
    },
  ];
  await fresh([conv(1), conv(2)], { keep: true });
  expect('K1', stack().length === 0, `после загрузки карточек: ${stack().length}`);
  expect(
    'K1',
    H.sounds.length === 0 && H.sys.length === 0,
    'первая загрузка дала звук/уведомление',
  );
  expect('K1', H.badges.length > 0, 'счётчик бесед не опубликован');
  H.reactions = [];
  // Правка старого сообщения (seq не больше курсора) после загрузки — не новое.
  H.syncImpl = async () => syncReply(conv(1), [msg(3, { rev: 6, bodyText: 'Поправили' })]);
  changed(1);
  await settle();
  expect('K1', stack().length === 0, `правка старого сообщения дала карточку: ${stack().length}`);

  // K2
  await fresh([conv(1), conv(2)]);
  H.syncImpl = async () => syncReply(conv(1, { lastSeq: 6, lastRev: 6 }), [msg(6)]);
  changed(1);
  await settle();
  expect('K2', stack().length === 1, `карточек: ${stack().length}`);
  expect('K2', stack()[0]?.kind === 'message', `вид: ${stack()[0]?.kind}`);
  expect('K2', H.sounds.length === 1 && H.sounds[0] === 'normal', `звук: ${H.sounds}`);
  const sy = H.calls.find((c) => c.n === 'im_sync');
  expect(
    'K2',
    sy &&
      sy.a.cursors[0].conversationId === 1 &&
      sy.a.cursors[0].rev === 5 &&
      sy.a.conversationIds[0] === 1,
    `запрос im_sync: ${JSON.stringify(sy?.a)}`,
  );
  await fresh([conv(1), conv(2)]);
  H.focused = false;
  H.prefs = { ...H.prefs, kind: 'system' };
  H.syncImpl = async () => syncReply(conv(1), [msg(6)]);
  changed(1);
  await settle();
  expect(
    'K2',
    H.sys.length === 1 && stack().length === 0,
    `системных: ${H.sys.length}, стопка: ${stack().length}`,
  );

  // K3
  await fresh([conv(1, { muted: true })]);
  H.syncImpl = async () => syncReply(conv(1), [msg(6)]);
  changed(1);
  await settle();
  expect('K3', stack().length === 0 && H.sounds.length === 0, 'заглушённая дала карточку');

  // K4
  await fresh([conv(1, { muted: true })]);
  H.syncImpl = async () => syncReply(conv(1), [msg(6, { attention: 'mention', attentionRev: 6 })]);
  changed(1);
  await settle();
  expect(
    'K4',
    stack().length === 1 && stack()[0].kind === 'mention',
    `карточек: ${stack().length}`,
  );
  expect('K4', H.sounds[0] === 'call', `звук: ${H.sounds}`);

  // K5
  await fresh([conv(1)]);
  H.syncImpl = async () => syncReply(conv(1, { lastSeq: 6 }), [msg(6)]);
  changed(1);
  await settle();
  expect('K5', stack().length === 1, 'нет карточки до прочтения');
  cs.chatConversations.list = [conv(1, { lastSeq: 6, lastReadSeq: 6 })];
  await settle();
  expect('K5', stack().length === 0, `карточка не снята по lastReadSeq: ${stack().length}`);

  // K6
  await fresh([conv(1)]);
  H.syncImpl = async () => syncReply(conv(1), [msg(6)]);
  changed(1);
  await settle();
  H.syncImpl = async () => syncReply(conv(1), [msg(6, { rev: 7, deleted: true, bodyText: '' })]);
  changed(1);
  await settle();
  expect('K6', stack().length === 0, `удалённое сообщение не сняло карточку: ${stack().length}`);

  // K6 (Фаза 52): стёртое навсегда снимает карточку так же, без нового уведомления.
  await fresh([conv(1)]);
  H.syncImpl = async () => syncReply(conv(1), [msg(6)]);
  changed(1);
  await settle();
  expect('K6', stack().length === 1, 'нет карточки до стирания');
  H.sounds.length = 0;
  H.syncImpl = async () => syncReply(conv(1), [msg(6, { rev: 7, purged: true, bodyText: '' })]);
  changed(1);
  await settle();
  expect('K6', stack().length === 0, `purged не снял карточку: ${stack().length}`);
  expect('K6', H.sounds.length === 0, `стирание зазвучало: ${H.sounds}`);

  // K7
  await fresh([conv(1)]);
  H.syncImpl = async () => syncReply(conv(1), [msg(6)]);
  changed(1);
  await settle();
  H.sounds.length = 0;
  H.syncImpl = async () => syncReply(conv(1), [msg(6, { rev: 7, bodyText: 'Исправлено' })]);
  changed(1);
  await settle();
  expect(
    'K7',
    stack().length === 1 && stack()[0].text === 'Исправлено',
    `текст: ${stack()[0]?.text}`,
  );
  expect('K7', H.sounds.length === 0, `правка зазвучала: ${H.sounds}`);

  // K8
  await fresh([conv(1)]);
  H.syncImpl = async () =>
    syncReply(conv(1), [msg(3, { rev: 7, attention: 'mention', attentionRev: 7 })]);
  changed(1);
  await settle();
  expect(
    'K8',
    stack().length === 1 && stack()[0].kind === 'edit_mention',
    `вид: ${stack()[0]?.kind}`,
  );
  await fresh([conv(1)]);
  H.syncImpl = async () =>
    syncReply(conv(1), [msg(3, { rev: 7, attention: 'mention', attentionRev: 4 })]);
  changed(1);
  await settle();
  expect('K8', stack().length === 0, 'правка без нового упоминания дала карточку');

  // K9: новая беседа. Комната, куда меня добавили: история до входа прочитана сервером (курсор
  // на строке «добавили»), сама строка — карточка added, упоминание после входа — карточка и звук
  // call (U-CR-01).
  await fresh([conv(1)]);
  cs.chatConversations.list = [conv(1), conv(9, { lastSeq: 3, lastRev: 3, lastReadSeq: 2 })];
  H.syncImpl = async () =>
    syncReply(conv(9, { lastSeq: 3, lastRev: 3, lastReadSeq: 2 }), [
      msg(1, { conversationId: 9 }),
      msg(2, {
        conversationId: 9,
        kind: 'system',
        attention: 'added',
        authorFullName: 'Сидоров С.С.',
      }),
      msg(3, { conversationId: 9, attention: 'mention', attentionRev: 3 }),
    ]);
  await settle();
  const sy9 = H.calls.find((c) => c.n === 'im_sync');
  expect('K9', sy9 && sy9.a.cursors[0].rev === 0, `курсор новой беседы: ${JSON.stringify(sy9?.a)}`);
  expect(
    'K9',
    stack().length === 2 && stack()[0]?.kind === 'added' && stack()[1]?.kind === 'mention',
    `карточки: ${stack().map((i) => i.kind)}`,
  );
  expect('K9', stack()[0]?.addedBy === 'Сидоров С.С.', `кто добавил: ${stack()[0]?.addedBy}`);
  expect('K9', H.sounds.includes('call'), `звук упоминания: ${H.sounds}`);
  H.sounds.length = 0;
  H.syncImpl = async () =>
    syncReply(conv(9, { lastSeq: 4, lastReadSeq: 2 }), [msg(4, { conversationId: 9 })]);
  changed(9);
  await settle();
  expect('K9', stack().length === 3, `следующее сообщение не показано: ${stack().length}`);
  // Новый диалог: первое сообщение нового собеседника — карточка и звук (строки «добавили» нет).
  await fresh([conv(1)]);
  cs.chatConversations.list = [
    conv(1),
    conv(10, {
      kind: 'dialog',
      peerFullName: 'Петров П.П.',
      lastSeq: 1,
      lastRev: 1,
      lastReadSeq: 0,
    }),
  ];
  H.syncImpl = async () =>
    syncReply(conv(10, { kind: 'dialog', lastSeq: 1, lastRev: 1, lastReadSeq: 0 }), [
      msg(1, { id: 201, conversationId: 10 }),
    ]);
  await settle();
  expect(
    'K9',
    stack().length === 1 && stack()[0]?.kind === 'message' && stack()[0]?.convKind === 'dm',
    `первое сообщение нового диалога: ${stack().map((i) => i.kind)}`,
  );
  expect('K9', H.sounds.length === 1 && H.sounds[0] === 'normal', `звук диалога: ${H.sounds}`);

  // K10
  const react = (o = {}) => ({
    messageId: 50,
    conversationId: 1,
    seq: 4,
    reactorUserId: 2,
    reactorFullName: 'Петров П.П.',
    emoji: '❤️',
    createdAtUtc: 0,
    messagePreview: 'Моё сообщение',
    ...o,
  });
  await fresh([conv(1)]);
  H.reactions = [react()];
  emit({ type: 'im_state_changed', conversationId: 1, scope: 'reaction' });
  await settle();
  expect(
    'K10',
    stack().length === 1 && stack()[0].kind === 'reaction',
    `карточек: ${stack().length}`,
  );
  expect('K10', stack()[0]?.emoji === '❤️', `эмодзи: ${stack()[0]?.emoji}`);
  expect('K10', H.sounds.length === 0, 'реакция зазвучала');
  H.reactions = [];
  emit({ type: 'im_state_changed', conversationId: 1, scope: 'reaction' });
  await settle();
  expect('K10', stack().length === 0, 'пропавшая реакция не снята');
  await fresh([conv(1, { muted: true })]);
  H.reactions = [react()];
  emit({ type: 'im_state_changed', conversationId: 1, scope: 'reaction' });
  await settle();
  expect('K10', stack().length === 0, 'реакция в заглушённой дала карточку');
  await fresh([conv(1)]);
  H.prefs = { ...H.prefs, chat: { ...H.prefs.chat, reactions: false } };
  H.reactions = [react()];
  emit({ type: 'im_state_changed', conversationId: 1, scope: 'reaction' });
  cs.chatConversations.list = [conv(1, { unreadReactionCount: 1 })];
  await settle();
  expect('K10', stack().length === 0, 'выключенные реакции дали карточку');
  expect('K10', H.badges[H.badges.length - 1] === 1, `счёт бесед при reactions=false: ${H.badges}`);

  // K11
  await fresh([conv(1), conv(2)]);
  const listAfter = [conv(1, { lastSeq: 8, lastRev: 8 }), conv(2, { lastSeq: 8, lastRev: 8 })];
  H.listImpl = async () => ({ conversations: listAfter });
  H.syncImpl = async () => ({
    conversations: [
      {
        conversation: listAfter[0],
        messages: [6, 7, 8].map((i) => msg(i, { conversationId: 1 })),
        reload: false,
      },
      {
        conversation: listAfter[1],
        messages: [
          msg(6, { id: 106, conversationId: 2 }),
          msg(7, { id: 107, conversationId: 2 }),
          msg(8, { id: 108, conversationId: 2, attention: 'mention', attentionRev: 8 }),
        ],
        reload: false,
      },
    ],
  });
  for (const h of [...H.resync]) h();
  await settle();
  const sum = stack().find((i) => i.kind === 'summary');
  expect('K11', !!sum, 'нет сводки');
  expect(
    'K11',
    sum?.summary?.messages === 5 && sum?.summary?.conversations === 2,
    `сводка: ${JSON.stringify(sum?.summary)}`,
  );
  expect(
    'K11',
    stack().filter((i) => i.kind === 'mention').length === 1,
    'нет карточки упоминания',
  );
  expect('K11', stack().length === 2, `карточек: ${stack().length}`);
  expect('K11', H.sounds.length === 1, `звуков: ${H.sounds.length}`);

  // K12
  await fresh([conv(1)]);
  H.syncImpl = async () => syncReply(conv(1), [msg(6, { isOwn: true, authorUserId: 1 })]);
  changed(1);
  await settle();
  expect('K12', stack().length === 0 && H.sounds.length === 0, 'своё сообщение дало карточку');
  await fresh([conv(1)]);
  cs.chatConversations.openId = 1;
  await settle();
  H.syncImpl = async () => syncReply(conv(1), [msg(6)]);
  changed(1);
  await settle();
  expect('K12', stack().length === 0, 'открытая беседа в фокусе дала карточку');
  cs.chatConversations.openId = null;
  await fresh([conv(1)]);
  H.prefs = { ...H.prefs, enabled: false };
  H.syncImpl = async () => syncReply(conv(1), [msg(6)]);
  changed(1);
  await settle();
  expect('K12', stack().length === 0, 'выключенные уведомления дали карточку');

  // K18: «Упоминания» выключены - карточка обычного сообщения, в догонке она в сводке (Фаза 57).
  const mention = { attention: 'mention', attentionRev: 6 };
  await fresh([conv(1)]);
  H.prefs = { ...H.prefs, chat: { ...H.prefs.chat, mentions: false } };
  H.syncImpl = async () => syncReply(conv(1), [msg(6, mention)]);
  changed(1);
  await settle();
  expect('K18', stack()[0]?.kind === 'message', `вид карточки: ${stack()[0]?.kind}`);
  expect('K18', H.sounds.join() === 'normal', `звук: ${H.sounds}`);
  await fresh([conv(1)]);
  H.prefs = { ...H.prefs, chat: { ...H.prefs.chat, mentions: false } };
  const slept = conv(1, { lastSeq: 6, lastRev: 6 });
  H.syncImpl = async () => syncReply(slept, [msg(6, mention)]);
  H.listImpl = async () => ({ conversations: [slept] });
  for (const h of [...H.resync]) h();
  await settle();
  expect(
    'K18',
    stack().length === 1 && stack()[0].summary?.messages === 1,
    `догонка: ${stack().map((i) => i.kind)}`,
  );

  // K13
  await fresh([conv(1)]);
  H.syncImpl = async () => syncReply(conv(1), [msg(6), msg(7), msg(8)]);
  changed(1);
  await settle();
  expect('K13', stack().length === 1, `карточек: ${stack().length}`);
  expect('K13', stack()[0]?.count === 3, `счётчик: ${stack()[0]?.count}`);

  // K14
  await fresh([conv(1)]);
  H.syncImpl = async () => {
    throw new Error('сеть');
  };
  changed(1);
  await settle();
  H.listImpl = async () => ({ conversations: [conv(1, { lastSeq: 8, lastRev: 8 })] });
  for (const h of [...H.resync]) h();
  await settle();
  H.syncImpl = async () => syncReply(conv(1, { lastSeq: 9 }), [msg(9)]);
  changed(1);
  await settle();
  expect(
    'K14',
    stack().length === 1 && stack()[0].kind === 'message',
    `после сбоя карточек: ${stack().length}, вид ${stack()[0]?.kind}`,
  );

  // K15: после сна прочитанное в другом месте не всплывает (U-CR-04, D-12/D-17/D-18). Беседа 1
  // дочитана в RDS до 8 (вместе с упоминанием) — ни карточки упоминания, ни строк в сводке; беседа
  // 2 не прочитана — сводка {2,1}. Прочтение в другом месте пересчитывает сводку, ноль — снимает.
  await fresh([conv(1), conv(2)]);
  const listSlept = [
    conv(1, { lastSeq: 8, lastRev: 8, lastReadSeq: 8 }),
    conv(2, { lastSeq: 7, lastRev: 7 }),
  ];
  H.listImpl = async () => ({ conversations: listSlept });
  H.syncImpl = async () => ({
    conversations: [
      {
        conversation: listSlept[0],
        messages: [
          msg(6, { conversationId: 1 }),
          msg(7, { conversationId: 1 }),
          msg(8, { conversationId: 1, attention: 'mention', attentionRev: 8 }),
        ],
        reload: false,
      },
      {
        conversation: listSlept[1],
        messages: [msg(6, { id: 206, conversationId: 2 }), msg(7, { id: 207, conversationId: 2 })],
        reload: false,
      },
    ],
  });
  for (const h of [...H.resync]) h();
  await settle();
  expect(
    'K15',
    !stack().some((i) => i.kind === 'mention'),
    'прочитанное упоминание всплыло после сна',
  );
  const sum15 = () => stack().find((i) => i.kind === 'summary');
  expect(
    'K15',
    sum15()?.summary?.messages === 2 && sum15()?.summary?.conversations === 1,
    `сводка: ${JSON.stringify(sum15()?.summary)}`,
  );
  cs.chatConversations.list = [listSlept[0], conv(2, { lastSeq: 7, lastRev: 7, lastReadSeq: 6 })];
  await settle();
  expect('K15', sum15()?.summary?.messages === 1, `сводка не пересчитана: ${sum15()?.count}`);
  cs.chatConversations.list = [listSlept[0], conv(2, { lastSeq: 7, lastRev: 7, lastReadSeq: 7 })];
  await settle();
  expect('K15', !sum15(), 'дочитанная сводка не снята');
  // Удалённое сообщение выпадает из сводки (D-13).
  await fresh([conv(2)]);
  H.listImpl = async () => ({ conversations: [listSlept[1]] });
  H.syncImpl = async () =>
    syncReply(listSlept[1], [
      msg(6, { id: 206, conversationId: 2 }),
      msg(7, { id: 207, conversationId: 2 }),
    ]);
  for (const h of [...H.resync]) h();
  await settle();
  H.syncImpl = async () =>
    syncReply(listSlept[1], [msg(7, { id: 207, rev: 9, conversationId: 2, deleted: true })]);
  changed(2);
  await settle();
  expect('K15', sum15()?.summary?.messages === 1, `удаление не пересчитало: ${sum15()?.count}`);
  // Правка-упоминание старого (прочитанного) сообщения не снимается тем же курсором.
  await fresh([conv(1)]);
  H.syncImpl = async () =>
    syncReply(conv(1), [msg(3, { rev: 7, attention: 'mention', attentionRev: 7 })]);
  changed(1);
  await settle();
  cs.chatConversations.list = [conv(1, { lastRev: 7 })];
  await settle();
  expect('K15', stack().length === 1, 'правка-упоминание снята неизменным курсором');

  // K16: два ресинка подряд (переподключение + пробуждение) не перекрываются: второй ответ
  // im_sync приходит позже первого, но тоже идёт в сводку, а не шквалом карточек (U-WR-01).
  await fresh([conv(1)]);
  H.listImpl = async () => ({ conversations: [conv(1, { lastSeq: 10, lastRev: 10 })] });
  let syncN = 0;
  H.syncImpl = async () => {
    syncN += 1;
    if (syncN === 1)
      return syncReply(conv(1, { lastSeq: 8, lastRev: 8 }), [msg(6), msg(7), msg(8)]);
    await new Promise((r) => setTimeout(r, 15));
    return syncReply(conv(1, { lastSeq: 10, lastRev: 10 }), [msg(9), msg(10)]);
  };
  for (const h of [...H.resync]) h();
  for (const h of [...H.resync]) h();
  await settle();
  await settle();
  expect(
    'K16',
    !stack().some((i) => i.kind === 'message'),
    `перекрытые догонки дали карточки: ${stack().map((i) => i.kind)}`,
  );
  expect(
    'K16',
    stack()
      .filter((i) => i.kind === 'summary')
      .reduce((n, i) => n + (i.summary?.messages ?? 0), 0) === 5,
    `в сводках: ${JSON.stringify(stack().map((i) => i.summary))}`,
  );

  // K17: устаревший полный снимок реакций (ушёл раньше, пришёл позже кадра беседы) не снимает
  // карточку реакции, иначе следующий кадр показал бы её второй раз (U-WR-02).
  H.reactions = [];
  H.fullReactionsDelay = 50;
  await fresh([conv(1)]);
  H.reactions = [react()];
  emit({ type: 'im_state_changed', conversationId: 1, scope: 'reaction' });
  await settle();
  expect('K17', stack().length === 1, `карточка реакции не показана: ${stack().length}`);
  await settle();
  await settle();
  expect('K17', stack().length === 1, 'устаревший полный снимок снял карточку реакции');
  H.fullReactionsDelay = 0;
  H.reactions = [];

  // K18: id автора (7, 8) и беседы (30) разные - по номеру беседы нашлось бы чужое фото.
  await fresh([conv(30)]);
  const from = (id, author, o = {}) =>
    msg(id, { conversationId: 30, authorUserId: author, attentionRev: id, ...o });
  H.syncImpl = async () =>
    syncReply(conv(30), [
      from(6, 7),
      from(7, 8, { attention: 'mention' }),
      from(8, 7, { attention: 'reply' }),
    ]);
  changed(30);
  await settle();
  H.reactions = [react({ conversationId: 30, reactorUserId: 8 })];
  emit({ type: 'im_state_changed', conversationId: 30, scope: 'reaction' });
  await settle();
  const authors = stack()
    .map((i) => `${i.kind}:${i.authorUserId}`)
    .join();
  expect('K18', authors === 'message:7,mention:8,reply:7,reaction:8', `авторы: ${authors}`);
  H.reactions = [];

  stop();
  return bad;
}

const MUTANTS = [
  {
    name: 'у сообщения вместо автора номер беседы',
    file: NF,
    from: 'authorUserId: m.authorUserId,',
    to: 'authorUserId: m.conversationId,',
    expect: 'K18',
  },
  {
    name: 'у реакции нет id поставившего',
    file: NF,
    from: '          authorUserId: r.reactorUserId,\n',
    to: '',
    expect: 'K18',
  },
  {
    name: 'снятие по lastReadSeq убрано',
    file: NF,
    from: 'if (c && m.seq <= c.lastReadSeq && c.lastReadSeq > m.readBase) gone.add(key);',
    to: 'if (false) gone.add(key);',
    expect: 'K5',
  },
  {
    name: 'реакции базовой загрузки показываются',
    file: NF,
    from: '  baseLoaded = true;\n  void loadReactions(null, true);',
    to: '  baseLoaded = true;\n  void loadReactions(null, false);',
    expect: 'K1',
  },
  {
    name: 'курсор seq базовой загрузки обнулён',
    file: NF,
    from: 'cursors.set(c.id, { rev: c.lastRev ?? 0, lastSeq: c.lastSeq, fresh: false });',
    to: 'cursors.set(c.id, { rev: c.lastRev ?? 0, lastSeq: 0, fresh: false });',
    expect: 'K8',
  },
  {
    name: 'снятие catchingUp переставлено до сводки',
    file: NF,
    from: '    if (mine !== epoch || !baseLoaded) return;\n    const ids: number[] = [];',
    to: '    if (mine !== epoch || !baseLoaded) return;\n    catchingUp = false;\n    const ids: number[] = [];',
    expect: 'K11',
  },
  {
    name: 'finally без снятия catchingUp',
    file: NF,
    from: '  } finally {\n    catchingUp = false;\n    const sound = catchSound;',
    to: '  } finally {\n    const sound = catchSound;',
    expect: 'K14',
  },
  {
    name: 'звук догонки играет сразу, а не один раз',
    file: NF,
    from: '  if (catchingUp) {\n    if (sound',
    to: '  if (false) {\n    if (sound',
    expect: 'K11',
  },
  {
    name: 'правка с упоминанием без проверки attentionRev',
    file: NF,
    from: 'm.attentionRev > baseRev;',
    to: 'true;',
    expect: 'K8',
  },
  {
    name: 'удаление не снимает карточку',
    file: NF,
    from: '    if (isGone(m)) {\n      removeMessageCard(m.id);\n      continue;\n    }',
    to: '',
    expect: 'K6',
  },
  {
    name: 'серия сообщений не сворачивается',
    file: NF,
    from: 'const folded = foldBurst(notifyState.items, item);',
    to: 'const folded = [...notifyState.items, item];',
    expect: 'K13',
  },
  {
    name: 'новая беседа: только «добавили» (U-CR-01)',
    file: NF,
    from: 'if (!added && m.seq <= readTo) continue;',
    to: 'if (!added) continue;',
    expect: 'K9',
  },
  {
    name: 'новая беседа: история до входа не отсекается курсором',
    file: NF,
    from: 'if (!added && m.seq <= readTo) continue;',
    to: 'if (!added && m.seq < 0) continue;',
    expect: 'K9',
  },
  {
    name: 'новые сообщения без сверки с курсором прочтения (U-CR-04)',
    file: NF,
    from: "if (attention !== 'added' && m.seq <= readTo) continue;",
    to: '',
    expect: 'K15',
  },
  {
    name: 'сводка не пересчитывается по прочтению',
    file: NF,
    from: 'return e.seq <= c.lastReadSeq || (focused',
    to: 'return false || (focused',
    expect: 'K15',
  },
  {
    name: 'удаление не трогает сводку',
    file: NF,
    from: '  if (recountSummaries((e) => e.id === id)) publish();',
    to: '',
    expect: 'K15',
  },
  {
    name: 'снятие карточки без сверки с курсором на момент показа',
    file: NF,
    from: 'm.seq <= c.lastReadSeq && c.lastReadSeq > m.readBase',
    to: 'm.seq <= c.lastReadSeq',
    expect: 'K15',
  },
  {
    name: 'выключенное упоминание показано упоминанием',
    file: NF,
    from: "d.demoted ? { ...a.item, kind: 'message' } : a.item",
    to: 'a.item',
    expect: 'K18',
  },
  {
    name: 'догонки перекрываются (U-WR-01)',
    file: NF,
    from: '        void requestCatchUp();',
    to: '        void catchUp();',
    expect: 'K16',
  },
  {
    name: 'снимок реакций без порядка ответов (U-WR-02)',
    file: NF,
    from: '      if (reactionsStale(req, cid)) continue;\n      reactionKeys.delete(key);',
    to: '      reactionKeys.delete(key);',
    expect: 'K17',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
