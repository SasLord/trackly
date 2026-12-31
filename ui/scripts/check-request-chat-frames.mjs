#!/usr/bin/env node
// [check-request-chat-frames] Гейт данных чата заявки (Фаза 56, план 26; RCH-01, RCH-08, RCH-13,
// T-56-26-01..03).
//
// Исполняет НАСТОЯЩИЕ requestChatFrames, requestChatApi, requestThreadStore, RequestThread.svelte,
// Thread.svelte и сторы пакета чата. Заглушены сокет, apiCall, вложения, вход, роутер, уведомления и
// остальные компоненты (_component-harness).
//
//   [F1] toImFrame: каждое событие и scope -> кадр с origin 'request'; битое поле, чужой тип - null;
//   [S1] событие другой заявки не читает и не меняет открытую; своё - доходит до сторов чата;
//   [S2] поздний ответ прежней заявки и обогнанный ответ этой же отброшены;
//   [S3] ответ не той формы - ошибка, а не пустой чат; повтор работает;
//   [S4] 404, удаление заявки - «нет доступа», переписка снята с экрана; сбой проверки доступа - тоже;
//        обычный сбой показанного не снимает;
//   [S5] что перечитывает каждое событие и ресинк; серия сигналов - одно чтение;
//   [S6] объединение: лента открывается заново с новой сводкой, набранное не пропадает молча,
//        переход по ссылке к прежнему номеру не повторяется, идущая правка не теряется;
//   [S7] прочтение событий помнит свою заявку; известный курсор сообщений назад не идёт;
//   [C1] состояния экрана UI-SPEC §8 и §8.1, полоса до ответа, тексты ветки;
//   [C2] закрытие заявки при набранном тексте: тост, даже когда черновик на сервере уже стёрт;
//   [C3] после размонтирования вкладки счётчик раздела «Чат» продолжает обновляться;
//   [C4] файл события: просмотр, скачивание, «Файл не найден на диске.»;
//   [C5] «Переслать» скрывает признак хоста; фоновые вызовы не дают тоста о правах (по тексту);
//   [C6] в RequestThread и Thread эффекты зовут функции только внутри untrack (по тексту).
// Ограничение: вид, высота и фокус проверяются в приложении.
//
// Usage: node scripts/check-request-chat-frames.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { installComponents } from './_component-harness.mjs';
import { gateMain, pkgUrl, SRC, srcUrl, until } from './_rune-harness.mjs';
import { stripComments } from './_strip.mjs';

const TAG = '[check-request-chat-frames]';
const DIR = 'features/requests/chat/';
const FRAMES = '../../packages/requests/src/chat/requestChatFrames.ts';
const API = '../../packages/requests/src/chat/requestChatApi.ts';
const STORE = '../../packages/requests/src/chat/requestThreadStore.svelte.ts';
const TEXTS = '../../packages/requests/src/chat/threadTexts.ts';
const VIEW = DIR + 'RequestThread.svelte';
const NOTICE = DIR + 'RequestChatNotice.svelte';
const HOST = 'features/chat/chatHost.ts';
const THREAD = '../../packages/chat/src/components/Thread.svelte';
const abs = (rel) => path.join(SRC, rel);

const NOTIFY = `export const requestOpenConversation = () => {};
  export const startBrowserNotify = () => {}; export const stopBrowserNotify = () => {};`;
const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
  '@trackly/transport/client': `export const apiCall = (n, a) => globalThis.__h.call(n, a);`,
  '@trackly/attachments/api': `export class AttachmentFetchError extends Error {
    constructor(status) { super('x'); this.status = status; } }
  export const attachments = {
    list: async (kind, id) => (kind === 'request' ? { items: globalThis.__h.files } : { items: [], maxSizeBytes: 1, maxVideoBytes: 1 }),
    remove: async () => {} };
  export const uploadAttachment = async () => ({ attachment: null, rejectCode: 'network' });
  export const downloadAttachment = async (a) => { globalThis.__h.saved.push(a.id);
    if (globalThis.__h.lost) throw new AttachmentFetchError(404); };`,
  '$lib/stores/auth.svelte': `export const authStore = { user: { id: 1, role: 'admin' } };`,
  '@trackly/kit/stores/theme.svelte': `export const themeStore = { resolved: 'light' };`,
  'svelte-spa-router': `export const push = async (p) => void globalThis.__h.pushed.push(p);`,
  '../../chat/chatNotify.svelte': NOTIFY,
  './chatNotify.svelte': NOTIFY,
};

const A = 5;
const B = 6;
const convId = (requestId) => 700 + requestId;

