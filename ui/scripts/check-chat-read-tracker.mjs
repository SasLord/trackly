#!/usr/bin/env node
// [check-chat-read-tracker] Поведенческий гейт ядра прочтения (фаза 48, план 17; CHT-07/CHT-08,
// D-05/D-06/D-07; угрозы T-48-17-01 ложное «прочитано», T-48-17-02 шторм, T-48-17-03 остатки).
// Исполняет НАСТОЯЩИЕ readTracker.svelte.ts + messages/conversations/realtime + readDecision через
// _rune-harness; заглушены только @trackly/transport/ws и host.call. Время — аргумент (nowMs),
// отправка пакетируется реальным таймером 500 мс. Данные — fixtures/chat-read-tracker/cases.json.
//
//   [T1] прочитано только после удержания >= 300 мс при доле >= 0.6; падение доли перезапускает отсчёт;
//        исчезнувшее с экрана (noteHidden) не читается;
//   [T2] фон/потеря фокуса: сообщение, бывшее на экране в фоне, не читается; возврат начинает отсчёт заново;
//   [T3] im_mark_read: один пакет на серию, upToSeq = максимум, повтор того же значения не шлётся,
//        свежая сводка из ответа применена в список бесед; ошибка оставляет sent, следующая отметка повторяет;
//   [T4] разделитель фиксируется при открытии и не двигается по мере чтения;
//   [T5] возврат из фона с новыми чужими сообщениями переставляет разделитель; без новых — не трогает;
//   [T6] смена беседы и смена пользователя сбрасывают состояние; ответ прежней сессии не пишет в стор;
//   [T7] readObserver.ts импортируется в Node (без DOM на уровне модуля).
//   [T8] уход из беседы отправляет прочитанное и гасит счётчик; ресинк повторяет неушедшее (WR-04);
//   [T9] readObserver на поддельном DOM: сообщение в 40 раз выше ленты читается, хотя пороги
//        IntersectionObserver больше не пересекаются; едва видимое — нет (CR-05).
//   [T10] реакция на подтверждённо просмотренное сообщение: один пакет im_reactions_seen, сводка перечитана;
//   [T11] не прошедшее порог или бывшее в фоне сообщение реакцию не гасит;
//   [T12] nextTarget: самое раннее вне видимой области, повтор — следующее;
//   [T13] кадр scope reaction перечитывает items; устаревший ответ после закрытия отбрасывается;
//   [T14] повторное удержание того же сообщения не шлёт второй пакет;
//   [T16] чат скрыт другим экраном (setReadHidden, D-25): не читается, события окна признак не
//        перебивают, после показа удержание начинается заново; скрыт раздел «Чат», а открыта лента
//        заявки (владелец request) - она читается, и наоборот;
//   [T15] реакция на уже просмотренное видимое сообщение и подтверждение раньше загрузки реакций
//         гасятся; уход из беседы в окне дебаунса отправляет просмотренное (U-WR-03).
// Ограничение: IntersectionObserver, фокус окна и реальная видимость — только в приложении
// (UNVERIFIED до живой проверки Плана 33).
//
// Usage: node scripts/check-chat-read-tracker.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-read-tracker]';
const TRK = '../../packages/chat/src/stores/readTracker.svelte.ts';
const RSN = '../../packages/chat/src/stores/reactionSeen.svelte.ts';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { globalThis.__h.ws.add(h); return () => globalThis.__h.ws.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};

const msg = (m, fx) => ({
  id: 100 + m.seq,
  conversationId: fx.conversation.id,
  seq: m.seq,
  rev: 1,
  kind: 'text',
  authorUserId: m.own ? fx.me : fx.peer,
  clientMsgId: null,
  isOwn: m.own,
  bodyJson: '{}',
  bodyText: 'Текст ' + m.seq,
  createdAtUtc: 1000 + m.seq,
});

