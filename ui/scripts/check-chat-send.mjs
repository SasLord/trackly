#!/usr/bin/env node
// [check-chat-send] Поведенческий гейт отправки чата (фаза 48, план 19; CHT-09, D-11, D-02;
// угрозы T-48-19-01 дубль при повторе, T-48-19-02 остатки на общем ПК, T-48-19-03 401 как сбой сети).
// Исполняет НАСТОЯЩИЕ pending.svelte.ts + sendPolicy.ts + drafts + messages через _rune-harness;
// заглушены только @trackly/transport/ws, host.call, хранилище (в памяти) и пауза между попытками.
// Данные — fixtures/chat-send/cases.json (вымышленные).
//
//   [S1] окно: 10 сетевых сбоев и успех — один clientMsgId на 11 попыток, паузы 1,2,4,8x7 (63 с),
//        запись и элемент сняты, сообщение влито в ленту, серверный черновик беседы стёрт;
//   [S2] replay сервера и эхо раньше ответа — одна копия в ленте; ответ пропал, а сообщение есть в
//        ленте (пришло до сбоя, после него или с открытием беседы) — «Не отправлено» нет;
//   [S3] не ушло за окно — 'failed', запись цела, текст НЕ в редакторе; retry — тот же clientMsgId,
//        повторный сбой оставляет 'failed', двойной щелчок «Повторить» второго запроса не даёт;
//   [S4] 400/403/404 — один вызов и 'failed'; discard стирает запись; 401 — хук onUnauthorized;
//   [S5] двойной Enter — один im_send; запись в localStorage пишется ДО очистки редактора;
//   [S6] набранное во время отправки при успехе не стирается;
//   [S7] put в полёте, затем send: im_send уходит после put, итог на сервере — без черновика;
//   [S8] сообщения одной беседы уходят по очереди; [S9] смена пользователя стирает записи и состояние;
//        при отзыве сессии (401, никто не вошёл) запись ждёт и возвращается в черновик (WR-12);
//   [S12] повторы и очередь прежнего пользователя не уходят под следующим (CR-04);
//   [S10] interruptibleSleep: побудка не раньше 250 мс, без побудки — через ms; настоящая пауза
//        стора прерывается событием online; isRetryableForChat по таблице;
//   [S11] composerKeyAction/canSend (простое поле ввода, план 23): Enter отправляет, Shift+Enter —
//        новая строка, при IME-композиции (isComposing, keyCode 229) Enter не отправляет; пустое
//        и длиннее 20000 знаков не отправляется;
//        с контекстом редактора (фаза 49, G-2): режим Enter определяет панель «Aa» (открыта: Enter —
//        новая строка; закрыта: отправка; Shift+Enter — новый пункт/строка в коде), Ctrl/Cmd+Enter
//        отправляет везде, при подсказках клавиши уходят им; подсказка и её акцент от панели;
//   [S13] physicalShortcut (D-11): Ctrl+Б/И/П/Л/Я/Н по event.code на кириллице; на ASCII-раскладке
//        и при IME-композиции (isComposing, keyCode 229) — null;
//   [S16] проводка G-2 текстом: Editor передаёт toolbarOpen в composerKeyAction, Composer — в
//        composerHint/hintAccent и вешает class:accent. Проверяется ТОЛЬКО проводка; живое поведение
//        Enter, IME и раскладок закрывает UAT-план 49-23.
//   [S17] CR-02 проводка текстом: Composer отмечает отказ зеркала по ЖИВОМУ документу (liveInvalid)
//        в onDoc до выхода, передаёт его в canSendDoc и показывает нейтральный текст; WR-06:
//        Composer передаёт Editor onLimit и показывает limitText;
//   [S21] поле ввода и чужие изменения (текст исходников): setEditable не шлёт onUpdate - иначе
//        прежний текст уходит на сервер поверх черновика с другого ПК; потеря фокуса меняет
//        состояние не сразу: поле убирают посреди перерисовки (state_unsafe_mutation);
//   [S18] WR-01: linkWordBefore (настоящий плагин, EditorState из схемы редактора) делает последнее
//        слово ссылкой, а Editor зовёт его в ветке send ДО onSubmit (порядок, а не наличие);
//   [S19] WR-03: buildSendWire снимает блоки attachment тела и картинки вне готовых чипов (уходят
//        только живые файлы); mergeRestore не возвращает в поле невидимые блоки attachment;
//   [S20] WR-05: ответ снимается синхронно в send (следующее сообщение, пока первое в пути, уходит
//        без replyToId), «Удалить» неотправленного возвращает выбор ответа;
//   [S14] markdown-сокращения (D-08): у bold/italic/code/strike/списков/heading/blockquote/codeBlock
//        есть addInputRules (настоящий buildExtensions, разворот StarterKit).
// Ограничение: настоящая сеть, WebSocket и localStorage — только в приложении (UNVERIFIED до Плана 33).
//
// Usage: node scripts/check-chat-send.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, pkgUrl, PKGS, until, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-send]';
const PND = '../../packages/chat/src/stores/pending.svelte.ts';
const POL = '../../packages/chat/src/policies/sendPolicy.ts';
const DRF = '../../packages/chat/src/stores/drafts.svelte.ts';
const KEY = '../../packages/chat/src/policies/composerKeys.ts';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};

const netErr = { code: 'NETWORK_ERROR', message: 'Нет связи с сервером' };
const httpErr = (s) => ({ code: `HTTP_${s}`, message: `HTTP ${s}` });