const conv = (requestId, extra = {}) => ({
  id: convId(requestId),
  kind: 'request',
  requestId,
  title: null,
  lastSeq: 3,
  lastReadSeq: 1,
  readOnly: false,
  readOnlyReason: null,
  leftSeq: null,
  unreadCount: 2,
  memberNames: [],
  pinnedMessage: null,
  ...extra,
});
const event = (auditId, action = 'create', extra = {}) => ({
  auditId,
  action,
  atUtc: 1000 + auditId,
  actorUserId: 2,
  actorName: 'Петров П.П.',
  notes: null,
  relatedRequestId: null,
  placePath: null,
  showNotes: false,
  resolutionNotes: null,
  attachment: null,
  ...extra,
});
const draftOf = (requestId, body, updatedAtUtc = 1900) => ({
  conversationId: convId(requestId),
  body,
  format: 'text',
  updatedAtUtc,
});
const opened = (requestId, extra = {}) => ({
  state: 'ok',
  conversation: conv(requestId),
  events: [event(10)],
  readAuditId: 5,
  draft: null,
  mergedIntoRequestId: null,
  ...extra,
});
const who = { requestedByUserId: 1, participantUserIds: [] };
const changed = (requestId, rev = 4) => ({
  type: 'request_chat_changed',
  requestId,
  conversationId: convId(requestId),
  rev,
  actorUserId: 2,
  ...who,
});
const state = (requestId, scope) => ({
  type: 'request_chat_state',
  requestId,
  conversationId: convId(requestId),
  scope,
  userId: null,
  ...who,
});
const typing = (requestId) => ({
  type: 'request_chat_typing',
  requestId,
  conversationId: convId(requestId),
  userId: 2,
  userName: 'Петров П.П.',
  state: 'typing',
  ...who,
});
const status = (requestId) => ({
  type: 'request_status_changed',
  requestId,
  newStatus: 'completed',
  ...who,
});
const files = (parentId, parentKind = 'request') => ({
  type: 'attachments_changed',
  parentKind,
  parentId,
  ...who,
});
const deferred = () => {
  const d = {};
  d.promise = new Promise((res, rej) => Object.assign(d, { res, rej }));
  d.promise.catch(() => {});
  return d;
};
const feedMessage = (conversationId, seq) => ({
  id: conversationId * 100 + seq,
  conversationId,
  seq,
  rev: seq,
  kind: 'text',
  authorUserId: 2,
  clientMsgId: null,
  isOwn: false,
  bodyJson: '{}',
  bodyText: 'Текст',
  createdAtUtc: 1000 + seq,
});
const NET = { code: 'NETWORK_ERROR', message: 'нет связи' };
const GONE = { code: 'NOT_FOUND', message: 'нет' };

