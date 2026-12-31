#!/usr/bin/env node
// [check-chat-open-context] Гейт беседы, открытой вне списка (Фаза 56, планы 21 и 40; RCH-01, RCH-05).
// Исполняет НАСТОЯЩИЕ сторы openContext, conversations, messages, readTracker, pins, realtime,
// typing и notifier через _rune-harness; заглушены только @trackly/transport/ws и host.call. Имена вымышленные.
//
//   [O1] upsertConversation заявки (открытой, чужой, без открытого контекста) не меняет список,
//        unreadTotal() и не перечитывает im_list;
//   [O2] сводка заявки обновляет контекст, только если открыта она;
//   [O3] заявка не ищется в списке: строка списка с тем же id не меняется;
//   [O4] findConversation: контекст, затем список, иначе undefined;
//   [O5] patchConversation: меняет беседу там, где она лежит, незнакомую не добавляет;
//   [O6] clearOpenContext и сброс пользователя очищают контекст;
//   [O7] диалоги и комнаты по-прежнему добавляются в список и обновляются в нём.
//   [O8] openConversation: курсор из контекста или из переданной сводки; кадр injectFrame ведёт к
//        im_sync, сводка из ответа попадает в контекст;
//   [O9] im_mark_read обновляет контекст, в том числе после ухода из ленты;
//   [O10] закреп и открепление меняют контекст;
//   [O11] кадры origin: 'request' не перечитывают im_list, набор текста при этом виден;
//   [O12] поздние ответы прежней заявки (im_history, im_sync, im_mark_read, закреп) не
//        применяются к новой;
//   [O13] заглушение: request_chat_mute с requestId, без im_list; ошибка откатывает; после серии
//        нажатий остаётся последнее сохранённое значение;
//   [O14] реакция в заявке не доходит до уведомителя раздела «Чат»;
//   [O15] origin из сетевого кадра не принимается: im_list перечитывается.
//   [O16] просмотр реакций и упоминаний заявки (план 22) отправляется, но im_list не перечитывает,
//        и при уходе из ленты тоже; в беседе из списка im_list перечитывается, как раньше.
//   После каждого из O8-O14 список и unreadTotal() прежние, im_list не вызывался.
// Ограничение: чат заявки в приложении этими сторами ещё не открывается (планы 25, 26, 28).
//
// Usage: node scripts/check-chat-open-context.mjs [--selftest]

import { gateMain, installHarness, pkgUrl } from './_rune-harness.mjs';