async function runCases(overrides) {
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-send/cases.json'), 'utf8'),
  );
  const H = {
    ws: new Set(),
    resync: new Set(),
    calls: [],
    sendFn: null,
    holdPut: null,
    user: fx.userA,
    serverDraft: undefined,
    drafts: [],
    unauth: 0,
    online: new Set(),
  };
  globalThis.__h = H;
  globalThis.addEventListener = (t, h) => t === 'online' && H.online.add(h);
  globalThis.removeEventListener = (t, h) => t === 'online' && H.online.delete(h);
  installHarness({ stubs: STUBS, overrides });
  const mem = new Map();
  const st = await import(pkgUrl('chat', 'storage.ts'));
  const pendKey = () => st.pendingKey(fx.userA);
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const d = await import(pkgUrl('chat', 'stores/drafts.svelte.ts'));
  const D = d.chatDrafts;
  const dd = await import(pkgUrl('chat', 'policies/draftDoc.ts'));
  /** Что должно уйти в im_send для простого текста черновика (документ, не text). */
  const wireOf = (text) => {
    const w = dd.buildSendWire(text, []);
    return w.ok ? w.wire : '<invalid>';
  };
  const storageSets = [];
  st.setStorage({
    get: (k) => (mem.has(k) ? mem.get(k) : null),
    set: (k, v) => {
      if (k.includes(':pending:')) storageSets.push({ editor: D.editorValue, v });
      mem.set(k, v);
    },
    remove: (k) => void mem.delete(k),
  });
  hostMod.setChatHost({
    userId: () => H.user,
    now: () => 2000,
    onUnauthorized: () => void (H.unauth += 1),
    call: async (name, args) => {
      H.calls.push({ name, args });
      if (name === 'im_draft_list') return { drafts: H.drafts };
      if (name === 'im_draft_put') {
        if (H.holdPut) await H.holdPut;
        H.serverDraft = args.body === '' ? undefined : args.body;
        return { updatedAtUtc: 2000 };
      }
      if (name === 'im_history') {
        return { messages: H.history ?? [], hasOlder: false, hasNewer: H.hasNewer === true };
      }
      if (name === 'im_send') {
        const n = H.calls.filter((c) => c.name === 'im_send').length;
        const res = await H.sendFn(args, n);
        H.serverDraft = undefined;
        return res;
      }
      return {};
    },
  });
  const ms = await import(pkgUrl('chat', 'stores/messages.svelte.ts'));
  const p = await import(pkgUrl('chat', 'stores/pending.svelte.ts'));
  const pol = await import(pkgUrl('chat', 'policies/sendPolicy.ts'));
  const P = p.chatPending;
  const A = fx.conv;

  const bad = [];
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };
  const wait = (ms_) => new Promise((r) => setTimeout(r, ms_));
  const sends = () => H.calls.filter((c) => c.name === 'im_send');
  const puts = () => H.calls.filter((c) => c.name === 'im_draft_put');
  const okMsg = (args, extra = {}) => ({
    message: {
      id: 900,
      conversationId: args.conversationId,
      seq: 5,
      rev: 1,
      kind: 'text',
      authorUserId: fx.userA,
      clientMsgId: args.clientMsgId,
      isOwn: true,
      bodyJson: '{}',
      bodyText: args.doc ?? args.text,
      createdAtUtc: 2000,
    },
    replay: false,
    ...extra,
  });
  let delays = [];
  const reset = () => {
    H.calls = [];
    H.sendFn = async (a) => okMsg(a);
    H.holdPut = null;
    H.user = fx.userA;
    H.serverDraft = undefined;
    H.drafts = [];
    H.unauth = 0;
    H.history = [];
    H.hasNewer = false;
    mem.clear();
    storageSets.length = 0;
    delays = [];
    scoped.resetUserScoped();
    p.setPendingSleep(async (ms_) => void delays.push(ms_));
  };

  const stopDrafts = d.startChatDrafts();
  await until(() => D.loaded);

  // S1: окно 63 с, один clientMsgId, влитие и стирание
  reset();
  H.drafts = [fx.serverDraft];
  await d.loadDrafts();
  await ms.openConversation(A);
  await d.openDraft(A);
  let release;
  const gate = new Promise((r) => (release = r));
  p.setPendingSleep(async (ms_) => {
    delays.push(ms_);
    if (delays.length === 3) await gate;
  });
  H.sendFn = async (a, n) => {
    if (n <= 10) throw netErr;
    return okMsg(a);
  };
  d.setText(A, fx.text);
  const id1 = p.send(A);
  expect('S1', typeof id1 === 'string' && id1.length > 0, `send вернул ${id1}`);
  expect('S1', D.editorValue === '', 'редактор не очищен синхронно');
  expect('S1', P.items.length === 1 && P.items[0].status === 'sending', 'нет элемента sending');
  await until(() => delays.length === 3);
  expect('S1', mem.has(pendKey()), 'записи в localStorage нет, пока идут повторы');
  expect(
    'S1',
    P.items.length === 1 && P.items[0].status === 'sending',
    'во время повторов не sending',
  );
  release();
  await until(() => P.items.length === 0);
  expect('S1', sends().length === 11, `попыток im_send: ${sends().length}`);
  expect(
    'S1',
    new Set(sends().map((c) => c.args.clientMsgId)).size === 1 &&
      sends()[0].args.clientMsgId === id1,
    'clientMsgId менялся между попытками',
  );
  expect('S1', JSON.stringify(delays) === JSON.stringify(fx.delays), `паузы: ${delays}`);
  expect('S1', delays.reduce((a, b) => a + b, 0) === fx.windowMs, 'сумма окна не 63 с');
  expect('S1', !mem.has(pendKey()), 'запись не снята после успеха');
  expect(
    'S1',
    ms.chatMessages.items.length === 1,
    `сообщение не влито: ${ms.chatMessages.items.length}`,
  );
  expect(
    'S1',
    D.serverDrafts[A] === undefined,
    'серверный черновик беседы не стёрт (clearAfterSend)',
  );

  // S2: эхо раньше ответа и replay
  reset();
  await ms.openConversation(A);
  await d.openDraft(A);
  H.sendFn = async (a) => {
    ms.ingestLocal(okMsg(a).message);
    return okMsg(a, { replay: true });
  };
  d.setText(A, fx.text);
  p.send(A);
  await until(() => P.items.length === 0);
  expect(
    'S2',
    ms.chatMessages.items.length === 1,
    `дубль в ленте: ${ms.chatMessages.items.length}`,
  );

  // S2: ответ пропал, а сообщение дошло
  for (const when of ['до сбоя', 'после сбоя', 'с открытием беседы', 'страницей вниз']) {
    reset();
    await ms.openConversation(A);
    await d.openDraft(A);
    let args = null;
    let fail;
    const lost = new Promise((r) => (fail = r));
    H.sendFn = async (a) => {
      args = a;
      await lost;
      throw httpErr(400);
    };
    d.setText(A, fx.text);
    let hooks = 0;
    p.send(A, { onSent: () => (hooks += 1) });
    await until(() => args !== null);
    if (when === 'до сбоя') {
      ms.ingestLocal(okMsg(args).message);
      expect('S2', P.items[0]?.status === 'sending', 'уходящее снято, не дождавшись ответа');
    }
    fail();
    if (when !== 'до сбоя') {
      await until(() => P.items[0]?.status === 'failed');
      ms.ingestLocal({ ...okMsg(args).message, id: 901, seq: 4, clientMsgId: 'другое' });
      expect('S2', P.items.length === 1, 'чужой clientMsgId снял неотправленное');
      if (when === 'после сбоя') ms.ingestLocal(okMsg(args).message);
      else {
        const down = when === 'страницей вниз';
        ms.closeConversation();
        H.history = [{ ...okMsg(args).message, ...(down ? { seq: 3, clientMsgId: null } : {}) }];
        H.hasNewer = down;
        await ms.openConversation(A);
        if (down) {
          H.history = [okMsg(args).message];
          H.hasNewer = false;
          await ms.loadNewer();
        }
      }
    }
    await until(() => P.items.length === 0);
    expect(
      'S2',
      P.items.length === 0 && !mem.has(pendKey()) && hooks === 1 && sends().length === 1,
      `сообщение в ленте (${when}), а «Не отправлено» осталось`,
    );
  }

  // S3: не ушло за окно, retry тем же id
  reset();
  await d.openDraft(A);
  H.sendFn = async () => {
    throw netErr;
  };
  d.setText(A, fx.text);
  const id3 = p.send(A);
  await until(() => P.items[0]?.status === 'failed');
  expect('S3', sends().length === 11, `попыток до отказа: ${sends().length}`);
  expect('S3', P.items[0]?.status === 'failed', 'нет статуса failed после окна');
  expect('S3', mem.has(pendKey()), 'запись исчезла при неудаче');
  expect('S3', D.editorValue === '', `текст вернулся в редактор при ошибке: ${D.editorValue}`);
  H.calls = [];
  H.sendFn = async (a) => okMsg(a);
  p.retry(id3);
  expect('S3', P.items[0]?.status === 'sending', 'retry не вернул sending');
  await until(() => P.items.length === 0);
  expect(
    'S3',
    sends().length === 1 && sends()[0]?.args.clientMsgId === id3,
    'retry с другим clientMsgId',
  );
  expect('S3', sends()[0]?.args.doc === wireOf(fx.text), 'retry с другим документом');
  // Повтор тоже не удался, потом двойной щелчок «Повторить».
  reset();
  await d.openDraft(A);
  H.sendFn = async () => {
    throw httpErr(400);
  };
  d.setText(A, fx.text);
  const again = p.send(A);
  await until(() => P.items[0]?.status === 'failed');
  p.retry(again);
  await until(() => sends().length === 2 && P.items[0]?.status === 'failed');
  expect(
    'S3',
    P.items.length === 1 && P.items[0]?.clientMsgId === again && mem.has(pendKey()),
    'после второго сбоя записи нет или она другая',
  );
  H.calls = [];
  let releaseTwice;
  const held = new Promise((r) => (releaseTwice = r));
  H.sendFn = async () => {
    await held;
    throw httpErr(400);
  };
  p.retry(again);
  p.retry(again);
  releaseTwice();
  await until(() => P.items[0]?.status === 'failed');
  await new Promise((r) => setTimeout(r, 20));
  expect('S3', sends().length === 1, `двойной «Повторить»: запросов ${sends().length}`);

  // S4: неповторяемые, discard, 401
  for (const status of [400, 403, 404]) {
    reset();
    await d.openDraft(A);
    H.sendFn = async () => {
      throw httpErr(status);
    };
    d.setText(A, fx.text);
    const id = p.send(A);
    await until(() => P.items[0]?.status === 'failed');
    expect('S4', sends().length === 1, `HTTP ${status}: попыток ${sends().length}`);
    expect('S4', delays.length === 0, `HTTP ${status}: была пауза повтора`);
    expect('S4', P.items[0]?.status === 'failed', `HTTP ${status}: нет failed`);
    p.discard(id);
    expect(
      'S4',
      P.items.length === 0 && !mem.has(pendKey()),
      `HTTP ${status}: discard не стёр запись`,
    );
  }
  reset();
  await d.openDraft(A);
  H.sendFn = async () => {
    throw httpErr(401);
  };
  d.setText(A, fx.text);
  p.send(A);
  await until(() => P.items[0]?.status === 'failed');
  expect('S4', sends().length === 1 && delays.length === 0, '401 повторялся как сбой сети');
  expect('S4', H.unauth === 1, `onUnauthorized вызван ${H.unauth} раз`);

  // S5: двойной Enter, запись до очистки редактора
  reset();
  await d.openDraft(A);
  let rel5;
  const hold5 = new Promise((r) => (rel5 = r));
  H.sendFn = async (a) => {
    await hold5;
    return okMsg(a);
  };
  d.setText(A, fx.text);
  const first = p.send(A);
  const second = p.send(A);
  expect('S5', typeof first === 'string' && second === null, `второй send: ${second}`);
  expect(
    'S5',
    storageSets.length >= 1 && storageSets[0].editor === fx.text,
    'запись в localStorage после очистки редактора',
  );
  rel5();
  await until(() => P.items.length === 0);
  expect('S5', sends().length === 1, `двойной Enter дал ${sends().length} im_send`);

  // S6: набранное во время отправки
  reset();
  await d.openDraft(A);
  let rel6;
  const hold6 = new Promise((r) => (rel6 = r));
  H.sendFn = async (a) => {
    await hold6;
    return okMsg(a);
  };
  d.setText(A, fx.text);
  p.send(A);
  d.setText(A, fx.typedDuring);
  await wait(650); // put набранного опередил im_send: сервер сотрёт и его
  rel6();
  await until(() => P.items.length === 0);
  expect('S6', D.editorValue === fx.typedDuring, `набранное стёрто: ${D.editorValue}`);
  await wait(650);
  expect('S6', H.serverDraft === fx.typedDuring, `набранное не переутверждено: ${H.serverDraft}`);

  // S7: put в полёте, затем send
  reset();
  await d.openDraft(A);
  let rel7;
  H.holdPut = new Promise((r) => (rel7 = r));
  d.setText(A, fx.text);
  await wait(650);
  expect('S7', puts().length === 1, `put в полёте: ${puts().length}`);
  p.send(A);
  await wait(80);
  expect('S7', sends().length === 0, 'im_send ушёл до завершения put');
  H.holdPut = null;
  rel7();
  await until(() => P.items.length === 0);
  expect('S7', sends().length === 1, 'im_send не ушёл после put');
  expect('S7', H.serverDraft === undefined, `на сервере остался черновик: ${H.serverDraft}`);

  // S8: очередность одной беседы
  reset();
  await d.openDraft(A);
  let rel8;
  const hold8 = new Promise((r) => (rel8 = r));
  H.sendFn = async (a, n) => {
    if (n === 1) await hold8;
    return okMsg(a);
  };
  d.setText(A, fx.text);
  p.send(A);
  d.setText(A, fx.textSecond);
  p.send(A);
  await wait(60);
  expect('S8', sends().length === 1, `второе ушло, не дожидаясь первого: ${sends().length}`);
  rel8();
  await until(() => P.items.length === 0);
  expect(
    'S8',
    sends().length === 2 &&
      sends()[0].args.doc === wireOf(fx.text) &&
      sends()[1].args.doc === wireOf(fx.textSecond),
    'порядок отправки нарушен',
  );

  // S9: смена пользователя
  reset();
  await d.openDraft(A);
  H.sendFn = async () => {
    throw httpErr(400);
  };
  d.setText(A, fx.text);
  p.send(A);
  await until(() => P.items[0]?.status === 'failed');
  expect('S9', mem.has(pendKey()), 'записи нет до смены пользователя');
  H.user = fx.userB;
  scoped.resetUserScoped();
  expect('S9', !mem.has(pendKey()), 'записи прежнего пользователя пережили смену');
  expect('S9', P.items.length === 0, 'элементы пережили смену пользователя');

  // S9: 401 без выхода
  reset();
  await d.openDraft(A);
  H.sendFn = async () => {
    H.user = null;
    scoped.resetUserScoped();
    throw httpErr(401);
  };
  d.setText(A, fx.text);
  p.send(A);
  await until(() => sends().length === 1);
  await wait(20);
  expect('S9', mem.has(pendKey()), 'отзыв сессии стёр неотправленное');
  H.user = fx.userA;
  await p.reconcileAll();
  expect('S9', d.draftPreviewFor(A) === fx.text, 'после входа текст не вернулся в черновик');

  // S12: общий компьютер
  reset();
  await d.openDraft(A);
  let wake12;
  p.setPendingSleep(() => new Promise((res) => (wake12 = res)));
  H.sendFn = async () => {
    throw netErr;
  };
  d.setText(A, fx.text);
  p.send(A);
  d.setText(A, fx.textSecond);
  p.send(A);
  await until(() => sends().length === 1);
  H.user = null;
  scoped.resetUserScoped();
  H.user = fx.userB;
  scoped.resetUserScoped();
  H.sendFn = async (a) => okMsg(a);
  wake12();
  await wait(50);
  expect(
    'S12',
    sends().length === 1,
    `под следующим пользователем ушло сообщений: ${sends().length - 1}`,
  );

  // S10: сон и таблица кодов
  let woke;
  const wake = (cb) => {
    woke = cb;
    return () => void (woke = null);
  };
  let t0 = Date.now();
  const sl = pol.interruptibleSleep(1500, wake);
  woke();
  await sl;
  let el = Date.now() - t0;
  expect('S10', el >= 240 && el < 1000, `побудка: ждали ${el} мс (нужно не раньше 250, раньше ms)`);
  t0 = Date.now();
  await pol.interruptibleSleep(120, () => () => {});
  el = Date.now() - t0;
  expect('S10', el >= 100 && el < 600, `без побудки ждали ${el} мс`);
  for (const c of fx.retryable)
    expect('S10', pol.isRetryableForChat({ code: c, message: '' }) === true, `${c} не повторяется`);
  for (const c of fx.notRetryable)
    expect('S10', pol.isRetryableForChat({ code: c, message: '' }) === false, `${c} повторяется`);
  // настоящая пауза стора прерывается online (ресинком)
  reset();
  p.setPendingSleep(null);
  await d.openDraft(A);
  H.sendFn = async (a, n) => {
    if (n === 1) throw netErr;
    return okMsg(a);
  };
  d.setText(A, fx.text);
  t0 = Date.now();
  p.send(A);
  await until(() => sends().length === 1);
  await wait(20);
  expect('S10', H.online.size === 1, `подписок на online: ${H.online.size}`);
  for (const h of [...H.online]) h();
  await until(() => P.items.length === 0, 3000);
  el = Date.now() - t0;
  expect(
    'S10',
    sends().length === 2 && el < 900,
    `online не прервал паузу: ${sends().length} попыток, ${el} мс`,
  );
  expect('S10', H.online.size === 0, 'подписка на online не снята');

  // S11: клавиши и лимит простого поля ввода
  const ck = await import(pkgUrl('chat', 'policies/composerKeys.ts'));
  const k = (o) =>
    ck.composerKeyAction({ key: 'Enter', shiftKey: false, isComposing: false, ...o });
  expect('S11', k({}) === 'send', 'Enter не отправляет');
  expect('S11', k({ shiftKey: true }) === 'newline', 'Shift+Enter не новая строка');
  expect('S11', k({ isComposing: true }) === 'none', 'Enter при IME-композиции действует');
  expect('S11', k({ keyCode: 229 }) === 'none', 'Enter с keyCode 229 действует');
  expect('S11', k({ key: 'a' }) === 'none', 'не-Enter действует');
  expect('S11', ck.canSend('Привет') === true, 'обычный текст не отправляется');
  expect('S11', ck.canSend('  \n ') === false, 'пробельный текст отправляется');
  expect('S11', ck.canSend('') === false, 'пустой текст отправляется');
  expect(
    'S11',
    ck.canSend('а'.repeat(ck.COMPOSER_MAX_CHARS)) === true,
    'ровно лимит не отправляется',
  );
  expect(
    'S11',
    ck.canSend('а'.repeat(ck.COMPOSER_MAX_CHARS + 1)) === false,
    'сверх лимита отправляется',
  );

  // S11: режимы Enter по панели «Aa» (фаза 49, G-2): 2 режима x 3 блока x 4 клавиши x 3 вида ввода
  const ctx = (o) => ({
    toolbarOpen: false,
    inList: false,
    inCodeBlock: false,
    inTable: false,
    suggestOpen: false,
    ...o,
  });
  const kc = (o, c) =>
    ck.composerKeyAction({ key: 'Enter', shiftKey: false, isComposing: false, ...o }, c);
  const blocks = {
    paragraph: {},
    list: { inList: true },
    code: { inCodeBlock: true },
  };
  const keys = {
    enter: {},
    shift: { shiftKey: true },
    ctrl: { ctrlKey: true },
    meta: { metaKey: true },
  };
  const want = (open, block, key) => {
    if (key === 'ctrl' || key === 'meta') return 'send';
    if (open && key === 'enter') return 'continue';
    if (key === 'shift') {
      if (block === 'code') return 'newlineInCode';
      if (!open && block === 'list') return 'splitItem';
      return 'newline';
    }
    return 'send';
  };
  for (const open of [false, true])
    for (const [bn, bo] of Object.entries(blocks))
      for (const [kn, ko] of Object.entries(keys)) {
        const c = ctx({ toolbarOpen: open, ...bo });
        expect(
          'S11',
          kc(ko, c) === want(open, bn, kn),
          `Enter: панель ${open ? 'открыта' : 'закрыта'}, ${bn}, ${kn}: ${kc(ko, c)}`,
        );
        expect(
          'S11',
          kc({ ...ko, isComposing: true }, c) === 'none' &&
            kc({ ...ko, keyCode: 229 }, c) === 'none',
          `IME: панель ${open ? 'открыта' : 'закрыта'}, ${bn}, ${kn} действует`,
        );
      }
  for (const open of [false, true])
    expect(
      'S11',
      kc({}, ctx({ toolbarOpen: open, suggestOpen: true })) === 'suggest' &&
        kc({ key: 'Escape' }, ctx({ toolbarOpen: open, suggestOpen: true })) === 'suggest' &&
        kc({ key: 'ArrowDown' }, ctx({ toolbarOpen: open, suggestOpen: true })) === 'suggest' &&
        kc({ key: 'ArrowDown' }, ctx({ toolbarOpen: open })) === 'none',
      'клавиши подсказок',
    );

  // S11: курсор в таблице (фаза 54, D-04, T-54-15): Enter и Shift+Enter — редактору при любой
  // панели и в списке внутри ячейки; отправка только Ctrl/Cmd+Enter.
  for (const open of [false, true])
    for (const inList of [false, true]) {
      const c = ctx({ toolbarOpen: open, inList, inTable: true });
      const at = `таблица: панель ${open ? 'открыта' : 'закрыта'}, список ${inList}`;
      for (const [kn, ko] of Object.entries(keys)) {
        const need = kn === 'ctrl' || kn === 'meta' ? 'send' : 'continue';
        expect('S11', kc(ko, c) === need, `${at}, ${kn}: ${kc(ko, c)}`);
        expect('S11', kc({ ...ko, isComposing: true }, c) === 'none', `${at}, ${kn}: IME`);
      }
      expect('S11', kc({}, { ...c, suggestOpen: true }) === 'suggest', `${at}: список подсказок`);
    }

  // S13: физические клавиши
  const ps = (o) => ck.physicalShortcut({ key: 'x', shiftKey: false, isComposing: false, ...o });
  const cyr = [
    ['и', 'KeyB', 'bold'],
    ['ш', 'KeyI', 'italic'],
    ['г', 'KeyU', 'underline'],
    ['л', 'KeyK', 'link'],
    ['я', 'KeyZ', 'undo'],
    ['н', 'KeyY', 'redo'],
  ];
  for (const [key, code, want] of cyr) {
    expect(
      'S13',
      ps({ key, code, ctrlKey: true }) === want && ps({ key, code, metaKey: true }) === want,
      `Ctrl/Cmd+${key} (${code}) не даёт ${want}`,
    );
    expect('S13', ps({ key, code }) === null, `${key} без Ctrl действует`);
    expect(
      'S13',
      ps({ key, code, ctrlKey: true, isComposing: true }) === null,
      `${key} действует при isComposing`,
    );
    expect(
      'S13',
      ps({ key, code, ctrlKey: true, keyCode: 229 }) === null,
      `${key} действует при keyCode 229`,
    );
  }
  expect(
    'S13',
    ps({ key: 'я', code: 'KeyZ', ctrlKey: true, shiftKey: true }) === 'redo',
    'Ctrl+Shift+Я не повтор',
  );
  expect(
    'S13',
    ps({ key: 'b', code: 'KeyB', ctrlKey: true }) === null &&
      ps({ key: 'B', code: 'KeyB', ctrlKey: true }) === null,
    'ASCII-раскладку обрабатывает штатный keymap, а не physicalShortcut',
  );
  expect('S13', ps({ key: 'я', code: 'KeyQ', ctrlKey: true }) === null, 'чужая клавиша действует');

  // S14: markdown-сокращения (D-08)
  const core = await import(
    pathToFileURL(path.join(PKGS, 'chat/node_modules/@tiptap/core/dist/index.js')).href
  );
  const sch = await import(pkgUrl('chat', 'editor/extensions/schema.ts'));
  const flat = core.flattenExtensions(sch.buildExtensions({ isRoom: true }));
  for (const name of [
    'bold',
    'italic',
    'code',
    'strike',
    'bulletList',
    'orderedList',
    'heading',
    'blockquote',
    'codeBlock',
  ]) {
    const e = flat.find((x) => x.name === name);
    expect('S14', e !== undefined, `расширение ${name} выпало из редактора`);
    expect(
      'S14',
      e !== undefined && typeof core.getExtensionField(e, 'addInputRules') === 'function',
      `у ${name} нет addInputRules (markdown-сокращение D-08)`,
    );
  }

  // S15: документ вместо текста (фаза 49, RTE-01)
  const para = (t) => ({ type: 'paragraph', content: [{ type: 'text', text: t }] });
  const bodyOf = (...ps) => {
    const r = dd.editorJsonToBody({ type: 'doc', content: ps.map(para) });
    return r.ok ? r.body : '<invalid>';
  };
  reset();
  await d.openDraft(A);
  const docBody = bodyOf('Первый абзац', 'Второй абзац');
  d.setDoc(A, docBody);
  await wait(650);
  const putDoc = H.calls.filter((c) => c.name === 'im_draft_put').at(-1);
  expect('S15', putDoc?.args.format === 'doc', `черновик-документ ушёл как ${putDoc?.args.format}`);
  H.calls = [];
  const id15 = p.send(A);
  expect('S15', id15 !== null, 'документ не отправлен');
  await until(() => P.items.length === 0);
  const s15 = sends()[0]?.args;
  expect('S15', s15?.doc !== undefined && s15?.text === undefined, 'im_send без doc или с text');
  expect('S15', s15?.doc === dd.buildSendWire(docBody, []).wire, 'ушёл не документ из toWireDoc');
  expect('S15', D.editorValue === '', 'поле не очищено после отправки документа');
  // только файлы-чипы, без текста: уходит блоками attachment
  reset();
  await d.openDraft(A);
  expect('S15', p.send(A) === null, 'пустое сообщение без файлов отправлено');
  H.calls = [];
  let sentHook = 0;
  const idChip = p.send(A, { attachmentIds: [41, 42], onSent: () => (sentHook += 1) });
  expect('S15', idChip !== null, 'сообщение из одних файлов не отправлено');
  await until(() => P.items.length === 0);
  const chipDoc = JSON.parse(sends()[0]?.args.doc ?? 'null');
  const chipIds = (chipDoc?.doc?.content ?? [])
    .filter((n) => n.type === 'attachment')
    .map((n) => n.attrs.attachmentId);
  expect('S15', chipIds.join() === '41,42', `блоки attachment: ${chipIds.join()}`);
  expect('S15', sentHook === 1, `onSent вызван ${sentHook} раз`);
  // отказ зеркала схемы: ничего не уходит, поле не очищается, показан нейтральный текст
  reset();
  await d.openDraft(A);
  const badBody = JSON.stringify({ v: 1, doc: { type: 'doc', content: [{ type: 'foo' }] } });
  d.setText(A, badBody);
  H.calls = [];
  expect('S15', p.send(A) === null, 'непроверенный документ отправлен');
  expect('S15', sends().length === 0, 'im_send ушёл с отказом зеркала');
  expect('S15', D.editorValue === badBody, 'поле очищено до успешной проверки документа');
  expect('S15', P.sendError === p.SEND_PREPARE_ERROR, `нет нейтрального текста: ${P.sendError}`);
  // простой текст прежних черновиков читается и уходит документом
  expect(
    'S15',
    JSON.stringify(dd.bodyToDoc('а\nб').content[0].content.map((n) => n.type)) ===
      '["text","hardBreak","text"]',
    'text -> документ через textToDoc',
  );
  expect(
    'S15',
    dd.canonBody('{"v":1,"doc":{"type":"doc"}}', 'doc') === '{"doc":{"type":"doc"},"v":1}',
    'канонизация doc',
  );
  expect(
    'S15',
    dd.editorJsonToBody({ type: 'doc', content: [{ type: 'paragraph' }] }).body === '',
    'пустой документ не пуст',
  );
  expect('S15', ck.canSendDoc('', 1) === true, 'чипы без текста не дают отправить');
  expect('S15', ck.canSendDoc('', 0) === false, 'пусто с нулём чипов отправляется');
  expect('S15', ck.canSendDoc(docBody, 0) === true, 'документ с текстом не отправляется');
  expect(
    'S15',
    ck.canSendDoc(docBody, 0, ck.COMPOSER_MAX_CHARS + 1) === false,
    'лимит по проекции снят',
  );
  expect(
    'S15',
    ck.canSendDoc(docBody, 0, ck.COMPOSER_MAX_CHARS) === true,
    'ровно лимит по проекции не отправляется',
  );
  {
    const raw = { type: 'doc', content: [para('а\u200bб\u3164в')] };
    expect(
      'S15',
      dd.liveLength(raw) === 3,
      `IN-05: счётчик считает неочищенный документ: ${dd.liveLength(raw)}`,
    );
  }
  expect(
    'S15',
    ck.limitText('depth') !== ck.limitText('nodes') &&
      ck.limitText('depth').length > 0 &&
      ck.limitText('nodes').length > 0,
    'WR-06: нет текста отказа по лимиту документа',
  );
  expect(
    'S15',
    ck.canSendDoc(docBody, 0, 12, true) === false && ck.canSendDoc(docBody, 2, 12, true) === false,
    'CR-02: живой документ отвергнут зеркалом, а отправка разрешена (уйдёт устаревшее тело)',
  );
  expect(
    'S15',
    ck.counterText(17999) === null && ck.counterText(18400) === '18\u00a0400 / 20\u00a0000',
    'счётчик D-13',
  );
  const H0 = 'Enter — отправить, Shift+Enter — новая строка';
  expect(
    'S15',
    ck.composerHint({ suggestOpen: false, toolbarOpen: false }, true) === H0 &&
      ck.composerHint({ suggestOpen: false, toolbarOpen: true }, true) ===
        'Enter — новая строка, ⌘+Enter — отправить' &&
      ck.composerHint({ suggestOpen: false, toolbarOpen: true }, false) ===
        'Enter — новая строка, Ctrl+Enter — отправить',
    'подсказка режимов',
  );
  expect(
    'S15',
    ck.composerHint({ suggestOpen: true, toolbarOpen: true }, false).startsWith('↑↓'),
    'подсказка списка выбора',
  );
  for (const open of [false, true]) {
    const t = (suggestOpen, mac) =>
      ck.composerHint({ suggestOpen, toolbarOpen: open, inTable: true }, mac);
    expect(
      'S15',
      t(false, false) === 'Tab — следующая ячейка, Ctrl+Enter — отправить' &&
        t(false, true) === 'Tab — следующая ячейка, ⌘+Enter — отправить' &&
        t(true, false).startsWith('↑↓'),
      `подсказка в таблице, панель ${open}`,
    );
  }
  // UAT фазы 54 (Q3): при правке те же клавиши, глагол «сохранить» и «Esc — отмена».
  const he = (o, mac) => ck.composerHint({ suggestOpen: false, editing: true, ...o }, mac);
  expect(
    'S15',
    he({ toolbarOpen: false }, true) === 'Enter — сохранить, Esc — отмена' &&
      he({ toolbarOpen: true }, true) ===
        'Enter — новая строка, ⌘+Enter — сохранить, Esc — отмена' &&
      he({ toolbarOpen: true }, false) ===
        'Enter — новая строка, Ctrl+Enter — сохранить, Esc — отмена' &&
      he({ toolbarOpen: false, inTable: true }, false) ===
        'Tab — следующая ячейка, Ctrl+Enter — сохранить, Esc — отмена' &&
      he({ toolbarOpen: true, inTable: true }, true) ===
        'Tab — следующая ячейка, ⌘+Enter — сохранить, Esc — отмена' &&
      ck
        .composerHint({ suggestOpen: true, toolbarOpen: true, editing: true }, false)
        .startsWith('↑↓'),
    'подсказка правки',
  );
  expect(
    'S15',
    ck.hintAccent({ suggestOpen: false, toolbarOpen: true }) === true &&
      ck.hintAccent({ suggestOpen: false, toolbarOpen: false }) === false &&
      ck.hintAccent({ suggestOpen: true, toolbarOpen: true }) === false,
    'акцент подсказки',
  );

  // S16: проводка режима Enter (комментарии отбрасываются)
  const code = (rel) =>
    (overrides[path.resolve(UI, 'src', rel)] ?? [])
      .reduce((t, [a, b]) => t.replace(a, b), fs.readFileSync(path.resolve(UI, 'src', rel), 'utf8'))
      .split('\n')
      .filter((l) => !/^\s*\/\//.test(l))
      .join('\n');
  const edSrc = code('../../packages/chat/src/editor/Editor.svelte');
  const cmpSrc = code('../../packages/chat/src/components/Composer.svelte');
  expect(
    'S16',
    /composerKeyAction\(event, \{\s*toolbarOpen,/.test(edSrc),
    'Editor не передаёт toolbarOpen в composerKeyAction',
  );
  expect(
    'S16',
    /composerHint\(\s*\{[^}]*toolbarOpen: aaOpen/.test(cmpSrc) &&
      /hintAccent\(\{[^}]*toolbarOpen: aaOpen/.test(cmpSrc) &&
      /class:accent(=\{accent\})?[ >]/.test(cmpSrc),
    'Composer не связывает подсказку с панелью «Aa»',
  );
  expect(
    'S16',
    /composerKeyAction\(event, \{[^}]*\binTable,/.test(edSrc) &&
      /onState\(\{[^}]*\binTable,/.test(edSrc),
    'Editor не передаёт inTable в политику или в состояние',
  );
  expect(
    'S16',
    /composerHint\(\s*\{[^}]*inTable: edState\.inTable/.test(cmpSrc) &&
      /composerHint\(\s*\{[^}]*\bediting\b[^}]*\}/.test(cmpSrc) &&
      !/Enter — сохранить/.test(cmpSrc),
    'Composer не показывает подсказку таблицы или правки через composerHint',
  );
  expect(
    'S21',
    /setEditable\(!disabled, false\);/.test(edSrc) &&
      (edSrc.match(/setEditable\(/g) ?? []).length === 1,
    'setEditable шлёт onUpdate: старый текст поля затирает черновик с другого ПК',
  );
  expect(
    'S21',
    /if \(transaction\.getMeta\('blur'\)\) queueMicrotask\(\(\) => void \(alive && apply\(\)\)\);/.test(
      edSrc,
    ),
    'Editor меняет состояние прямо при потере фокуса',
  );
  for (const name of ['FloatingMenu', 'TableHandle'])
    expect(
      'S21',
      /onBlur = \(\): void => \{\s*queueMicrotask\(\(\) => \(focused = ed\.isFocused\)\);\s*\};/.test(
        code(`../../packages/chat/src/editor/${name}.svelte`),
      ),
      `${name} меняет состояние прямо при потере фокуса`,
    );
  // IN-03: Composer живёт ровно одну беседу — ChatShell пересоздаёт его по ключу беседы, а
  // initialDoc/lastEmitted внутри читаются один раз (своего {#key} у Composer нет).
  const shellSrc = code('../../packages/chat/src/components/ChatShell.svelte');
  expect(
    'S17',
    /\{#key conversation\.id\}\s*<Composer\b/.test(shellSrc) && !/\{#key\b/.test(cmpSrc),
    'IN-03: Composer не пересоздаётся по беседе в ChatShell или держит свой {#key}',
  );
  expect(
    'S17',
    /liveLen = liveLength\(json\);/.test(cmpSrc),
    'IN-05: Composer считает длину не через liveLength',
  );
  // CR-02: отказ зеркала по живому документу запрещает отправку и показывается.
  const onDocBody = cmpSrc.slice(cmpSrc.indexOf('function onDoc('), cmpSrc.indexOf('$effect('));
  expect(
    'S17',
    /canSendDoc\(value, readyCount, liveLen \?\? undefined, liveInvalid\)/.test(cmpSrc),
    'Composer не передаёт liveInvalid в canSendDoc',
  );
  expect(
    'S17',
    /liveInvalid = !r\.ok;\s*if \(!r\.ok\) return;/.test(onDocBody),
    'onDoc не отмечает отказ зеркала ДО выхода',
  );
  expect(
    'S17',
    /onLimit=\{\(reason\) => \(limitNote = limitText\(reason\)\)\}/.test(cmpSrc) &&
      /\{:else if limitNote\}\s*<span[^>]*>\{limitNote\}/.test(cmpSrc),
    'WR-06: Composer не передаёт onLimit в Editor или не показывает отказ',
  );
  expect(
    'S17',
    /\{:else if liveInvalid\}\s*<span[^>]*role="alert"/.test(cmpSrc),
    'отказ зеркала по живому документу не показан',
  );

  // S19: невидимые блоки attachment и картинки удалённых чипов (WR-03)
  {
    const img = (id) => ({ type: 'image', attrs: { attachmentId: id } });
    const att = (id) => ({ type: 'attachment', attrs: { attachmentId: id } });
    const body = JSON.stringify({
      v: 1,
      doc: {
        type: 'doc',
        content: [
          { type: 'paragraph', content: [{ type: 'text', text: 'а' }, img(98), img(5)] },
          att(99),
        ],
      },
    });
    const w = dd.buildSendWire(body, [5, 6]);
    const ids = w.ok ? w.attachmentIds.join() : `отказ ${w.reason}`;
    expect('S19', ids === '5,6', `в отправку ушли файлы ${ids}, ждали только живые чипы 5,6`);
    const restored = dd.mergeRestore(w.ok ? w.wire : body, '');
    expect(
      'S19',
      !restored.includes('"attachment"') && restored.includes('"image"'),
      `возвращённое тело несёт невидимые блоки attachment: ${restored}`,
    );
    // G-12: повторы image готового чипа остаются все, дописывается только чип без картинки
    const rep = dd.buildSendWire(
      JSON.stringify({
        v: 1,
        doc: {
          type: 'doc',
          content: [
            { type: 'paragraph', content: [img(41)] },
            { type: 'paragraph', content: [img(41)] },
          ],
        },
      }),
      [41, 42],
    );
    const repImages = rep.ok ? rep.wire.split('"type":"image"').length - 1 : -1;
    expect(
      'S19',
      rep.ok && repImages === 2 && rep.attachmentIds.join() === '41,42',
      `G-12: повтор image потерян или id не уникальны (${repImages}, ${rep.ok ? rep.attachmentIds.join() : rep.reason})`,
    );
    const onlyChips = dd.buildSendWire('', [7]);
    expect(
      'S19',
      onlyChips.ok && dd.mergeRestore(onlyChips.wire, '') === '',
      'сообщение из одних чипов вернулось в поле непустым',
    );
  }

  // S20: ответ снимается при отправке, а не при доставке (WR-05)
  {
    const rp = await import(pkgUrl('chat', 'stores/reply.svelte.ts'));
    const orig = { id: 77, seq: 3, kind: 'text', authorName: 'Иванов И.И.', bodyText: 'исходное' };
    reset();
    await d.openDraft(A);
    let releaseSend;
    const held = new Promise((r) => (releaseSend = r));
    H.sendFn = async (a) => {
      await held;
      return okMsg(a);
    };
    rp.setReply(A, orig);
    d.setText(A, 'первое');
    const r1 = p.send(A);
    expect(
      'S20',
      r1 !== null && rp.currentReplyId(A) === null,
      'ответ не снят синхронно при отправке',
    );
    d.setText(A, 'второе');
    p.send(A);
    releaseSend();
    await until(() => P.items.length === 0);
    const rs = sends().map((c) => c.args.replyToId ?? null);
    expect(
      'S20',
      rs.join() === '77,',
      `replyToId отправок: ${JSON.stringify(rs)}, ждали ответ только у первого`,
    );
    // не ушло -> «Удалить»: выбор ответа возвращается
    reset();
    await d.openDraft(A);
    H.sendFn = async () => {
      throw httpErr(400);
    };
    rp.setReply(A, orig);
    d.setText(A, 'третье');
    const r3 = p.send(A);
    await until(() => P.items[0]?.status === 'failed');
    p.discard(r3);
    expect('S20', rp.currentReplyId(A) === 77, 'удалённое неотправленное не вернуло выбор ответа');
  }

  // S18: автоссылка последнего слова перед Enter-отправкой (WR-01)
  {
    const lk = await import(pkgUrl('chat', 'editor/extensions/linkify.ts'));
    const pmState = await import(
      pathToFileURL(path.join(PKGS, 'chat/node_modules/@tiptap/pm/dist/state/index.js')).href
    );
    const schema = core.getSchema(sch.buildExtensions({ isRoom: true }));
    const linkedAfter = (text) => {
      const pmDoc = schema.nodeFromJSON({ type: 'doc', content: [para(text)] });
      let st = pmState.EditorState.create({
        schema,
        doc: pmDoc,
        selection: pmState.TextSelection.atEnd(pmDoc),
      });
      const view = {
        get state() {
          return st;
        },
        composing: false,
        dispatch(tr) {
          st = st.apply(tr);
        },
      };
      lk.linkWordBefore(view, st.selection.from);
      const out = [];
      st.doc.descendants((n) => {
        const m = n.marks?.find((x) => x.type.name === 'link');
        if (n.isText && m) out.push(`${n.text}=${m.attrs.href}`);
      });
      return out.join('|');
    };
    expect(
      'S18',
      linkedAfter('смотри https://srv-demo.example/a') ===
        'https://srv-demo.example/a=https://srv-demo.example/a',
      `последнее слово не стало ссылкой: ${linkedAfter('смотри https://srv-demo.example/a')}`,
    );
    expect('S18', linkedAfter('C:\\x') === '', 'локальный путь стал ссылкой');
    const sendBranch = edSrc.slice(edSrc.indexOf("if (action === 'send'"));
    expect(
      'S18',
      /^if \(action === 'send' && !view\.composing\) \{[^}]*?linkWordBefore\(view, view\.state\.selection\.from\);\s*onSubmit\(\);/.test(
        sendBranch,
      ),
      'Editor не ставит автоссылку ДО onSubmit в ветке send',
    );
  }

  scoped.resetUserScoped();
  stopDrafts();
  return bad;
}

const MUTANTS = [
  {
    name: 'окно 7 с вместо 63',
    file: POL,
    from: '  1000, 2000, 4000, 8000, 8000, 8000, 8000, 8000, 8000, 8000,\n',
    to: '  1000, 2000, 4000,\n',
    expect: 'S1',
  },
  {
    name: 'новый clientMsgId на попытку',
    file: PND,
    from: '          clientMsgId: item.clientMsgId,\n          doc: item.text,',
    to: '          clientMsgId: item.clientMsgId + String(Math.random()).slice(2, 6),\n          doc: item.text,',
    expect: 'S1',
  },
  {
    name: 'повтор на 400',
    file: POL,
    from: '  return isNetworkFailure(e);',
    to: "  return isNetworkFailure(e) || parseAppError(e).code === 'HTTP_400';",
    expect: 'S4',
  },
  {
    name: 'пропуск стирания черновика',
    file: PND,
    from: '  clearAfterSend(item.conversationId, item.sentStamp);\n',
    to: '',
    expect: 'S6',
  },
  {
    name: 'запись не снимается после успеха',
    file: PND,
    from: '  storeRemove(userId, [item.clientMsgId]);\n  if (message',
    to: '  if (message',
    expect: 'S1',
  },
  {
    name: 'после сбоя лента не проверяется',
    file: PND,
    from: 'm.isOwn && m.clientMsgId === item.clientMsgId',
    to: 'false',
    expect: 'S2',
  },
  {
    name: 'сообщение из ленты снимает уходящее раньше ответа',
    file: PND,
    from: "i.status === 'failed' && ids",
    to: 'ids',
    expect: 'S2',
  },
  {
    name: 'пришедшее в ленту не сверяется с неотправленным',
    file: '../../packages/chat/src/stores/messages.svelte.ts',
    from: '  noteOwn(incoming);\n',
    to: '',
    expect: 'S2',
  },
  {
    name: 'открытие беседы не сверяет неотправленное',
    file: '../../packages/chat/src/stores/messages.svelte.ts',
    from: '  noteOwn(messages);\n',
    to: '',
    expect: 'S2',
  },
  {
    name: 'страница истории не сверяет неотправленное',
    file: '../../packages/chat/src/stores/messages.svelte.ts',
    from: '    noteOwn(res.messages);\n',
    to: '',
    expect: 'S2',
  },
  {
    name: 'повтор уходящего сообщения отправляет его снова',
    file: PND,
    from: "it.status !== 'failed') return;\n  it.status = 'sending';",
    to: "false) return;\n  it.status = 'sending';",
    expect: 'S3',
  },
  {
    name: 'текст возвращается в редактор при ошибке',
    file: PND,
    from: "    setStatus(item.clientMsgId, 'failed');",
    to: "    setStatus(item.clientMsgId, 'failed');\n    restore(item.conversationId, item.text);",
    expect: 'S3',
  },
  {
    name: 'пропуск beginSend',
    file: PND,
    from: '  const snap = beginSend(conversationId, text);',
    to: '  const snap = { text, ready: Promise.resolve(), stamp: 0 };',
    expect: 'S5',
  },
  {
    name: 'запись в localStorage после beginSend',
    file: PND,
    edits: [
      [
        '  storeAdd({\n    clientMsgId,\n    conversationId,\n    text,\n    createdAtSec,\n    reply: replyTarget,\n    ...(isOutside(conversationId) ? { out: true } : {}),\n  });\n',
        '',
      ],
      [
        '  const snap = beginSend(conversationId, text);\n',
        '  const snap = beginSend(conversationId, text);\n  storeAdd({\n    clientMsgId,\n    conversationId,\n    text,\n    createdAtSec,\n    reply: replyTarget,\n    ...(isOutside(conversationId) ? { out: true } : {}),\n  });\n',
      ],
    ],
    expect: 'S5',
  },
  {
    name: 'ready не ждёт put в полёте',
    file: PND,
    from: '  enqueue(item, snap.ready);',
    to: '  enqueue(item);',
    expect: 'S7',
  },
  {
    name: 'набранное стирается при успехе',
    file: DRF,
    edits: [
      [
        '  const open = conv === chatDrafts.conversationId;\n  const typed',
        "  const open = conv === chatDrafts.conversationId;\n  if (open) chatDrafts.editorValue = '';\n  const typed",
      ],
      [
        "chatDrafts.editorValue !== '' ? chatDrafts.editorValue : newer",
        "chatDrafts.editorValue !== '' ? chatDrafts.editorValue : ''",
      ],
    ],
    expect: 'S6',
  },
  {
    name: 'нет очереди беседы',
    file: PND,
    from: '  const prev = chains.get(item.conversationId) ?? Promise.resolve();',
    to: '  const prev = Promise.resolve();',
    expect: 'S8',
  },
  {
    name: 'retry с новым clientMsgId',
    file: PND,
    from: '  enqueue({ ...it });',
    to: '  enqueue({ ...it, clientMsgId: newClientId() });',
    expect: 'S3',
  },
  {
    name: '401 без хука',
    file: PND,
    from: '    if (isUnauthorized(e)) host.onUnauthorized?.();\n',
    to: '',
    expect: 'S4',
  },
  {
    name: 'discard не стирает запись',
    file: PND,
    from: '  dropItem(clientMsgId);\n  storeRemove(uid(), [clientMsgId]);\n  endSend',
    to: '  dropItem(clientMsgId);\n  endSend',
    expect: 'S4',
  },
  {
    name: 'сон игнорирует побудку',
    file: POL,
    from: '    off = wake(() => {\n      if (done || early !== undefined) return;',
    to: '    off = wake(() => {\n      if (true) return;\n      if (done || early !== undefined) return;',
    expect: 'S10',
  },
  {
    name: 'побудка без минимальной паузы',
    file: POL,
    from: '      const left = MIN_SLEEP_MS - (Date.now() - started);',
    to: '      const left = 0;',
    expect: 'S10',
  },
  {
    name: 'смена пользователя не стирает записи',
    file: DRF,
    from: '  releaseUser(getChatHost().userId());\n',
    to: '',
    expect: 'S9',
  },
  {
    name: 'отзыв сессии стирает неотправленное (WR-12)',
    file: '../../packages/chat/src/storage.ts',
    from: 'if (nextId !== null && nextId !== rememberedId)',
    to: 'if (nextId !== rememberedId)',
    expect: 'S9',
  },
  {
    name: 'попытка не проверяет сессию (CR-04)',
    file: PND,
    from: '        if (sess !== session || host.userId() !== userId) {',
    to: '        if (sess < 0) {',
    expect: 'S12',
  },
  {
    name: 'сессия захвачена при старте доставки (CR-04)',
    file: PND,
    edits: [
      [
        'prev.then(() => deliver(item, sess, userId, ready))',
        'prev.then(() => deliver(item, session, uid(), ready))',
      ],
      // второй слой (записи нет в хранилище нового пользователя) снят: он бессилен без localStorage
      ['if (item.stored && !isStored(userId, item.clientMsgId)) {', 'if (sess < 0) {'],
    ],
    expect: 'S12',
  },
  {
    name: 'Enter при IME-композиции отправляет',
    file: KEY,
    from: "  if (e.isComposing || e.keyCode === 229) return 'none';\n",
    to: '',
    expect: 'S11',
  },
  {
    name: 'Shift+Enter отправляет',
    file: KEY,
    from: "  return e.shiftKey ? 'newline' : 'send';",
    to: "  return 'send';",
    expect: 'S11',
  },
  {
    name: 'лимит текста снят',
    file: KEY,
    from: '  return [...text].length <= COMPOSER_MAX_CHARS;',
    to: '  return true;',
    expect: 'S11',
  },
  {
    name: 'пробельный текст отправляется',
    file: KEY,
    from: "  if (text.trim() === '') return false;\n",
    to: '',
    expect: 'S11',
  },
  {
    name: 'physicalShortcut не смотрит на композицию',
    file: KEY,
    from: '  if (e.isComposing || e.keyCode === 229) return null;\n',
    to: '',
    expect: 'S13',
  },
  {
    name: 'перестановка: Ctrl проверяется после чтения code',
    file: KEY,
    edits: [
      ['  if (!(e.ctrlKey || e.metaKey)) return null;\n', ''],
      ['  return action;\n', '  return action;\n  if (!(e.ctrlKey || e.metaKey)) return null;\n'],
    ],
    expect: 'S13',
  },
  {
    name: 'ASCII-раскладка перехватывается',
    file: KEY,
    from: '  if (/^[A-Za-z]$/u.test(e.key)) return null;\n',
    to: '',
    expect: 'S13',
  },
  {
    name: 'Enter при открытой панели отправляет',
    file: KEY,
    from: "    if (ctx.toolbarOpen && !e.shiftKey) return 'continue';",
    to: '',
    expect: 'S11',
  },
  {
    name: 'IME: keyCode 229 не учитывается',
    file: KEY,
    from: "  if (e.isComposing || e.keyCode === 229) return 'none';",
    to: "  if (e.isComposing) return 'none';",
    expect: 'S11',
  },
  {
    name: 'newlineInCode заменён на newline',
    file: KEY,
    from: "      if (ctx.inCodeBlock) return 'newlineInCode';",
    to: "      if (ctx.inCodeBlock) return 'newline';",
    expect: 'S11',
  },
  {
    name: 'hintAccent всегда false',
    file: KEY,
    from: '  return ctx.toolbarOpen && !ctx.suggestOpen;',
    to: '  return false;',
    expect: 'S15',
  },
  {
    name: 'Editor не передаёт toolbarOpen в политику',
    file: '../../packages/chat/src/editor/Editor.svelte',
    from: '            toolbarOpen,\n            inList,',
    to: '            inList,',
    expect: 'S16',
  },
  {
    name: 'Composer без class:accent',
    file: '../../packages/chat/src/components/Composer.svelte',
    from: ' class:accent>',
    to: '>',
    expect: 'S16',
  },
  {
    name: 'Ctrl+Enter в списке не отправляет',
    file: KEY,
    from: "    if (e.ctrlKey || e.metaKey) return 'send';\n",
    to: '',
    expect: 'S11',
  },
  {
    name: 'Enter в таблице отправляет (нет ветки inTable)',
    file: KEY,
    from: "    if (ctx.inTable) return 'continue';\n",
    to: '',
    expect: 'S11',
  },
  {
    name: 'перестановка: ветка таблицы раньше Ctrl+Enter',
    file: KEY,
    edits: [
      ["    if (ctx.inTable) return 'continue';\n", ''],
      [
        "    if (e.ctrlKey || e.metaKey) return 'send';\n",
        "    if (ctx.inTable) return 'continue';\n    if (e.ctrlKey || e.metaKey) return 'send';\n",
      ],
    ],
    expect: 'S11',
  },
  {
    name: 'подсказки таблицы нет',
    file: KEY,
    from: '  if (ctx.inTable) return `Tab',
    to: '  if (false) return `Tab',
    expect: 'S15',
  },
  {
    name: 'Editor не передаёт inTable в политику',
    file: '../../packages/chat/src/editor/Editor.svelte',
    from: '            inTable,\n            suggestOpen:',
    to: '            suggestOpen:',
    expect: 'S16',
  },
  {
    name: 'подсказки не перехватывают клавиши',
    file: KEY,
    from: "  if (ctx?.suggestOpen && SUGGEST_KEYS.has(e.key) && !e.isComposing && e.keyCode !== 229)\n    return 'suggest';\n",
    to: '',
    expect: 'S11',
  },
  {
    name: 'отправка без toWireDoc',
    file: PND,
    from: '  const text = wire.wire;',
    to: '  const text = draft;',
    expect: 'S15',
  },
  {
    name: 'перестановка: поле очищается до проверки документа',
    file: PND,
    from: '  const wire = buildSendWire(draft, ids);',
    to: "  chatDrafts.editorValue = '';\n  const wire = buildSendWire(draft, ids);",
    expect: 'S15',
  },
  {
    name: 'отказ зеркала не останавливает отправку',
    file: PND,
    from: '  if (!wire.ok) {',
    to: '  if (!wire.ok && false) {',
    expect: 'S15',
  },
  {
    name: 'canSendDoc игнорирует чипы',
    file: KEY,
    from: '  if (!hasText && chipCount <= 0) return false;',
    to: '  if (!hasText) return false;',
    expect: 'S15',
  },
  {
    name: 'лимит по проекции снят',
    file: KEY,
    from: '  return (plainLen ?? plainLength(body)) <= COMPOSER_MAX_CHARS;',
    to: '  return true;',
    expect: 'S15',
  },
  {
    name: 'CR-02: canSendDoc игнорирует отказ зеркала',
    file: KEY,
    from: '  if (liveInvalid) return false;\n',
    to: '',
    expect: 'S15',
  },
  {
    name: 'CR-02: Composer не передаёт liveInvalid',
    file: '../../packages/chat/src/components/Composer.svelte',
    from: 'liveLen ?? undefined, liveInvalid),',
    to: 'liveLen ?? undefined),',
    expect: 'S17',
  },
  {
    name: 'CR-02: onDoc не отмечает отказ',
    file: '../../packages/chat/src/components/Composer.svelte',
    from: '    liveInvalid = !r.ok;\n',
    to: '',
    expect: 'S17',
  },
  {
    name: 'setEditable шлёт onUpdate',
    file: '../../packages/chat/src/editor/Editor.svelte',
    from: 'setEditable(!disabled, false)',
    to: 'setEditable(!disabled)',
    expect: 'S21',
  },
  {
    name: 'Editor меняет состояние прямо при потере фокуса',
    file: '../../packages/chat/src/editor/Editor.svelte',
    from: "if (transaction.getMeta('blur')) queueMicrotask(() => void (alive && apply()));\n        else apply();",
    to: 'apply();',
    expect: 'S21',
  },
  {
    name: 'FloatingMenu меняет состояние прямо при потере фокуса',
    file: '../../packages/chat/src/editor/FloatingMenu.svelte',
    from: 'queueMicrotask(() => (focused = ed.isFocused));',
    to: 'focused = false;',
    expect: 'S21',
  },
  {
    name: 'TableHandle меняет состояние прямо при потере фокуса',
    file: '../../packages/chat/src/editor/TableHandle.svelte',
    from: 'queueMicrotask(() => (focused = ed.isFocused));',
    to: 'focused = false;',
    expect: 'S21',
  },
  {
    name: 'WR-01: send без автоссылки последнего слова',
    file: '../../packages/chat/src/editor/Editor.svelte',
    from: '            if (view.state.selection.empty) linkWordBefore(view, view.state.selection.from);\n',
    to: '',
    expect: 'S18',
  },
  {
    name: 'WR-01: перестановка — автоссылка после onSubmit',
    file: '../../packages/chat/src/editor/Editor.svelte',
    edits: [
      [
        '            if (view.state.selection.empty) linkWordBefore(view, view.state.selection.from);\n            onSubmit();\n',
        '            onSubmit();\n            if (view.state.selection.empty) linkWordBefore(view, view.state.selection.from);\n',
      ],
    ],
    expect: 'S18',
  },
  {
    name: 'WR-01: linkWordBefore не ставит метку',
    file: '../../packages/chat/src/editor/extensions/linkify.ts',
    from: '  view.dispatch(view.state.tr.addMark(start, end, link.create({ href })));',
    to: '  void start;',
    expect: 'S18',
  },
  {
    name: 'WR-03: отправка без чистки медиа тела',
    file: '../../packages/chat/src/policies/draftDoc.ts',
    from: '  return toWireDoc(pruneMedia(bodyToDoc(body), new Set(attachmentIds)), { attachmentIds });',
    to: '  return toWireDoc(bodyToDoc(body), { attachmentIds });',
    expect: 'S19',
  },
  {
    name: 'WR-03: картинка удалённого чипа остаётся',
    file: '../../packages/chat/src/policies/draftDoc.ts',
    from: "        if (typeof id !== 'number' || !keep.has(id)) continue;\n",
    to: '',
    expect: 'S19',
  },
  {
    name: 'WR-03: возврат тела с блоками attachment',
    file: '../../packages/chat/src/policies/draftDoc.ts',
    from: '  const sent = dropAttachmentBlocks(sentRaw);',
    to: '  const sent = sentRaw;',
    expect: 'S19',
  },
  {
    name: 'WR-05: ответ не снимается при отправке',
    file: PND,
    from: '  if (replyTarget !== null) clearReply(conversationId);\n',
    to: '',
    expect: 'S20',
  },
  {
    name: 'WR-05: «Удалить» не возвращает ответ',
    file: PND,
    from: '  if (it.replyTarget !== null) restoreReply(it.conversationId, it.replyTarget);\n',
    to: '',
    expect: 'S20',
  },
  {
    name: 'WR-06: Composer без onLimit',
    file: '../../packages/chat/src/components/Composer.svelte',
    from: '        onLimit={(reason) => (limitNote = limitText(reason))}\n',
    to: '',
    expect: 'S17',
  },
  {
    name: 'WR-06: limitText пустой',
    file: KEY,
    from: "  depth: 'Слишком глубокая вложенность: вставка не выполнена',",
    to: "  depth: '',",
    expect: 'S15',
  },
  {
    name: 'IN-03: ChatShell не пересоздаёт Composer по беседе',
    file: '../../packages/chat/src/components/ChatShell.svelte',
    from: '{#key conversation.id}\n          <Composer',
    to: '<Composer',
    expect: 'S17',
  },
  {
    name: 'IN-05: liveLength по сырому JSON',
    file: '../../packages/chat/src/policies/draftDoc.ts',
    from: '  if (w.ok) return [...w.plainText].length;\n',
    to: '',
    expect: 'S15',
  },
  {
    name: 'IN-05: Composer считает длину по сырому JSON',
    file: '../../packages/chat/src/components/Composer.svelte',
    from: '    liveLen = liveLength(json);',
    to: '    liveLen = [...JSON.stringify(json)].length;',
    expect: 'S17',
  },
  {
    name: 'черновик-документ пишется как text',
    file: DRF,
    from: "      format: isWireBody(body) ? 'doc' : 'text',",
    to: "      format: 'text',",
    expect: 'S15',
  },
  {
    name: 'markdown-правила bold выключены',
    file: '../../packages/chat/src/editor/extensions/schema.ts',
    from: '      horizontalRule: false,\n',
    to: '      horizontalRule: false,\n      bold: false,\n',
    expect: 'S14',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