async function runCases(overrides) {
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-read-tracker/cases.json'), 'utf8'),
  );
  const H = {
    calls: [],
    fail: false,
    hold: null,
    resync: new Set(),
    ws: new Set(),
    reactions: [],
    keepOnSeen: false,
    holdUnread: null,
  };
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  hostMod.setChatHost({
    userId: () => fx.me,
    now: () => 2000,
    call: async (name, args) => {
      H.calls.push({ name, args });
      if (name === 'im_reactions_unread') {
        const snapshot = H.reactions.map((r) => ({ ...r }));
        if (H.holdUnread) await H.holdUnread;
        return { items: snapshot };
      }
      if (name === 'im_reactions_seen') {
        if (!H.keepOnSeen) {
          H.reactions = H.reactions.filter((r) => !args.messageIds.includes(r.messageId));
        }
        return {};
      }
      if (name === 'im_list') return { conversations: [{ ...fx.conversation }] };
      if (H.fail) throw { code: 'NETWORK_ERROR', message: 'нет связи' };
      if (H.hold) await H.hold;
      return { ...fx.conversation, lastReadSeq: args.upToSeq, unreadCount: 6 - args.upToSeq };
    },
  });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const conv = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const mess = await import(pkgUrl('chat', 'stores/messages.svelte.ts'));
  const t = await import(pkgUrl('chat', 'stores/readTracker.svelte.ts'));
  const R = t.chatRead;
  const rs = await import(pkgUrl('chat', 'stores/reactionSeen.svelte.ts'));
  const rt = await import(pkgUrl('chat', 'stores/realtime.svelte.ts'));

  const bad = [];
  const expect = (code, cond, msgText) => {
    if (!cond) bad.push(`[${code}] ${msgText}`);
  };
  const marks = () => H.calls.filter((c) => c.name === 'im_mark_read');
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const FG = { visible: true, focused: true };
  const open = () => {
    H.calls = [];
    H.fail = false;
    H.hold = null;
    conv.chatConversations.list = [{ ...fx.conversation }];
    mess.chatMessages.items = fx.messages.map((m) => msg(m, fx));
    t.setForeground(FG);
    t.startTracking(fx.conversation.id, fx.readSeqAtOpen);
  };

  // T1
  open();
  t.noteVisible(4, 1, 0);
  t.evaluate(100);
  expect('T1', R.maxVisibleSeq === 3, `до 300 мс прочитано: ${R.maxVisibleSeq}`);
  t.evaluate(400);
  expect('T1', R.maxVisibleSeq === 4, `после 300 мс не прочитано: ${R.maxVisibleSeq}`);
  t.noteVisible(5, 0.3, 0);
  t.evaluate(5000);
  expect('T1', R.maxVisibleSeq === 4, `доля 0.3 прочитана: ${R.maxVisibleSeq}`);
  t.noteVisible(5, 1, 6000);
  t.noteVisible(5, 0.3, 6200);
  t.noteVisible(5, 1, 6250);
  t.evaluate(6400);
  expect('T1', R.maxVisibleSeq === 4, `падение доли не перезапустило отсчёт: ${R.maxVisibleSeq}`);
  t.noteHidden(5);
  t.noteVisible(6, 1, 7000);
  t.noteHidden(6);
  t.evaluate(9000);
  expect('T1', R.maxVisibleSeq === 4, `ушедшее с экрана прочитано: ${R.maxVisibleSeq}`);
  t.stopTracking();

  // T2
  open();
  t.setForeground({ visible: false, focused: true });
  t.noteVisible(4, 1, 0);
  t.evaluate(1000);
  expect('T2', R.maxVisibleSeq === 3, `в фоне прочитано: ${R.maxVisibleSeq}`);
  t.setForeground({ visible: true, focused: false });
  t.evaluate(2000);
  expect('T2', R.maxVisibleSeq === 3, `без фокуса прочитано: ${R.maxVisibleSeq}`);
  t.setForeground(FG);
  t.noteVisible(4, 1, 3000);
  t.setForeground({ visible: false, focused: true });
  t.setForeground(FG);
  t.evaluate(3350);
  expect('T2', R.maxVisibleSeq === 3, `удержание не сброшено после фона: ${R.maxVisibleSeq}`);
  t.evaluate(3700);
  expect('T2', R.maxVisibleSeq === 4, `после возврата не дочитано: ${R.maxVisibleSeq}`);
  t.stopTracking();

  // T3
  open();
  t.noteVisible(4, 1, 0);
  t.noteVisible(5, 1, 0);
  t.noteVisible(6, 1, 0);
  t.evaluate(400);
  t.evaluate(450);
  expect('T3', marks().length === 0, 'отправка без дебаунса');
  await wait(650);
  expect('T3', marks().length === 1, `пакетов: ${marks().length}`);
  expect(
    'T3',
    marks()[0]?.args.upToSeq === 6 && marks()[0]?.args.conversationId === fx.conversation.id,
    `аргументы: ${JSON.stringify(marks()[0]?.args)}`,
  );
  expect('T3', R.sentSeq === 6, `sentSeq: ${R.sentSeq}`);
  expect(
    'T3',
    conv.chatConversations.list[0].lastReadSeq === 6 &&
      conv.chatConversations.list[0].unreadCount === 0,
    'сводка из ответа не применена к списку',
  );
  t.noteVisible(6, 1, 1000);
  t.evaluate(2000);
  t.noteVisible(4, 1, 1000);
  t.evaluate(2000);
  await wait(650);
  expect('T3', marks().length === 1, `повтор того же/меньшего значения: ${marks().length}`);
  t.stopTracking();
  // ошибка отправки
  open();
  H.fail = true;
  t.noteVisible(4, 1, 0);
  t.evaluate(400);
  await wait(650);
  expect('T3', R.sentSeq === 3, `sentSeq после ошибки: ${R.sentSeq}`);
  H.fail = false;
  t.noteVisible(5, 1, 500);
  t.evaluate(900);
  await wait(650);
  expect('T3', R.sentSeq === 5, `повтор после ошибки не прошёл: ${R.sentSeq}`);
  t.stopTracking();

  // T4
  open();
  expect('T4', R.dividerSeq === 4, `разделитель при открытии: ${R.dividerSeq}`);
  for (const s of [4, 5, 6]) t.noteVisible(s, 1, 0);
  t.evaluate(400);
  expect('T4', R.maxVisibleSeq === 6, `чтение не дошло: ${R.maxVisibleSeq}`);
  expect('T4', R.dividerSeq === 4, `разделитель сдвинулся при чтении: ${R.dividerSeq}`);
  t.stopTracking();

  // T5
  open();
  for (const s of [4, 5, 6]) t.noteVisible(s, 1, 0);
  t.evaluate(400);
  t.setForeground({ visible: false, focused: true });
  t.setForeground(FG);
  expect('T5', R.dividerSeq === 4, `возврат без новых тронул разделитель: ${R.dividerSeq}`);
  t.setForeground({ visible: false, focused: true });
  mess.chatMessages.items = [...mess.chatMessages.items, msg({ seq: 7, own: true }, fx)];
  t.setForeground(FG);
  expect('T5', R.dividerSeq === 4, `своё сообщение в фоне тронуло разделитель: ${R.dividerSeq}`);
  t.setForeground({ visible: false, focused: true });
  mess.chatMessages.items = [
    ...mess.chatMessages.items,
    ...fx.background.map((m) => msg({ ...m, seq: m.seq + 1 }, fx)),
  ];
  t.setForeground(FG);
  expect('T5', R.dividerSeq === 8, `разделитель не переставлен на первое новое: ${R.dividerSeq}`);
  t.stopTracking();
  // открыта в фоне
  H.calls = [];
  conv.chatConversations.list = [{ ...fx.conversation }];
  mess.chatMessages.items = fx.messages.map((m) => msg(m, fx));
  t.setForeground({ visible: false, focused: false });
  t.startTracking(fx.conversation.id, 6);
  expect(
    'T5',
    R.dividerSeq === null,
    `разделитель при полностью прочитанной беседе: ${R.dividerSeq}`,
  );
  mess.chatMessages.items = [...mess.chatMessages.items, msg({ seq: 9, own: false }, fx)];
  t.setForeground(FG);
  expect(
    'T5',
    R.dividerSeq === 9,
    `открытая в фоне беседа не получила разделитель: ${R.dividerSeq}`,
  );
  t.stopTracking();

  // T6
  open();
  for (const s of [4, 5]) t.noteVisible(s, 1, 0);
  t.evaluate(400);
  let release;
  H.hold = new Promise((r) => (release = r));
  await wait(650);
  t.startTracking(99, 0);
  release();
  await wait(50);
  expect(
    'T6',
    R.conversationId === 99 && R.maxVisibleSeq === 0 && R.sentSeq === 0,
    `смена беседы не сбросила состояние: ${JSON.stringify(R)}`,
  );
  H.hold = null;
  conv.chatConversations.list = [{ ...fx.conversation }];
  t.startTracking(fx.conversation.id, fx.readSeqAtOpen);
  t.noteVisible(4, 1, 0);
  t.evaluate(400);
  scoped.resetUserScoped();
  expect(
    'T6',
    R.conversationId === null && R.maxVisibleSeq === 0 && R.dividerSeq === null && !R.foreground,
    `смена пользователя не очистила стор: ${JSON.stringify(R)}`,
  );
  const n = marks().length;
  await wait(650);
  expect('T6', marks().length === n, 'после сброса ушла отметка прежнего пользователя');

  // T7
  const ro = await import(pkgUrl('chat', 'readObserver.ts'));
  expect('T7', typeof ro.attachReadObserver === 'function', 'attachReadObserver не экспортирован');

  // T8
  open();
  t.noteVisible(6, 1, 0);
  t.evaluate(400);
  t.stopTracking();
  await wait(50);
  expect('T8', marks()[0]?.args.upToSeq === 6, 'уход из беседы потерял прочитанное');
  expect('T8', conv.chatConversations.list[0].unreadCount === 0, 'счётчик не погас после ухода');
  rt.startChatRealtime();
  open();
  H.fail = true;
  t.noteVisible(6, 1, 0);
  t.evaluate(400);
  await wait(650);
  H.fail = false;
  for (const h of [...H.resync]) h();
  await wait(50);
  expect('T8', R.sentSeq === 6, `ресинк не повторил отметку: ${R.sentSeq}`);
  t.stopTracking();
  rt.stopChatRealtime();

  // T9
  let ioCb;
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
  const noop = () => {};
  globalThis.document = {
    visibilityState: 'visible',
    hasFocus: () => true,
    addEventListener: noop,
    removeEventListener: noop,
  };
  globalThis.window = { addEventListener: noop, removeEventListener: noop };
  const rect = (top, height) => ({ top, height, bottom: top + height });
  const box = { top: 0 };
  const tall = new globalThis.HTMLElement();
  tall.dataset = { seq: '6' };
  tall.getBoundingClientRect = () => rect(box.top, 20000);
  const root = new globalThis.HTMLElement();
  root.clientHeight = 500;
  root.getBoundingClientRect = () => rect(0, 500);
  root.querySelectorAll = () => [tall];
  open();
  let clock = 0;
  const detach = ro.attachReadObserver(root, t.readTrackerApi, { tickMs: 5, now: () => clock });
  // вошло в область нижним краем ленты: видно 40 px
  box.top = 460;
  ioCb([
    {
      target: tall,
      isIntersecting: true,
      intersectionRatio: 0.002,
      intersectionRect: { height: 40 },
      boundingClientRect: { height: 20000 },
      rootBounds: { height: 500 },
    },
  ]);
  await wait(30);
  clock = 1000;
  await wait(30);
  expect('T9', R.maxVisibleSeq === 3, `едва видимое прочитано: ${R.maxVisibleSeq}`);
  box.top = -4000; // прокрутили: сообщение заполняет область, событий больше нет
  await wait(30);
  clock = 2000;
  await wait(30);
  expect('T9', R.maxVisibleSeq === 6, `длинное сообщение не прочитано: ${R.maxVisibleSeq}`);
  detach();
  t.stopTracking();

  // T10-T14: непрочитанные реакции (ALR-08, D-08)
  const react = (seq) => ({
    messageId: 100 + seq,
    conversationId: fx.conversation.id,
    seq,
    reactorUserId: fx.peer,
    reactorFullName: 'Петров П.П.',
    emoji: '👍',
    createdAtUtc: 1000 + seq,
    messagePreview: 'Текст ' + seq,
  });
  const seenCalls = () => H.calls.filter((c) => c.name === 'im_reactions_seen');
  const listCalls = () => H.calls.filter((c) => c.name === 'im_list');
  const openReactions = async () => {
    open();
    H.reactions = [react(2), react(5)];
    H.keepOnSeen = false;
    H.holdUnread = null;
    await rs.loadForConversation(fx.conversation.id);
    t.setConfirmedListener(rs.noteConfirmed);
  };
  const closeReactions = () => {
    t.setConfirmedListener(null);
    t.stopTracking();
    rs.resetReactions();
  };

  // T10
  await openReactions();
  expect('T10', rs.chatReactions.items.length === 2, `загружено: ${rs.chatReactions.items.length}`);
  t.noteVisible(5, 1, 0);
  t.evaluate(400);
  expect('T10', seenCalls().length === 0, 'пакет без дебаунса');
  await wait(650);
  expect('T10', seenCalls().length === 1, `пакетов im_reactions_seen: ${seenCalls().length}`);
  expect(
    'T10',
    JSON.stringify(seenCalls()[0]?.args) ===
      JSON.stringify({ conversationId: fx.conversation.id, messageIds: [105] }),
    `аргументы: ${JSON.stringify(seenCalls()[0]?.args)}`,
  );
  expect(
    'T10',
    rs.chatReactions.items.length === 1 && rs.chatReactions.items[0].seq === 2,
    'просмотренная реакция не убрана локально',
  );
  await wait(700);
  expect('T10', listCalls().length >= 1, 'сводка беседы не перечитана');
  closeReactions();

  // T11
  await openReactions();
  t.noteVisible(5, 0.3, 0);
  t.evaluate(5000);
  t.setForeground({ visible: false, focused: true });
  t.noteVisible(2, 1, 6000);
  t.evaluate(8000);
  await wait(650);
  expect('T11', seenCalls().length === 0, `погашено без права: ${seenCalls().length}`);
  expect('T11', rs.chatReactions.items.length === 2, 'реакции убраны без просмотра');
  closeReactions();

  // T12
  await openReactions();
  expect('T12', rs.nextTarget(new Set()) === 2, 'не самое раннее');
  expect('T12', rs.nextTarget(new Set(), 2) === 5, 'повтор не к следующему');
  expect('T12', rs.nextTarget(new Set([2])) === 5, 'видимое не пропущено');
  expect('T12', rs.nextTarget(new Set([2, 5])) === null, 'всё видимо, а цель есть');
  closeReactions();

  // T13
  await openReactions();
  rt.startChatRealtime();
  H.reactions = [react(5)];
  const frame = (scope, conversationId) => {
    for (const h of [...H.ws]) h({ type: 'im_state_changed', scope, conversationId });
  };
  frame('reaction', fx.conversation.id);
  await wait(50);
  expect('T13', rs.chatReactions.items.length === 1, 'кадр reaction не перечитал items');
  H.reactions = [];
  frame('reaction', 99);
  await wait(50);
  expect('T13', rs.chatReactions.items.length === 1, 'кадр чужой беседы перечитал items');
  H.reactions = [react(2), react(5)];
  let releaseU;
  H.holdUnread = new Promise((r) => (releaseU = r));
  frame('reaction', fx.conversation.id);
  await wait(20);
  rs.resetReactions();
  releaseU();
  await wait(50);
  expect(
    'T13',
    rs.chatReactions.items.length === 0 && rs.chatReactions.conversationId === null,
    `устаревший ответ применён: ${rs.chatReactions.items.length}`,
  );
  rt.stopChatRealtime();
  closeReactions();

  // T14
  await openReactions();
  rt.startChatRealtime();
  H.keepOnSeen = true;
  t.noteVisible(5, 1, 0);
  t.evaluate(400);
  t.noteVisible(5, 1, 500);
  t.evaluate(900);
  await wait(650);
  expect('T14', seenCalls().length === 1, `пакетов в окне дебаунса: ${seenCalls().length}`);
  for (const h of [...H.ws]) {
    h({ type: 'im_state_changed', scope: 'reaction', conversationId: fx.conversation.id });
  }
  await wait(50);
  t.noteVisible(5, 1, 1000);
  t.evaluate(1400);
  await wait(650);
  expect('T14', seenCalls().length === 1, `повтор уже отправленного: ${seenCalls().length}`);
  rt.stopChatRealtime();
  closeReactions();
  // T15: реакция на уже просмотренное и не уходившее с экрана сообщение гасится (U-WR-03).
  await openReactions();
  rt.startChatRealtime();
  H.reactions = [react(2)];
  frame('reaction', fx.conversation.id);
  await wait(30);
  t.noteVisible(5, 1, 0);
  t.evaluate(400);
  H.reactions = [react(2), react(5)];
  frame('reaction', fx.conversation.id);
  await wait(30);
  t.evaluate(500);
  t.evaluate(900);
  await wait(650);
  expect(
    'T15',
    seenCalls().some((c) => c.args.messageIds.includes(105)),
    `реакция на видимое сообщение не погашена: ${JSON.stringify(seenCalls().map((c) => c.args))}`,
  );
  rt.stopChatRealtime();
  closeReactions();
  // Подтверждение пришло раньше ответа im_reactions_unread при открытии беседы.
  open();
  H.reactions = [react(2), react(5)];
  H.keepOnSeen = false;
  let releaseO;
  H.holdUnread = new Promise((r) => (releaseO = r));
  const loading = rs.loadForConversation(fx.conversation.id);
  t.setConfirmedListener(rs.noteConfirmed);
  t.noteVisible(5, 1, 0);
  t.evaluate(400);
  releaseO();
  await loading;
  H.holdUnread = null;
  t.evaluate(500);
  t.evaluate(900);
  await wait(650);
  expect(
    'T15',
    seenCalls().some((c) => c.args.messageIds.includes(105)),
    'подтверждение до загрузки реакций потеряно',
  );
  closeReactions();
  // Уход из беседы в окне дебаунса отправляет просмотренное, а не теряет его.
  await openReactions();
  t.noteVisible(5, 1, 0);
  t.evaluate(400);
  closeReactions();
  await wait(30);
  expect(
    'T15',
    seenCalls().length === 1 && seenCalls()[0].args.messageIds.includes(105),
    `уход из беседы потерял просмотренное: ${seenCalls().length}`,
  );
  // T16
  open();
  t.setReadHidden('shell', true);
  t.noteVisible(4, 1, 0);
  t.evaluate(1000);
  expect('T16', R.maxVisibleSeq === 3, `в скрытом чате прочитано: ${R.maxVisibleSeq}`);
  t.setForeground(FG);
  t.noteVisible(4, 1, 2000);
  t.evaluate(3000);
  expect('T16', R.maxVisibleSeq === 3, `событие окна перебило скрытие: ${R.maxVisibleSeq}`);
  t.setReadHidden('shell', false);
  t.evaluate(3100);
  expect('T16', R.maxVisibleSeq === 3, `удержание не начато заново: ${R.maxVisibleSeq}`);
  t.evaluate(3500);
  expect('T16', R.maxVisibleSeq === 4, `после показа не прочитано: ${R.maxVisibleSeq}`);
  t.stopTracking();
  // беседа открыта, пока чат скрыт
  t.setReadHidden('shell', true);
  open();
  t.noteVisible(4, 1, 0);
  t.evaluate(1000);
  expect('T16', R.maxVisibleSeq === 3, `открытая в скрытом чате прочитана: ${R.maxVisibleSeq}`);
  t.stopTracking();
  // скрыт shell, открыта лента request: она на экране и читается
  const openAs = (owner) => {
    open();
    t.startTracking(fx.conversation.id, 3, { owner });
    t.noteVisible(4, 1, 0);
    t.evaluate(1000);
  };
  openAs('request');
  expect('T16', R.maxVisibleSeq === 4, `видимая лента request не читается: ${R.maxVisibleSeq}`);
  // скрыта сама лента request, shell виден
  t.setReadHidden('shell', false);
  t.setReadHidden('request', true);
  openAs('request');
  expect('T16', R.maxVisibleSeq === 3, `скрытая лента request прочитана: ${R.maxVisibleSeq}`);
  openAs('shell');
  expect('T16', R.maxVisibleSeq === 4, `видимая лента shell не читается: ${R.maxVisibleSeq}`);
  t.stopTracking();
  t.setReadHidden('request', false);
  scoped.resetUserScoped();
  return bad;
}