const TAG = '[check-chat-open-context]';
const CTX = '../../packages/chat/src/stores/openContext.svelte.ts';
const CONV = '../../packages/chat/src/stores/conversations.svelte.ts';
const MSG = '../../packages/chat/src/stores/messages.svelte.ts';
const READ = '../../packages/chat/src/stores/readTracker.svelte.ts';
const PINS = '../../packages/chat/src/stores/pins.svelte.ts';
const RT = '../../packages/chat/src/stores/realtime.svelte.ts';
const REACT = '../../packages/chat/src/stores/reactionSeen.svelte.ts';
const MENTION = '../../packages/chat/src/stores/mentionSeen.svelte.ts';
const NOTIFIER = '../../packages/chat/src/stores/notifier.svelte.ts';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync() { return () => {}; }`,
};

/** Больше REFRESH_DEBOUNCE_MS: отложенный im_list успел бы уйти. */
const SETTLE_MS = 700;

const conv = (id, kind, extra = {}) => ({
  id,
  kind,
  title: `Беседа ${id}`,
  lastSeq: 5,
  lastReadSeq: 2,
  readOnly: false,
  leftSeq: null,
  unreadCount: 3,
  memberNames: ['Иванов И.И.', 'Петров П.П.'],
  ...extra,
});

const msg = (conversationId, seq) => ({
  id: conversationId * 100 + seq,
  conversationId,
  seq,
  rev: seq,
  kind: 'text',
  authorUserId: 2,
  clientMsgId: null,
  isOwn: false,
  bodyJson: '{}',
  bodyText: `Текст ${seq}`,
  createdAtUtc: 0,
});
const page = (id) => ({
  messages: [1, 2, 3, 4, 5].map((s) => msg(id, s)),
  hasOlder: false,
  hasNewer: false,
});
const tick = () => new Promise((r) => setTimeout(r, 20));
/** Ответ, который приходит по команде. */
const deferred = () => {
  const d = {};
  d.promise = new Promise((res, rej) => Object.assign(d, { res, rej }));
  d.promise.catch(() => {}); // отказ, которого мутант не ждёт, не должен ронять процесс
  return d;
};

async function runCases(overrides) {
  const calls = [];
  const args = [];
  const handlers = {};
  const ws = new Set();
  globalThis.__h = { ws };
  installHarness({ stubs: STUBS, overrides });
  const host = await import(pkgUrl('chat', 'host.ts'));
  const list0 = () => [conv(1, 'dialog'), conv(2, 'room', { unreadCount: 0 })];
  host.setChatHost({
    call: async (n, a) => {
      calls.push(n);
      args.push({ n, a });
      if (handlers[n]) return handlers[n](a);
      return { conversations: list0() };
    },
    userId: () => 1,
    now: () => 0,
  });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const cs = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const oc = await import(pkgUrl('chat', 'stores/openContext.svelte.ts'));

  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const ids = () => cs.chatConversations.list.map((c) => c.id);
  const ctx = () => oc.openContext.conversation;
  const start = () => {
    scoped.resetUserScoped();
    cs.chatConversations.list = list0();
  };

  // O1, O2: контекста нет, затем открыта заявка 50.
  start();
  cs.upsertConversation(conv(50, 'request'));
  eq('O1', 'контекста нет: список', ids(), [1, 2]);
  eq('O2', 'контекста нет: сам не открывается', ctx(), null);
  oc.setOpenContext(conv(50, 'request'));
  eq('O1', 'открытие: список', ids(), [1, 2]);
  cs.upsertConversation(conv(50, 'request', { lastSeq: 6, unreadCount: 4 }));
  eq('O1', 'открытая заявка: список', ids(), [1, 2]);
  eq('O1', 'открытая заявка: счётчик', cs.unreadTotal(), 1);
  eq('O2', 'открытая заявка: контекст обновлён', [ctx()?.id, ctx()?.lastSeq], [50, 6]);
  cs.upsertConversation(conv(51, 'request', { lastSeq: 9 }));
  eq('O1', 'чужая заявка: список', ids(), [1, 2]);
  eq('O1', 'чужая заявка: счётчик', cs.unreadTotal(), 1);
  eq('O2', 'чужая заявка: контекст прежний', [ctx()?.id, ctx()?.lastSeq], [50, 6]);
  await new Promise((r) => setTimeout(r, SETTLE_MS));
  eq('O1', 'im_list не перечитан', calls, []);

  // O3: в списке оказалась строка с тем же id.
  start();
  cs.chatConversations.list = [...list0(), conv(50, 'request', { title: 'Строка списка' })];
  cs.upsertConversation(conv(50, 'request', { title: 'Сводка' }));
  eq('O3', 'строка списка', cs.chatConversations.list[2]?.title, 'Строка списка');
  oc.setOpenContext(conv(50, 'request', { title: 'Открыта' }));
  cs.upsertConversation(conv(50, 'request', { title: 'Сводка' }));
  eq('O3', 'строка списка при открытой', cs.chatConversations.list[2]?.title, 'Строка списка');
  eq('O3', 'контекст', ctx()?.title, 'Сводка');

  // O4: тот же id в контексте и в списке.
  eq('O4', 'сначала контекст', oc.findConversation(50)?.title, 'Сводка');
  eq('O4', 'затем список', oc.findConversation(2)?.title, 'Беседа 2');
  eq('O4', 'незнакомая', oc.findConversation(77) === undefined, true);

  // O5
  oc.patchConversation(50, { muted: true });
  eq('O5', 'контекст', [ctx()?.id, ctx()?.muted, ctx()?.title], [50, true, 'Сводка']);
  eq('O5', 'строка списка с тем же id', cs.chatConversations.list[2]?.muted ?? null, null);
  oc.patchConversation(1, { muted: true });
  eq(
    'O5',
    'список',
    cs.chatConversations.list.map((c) => c.muted ?? null),
    [true, null, null],
  );
  eq('O5', 'прочие поля строки', cs.chatConversations.list[0]?.title, 'Беседа 1');
  oc.patchConversation(77, { muted: true });
  eq('O5', 'незнакомая не добавлена', ids(), [1, 2, 50]);

  // O6
  oc.clearOpenContext();
  eq('O6', 'очистка', ctx(), null);
  cs.upsertConversation(conv(50, 'request'));
  eq('O6', 'сводка после закрытия не открывает заявку', ctx(), null);
  oc.setOpenContext(conv(50, 'request'));
  scoped.resetUserScoped();
  eq('O6', 'сброс пользователя', ctx(), null);

  // O7
  start();
  oc.setOpenContext(conv(50, 'request'));
  cs.upsertConversation(conv(2, 'room', { title: 'Новое имя' }));
  eq('O7', 'комната обновлена на месте', cs.chatConversations.list[1]?.title, 'Новое имя');
  cs.upsertConversation(conv(3, 'dialog'));
  cs.upsertConversation(conv(4, 'everyone'));
  eq('O7', 'новые беседы добавлены', ids(), [4, 3, 1, 2]);
  eq('O7', 'контекст не тронут', ctx()?.id, 50);
  scoped.resetUserScoped(); // снимает отложенный im_list

  // Дальше раздел «Чат» запущен целиком: список, уведомитель, набор текста.
  const ms = await import(pkgUrl('chat', 'stores/messages.svelte.ts'));
  const rd = await import(pkgUrl('chat', 'stores/readTracker.svelte.ts'));
  const ps = await import(pkgUrl('chat', 'stores/pins.svelte.ts'));
  const rt = await import(pkgUrl('chat', 'stores/realtime.svelte.ts'));
  const ty = await import(pkgUrl('chat', 'stores/typing.svelte.ts'));
  const nf = await import(pkgUrl('chat', 'stores/notifier.svelte.ts'));
  const toast = await import(pkgUrl('chat', 'toast.svelte.ts'));
  const argsOf = (n) => args.filter((c) => c.n === n).map((c) => c.a);
  const count = (n) => argsOf(n).length;
  const inject = (frame) => rt.injectFrame({ ...frame, origin: 'request' });
  const changed = (id) => inject({ type: 'im_changed', conversationId: id, rev: 9 });
  const state = (id, scope) => inject({ type: 'im_state_changed', conversationId: id, scope });
  handlers.im_reactions_unread = () => ({ items: [] });
  handlers.im_history = (a) => page(a.conversationId);
  handlers.im_sync = () => ({ conversations: [] });
  cs.startChatConversations();
  ty.startChatTyping();
  nf.startNotifier({
    getPrefs: () => ({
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
    }),
    windowFocused: () => true,
    now: () => 0,
    sinks: { onStack() {}, onSystem() {}, onSound() {}, onBadge() {} },
  });
  await tick();
  const quiet = () => {
    calls.length = 0;
    args.length = 0;
  };
  const same = async (code) => {
    await new Promise((r) => setTimeout(r, SETTLE_MS));
    eq(code, 'список прежний', cs.chatConversations.list, list0());
    eq(code, 'unreadTotal() прежний', cs.unreadTotal(), 1);
    eq(code, 'вызовов im_list', count('im_list'), 0);
  };
  const reqConv = (id, extra = {}) => conv(id, 'request', { requestId: id + 1000, ...extra });
  const open = async (id, extra) => {
    oc.setOpenContext(reqConv(id, extra));
    quiet();
    return ms.openConversation(id);
  };

  // O8
  eq('O8', 'лента открыта', await open(50), true);
  eq('O8', 'курсор из контекста', argsOf('im_history')[0], { conversationId: 50, aroundSeq: 3 });
  eq('O8', 'readSeqAtOpen из контекста', ms.chatMessages.readSeqAtOpen, 2);
  handlers.im_sync = () => ({
    conversations: [{ conversation: reqConv(50, { lastSeq: 6 }), messages: [msg(50, 6)] }],
  });
  changed(50);
  await tick();
  eq('O8', 'im_sync по кадру', argsOf('im_sync')[0]?.conversationIds, [50]);
  eq('O8', 'сообщение в ленте', ms.chatMessages.items.at(-1)?.seq, 6);
  eq('O8', 'сводка в контексте', ctx()?.lastSeq, 6);
  await same('O8');
  handlers.im_sync = () => ({ conversations: [] });
  quiet();
  await ms.openConversation(50, { summary: reqConv(50, { lastReadSeq: 4, unreadCount: 1 }) });
  eq('O8', 'курсор из сводки', argsOf('im_history')[0], { conversationId: 50, aroundSeq: 5 });
  eq('O8', 'readSeqAtOpen из сводки', ms.chatMessages.readSeqAtOpen, 4);

  // O9
  handlers.im_mark_read = (a) =>
    reqConv(a.conversationId, { lastReadSeq: a.upToSeq, unreadCount: 5 - a.upToSeq });
  const see = (seq) => {
    rd.noteVisible(seq, 1, 0);
    rd.evaluate(1000);
  };
  await open(50);
  rd.startTracking(50, 2);
  rd.setForeground({ visible: true, focused: true });
  see(4);
  await same('O9');
  eq('O9', 'im_mark_read', argsOf('im_mark_read'), [{ conversationId: 50, upToSeq: 4 }]);
  eq('O9', 'курсор в контексте', [ctx()?.lastReadSeq, ctx()?.unreadCount], [4, 1]);
  see(5);
  rd.stopTracking();
  await same('O9');
  eq('O9', 'прочтение при уходе', [ctx()?.lastReadSeq, ctx()?.unreadCount], [5, 0]);

  // O10
  await open(50);
  handlers.im_message_pin = (a) =>
    a.messageId === null
      ? null
      : { id: a.messageId, seq: 3, authorFullName: 'Иванов И.И.', preview: 'Текст 3' };
  eq('O10', 'закреп удался', await ps.pinMessage(50, 5003), true);
  eq('O10', 'плашка в контексте', ctx()?.pinnedMessage?.id, 5003);
  await ps.unpinMessage(50);
  eq('O10', 'плашка снята', ctx()?.pinnedMessage, null);
  await same('O10');

  // O11
  await open(50);
  changed(50);
  changed(51);
  for (const scope of ['read', 'list', 'mute', 'reaction']) state(50, scope);
  inject({
    type: 'im_typing',
    conversationId: 50,
    userId: 2,
    userName: 'Петров П.П.',
    state: 'typing',
  });
  eq('O11', 'набор текста виден', ty.typingEntries(50).length, 1);
  await same('O11');
  eq('O14', 'реакции запросил уведомитель', count('im_reactions_unread'), 0);

  // O12: ответы заявки 50 приходят, когда открыта 51.
  const slow = { im_history: deferred(), im_sync: deferred(), im_message_pin: deferred() };
  slow.im_mark_read = deferred();
  await open(50);
  rd.startTracking(50, 2);
  see(4);
  handlers.im_sync = () => slow.im_sync.promise;
  handlers.im_message_pin = () => slow.im_message_pin.promise;
  handlers.im_mark_read = () => slow.im_mark_read.promise;
  changed(50);
  const latePin = ps.pinMessage(50, 5003);
  rd.stopTracking(); // отправляет прочитанное сразу
  handlers.im_history = (a) =>
    a.conversationId === 50 ? slow.im_history.promise : page(a.conversationId);
  const lateOpen = ms.openConversation(50);
  await tick();
  eq('O12', 'прочтение ушло', count('im_mark_read'), 1);
  oc.setOpenContext(reqConv(51));
  await ms.openConversation(51);
  const before = JSON.stringify([ctx(), ms.chatMessages]);
  slow.im_history.res(page(50));
  slow.im_sync.res({
    conversations: [{ conversation: reqConv(50, { lastSeq: 6 }), messages: [msg(50, 6)] }],
  });
  slow.im_message_pin.res({ id: 5003, seq: 3, authorFullName: null, preview: 'Текст 3' });
  slow.im_mark_read.res(reqConv(50, { lastReadSeq: 4 }));
  await Promise.all([lateOpen, latePin]);
  await tick();
  eq('O12', 'новая заявка не изменилась', JSON.stringify([ctx(), ms.chatMessages]), before);
  await same('O12');

  // O13
  const mutedNow = () => ctx()?.muted ?? null;
  const toasts = () => toast.chatToasts.items.length;
  toast.chatToasts.items = [];
  handlers.request_chat_mute = () => null;
  await open(50, { muted: false });
  const saving = cs.setConversationMuted(50, true);
  eq('O13', 'значение меняется сразу', mutedNow(), true);
  await saving;
  eq('O13', 'аргументы', argsOf('request_chat_mute'), [{ requestId: 1050, muted: true }]);
  eq('O13', 'im_mute не зовётся', count('im_mute'), 0);
  eq('O13', 'сохранённое осталось', [mutedNow(), toasts()], [true, 0]);
  handlers.request_chat_mute = () => Promise.reject(new Error('boom'));
  await cs.setConversationMuted(50, false);
  eq('O13', 'ошибка: откат и тост', [mutedNow(), toasts()], [true, 1]);
  /** Два быстрых нажатия (выключить, включить); ответы приходят в порядке order. */
  const twoClicks = async (order, outcome) => {
    await open(50, { muted: true });
    const ds = [deferred(), deferred()];
    const queue = [...ds];
    handlers.request_chat_mute = () => queue.shift().promise;
    const both = [cs.setConversationMuted(50, false), cs.setConversationMuted(50, true)];
    for (const i of order) {
      if (outcome[i]) ds[i].res(null);
      else ds[i].rej(new Error('boom'));
      await tick();
    }
    await Promise.all(both);
    return mutedNow();
  };
  eq('O13', 'удался только первый', await twoClicks([0, 1], [true, false]), false);
  eq('O13', 'первый удался после отказа второго', await twoClicks([1, 0], [true, false]), false);
  eq('O13', 'удались оба, первый ответил позже', await twoClicks([1, 0], [true, true]), true);
  eq('O13', 'не удался ни один', await twoClicks([0, 1], [false, false]), true);
  // Ответ приходит, когда открыта другая заявка.
  await open(50, { muted: false });
  const lateMute = deferred();
  handlers.request_chat_mute = () => lateMute.promise;
  const muting = cs.setConversationMuted(50, true);
  oc.setOpenContext(reqConv(51, { muted: false }));
  lateMute.rej(new Error('boom'));
  await muting;
  eq('O13', 'другая заявка не тронута', [ctx()?.id, mutedNow()], [51, false]);
  await same('O13');

  // O15
  quiet();
  for (const h of [...ws]) h({ type: 'im_changed', conversationId: 1, rev: 9, origin: 'request' });
  await new Promise((r) => setTimeout(r, SETTLE_MS));
  eq('O15', 'im_list после сетевого кадра', count('im_list'), 1);

  // O16
  const rs = await import(pkgUrl('chat', 'stores/reactionSeen.svelte.ts'));
  const mn = await import(pkgUrl('chat', 'stores/mentionSeen.svelte.ts'));
  rd.setConfirmedListener((seqs) => {
    rs.noteConfirmed(seqs);
    mn.noteMentionConfirmed(seqs);
  });
  handlers.im_mark_read = (a) =>
    conv(a.conversationId, a.conversationId === 50 ? 'request' : 'dialog');
  handlers.im_reactions_seen = () => ({});
  handlers.im_mentions_seen = () => ({});
  handlers.im_history = (a) => {
    const p = page(a.conversationId);
    p.messages[3].mentionUnseen = true;
    return p;
  };
  handlers.im_reactions_unread = (a) => ({
    items: [3, 5].map((seq) => ({ messageId: a.conversationId * 100 + seq, seq, emoji: '👍' })),
  });
  const view = async (id) => {
    await ms.openConversation(id);
    rd.startTracking(id, 2);
    await rs.loadForConversation(id);
    quiet();
    see(3); // реакция
    see(4); // упоминание, добавленное правкой
    await new Promise((r) => setTimeout(r, SETTLE_MS));
  };
  /** Уходит из ленты сразу после просмотра: пакет реакций отправляет сам уход. */
  const leave = () => {
    see(5);
    rd.stopTracking();
    rs.resetReactions();
  };
  oc.setOpenContext(reqConv(50));
  await view(50);
  eq('O16', 'просмотр отправлен', [count('im_reactions_seen'), count('im_mentions_seen')], [1, 1]);
  await same('O16');
  leave();
  oc.clearOpenContext(); // раньше ответа сервера
  eq('O16', 'просмотр отправлен при уходе', count('im_reactions_seen'), 2);
  await same('O16');
  const listed = async (seen) => {
    await new Promise((r) => setTimeout(r, SETTLE_MS));
    eq('O16', `беседа из списка: ${seen}`, count('im_list') > 0, true);
  };
  await view(1);
  await listed('просмотр');
  quiet();
  leave();
  await listed('уход');
  return bad;
}

const BRANCH =
  '  if (isRequest(dto.kind)) {\n' +
  '    if (openContext.conversation?.id === dto.id) setOpenContext(dto);\n' +
  '    return;\n' +
  '  }\n';
const SEARCH =
  '  const i = chatConversations.list.findIndex((c) => c.id === dto.id);\n  if (i < 0) {\n';
const CTX_FIRST =
  '  if (openContext.conversation?.id === id) return openContext.conversation;\n' +
  '  return chatConversations.list.find((c) => c.id === id);\n';

const ORIGIN_CHECK = "  if (frame.origin === 'request') return;\n";

const MUTANTS = [
  {
    name: 'ветки isRequest нет: заявка попадает в список',
    file: CONV,
    from: BRANCH,
    to: '',
    expect: 'O1',
  },
  {
    name: 'upsertConversation сначала ищет заявку в списке',
    file: CONV,
    edits: [
      [BRANCH, ''],
      [SEARCH, SEARCH.replace('  if (i < 0) {\n', `  if (i < 0) {\n${BRANCH}`)],
    ],
    expect: 'O3',
  },
  {
    name: 'сводка любой заявки занимает контекст',
    file: CONV,
    from: 'if (openContext.conversation?.id === dto.id) setOpenContext(dto);',
    to: 'setOpenContext(dto);',
    expect: 'O2',
  },
  {
    name: 'сводка открытой заявки теряется',
    file: CONV,
    from: '    if (openContext.conversation?.id === dto.id) setOpenContext(dto);\n',
    to: '',
    expect: 'O2',
  },
  {
    name: 'findConversation сначала ищет в списке',
    file: CTX,
    from: CTX_FIRST,
    to:
      '  const c = chatConversations.list.find((c) => c.id === id);\n' +
      '  if (c) return c;\n' +
      '  if (openContext.conversation?.id === id) return openContext.conversation;\n',
    expect: 'O4',
  },
  {
    name: 'patchConversation не знает контекста',
    file: CTX,
    from: '    openContext.conversation = { ...openContext.conversation, ...patch };\n    return;\n',
    to: '',
    expect: 'O5',
  },
  {
    name: 'контекст переживает смену пользователя',
    file: CTX,
    from: 'registerUserScopedReset(clearOpenContext);',
    to: '',
    expect: 'O6',
  },
  {
    name: 'список перечитывается по кадру заявки',
    file: CONV,
    from: ORIGIN_CHECK,
    to: '',
    expect: 'O11',
  },
  {
    name: 'origin принимается из сети',
    file: RT,
    from: "rev: typeof r.rev === 'number' ? r.rev : 0,\n",
    to:
      "rev: typeof r.rev === 'number' ? r.rev : 0,\n" +
      "      origin: r.origin === 'request' ? 'request' : undefined,\n",
    expect: 'O15',
  },
  {
    name: 'messages ищет беседу прямо в списке',
    file: MSG,
    edits: [
      [
        "import { upsertConversation } from './conversations.svelte';",
        "import { chatConversations, upsertConversation } from './conversations.svelte';",
      ],
      ['findConversation(id);', 'chatConversations.list.find((c) => c.id === id);'],
    ],
    expect: 'O8',
  },
  {
    name: 'переданная сводка не читается',
    file: MSG,
    from: 'opts.summary ?? ',
    to: '',
    expect: 'O8',
  },
  {
    name: 'injectFrame никому не раздаёт',
    file: RT,
    from: '  for (const h of [...frameHandlers]) h(frame);\n',
    to: '',
    expect: 'O8',
  },
  {
    name: 'readTracker ищет беседу прямо в списке',
    file: READ,
    edits: [
      [
        "import { upsertConversation } from './conversations.svelte';",
        "import { chatConversations, upsertConversation } from './conversations.svelte';",
      ],
      [
        'if (findConversation(conversationId)) upsertConversation(res);',
        'if (chatConversations.list.some((c) => c.id === conversationId)) upsertConversation(res);',
      ],
    ],
    expect: 'O9',
  },
  {
    name: 'закреп не пишется в беседу',
    file: PINS,
    from: '  patchConversation(conversationId, { pinnedMessage: pinned });\n',
    to: '',
    expect: 'O10',
  },
  {
    name: 'поздняя страница прежней заявки применяется',
    file: MSG,
    from: '    if (mine !== token) return false;\n    if (!page) {',
    to: '    if (!page) {',
    expect: 'O12',
  },
  {
    name: 'заявка заглушается через im_mute',
    file: CONV,
    from: '  if (known && isRequest(known.kind)) return setRequestMuted(known, muted);\n',
    to: '',
    expect: 'O13',
  },
  {
    name: 'ошибка заглушения заявки не откатывается',
    file: CONV,
    from: 'patchConversation(id, { muted: entry.base });',
    to: '',
    expect: 'O13',
  },
  {
    name: 'поздний ответ раннего нажатия побеждает',
    file: CONV,
    from: 'if (req > entry.baseReq) {',
    to: 'if (req > 0) {',
    expect: 'O13',
  },
  {
    name: 'просмотр реакции в заявке перечитывает im_list',
    file: REACT,
    from: '  if (!outsideList) scheduleRefresh();',
    to: '  scheduleRefresh();',
    expect: 'O16',
  },
  {
    name: 'уход из заявки перечитывает im_list',
    file: REACT,
    from: '  const refresh = !outsideList;',
    to: '  const refresh = leaving !== null && !isOutsideList(-1);',
    expect: 'O16',
  },
  {
    name: 'просмотр упоминания в заявке перечитывает im_list',
    file: MENTION,
    from: 'if (refresh && mine === session)',
    to: 'if (mine === session)',
    expect: 'O16',
  },
  {
    name: 'беседа из списка после просмотра реакции не перечитывается',
    file: REACT,
    from: '  outsideList = isOutsideList(conversationId);',
    to: '  outsideList = true;',
    expect: 'O16',
  },
  {
    name: 'уведомитель чата берёт кадр заявки',
    file: NOTIFIER,
    from: ORIGIN_CHECK,
    to: '',
    expect: 'O14',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