async function runCases(overrides) {
  const H = {
    ws: new Set(),
    resync: new Set(),
    calls: [],
    on: {},
    files: [],
    saved: [],
    pushed: [],
    lost: false,
    call: async (n, a) => {
      H.calls.push({ n, a });
      if (H.on[n]) return H.on[n](a);
      if (n === 'request_chat_open') return opened(a.requestId);
      if (n === 'request_chat_events') return { events: [event(10), event(11)], readAuditId: 5 };
      if (n === 'im_history')
        return {
          messages: [1, 2, 3].map((seq) => feedMessage(a.conversationId, seq)),
          hasOlder: false,
          hasNewer: false,
        };
      if (n === 'im_draft_list') return { drafts: [] };
      if (n === 'im_draft_put') return { updatedAtUtc: 2000 };
      if (n === 'im_reactions_unread') return { items: [] };
      if (n === 'im_list') return { conversations: [] };
      return {};
    },
  };
  globalThis.__h = H;
  const ui = await installComponents({
    real: [VIEW, NOTICE, THREAD].map(abs),
    stubs: STUBS,
    overrides,
  });
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  const mem = new Map();
  const st = await import(pkgUrl('chat', 'storage.ts'));
  st.setStorage({
    get: (k) => mem.get(k) ?? null,
    set: (k, v) => void mem.set(k, v),
    remove: (k) => void mem.delete(k),
  });
  const host = await import(pkgUrl('chat', 'host.ts'));
  host.setChatHost({ userId: () => 1, now: () => 2000, call: (n, a) => H.call(n, a) });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const kitToast = await import(pkgUrl('kit', 'stores/toast.svelte.ts'));
  const chatToast = await import(pkgUrl('chat', 'toast.svelte.ts'));
  const chatStore = (name) => import(pkgUrl('chat', `stores/${name}.svelte.ts`));
  const realtime = await chatStore('realtime');
  const drafts = await chatStore('drafts');
  const edit = await chatStore('edit');
  const { openContext, setOpenContext } = await chatStore('openContext');
  const { chatMessages } = await chatStore('messages');
  const { toImFrame } = await import(srcUrl(FRAMES));
  const S = await import(srcUrl(STORE));
  // Настоящий адаптер Trackly: тост чата заявки обязан дойти до kit.
  (await import(srcUrl('features/requests/requestsHost.ts'))).installRequestsHost();
  const badge = await import(srcUrl('features/chat/chatBadge.svelte.ts'));
  const T = S.requestThread;

  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const count = (n) => H.calls.filter((c) => c.n === n).length;
  const emit = async (ev) => {
    for (const h of [...H.ws]) h(ev);
    await ui.settle();
  };
  const resync = async () => {
    for (const h of [...H.resync]) h();
    await ui.settle();
  };
  const wait = async (ms) => {
    await new Promise((r) => setTimeout(r, ms));
    await ui.settle();
  };
  const guard = async (code, f) => {
    try {
      await ui.closeAll();
      S.closeRequestThread();
      Object.assign(H, { on: {}, files: [], saved: [], pushed: [], lost: false });
      mem.clear();
      scoped.resetUserScoped();
      kitToast.clearToasts();
      openContext.conversation = null;
      await ui.settle();
      H.calls = [];
      await f();
    } catch (e) {
      bad.push(`[${code}] кейс бросил ${e && e.stack ? e.stack : e}`);
    }
  };
  const open = async (id) => {
    S.openRequestThread(id);
    await ui.settle();
  };

  await guard('F1', async () => {
    const origin = 'request';
    const conversationId = convId(A);
    eq('F1', 'сообщения', toImFrame(changed(A)), {
      type: 'im_changed',
      conversationId,
      rev: 4,
      origin,
    });
    for (const scope of ['read', 'reaction', 'draft'])
      eq('F1', scope, toImFrame(state(A, scope)), {
        type: 'im_state_changed',
        conversationId,
        scope,
        origin,
      });
    eq('F1', 'набор', toImFrame(typing(A)), {
      type: 'im_typing',
      conversationId,
      userId: 2,
      userName: 'Петров П.П.',
      state: 'typing',
      origin,
    });
    for (const [name, ev] of [
      ['events', state(A, 'events')],
      ['mute', state(A, 'mute')],
      ['незнакомый scope', state(A, 'prefs')],
      ['беседа строкой', { ...changed(A), conversationId: '705' }],
      ['без rev', { ...changed(A), rev: undefined }],
      ['без заявки', { ...changed(A), requestId: null }],
      ['набор без имени', { ...typing(A), userName: null }],
      ['набор с чужим состоянием', { ...typing(A), state: 'dance' }],
      ['другое событие', status(A)],
      ['не объект', 'x'],
    ])
      eq('F1', name, toImFrame(ev), null);
  });

  await guard('S1', async () => {
    const seen = [];
    const off = realtime.subscribeFrames((f) => seen.push(f));
    await open(A);
    const before = JSON.stringify(T);
    H.calls = [];
    for (const ev of [
      changed(B),
      typing(B),
      state(B, 'read'),
      state(B, 'events'),
      status(B),
      files(B),
      files(A, 'device'),
      { type: 'request_removed', requestId: B, ...who },
      // Беседа не та, хотя номер заявки свой.
      { ...changed(A), conversationId: convId(B) },
    ])
      await emit(ev);
    await wait(S.RELOAD_DELAY_MS + 50);
    eq('S1', 'чужие кадры', seen, []);
    eq(
      'S1',
      'чужие чтения',
      H.calls.map((c) => c.n),
      [],
    );
    eq('S1', 'состояние', JSON.stringify(T), before);
    await emit(changed(A));
    await emit(typing(A));
    await emit(state(A, 'reaction'));
    eq(
      'S1',
      'свои кадры',
      seen.map((f) => [f.type, f.conversationId, f.origin]),
      ['im_changed', 'im_typing', 'im_state_changed'].map((t) => [t, convId(A), 'request']),
    );
    off();
  });

  await guard('S2', async () => {
    const late = deferred();
    H.on.request_chat_open = async (a) => {
      if (a.requestId === A) await late.promise;
      return opened(a.requestId);
    };
    S.openRequestThread(A);
    await open(B);
    late.res();
    await ui.settle();
    eq('S2', 'открыта вторая', [T.requestId, T.conversation?.id], [B, convId(B)]);
    // Два чтения одной заявки: первое отвечает последним.
    const slow = deferred();
    let n = 0;
    H.on.request_chat_open = async () => {
      const mine = ++n;
      if (mine === 1) await slow.promise;
      return opened(B, { events: Array.from({ length: mine }, (_, i) => event(10 + i)) });
    };
    void S.reloadSummary();
    await S.reloadSummary();
    slow.res();
    await ui.settle();
    eq('S2', 'обогнанный ответ', T.events.length, 2);
    // Поздний ответ события не трогает уже закрытую заявку.
    const ev = deferred();
    H.on.request_chat_events = async () => {
      await ev.promise;
      return { events: [], readAuditId: 0 };
    };
    void S.reloadEvents();
    H.on.request_chat_open = undefined;
    await open(A);
    ev.res();
    await ui.settle();
    eq('S2', 'события прежней заявки', T.events.length, 1);
  });

  await guard('S3', async () => {
    for (const [name, res] of [
      ['HTML', '<!doctype html>'],
      ['пустой объект', {}],
      ['события не списком', opened(A, { events: {} })],
      ['готова, но беседы нет', opened(A, { conversation: null })],
      ['черновик не той формы', opened(A, { draft: { body: 1 } })],
    ]) {
      H.on.request_chat_open = async () => res;
      await open(A);
      eq('S3', name, [T.phase, T.conversation], ['error', null]);
    }
    H.on = {};
    S.retryRequestThread();
    await ui.settle();
    eq('S3', 'повтор', T.phase, 'ready');
    H.on.request_chat_events = async () => '<!doctype html>';
    await S.reloadEvents();
    eq('S3', 'события HTML', [T.phase, T.events.length], ['ready', 1]);
  });

  await guard('S4', async () => {
    const blank = () => [T.phase, T.conversation, T.summary, T.events.length, T.draft];
    const denied = ['denied', null, null, 0, null];
    const fail = (e) => async () => {
      throw e;
    };
    H.on.request_chat_open = async () => opened(A, { draft: draftOf(A, 'Черновик') });
    await open(A);
    await emit({ type: 'request_removed', requestId: A, ...who });
    eq('S4', 'удалена', blank(), denied);
    H.on = {};
    await open(A);
    H.on.request_chat_open = fail(NET);
    await emit(status(A));
    eq('S4', 'обычный сбой', [T.phase, T.conversation?.id], ['ready', convId(A)]);
    H.on.request_chat_open = fail(GONE);
    await emit(status(A));
    eq('S4', '404', blank(), denied);
    H.on = {};
    await open(A);
    H.on.request_chat_events = fail(GONE);
    await emit(files(A));
    eq('S4', '404 событий', blank(), denied);
    H.on = {};
    await open(A);
    H.on.request_chat_open = fail(NET);
    await emit({ type: 'access_changed', userId: 1 });
    eq('S4', 'доступ не подтверждён', blank(), ['error', null, null, 0, null]);
    H.on = {};
    await emit({ type: 'access_changed', userId: 1 });
    eq('S4', 'доступ есть', T.phase, 'ready');
  });

  await guard('S5', async () => {
    await open(A);
    const reads = async (act, ms = 0) => {
      H.calls = [];
      await act();
      if (ms > 0) await wait(ms);
      return [count('request_chat_open'), count('request_chat_events')];
    };
    const pause = S.RELOAD_DELAY_MS + 50;
    eq('S5', 'статус', await reads(() => emit(status(A))), [1, 0]);
    eq('S5', 'вложения', await reads(() => emit(files(A))), [0, 1]);
    eq('S5', 'events', await reads(() => emit(state(A, 'events')), pause), [0, 1]);
    eq('S5', 'ресинк', await reads(resync), [1, 0]);
    for (const scope of ['read', 'reaction', 'draft', 'mute'])
      eq('S5', scope, await reads(() => emit(state(A, scope)), pause), [1, 0]);
    const burst = async () => {
      for (let i = 0; i < 5; i++) await emit(state(A, 'read'));
    };
    eq('S5', 'серия', await reads(burst, pause), [1, 0]);
    S.closeRequestThread();
    eq('S5', 'после закрытия', await reads(() => emit(status(A)), pause), [0, 0]);
    eq('S5', 'подписки', [H.ws.size, H.resync.size], [0, 0]);
  });

  /** Свойства RequestThread. */
  const props = (extra = {}) => ({
    request: {
      id: A,
      requestType: 'free_form',
      status: 'open',
      printerDeviceId: null,
      resolutionNotes: null,
    },
    repair: null,
    isAdmin: false,
    ...extra,
  });
  const show = (extra) => ui.open(abs(VIEW), props(extra));
  const composer = () => until(() => ui.seen('Composer').length === 1);
  const toasts = () => chatToast.chatToasts.items.map((t) => t.text);
  const kit = () => kitToast.toastStore.items.map((t) => t.message ?? t.text);
  const CLOSED = 'Заявка закрыта. Черновик удалён.';
  const shut = conv(A, { readOnly: true, readOnlyReason: 'request_closed' });

  await guard('S6', async () => {
    await show();
    await composer();
    const was = T.epoch;
    H.on.request_chat_open = async () =>
      opened(A, {
        conversation: conv(A, { lastSeq: 9, lastReadSeq: 7 }),
        events: [event(10), event(11, 'custom:repair_merge')],
      });
    H.calls = [];
    // Объединение видно и по перечитанным событиям.
    H.on.request_chat_events = async () => ({
      events: [event(10), event(11, 'custom:repair_merge')],
      readAuditId: 5,
    });
    await emit(files(A));
    await composer();
    eq('S6', 'открыта заново', [T.epoch - was, T.summary.lastReadSeq], [1, 7]);
    eq('S6', 'лента перечитана', count('im_history') >= 1, true);
    await emit(status(A));
    eq('S6', 'второй раз не открывается', T.epoch - was, 1);
    // Источник объединения закрылся: набранное не пропадает молча.
    drafts.setText(convId(A), 'Набрано');
    // Прежняя ветка сообщает о закрытии ДО открытия новой: иначе правка сообщения пропала бы без слов.
    let before = null;
    H.on.im_history = async () => {
      before ??= toasts().length;
      return { messages: [], hasOlder: false, hasNewer: false };
    };
    H.on.request_chat_open = async () =>
      opened(A, {
        conversation: shut,
        events: [event(10), event(11, 'custom:repair_merge'), event(12, 'repair_merged_into')],
        mergedIntoRequestId: 23,
      });
    await emit(status(A));
    await until(() => T.epoch - was === 2);
    await ui.settle();
    eq('S6', 'источник закрыт', [toasts(), before], [[CLOSED], 1]);

    // Номер из ссылки: лента после объединения к нему не переходит, номера уже другие.
    await ui.closeAll();
    H.on = {};
    await show({ jumpSeq: 77 });
    await composer();
    const jumps = () => H.calls.filter((c) => c.n === 'im_history' && c.a.aroundSeq === 77).length;
    await until(() => jumps() === 1);
    const old = T.epoch;
    H.on.request_chat_open = async () =>
      opened(A, { events: [event(10), event(11, 'custom:repair_merge')] });
    await emit(status(A));
    await until(() => T.epoch === old + 1);
    await composer();
    await ui.settle();
    eq('S6', 'переход по ссылке один', jumps(), 1);
  });

  // Объединение, когда в целевой заявке правят сообщение: Composer, уходя, отменил бы правку.
  await guard('S6', async () => {
    const own = { ...feedMessage(convId(A), 1), authorUserId: 1, isOwn: true };
    const begin = () => edit.startEdit(own);
    const merged = (n, lastReadSeq) =>
      opened(A, {
        conversation: conv(A, { lastSeq: 9 + n, lastReadSeq }),
        events: [event(10), ...Array.from({ length: n }, (_, i) => event(11 + i, 'repair_merge'))],
      });
    await show();
    await composer();
    const was = T.epoch;
    eq('S6', 'правка началась', begin(), true);
    edit.setEditBody('Исправлено');
    H.on.request_chat_open = async () => merged(1, 7);
    // Перенос дал сообщениям новые номера: они приходят дельтой в ленту, открытую до него.
    H.on.im_sync = async () => ({
      conversations: [
        {
          conversation: merged(1, 7).conversation,
          messages: [
            { ...feedMessage(convId(A), 9), id: 900, rev: 20 },
            { ...own, seq: 8, rev: 19 },
          ],
        },
      ],
    });
    await emit(status(A));
    await emit(changed(A, 20));
    await until(() => chatMessages.items.some((m) => m.id === 900));
    await ui.settle();
    eq('S6', 'идёт правка', [T.epoch - was, edit.chatEdit.body], [0, 'Исправлено']);
    eq(
      'S6',
      'лента догружена и при правке',
      chatMessages.items.map((m) => [m.id, m.seq]),
      [
        [own.id + 1, 2],
        [own.id + 2, 3],
        [own.id, 8],
        [900, 9],
      ],
    );
    // Пока правят, сводка обновилась: лента откроется с последней.
    H.on.request_chat_open = async () => merged(1, 8);
    await emit(status(A));
    eq('S6', 'правка ещё идёт', T.epoch - was, 0);
    H.on.im_edit = async () => ({ ...own, seq: 8, rev: 21, bodyText: 'Исправлено' });
    eq('S6', 'правка сохранена', await edit.saveEdit(), true);
    await ui.settle();
    eq('S6', 'после сохранения', [T.epoch - was, T.summary.lastReadSeq], [1, 8]);
    await composer();
    begin();
    H.on.request_chat_open = async () => merged(2, 9);
    await emit(status(A));
    eq('S6', 'вторая правка', T.epoch - was, 1);
    edit.cancelEdit();
    await ui.settle();
    eq('S6', 'после отмены', T.epoch - was, 2);
    await emit(status(A));
    eq('S6', 'лишний раз не открывается', [T.epoch - was, toasts()], [2, []]);

    // Доступ не подтверждён: переписка снимается с экрана, о правке сказано в приложении.
    await composer();
    begin();
    H.on.request_chat_open = async () => {
      throw NET;
    };
    await emit({ type: 'access_changed', userId: 1 });
    eq('S6', 'правка при сбое доступа', [T.phase, kit()], ['error', ['Правка не сохранена.']]);
  });

  await guard('S7', async () => {
    await open(A);
    const read = S.eventsReader(A);
    await open(B);
    H.calls = [];
    await read(12);
    eq('S7', 'номер заявки', H.calls, [
      { n: 'request_chat_events_read', a: { requestId: A, upToAuditId: 12 } },
    ]);
    setOpenContext(conv(B, { lastReadSeq: 3, unreadCount: 0 }));
    await S.reloadSummary();
    eq('S7', 'курсор', [T.conversation.lastReadSeq, T.conversation.unreadCount], [3, 0]);
  });

  await guard('C1', async () => {
    const hold = deferred();
    H.on.request_chat_open = async () => {
      await hold.promise;
      throw NET;
    };
    const view = await show();
    eq('C1', 'загрузка', ui.one('LkSpinner').label, 'Загрузка переписки…');
    eq('C1', 'полоса до ответа', ui.one('StateBar').model.status, 'Создана');
    hold.res();
    await ui.settle();
    eq('C1', 'ошибка', view.text().includes('Не удалось загрузить переписку.'), true);
    eq('C1', 'кнопка', view.labels(), ['Повторить']);
    H.on.request_chat_open = async () => {
      throw GONE;
    };
    await view.click('Повторить');
    eq('C1', 'нет доступа', view.text(), 'Нет доступа к переписке этой заявки.');
    eq(
      'C1',
      'нет доступа: ни кнопки, ни полосы',
      [view.labels(), ui.seen('StateBar').length],
      [[], 0],
    );
    await view.close();

    H.on.request_chat_open = async () =>
      opened(A, { state: 'not_migrated', conversation: null, readAuditId: 10 });
    H.calls = [];
    const old = await show({ isAdmin: true });
    eq('C1', 'не перенесена', old.text().startsWith('Переписка ещё не перенесена'), true);
    eq('C1', 'администратору', old.text().includes('Причина записана в журнал'), true);
    eq('C1', 'лента и кнопки', [ui.seen('Feed').length, old.labels()], [0, []]);
    const bar = ui.one('StateBar').model;
    eq('C1', 'полоса видна и не кнопка', [bar.status, bar.targetKey], ['Создана', null]);
    eq('C1', 'лишние вызовы', count('request_chat_events_read') + count('im_history'), 0);
    await old.close();
    const plain = await show();
    eq('C1', 'не администратору', plain.text().includes('Причина записана'), false);
    await plain.close();

    H.on.request_chat_open = async () => opened(A, { mergedIntoRequestId: 23 });
    await show();
    await composer();
    const feed = ui.one('Feed');
    eq(
      'C1',
      'лента',
      [feed.ariaLabel, feed.dividerLabel, feed.canForward],
      ['Переписка по заявке', 'Новое', true],
    );
    eq('C1', 'неотправленное', feed.closedPending, 'Заявка закрыта — сообщение не отправлено');
    eq('C1', 'события', [feed.events[0].key, feed.events[0].own], ['evt:10', false]);
    const box = ui.one('Composer');
    eq('C1', 'поле', [box.placeholder, box.mentions], ['Написать сообщение…', true]);
    eq('C1', 'группы', box.peopleSource.groups, ['Участвуют в заявке', 'Другие специалисты']);
    H.on.request_chat_people = async () => ({
      items: [
        { userId: 3, fullName: 'Сидорова А.В.', involved: true, isAuthor: true },
        { userId: 2, fullName: 'Иванов И.И.', involved: false, isAuthor: false },
      ],
    });
    eq(
      'C1',
      'люди',
      (await box.peopleSource.load()).map((p) => [p.userId, p.group]),
      [
        [3, 0],
        [2, 1],
      ],
    );
    // Обе ветви и то, что экран берёт слова отсюда, держит check-request-chat-tab [T1].
    const { requestThreadTexts } = await import(srcUrl(TEXTS));
    if (requestThreadTexts(23).emptyTitle !== 'Сообщения перенесены в заявку №23')
      bad.push('[C1] нет текста об объединённой заявке');
  });

  await guard('C2', async () => {
    // Черновик пришёл с сервера и в поле не тронут: стирание на сервере убрало бы его молча.
    H.on.request_chat_open = async () => opened(A, { draft: draftOf(A, 'С сервера') });
    await show();
    await composer();
    eq('C2', 'в поле', drafts.chatDrafts.editorValue, 'С сервера');
    H.on.request_chat_open = async () => opened(A, { draft: draftOf(A, 'С другого ПК', 2100) });
    await emit(state(A, 'draft'));
    await wait(S.RELOAD_DELAY_MS + 50);
    eq('C2', 'сигнал черновика', drafts.chatDrafts.editorValue, 'С другого ПК');
    H.on.request_chat_open = async () => opened(A, { conversation: shut });
    await emit(state(A, 'draft'));
    await wait(S.RELOAD_DELAY_MS + 50);
    eq('C2', 'тост', toasts(), [CLOSED]);
    eq('C2', 'поле', [drafts.chatDrafts.editorValue, ui.seen('Composer').length], ['', 0]);
  });

  await guard('C3', async () => {
    const list = (unreadCount) => ({
      conversations: [{ ...conv(B), id: 1, kind: 'dialog', requestId: null, unreadCount }],
    });
    H.on.im_list = async () => list(0);
    badge.startChatBadge();
    await ui.settle();
    const view = await show();
    await composer();
    await view.close();
    eq(
      'C3',
      'лента закрыта',
      [chatMessages.conversationId, openContext.conversation],
      [null, null],
    );
    H.on.im_list = async () => list(4);
    await emit({ type: 'im_changed', conversationId: 1, rev: 9 });
    await until(() => badge.chatUnreadTotal() === 1);
    eq('C3', 'счётчик после сигнала', badge.chatUnreadTotal(), 1);
    H.on.im_list = async () => list(0);
    await resync();
    eq('C3', 'счётчик после ресинка', badge.chatUnreadTotal(), 0);
    badge.stopChatBadge();
    eq('C3', 'подписки', [H.ws.size, H.resync.size], [0, 0]);
  });

  await guard('C4', async () => {
    await show();
    await composer();
    const { onfile } = ui.one('Feed');
    H.files = [
      { id: 1, viewable: true, missing: false },
      { id: 2, viewable: false, missing: false },
      { id: 3, viewable: true, missing: true },
    ];
    onfile(1);
    await ui.settle();
    eq('C4', 'просмотр', ui.one('AttachmentViewer').startId, 1);
    onfile(2);
    await ui.settle();
    eq('C4', 'скачивание', [H.saved, kit()], [[2], []]);
    onfile(3);
    await ui.settle();
    eq('C4', 'потерян', kit(), ['Файл не найден на диске.']);
    kitToast.clearToasts();
    H.lost = true;
    onfile(2);
    await ui.settle();
    eq('C4', 'потерян при скачивании', kit(), ['Файл не найден на диске.']);
  });

  const read = (rel) => {
    let src = fs.readFileSync(abs(rel), 'utf8');
    for (const [from, to] of overrides[abs(rel)] ?? []) src = src.replace(from, () => to);
    return src;
  };
  if (!read(VIEW).includes('canForward={!isTauri}'))
    bad.push('[C5] «Переслать» решает не признак хоста');
  const background = /const BACKGROUND[\s\S]*?\]\);/.exec(read(HOST))?.[0] ?? '';
  for (const n of ['open', 'events', 'events_read', 'people', 'unread', 'search'])
    if (!background.includes(`'request_chat_${n}'`))
      bad.push(`[C5] request_chat_${n} не числится фоновым`);
  // Без untrack вокруг `open` в Thread рантайм рун падает сам: такой мутант роняет весь прогон.
  // Дефект UAT 41.5: стор, записанный эффектом без untrack, запускал его же без конца.
  for (const [rel, min] of [
    [VIEW, 2],
    [THREAD, 5],
  ]) {
    const bodies = trackedCode(stripComments(read(rel)));
    if (bodies.length < min)
      bad.push(`[C6] ${rel}: эффектов ${bodies.length}, ожидалось от ${min}`);
    for (const code of bodies)
      for (const [, name] of code.matchAll(/(?<![\w.$])(\w+)\s*\(/g))
        if (!['if', 'return'].includes(name))
          bad.push(`[C6] ${rel}: ${name}( внутри $effect вне untrack(`);
  }
  await ui.closeAll();
  return bad;
}