const MUTANTS = [
  {
    name: 'скрытие чата не учитывается (D-25)',
    file: TRK,
    from: '  hiddenBy[owner] = hidden;\n',
    to: '',
    expect: 'T16',
  },
  {
    name: 'владелец не учитывается',
    file: TRK,
    from: 'const shown = !hiddenBy[trackOwner];',
    to: 'const shown = !hiddenBy.shell && !hiddenBy.request;',
    expect: 'T16',
  },
  {
    name: 'владелец ленты не запоминается',
    file: TRK,
    from: "  trackOwner = opts.owner ?? 'shell';\n",
    to: '',
    expect: 'T16',
  },
  {
    name: 'событие окна перебивает скрытие (D-25)',
    file: TRK,
    from: 'visibleFlag = windowState.visible && shown;\n  focusedFlag = windowState.focused && shown;',
    to: 'visibleFlag = windowState.visible;\n  focusedFlag = windowState.focused;',
    expect: 'T16',
  },
  {
    name: 'решение без учёта переднего плана',
    file: TRK,
    from: 'return readDecision(c.ratio, dwell, visibleFlag, focusedFlag);',
    to: 'return readDecision(c.ratio, dwell, true, true);',
    equivalent: true,
    reason: 'второй слой: since не отсчитывается вне переднего плана, dwell = 0',
  },
  {
    name: 'удержание не сбрасывается при смене фона',
    file: TRK,
    from: '  for (const c of candidates.values()) c.since = null;\n  const id =',
    to: '  const id =',
    expect: 'T2',
  },
  {
    name: 'падение доли не перезапускает отсчёт',
    file: TRK,
    from: '  if (ratio < READ_RATIO) {\n    since = null;',
    to: '  if (false) {\n    since = null;',
    expect: 'T1',
  },
  {
    name: 'noteHidden не снимает кандидата',
    file: TRK,
    from: 'export function noteHidden(seq: number): void {\n  candidates.delete(seq);',
    to: 'export function noteHidden(seq: number): void {\n  void seq;',
    expect: 'T1',
  },
  {
    name: 'разделитель двигается при чтении',
    file: TRK,
    from: '    chatRead.maxVisibleSeq = max;\n',
    to: '    chatRead.maxVisibleSeq = max;\n    chatRead.dividerSeq = null;\n',
    expect: 'T4',
  },
  {
    name: 'возврат из фона не переставляет разделитель',
    file: TRK,
    from: '    if (hasNew) {',
    to: '    if (false) {',
    expect: 'T5',
  },
  {
    name: 'возврат из фона переставляет разделитель всегда',
    file: TRK,
    from: '    if (hasNew) {',
    to: '    if (true) {',
    expect: 'T5',
  },
  {
    name: 'ответ прежней сессии пишет в стор',
    file: TRK,
    from: '      if (mine !== session) {',
    to: '      if (user < 0) {',
    expect: 'T6',
  },
  {
    name: 'пропуск сброса при смене пользователя',
    file: TRK,
    from: '  userEpoch += 1;\n  reset(false);\n',
    to: '  userEpoch += 1;\n',
    expect: 'T6',
  },
  {
    name: 'сводка из ответа не применяется',
    file: TRK,
    from: '      upsertConversation(res);\n',
    to: '',
    expect: 'T3',
  },
  {
    name: 'уход из беседы отменяет отметку (WR-04)',
    file: TRK,
    from: '  if (flush) batcher?.flush();',
    to: '  if (flush) batcher?.cancel();',
    expect: 'T8',
  },
  {
    name: 'ресинк не повторяет отметку (WR-04)',
    file: TRK,
    from: '    batcher?.retryNow();\n',
    to: '',
    expect: 'T8',
  },
  {
    name: 'длинное сообщение не меряется (CR-05)',
    file: '../../packages/chat/src/readObserver.ts',
    from: '    measureTall();\n',
    to: '',
    expect: 'T9',
  },
  {
    name: 'пакет im_reactions_seen не отправляется',
    file: RSN,
    from: "call('im_reactions_seen', { conversationId: id,",
    to: "call('im_reactions_noop', { conversationId: id,",
    expect: 'T10',
  },
  {
    name: 'подтверждённые seq не доходят до слушателя',
    file: TRK,
    from: '  if (confirmed.length > 0) confirmedListener?.(confirmed);',
    to: '  if (confirmed.length > 0) void confirmedListener;',
    expect: 'T10',
  },
  {
    name: 'реакция гасится до проверки решения о просмотре (перестановка)',
    file: TRK,
    from: '    if (ripe(c, nowMs)) {\n      if (seq > max) max = seq;\n      confirmed.push(seq);',
    to: '    confirmed.push(seq);\n    if (ripe(c, nowMs)) {\n      if (seq > max) max = seq;',
    expect: 'T11',
  },
  {
    name: 'nextTarget берёт самое позднее, а не раннее',
    file: RSN,
    from: '    .sort((a, b) => a - b);',
    to: '    .sort((a, b) => b - a);',
    expect: 'T12',
  },
  {
    name: 'устаревший ответ im_reactions_unread применяется',
    file: RSN,
    from: '    if (mine !== session) return;\n    const raw =',
    to: '    const raw =',
    expect: 'T13',
  },
  {
    name: 'уже отправленные id шлются повторно',
    file: RSN,
    from: 'if (r.seq !== seq || sent.has(r.messageId)) continue;',
    to: 'if (r.seq !== seq) continue;',
    expect: 'T14',
  },
  {
    name: 'просмотренное видимое не предлагается снова (U-WR-03)',
    file: RSN,
    from: '    reofferSeen(\n',
    to: '    void reofferSeen;\n    [].push(\n',
    expect: 'T15',
  },
  {
    name: 'уход из беседы отбрасывает очередь реакций',
    file: RSN,
    from: '  if (flushQueued && leaving !== null && queued.size > 0) {',
    to: '  if (false) {',
    expect: 'T15',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