/** Тела `$effect(…)` без того, что лежит в `untrack(…)`. */
function trackedCode(src) {
  const paren = (open) => {
    let depth = 0;
    for (let i = open; i < src.length; i++) {
      if (src[i] === '(') depth++;
      else if (src[i] === ')' && --depth === 0) return i;
    }
    return src.length;
  };
  return [...src.matchAll(/\$effect(?:\.pre)?\s*\(/g)].map((m) => {
    const end = paren(m.index + m[0].length - 1);
    let out = '';
    let at = m.index + m[0].length;
    for (const u of src.slice(0, end).matchAll(/\buntrack\s*\(/g)) {
      if (u.index < at) continue;
      out += src.slice(at, u.index);
      at = paren(u.index + u[0].length - 1);
    }
    return out + src.slice(at, end);
  });
}

const MUTANTS = [
  {
    name: 'открытие заявки подписывает эффект на свой же стор',
    file: VIEW,
    from: 'untrack(() => openRequestThread(own));',
    to: 'openRequestThread(own);',
    expect: 'C6',
  },
  {
    name: 'переход к сообщению вне untrack',
    file: THREAD,
    from: 'untrack(() => void jumpToSeq(seq));',
    to: 'void jumpToSeq(seq);',
    expect: 'C6',
  },
  {
    name: 'кадр без origin',
    file: FRAMES,
    from: "rev: r.rev, origin: 'request' }",
    to: 'rev: r.rev }',
    expect: 'F1',
  },
  {
    name: 'любой scope проходит',
    file: FRAMES,
    from: ' || !SCOPES.has(r.scope)',
    to: '',
    expect: 'F1',
  },
  {
    name: 'битое поле принято',
    file: FRAMES,
    from: "      if (typeof r.rev !== 'number') return null;\n",
    to: '',
    expect: 'F1',
  },
  {
    name: 'событие чужой заявки принято',
    file: STORE,
    from: ' || ev.requestId !== id) return;\n  switch',
    to: ') return;\n  switch',
    expect: 'S1',
  },
  {
    name: 'кадр чужой беседы роздан',
    file: STORE,
    from: 'if (frame.conversationId === requestThread.conversation?.id) injectFrame',
    to: 'injectFrame',
    expect: 'S1',
  },
  {
    name: 'вложения чужой заявки',
    file: STORE,
    from: "ev.parentKind === 'request' && ev.parentId === id",
    to: "ev.parentKind === 'request'",
    expect: 'S1',
  },
  {
    name: 'поздний ответ прежней заявки',
    file: STORE,
    from: '    if (mine !== session || n < summaryDone) return;\n    summaryDone = n;\n    mustConfirm',
    to: '    summaryDone = n;\n    mustConfirm',
    expect: 'S2',
  },
  {
    name: 'обогнанный ответ применён',
    file: STORE,
    from: '    if (mine !== session || n < summaryDone) return;\n    summaryDone = n;\n    mustConfirm = false;\n    applyOpened(res, n);',
    to: '    if (mine !== session) return;\n    eventsDone = 0;\n    applyOpened(res, n);',
    expect: 'S2',
  },
  {
    name: 'форма ответа не проверяется',
    file: API,
    from: 'return expectShape(name, await apiCall<unknown>(name, args), ok);',
    to: 'return (await apiCall<unknown>(name, args)) as T;',
    expect: 'S3',
  },
  {
    name: 'готовая без беседы принята',
    file: API,
    from: "v.state === 'ok' && isConversation(v.conversation) && ",
    to: "v.state === 'ok' && ",
    expect: 'S3',
  },
  {
    name: '404 не снимает переписку',
    file: STORE,
    from: "      summaryDone = n;\n      blank('denied');\n      return;",
    to: '      return;',
    expect: 'S4',
  },
  {
    name: 'сбой проверки доступа оставляет переписку',
    file: STORE,
    from: '    mustConfirm = true;\n',
    to: '',
    expect: 'S4',
  },
  {
    name: 'удаление заявки не замечено',
    file: STORE,
    from: "      eventsDone = asked;\n      blank('denied');",
    to: '      eventsDone = asked;',
    expect: 'S4',
  },
  {
    name: 'сбой сети снимает показанное',
    file: STORE,
    from: "if (mustConfirm || (phase !== 'ready' && phase !== 'not_migrated')) blank",
    to: 'blank',
    expect: 'S4',
  },
  {
    name: 'каждый сигнал читает отдельно',
    file: STORE,
    from: 'timer ??= setTimeout',
    to: 'timer = setTimeout',
    expect: 'S5',
  },
  {
    name: 'ресинк не перечитывает',
    file: STORE,
    from: 'onWsResync(() => void reloadSummary())',
    to: 'onWsResync(() => {})',
    expect: 'S5',
  },
  {
    name: 'лента после объединения прежняя',
    file: STORE,
    from: '  if (merged) void reopen(conversation);\n',
    to: '',
    expect: 'S6',
  },
  {
    name: 'объединение обрывает правку',
    file: STORE,
    from: '  if (isEditing(summary.id)) {',
    to: '  if (summary === null) {',
    expect: 'S6',
  },
  {
    name: 'после правки лента не открывается заново',
    file: VIEW,
    from: 'if (!editing) untrack(resumeReopen);',
    to: 'void editing;',
    expect: 'S6',
  },
  {
    name: 'отложенная лента с прежней сводкой',
    file: STORE,
    from: '  if (waiting !== null) waiting = conversation;\n',
    to: '',
    expect: 'S6',
  },
  {
    name: 'правка пропала молча вместе с перепиской',
    file: STORE,
    from: "getRequestsHost().toast('info', EDIT_LOST)",
    to: 'void EDIT_LOST',
    expect: 'S6',
  },
  {
    name: 'после объединения переход по старому номеру',
    file: VIEW,
    from: 'jumpSeq={jump.epoch === requestThread.epoch ? jump.seq : null}',
    to: 'jumpSeq={jump.seq}',
    expect: 'S6',
  },
  {
    name: 'лента источника заменена раньше предупреждения',
    file: STORE,
    from: '  await tick();\n',
    to: '',
    expect: 'S6',
  },
  {
    name: 'прочтение берёт текущую заявку',
    file: STORE,
    from: 'requestChat.eventsRead(requestId, upToAuditId)',
    to: 'requestChat.eventsRead(requestThread.requestId ?? 0, upToAuditId)',
    expect: 'S7',
  },
  {
    name: 'курсор сообщений идёт назад',
    file: STORE,
    from: 'wasReady && !merged ? withKnownRead(conversation) : conversation',
    to: 'conversation',
    expect: 'S7',
  },
  {
    name: 'лента до переноса',
    file: STORE,
    from: "    requestThread.phase = 'not_migrated';",
    to: "    requestThread.phase = 'loading';",
    expect: 'C1',
  },
  {
    name: 'полоса без перехода остаётся кнопкой',
    file: VIEW,
    from: 'model={{ ...stateBar, targetKey: null }}',
    to: 'model={stateBar}',
    expect: 'C1',
  },
  {
    name: 'строка администратора видна всем',
    file: NOTICE,
    from: '{#if isAdmin}',
    to: '{#if true}',
    expect: 'C1',
  },
  {
    name: 'стёртый черновик забирает текст молча',
    file: STORE,
    from: 'if (!wasReady || !conversation.readOnly) requestThread.draft',
    to: 'requestThread.draft',
    expect: 'C2',
  },
  {
    name: 'черновик с другого ПК не доходит',
    file: VIEW,
    from: '          draft={requestThread.draft}\n',
    to: '          draft={null}\n',
    expect: 'C2',
  },
  {
    name: 'остановка ветки гасит общий сокет',
    file: '../../packages/chat/src/stores/realtime.svelte.ts',
    from: '  refs -= 1;\n  if (refs > 0) return;',
    to: '  refs = 0;',
    expect: 'C3',
  },
  {
    name: 'потерянный файл без тоста',
    file: VIEW,
    from: "if (!found || found.missing) pushToast('error', THREAD_TEXT.fileMissing);\n      else if",
    to: 'if (!found || found.missing) return;\n      else if',
    expect: 'C4',
  },
  {
    name: '«Переслать» в десктопе',
    file: VIEW,
    from: 'canForward={!isTauri}',
    to: 'canForward={true}',
    expect: 'C5',
  },
  {
    name: 'фоновый вызов даёт тост о правах',
    file: HOST,
    from: "  'request_chat_events',\n",
    to: '',
    expect: 'C5',
  },
  {
    name: 'отказ поиска даёт тост о правах',
    file: HOST,
    from: "  'request_chat_search',\n",
    to: '',
    expect: 'C5',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
