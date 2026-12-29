#!/usr/bin/env node
// [check-thread-session] Гейт общей последовательности открытия беседы и компонента ветки
// (Фаза 56, план 25; RCH-01, RCH-13, T-56-25-01, T-56-25-02).
//
// Исполняет НАСТОЯЩИЙ threadSession.ts со всеми сторами пакета чата. Порядок шагов виден по вызовам
// хоста, подпискам и состоянию сторов. Заглушены @trackly/transport/ws, вложения и host.call.
//
//   [T1] порядок открытия: беседа, отслеживание, реакции, сверка неотправленного, черновик, готовность;
//        поле ввода не готово, пока сверка не закончилась;
//   [T2] гонка двух select: поздний ответ первой беседы не меняет ни ленту, ни черновик, ни готовность;
//   [T3] закрытие во время загрузки: ничего не открывается, сторы пусты;
//   [T4] startThreadRuntime: части снимаются в обратном порядке, подписок и слушателей не остаётся;
//   [T5] ветка не зовёт im_list и im_draft_list, а копии чужих бесед не трогает; раздел «Чат» - зовёт;
//   [T6] неудачное открытие: failed, повтор только по retry и retryFailed;
//   [T7] черновик, пришедший за время открытия (setDraft), побеждает тот, с которым открывали;
//   [T8] неотправленное ветки сверяется при её открытии, до показа поля ввода: её серверный черновик не затёрт, в поле оба;
//
// И НАСТОЯЩИЙ Thread.svelte в подставной DOM (_component-harness), дочерние компоненты - заглушки:
//   [V1] до готовности - загрузка, затем лента и поле ввода с событиями и текстами владельца;
//   [V2] беседа стала только для чтения: пустое поле - без тоста; текст, файл, правка - свой тост,
//        черновик и файлы сняты, правка закрыта, на сервер ничего не ушло; открытая такой - без тоста,
//        неотправленное прошлого запуска видно;
//   [V3] смена беседы в том же компоненте: сторы от прежней очищены, лента и черновик - новой;
//   [V4] событие и сообщение недоступны - тост; доступное сообщение - переход;
//   [V5] размонтирование очищает контекст, события, ленту и подписки;
//   [V6] закреп: отдельной плашкой, в низкой ветке - кнопкой полосы, а без полосы - снова плашкой;
//   [V7] пересылка и люди для «@» по props;
//   [V8] меню, облачко и подтверждение удаления закрываются (MessageGroup, по тексту);
//   [V9] неотправленное в закрытой ветке: свой текст, только «Удалить» (настоящий PendingMessage);
//   [V10] в Thread.svelte нет ни слова о том, к чему она относится, и сравнения вида беседы;
//   [V12] тост чата не прячется под общими тостами Trackly: их высоту сообщает ToastHost (текст);
//   [V11] копия, оставшаяся без связи, уходит по следующей сводке, даже если черновика нет, как и раньше.
// Ограничение: высота, фокус, прокрутка и вид проверяются в приложении.
//
// Usage: node scripts/check-thread-session.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { installComponents } from './_component-harness.mjs';
import { gateMain, pkgUrl, SRC, until } from './_rune-harness.mjs';
import { stripComments } from './_strip.mjs';

const TAG = '[check-thread-session]';
const CHAT = '../../packages/chat/src/';
const SES = CHAT + 'threadSession.ts';
const THREAD = CHAT + 'components/Thread.svelte';
const PENDING = CHAT + 'components/PendingMessage.svelte';
const GROUP = CHAT + 'components/MessageGroup.svelte';
const CHAT_TOASTS = CHAT + 'components/ChatToastHost.svelte';
const KIT_TOASTS = '../../packages/kit/src/components/ToastHost.svelte';
const abs = (rel) => path.join(SRC, rel);

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); globalThis.__h.log.push('+ws'); return () => { s.delete(h); globalThis.__h.log.push('-ws'); }; }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
  '@trackly/attachments/api': `export const attachments = {
    list: async () => ({ items: [], maxSizeBytes: 1, maxVideoBytes: 1 }),
    remove: async (id) => void globalThis.__h.calls.push({ n: 'attachments_remove', a: { id } }) };
  export const uploadAttachment = async () => ({ attachment: null, rejectCode: 'network' });`,
};

const A = 701;
const B = 702;

const conv = (id, extra = {}) => ({
  id,
  kind: 'request',
  requestId: id - 700,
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
const msg = (conversationId, seq) => ({
  id: conversationId * 100 + seq,
  conversationId,
  seq,
  rev: seq,
  kind: 'text',
  authorUserId: 2,
  authorFullName: 'Петров П.П.',
  clientMsgId: null,
  isOwn: false,
  bodyJson: '{}',
  bodyText: `Текст ${conversationId}/${seq}`,
  createdAtUtc: 1000 + seq,
});
const draftOf = (conversationId, body, updatedAtUtc = 1900) => ({
  conversationId,
  body,
  format: 'text',
  updatedAtUtc,
});
const event = (auditId) => ({
  key: `e${auditId}`,
  auditId,
  atUtc: 1000,
  own: false,
  level: 'plain',
  tone: 'info',
  icon: 'info',
  text: 'Создана',
  actor: null,
  second: null,
  comment: null,
  file: null,
  request: null,
});
const TEXTS = {
  feedLabel: 'Переписка',
  divider: 'Новое',
  placeholder: 'Написать…',
  emptyTitle: 'Сообщений пока нет',
  emptyBody: 'Напишите',
  forwardNote: 'Кому видно',
  deleteFilesNote: 'Файлы останутся',
  removedFileHint: 'Файл исчезнет',
  loading: 'Загрузка…',
  loadError: 'Не загрузилось',
  closedDraft: 'Закрыто. Черновик удалён.',
  closedEdit: 'Закрыто. Правка не сохранена.',
  closedPending: 'Закрыто - не отправлено',
};
const deferred = () => {
  const d = {};
  d.promise = new Promise((res, rej) => Object.assign(d, { res, rej }));
  d.promise.catch(() => {});
  return d;
};

async function runCases(overrides) {
  const H = { ws: new Set(), resync: new Set(), calls: [], log: [], on: {}, user: 1 };
  globalThis.__h = H;
  const ui = await installComponents({
    real: [THREAD, PENDING].map(abs),
    stubs: STUBS,
    overrides,
  });
  // bind:clientHeight: высоту сообщает ResizeObserver, в стенде - по команде.
  const observers = [];
  globalThis.ResizeObserver = class {
    constructor(cb) {
      this.cb = cb;
      this.els = new Set();
      observers.push(this);
    }
    observe(el) {
      this.els.add(el);
    }
    unobserve(el) {
      this.els.delete(el);
    }
    disconnect() {
      this.els.clear();
    }
  };
  const setHeight = async (px) => {
    for (const o of observers)
      for (const el of o.els) {
        el.clientHeight = px;
        o.cb([{ target: el }]);
      }
    await ui.settle();
  };

  const mem = new Map();
  const st = await import(pkgUrl('chat', 'storage.ts'));
  st.setStorage({
    get: (k) => mem.get(k) ?? null,
    set: (k, v) => void mem.set(k, v),
    remove: (k) => void mem.delete(k),
  });
  const page = (id) => ({
    messages: [1, 2, 3].map((s) => msg(id, s)),
    hasOlder: false,
    hasNewer: false,
  });
  const host = await import(pkgUrl('chat', 'host.ts'));
  host.setChatHost({
    userId: () => H.user,
    now: () => 2000,
    call: async (n, a) => {
      H.calls.push({ n, a });
      H.log.push(n);
      if (H.on[n]) return H.on[n](a);
      if (n === 'im_history') return page(a.conversationId);
      if (n === 'im_draft_list') return { drafts: [] };
      if (n === 'im_draft_put') return { updatedAtUtc: 2000 };
      if (n === 'im_reactions_unread') return { items: [] };
      if (n === 'im_list') return { conversations: [] };
      return {};
    },
  });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const store = (name) => import(pkgUrl('chat', `stores/${name}.svelte.ts`));
  const ses = await import(pkgUrl('chat', 'threadSession.ts'));
  const { chatMessages } = await store('messages');
  const { chatRead } = await store('readTracker');
  const { chatReactions } = await store('reactionSeen');
  const drafts = await store('drafts');
  const { chatDraftFiles } = await store('draftFiles');
  const edit = await store('edit');
  const { openContext } = await store('openContext');
  const { threadEvents } = await store('threadEvents');
  const pending = await store('pending');
  const toast = await import(pkgUrl('chat', 'toast.svelte.ts'));
  const D = drafts.chatDrafts;

  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const names = () => H.calls.map((c) => c.n);
  const reset = async () => {
    await ui.closeAll();
    H.on = {};
    mem.clear();
    scoped.resetUserScoped();
    await ui.settle();
    H.calls = [];
    H.log = [];
  };
  const guard = async (code, f) => {
    try {
      await reset();
      await f();
    } catch (e) {
      bad.push(`[${code}] кейс бросил ${e && e.stack ? e.stack : e}`);
    }
  };
  const read = (rel) => {
    let src = fs.readFileSync(abs(rel), 'utf8');
    for (const [from, to] of overrides[abs(rel)] ?? []) {
      if (src.split(from).length !== 2) throw new Error(`якорь мутации не один: ${from}`);
      src = src.replace(from, () => to);
    }
    return src;
  };

  /** Сессия и список её состояний. */
  const make = () => {
    const seen = [];
    const session = ses.createThreadSession({
      isAlive: () => true,
      onphase: (p) => {
        seen.push(p);
        H.log.push(`phase:${p.id}:${p.feedReady ? 'feed' : ''}${p.draftReady ? '+draft' : ''}`);
      },
    });
    return { session, last: () => seen.at(-1) };
  };
  /** Запись прошлого сеанса: сверка ждёт im_history этой беседы. */
  const orphan = (conversationId, text) =>
    mem.set(
      st.pendingKey(H.user),
      JSON.stringify([{ clientMsgId: 'c1', conversationId, text, createdAtSec: 1 }]),
    );

  await guard('T1', async () => {
    const wait = deferred();
    orphan(A, 'Неотправленное');
    H.on.im_history = async (a) => {
      if (a.limit !== undefined) await wait.promise; // запрос сверки
      return page(a.conversationId);
    };
    void pending.reconcileAll();
    // Дольше TABS_WAIT_MS: сверка спросила другие вкладки и дошла до истории.
    await until(() => H.calls.some((c) => c.n === 'im_history' && c.a.limit !== undefined));
    H.log = [];
    const { session, last } = make();
    const done = session.select(A, { summary: conv(A), draft: draftOf(A, 'Черновик') });
    eq('T1', 'начало', last(), { id: A, feedReady: false, draftReady: false, failed: false });
    await until(() => last().feedReady);
    await ui.settle();
    eq('T1', 'отслеживание', [chatRead.conversationId, chatRead.dividerSeq], [A, 2]);
    eq('T1', 'реакции', chatReactions.conversationId, A);
    eq('T1', 'сверка не закончилась: поле не готово', last().draftReady, false);
    eq('T1', 'сверка не закончилась: черновик закрыт', D.conversationId, null);
    wait.res();
    await done;
    eq('T1', 'готово', last(), { id: A, feedReady: true, draftReady: true, failed: false });
    eq('T1', 'в поле', D.editorValue, 'Неотправленное\nЧерновик');
    eq(
      'T1',
      'порядок',
      H.log.filter((x) => /^phase|im_history|im_reactions_unread/.test(x)),
      [
        `phase:${A}:`,
        'im_history',
        'im_reactions_unread',
        `phase:${A}:feed`,
        `phase:${A}:feed+draft`,
      ],
    );
    session.close();

    // Ветку в этом сеансе уже открывали: её версия известна, а черновик сменили с другого ПК.
    await reset();
    const again = make().session;
    await again.select(A, { summary: conv(A), draft: null });
    again.close();
    const slow = deferred();
    orphan(A, 'Неотправленное');
    H.on.im_history = async (a) => {
      if (a.limit !== undefined) await slow.promise;
      return page(a.conversationId);
    };
    void pending.reconcileAll();
    await until(() => H.calls.some((c) => c.n === 'im_history' && c.a.limit !== undefined));
    const reopened = again.select(A, { summary: conv(A), draft: draftOf(A, 'С другого ПК') });
    await ui.settle();
    slow.res();
    await reopened;
    eq('T1', 'в поле при повторном открытии', D.editorValue, 'Неотправленное\nС другого ПК');
    again.close();
  });

  await guard('T2', async () => {
    const first = deferred();
    H.on.im_history = async (a) => {
      if (a.conversationId === A) await first.promise;
      return page(a.conversationId);
    };
    const { session, last } = make();
    const a = session.select(A, { summary: conv(A), draft: draftOf(A, 'Черновик А') });
    const b = session.select(B, { summary: conv(B), draft: draftOf(B, 'Черновик Б') });
    await b;
    first.res();
    await a;
    await ui.settle();
    const state = () => [last().id, chatMessages.conversationId, chatRead.conversationId];
    eq('T2', 'открыта вторая', state(), [B, B, B]);
    eq('T2', 'лента', chatMessages.items[0]?.bodyText, `Текст ${B}/1`);
    eq('T2', 'черновик', [D.conversationId, D.editorValue], [B, 'Черновик Б']);
    session.close();
    // Первая уже в ленте и ждёт реакции: её продолжение не должно открыть свой черновик.
    const react = deferred();
    H.on = {
      im_reactions_unread: async (x) => {
        if (x.conversationId === A) await react.promise;
        return { items: [] };
      },
    };
    const a2 = session.select(A, { summary: conv(A), draft: null, toReaction: true });
    await until(() => last().feedReady);
    const b2 = session.select(B, { summary: conv(B), draft: draftOf(B, 'Черновик Б') });
    react.res();
    await Promise.all([a2, b2]);
    eq('T2', 'после ленты: открыта вторая', state(), [B, B, B]);
    eq('T2', 'после ленты: черновик', [D.conversationId, D.editorValue], [B, 'Черновик Б']);
    session.close();
  });

  await guard('T3', async () => {
    const hold = deferred();
    H.on.im_history = async (a) => {
      await hold.promise;
      return page(a.conversationId);
    };
    const { session, last } = make();
    const done = session.select(A, { summary: conv(A), draft: draftOf(A, 'Черновик') });
    session.close();
    hold.res();
    await done;
    await ui.settle();
    eq('T3', 'состояние', last(), { id: null, feedReady: false, draftReady: false, failed: false });
    eq(
      'T3',
      'сторы',
      [chatMessages.conversationId, chatRead.conversationId, chatReactions.conversationId],
      [null, null, null],
    );
    eq('T3', 'черновик', [D.conversationId, D.editorValue], [null, '']);
  });

  await guard('T4', async () => {
    const order = [];
    const win = globalThis.window;
    const off = win.removeEventListener;
    win.removeEventListener = function (...a) {
      order.push(a[0]);
      return off.apply(this, a);
    };
    let fg = 0;
    let resyncs = 0;
    const stop = ses.startThreadRuntime({
      withConversations: true,
      onforeground: () => (fg += 1),
      onresync: () => (resyncs += 1),
    });
    await ui.settle();
    win.fire({ type: 'focus' }, false);
    globalThis.document.fire({ type: 'visibilitychange' }, false);
    for (const h of [...H.resync]) h();
    eq('T4', 'слушатели', [fg, resyncs], [2, 1]);
    H.log = [];
    stop();
    stop();
    win.removeEventListener = off;
    eq('T4', 'слушатели сняты', order, ['focus', 'blur']);
    eq('T4', 'подписка на сокет снята один раз', H.log, ['-ws']);
    eq('T4', 'подписок не осталось', [H.ws.size, H.resync.size], [0, 0]);
    win.fire({ type: 'focus' }, false);
    eq('T4', 'слушатель жив после остановки', fg, 2);
    if (!read(SES).includes('for (const stop of stops.reverse()) stop();'))
      bad.push('[T4] части снимаются не в обратном порядке');
  });

  await guard('T5', async () => {
    const stop = ses.startThreadRuntime({ withConversations: false });
    const { session } = make();
    await session.select(A, { summary: conv(A), draft: null });
    for (const h of [...H.resync]) h();
    for (const h of [...H.ws]) h({ type: 'im_state_changed', conversationId: A, scope: 'read' });
    await new Promise((r) => setTimeout(r, 700));
    eq('T5', 'ветка зовёт im_list', names().filter((n) => n === 'im_list').length, 0);
    session.close();
    stop();
    await reset();
    const stopChat = ses.startThreadRuntime({ withConversations: true });
    eq('T5', 'раздел «Чат» зовёт im_list', names().includes('im_list'), true);
    stopChat();
  });

  // Черновик ветки приходит с ней самой, а im_draft_list в десктопе нет (FE-IN-02 ревью фазы 56).
  await guard('T5', async () => {
    const DIALOG = 900;
    const copy = (body, extra = {}) => ({ body, ts: 1000, base: 1000, ...extra });
    mem.set(
      st.draftKey(H.user),
      JSON.stringify({ [A]: copy('Копия ветки', { out: true }), [DIALOG]: copy('Копия беседы') }),
    );
    const lost = {
      clientMsgId: 'c1',
      conversationId: A,
      text: 'Не ушло',
      createdAtSec: 1,
      out: true,
    };
    mem.set(st.pendingKey(H.user), JSON.stringify([lost]));
    const stop = ses.startThreadRuntime({ withConversations: false });
    const { session } = make();
    await session.select(A, { summary: conv(A), draft: null });
    // В браузере список бесед держит счётчик раздела «Чат», и сигнал черновика доходит и сюда.
    const { startChatConversations } = await import(
      pkgUrl('chat', 'stores/conversations.svelte.ts')
    );
    const stopList = startChatConversations();
    for (const h of [...H.ws]) h({ type: 'im_state_changed', conversationId: A, scope: 'draft' });
    stopList();
    for (const h of [...H.resync]) h();
    drafts.endSend(A, 0, false);
    await new Promise((res) => setTimeout(res, 700));
    const { bodyPlain } = await import(pkgUrl('chat', 'policies/draftDoc.ts'));
    eq('T5', 'ветка зовёт im_draft_list', names().filter((n) => n === 'im_draft_list').length, 0);
    eq('T5', 'неотправленное и копия ветки', bodyPlain(D.editorValue), 'Не ушло\nКопия ветки');
    session.setDraft(null);
    await new Promise((res) => setTimeout(res, 100));
    const puts = H.calls.filter((c) => c.n === 'im_draft_put').map((c) => c.a.conversationId);
    eq('T5', 'копия ветки ушла', puts.includes(A), true);
    // Что в этой беседе на сервере, ветка не знает: запись могла бы стереть более новое.
    eq('T5', 'копия беседы ждёт раздела «Чат»', puts.includes(DIALOG), false);
    session.close();
    H.calls = [];
    const stopChat = ses.startThreadRuntime({ withConversations: true });
    await ui.settle();
    for (const h of [...H.ws]) h({ type: 'im_state_changed', conversationId: 1, scope: 'draft' });
    await ui.settle();
    const sent = () => H.calls.some((c) => c.n === 'im_draft_put' && c.a.conversationId === DIALOG);
    eq('T5', 'копия беседы ушла из раздела «Чат»', await until(sent), true);
    stopChat();
    const lists = names().filter((n) => n === 'im_draft_list').length;
    eq('T5', 'раздел «Чат» читает список при запуске и по сигналу', lists >= 2, true);
    stop();
  });

  await guard('T6', async () => {
    H.on.im_history = async () => {
      throw new Error('сеть');
    };
    const { session, last } = make();
    await session.select(A, { summary: conv(A), draft: draftOf(A, 'Черновик') });
    eq('T6', 'неудача', last(), { id: A, feedReady: true, draftReady: false, failed: true });
    eq('T6', 'не отслеживается', chatRead.conversationId, null);
    H.on = {};
    session.retryFailed();
    await until(() => last().draftReady);
    eq('T6', 'повтор', [last().failed, D.editorValue, chatRead.dividerSeq], [false, 'Черновик', 2]);
    H.calls = [];
    session.retryFailed();
    await ui.settle();
    eq('T6', 'удачное открытие не повторяется', names(), []);
    session.close();
  });

  await guard('T7', async () => {
    const hold = deferred();
    H.on.im_history = async (a) => {
      await hold.promise;
      return page(a.conversationId);
    };
    const { session } = make();
    const done = session.select(A, { summary: conv(A), draft: draftOf(A, 'Старый') });
    session.setDraft(null); // отправлен с другого ПК
    hold.res();
    await done;
    eq('T7', 'в поле', D.editorValue, '');
    session.setDraft(draftOf(A, 'С другого ПК', 2100));
    eq('T7', 'после открытия', D.editorValue, 'С другого ПК');
    session.close();
  });

  await guard('T8', async () => {
    // Прежний сеанс: ветку открыли, отправка не прошла.
    const { session } = make();
    H.on.im_send = async () => {
      throw { code: 'VALIDATION', message: 'x' };
    };
    await session.select(A, { summary: conv(A), draft: null });
    drafts.setText(A, 'Неотправленное');
    pending.send(A);
    await until(() => pending.chatPending.items[0]?.status === 'failed');
    session.close();
    // Перезапуск: память пуста, хранилище цело.
    const kept = new Map(mem);
    scoped.resetUserScoped();
    for (const [k, v] of kept) mem.set(k, v);
    H.on = {};
    H.calls = [];
    await pending.reconcileAll();
    await new Promise((r) => setTimeout(r, drafts.DRAFT_DEBOUNCE_MS + 100));
    eq('T8', 'до открытия на сервер ничего не ушло', names().includes('im_draft_put'), false);
    eq('T8', 'запись ждёт открытия', mem.has(st.pendingKey(H.user)), true);
    const next = make().session;
    await next.select(A, { summary: conv(A), draft: draftOf(A, 'С другого ПК') });
    const { bodyPlain } = await import(pkgUrl('chat', 'policies/draftDoc.ts'));
    eq('T8', 'в поле', bodyPlain(D.editorValue), 'Неотправленное\nС другого ПК');
    eq('T8', 'запись прошлого сеанса снята', mem.has(st.pendingKey(H.user)), false);
    next.close();
  });

  // --- Thread.svelte ---
  const { SvelteMap } = await import('svelte/reactivity');
  /** Свойства от владельца; extra может быть с геттерами. */
  const propsOf = (extra = {}) =>
    Object.defineProperties(
      {
        conversation: conv(A),
        summary: conv(A),
        draft: null,
        events: [event(10)],
        readAuditId: 5,
        stateBar: null,
        texts: TEXTS,
      },
      Object.getOwnPropertyDescriptors(extra),
    );
  const openThread = async (extra) => {
    const view = await ui.open(abs(THREAD), propsOf(extra));
    await until(() => ui.seen('Feed').length === 1);
    await ui.settle();
    return view;
  };
  /** Свойства, которые владелец меняет на ходу. */
  const changing = (first) => {
    const map = new SvelteMap(Object.entries(first));
    const props = {};
    for (const k of Object.keys(first))
      Object.defineProperty(props, k, {
        get: () => map.get(k),
        enumerable: true,
        configurable: true,
      });
    const set = (next) => {
      for (const [k, v] of Object.entries(next)) map.set(k, v);
    };
    return { props, set };
  };
  const toasts = () => toast.chatToasts.items.map((t) => t.text);

  await guard('V1', async () => {
    const hold = deferred();
    H.on.im_history = async (a) => {
      await hold.promise;
      return page(a.conversationId);
    };
    await ui.open(abs(THREAD), propsOf({ draft: draftOf(A, 'Черновик') }));
    eq('V1', 'загрузка', [ui.seen('Feed').length, ui.one('LkSpinner').label], [0, 'Загрузка…']);
    eq('V1', 'поле до готовности', ui.seen('Composer').length, 0);
    eq('V1', 'контекст', openContext.conversation?.id, A);
    hold.res();
    await until(() => ui.seen('Composer').length === 1);
    const feed = ui.one('Feed');
    eq(
      'V1',
      'лента',
      [feed.conversation.id, feed.events.length, feed.dividerLabel, feed.ariaLabel, feed.errorText],
      [A, 1, 'Новое', 'Переписка', 'Не загрузилось'],
    );
    eq('V1', 'разделитель по событиям', chatRead.dividerAuditId, 10);
    const cmp = ui.one('Composer');
    eq(
      'V1',
      'поле',
      [cmp.conversationId, cmp.placeholder, cmp.removedFileHint, cmp.typingNames, cmp.mentions],
      [A, 'Написать…', 'Файл исчезнет', true, false],
    );
    eq('V1', 'черновик', D.editorValue, 'Черновик');
  });

  // Настоящий Composer, уходя с экрана, сам отменяет правку - раньше, чем Thread заметит закрытие.
  const seen = globalThis.__ui.seen;
  globalThis.__ui.seen = (name, props) => {
    const gone = seen(name, props);
    if (name !== 'Composer') return gone;
    const own = props.conversationId;
    return () => {
      if (edit.isEditing(own)) edit.cancelEdit();
      gone();
    };
  };
  for (const [name, prepare, want] of [
    ['пустое поле', () => {}, []],
    ['текст', () => drafts.setText(A, 'Набрано'), [TEXTS.closedDraft]],
    [
      'файл',
      () => (chatDraftFiles.byConversation = { [A]: [{ key: 'k', state: 'ready' }] }),
      [TEXTS.closedDraft],
    ],
    [
      'правка',
      () => edit.startEdit({ ...msg(A, 1), isOwn: true, authorUserId: 1 }),
      [TEXTS.closedEdit],
    ],
  ])
    await guard('V2', async () => {
      const own = changing({ conversation: conv(A) });
      await openThread(own.props);
      prepare();
      await ui.settle();
      H.calls = [];
      // Как в приложении: новую сводку даёт владелец, и в контекст её кладёт эффект Thread.
      own.set({ conversation: conv(A, { readOnly: true, readOnlyReason: 'request_closed' }) });
      await ui.settle();
      eq('V2', `${name}: тосты`, toasts(), want);
      eq(
        'V2',
        `${name}: поле и полоса`,
        [ui.seen('Composer').length, ui.one('ReadOnlyBar').reason],
        [0, 'request_closed'],
      );
      eq('V2', `${name}: черновик`, [D.editorValue, drafts.draftPreviewFor(A)], ['', null]);
      eq('V2', `${name}: файлы`, (chatDraftFiles.byConversation[A] ?? []).length, 0);
      eq('V2', `${name}: правка`, edit.isEditing(A), false);
      await new Promise((r) => setTimeout(r, 600));
      eq(
        'V2',
        `${name}: на сервер`,
        names().filter((n) => n === 'im_draft_put'),
        [],
      );
    });

  await guard('V2', async () => {
    const closed = conv(A, { readOnly: true, readOnlyReason: 'request_closed' });
    // Остаток прежнего черновика на этом ПК - не повод для тоста.
    drafts.applyServerDraft(A, null);
    drafts.setText(A, 'Остаток');
    await openThread({ conversation: closed, summary: closed });
    await until(() => ui.seen('ReadOnlyBar').length === 1);
    eq('V2', 'открыта закрытой: тосты', toasts(), []);
  });

  // Сообщение не ушло, программу перезапустили, заявку тем временем закрыли (FE-WR-02).
  await guard('V2', async () => {
    const closed = conv(A, { readOnly: true, readOnlyReason: 'request_closed' });
    const rec = {
      clientMsgId: 'c1',
      conversationId: A,
      text: 'Не ушло',
      createdAtSec: 1,
      out: true,
    };
    mem.set(st.pendingKey(H.user), JSON.stringify([rec]));
    await pending.reconcileAll();
    await openThread({ conversation: closed, summary: closed });
    await until(() => pending.chatPending.items.length === 1);
    eq(
      'V2',
      'открыта закрытой: неотправленное',
      pending.chatPending.items.map((i) => [i.conversationId, i.status, i.previewText]),
      [[A, 'failed', 'Не ушло']],
    );
    eq('V2', 'запись цела', mem.has(st.pendingKey(H.user)), true);
  });

  await guard('V3', async () => {
    const cur = changing({
      conversation: conv(A),
      summary: conv(A),
      draft: draftOf(A, 'Черновик А'),
      events: [event(10)],
    });
    await openThread(cur.props);
    await until(() => ui.seen('Composer').length === 1);
    drafts.setText(A, 'Дописано А');
    H.log = [];
    cur.set({
      conversation: conv(B),
      summary: conv(B),
      draft: draftOf(B, 'Черновик Б'),
      events: [event(20)],
    });
    await ui.settle();
    await until(() => D.conversationId === B && ui.seen('Composer').length === 1);
    eq(
      'V3',
      'сторы',
      [openContext.conversation?.id, chatMessages.conversationId, threadEvents.conversationId],
      [B, B, B],
    );
    eq(
      'V3',
      'события',
      threadEvents.items.map((e) => e.auditId),
      [20],
    );
    eq('V3', 'черновик', D.editorValue, 'Черновик Б');
    eq(
      'V3',
      'лента и поле',
      [ui.one('Feed').conversation.id, ui.one('Composer').conversationId],
      [B, B],
    );
    // Новая сводка той же беседы и черновик с другого ПК.
    cur.set({ conversation: conv(B, { lastSeq: 9 }), draft: draftOf(B, 'С другого ПК', 2100) });
    await ui.settle();
    eq('V3', 'сводка обновлена', openContext.conversation?.lastSeq, 9);
    eq('V3', 'черновик обновлён', D.editorValue, 'С другого ПК');
  });

  await guard('V4', async () => {
    await openThread();
    ui.one('StateBar').onjump('нет такого');
    await ui.settle();
    eq('V4', 'событие', toasts(), ['Не удалось перейти к событию. Повторите.']);
    ui.one('StateBar').onjump('e10');
    await ui.settle();
    eq('V4', 'событие есть', [threadEvents.focusReq?.key, ui.one('StateBar').busy], ['e10', false]);
    await reset();
    await openThread({ jumpSeq: 77 });
    await ui.settle();
    eq('V4', 'сообщения нет', toasts(), ['Сообщение недоступно']);
    await reset();
    await openThread({ jumpSeq: 3 });
    await until(() => ui.seen('Composer').length === 1);
    eq('V4', 'сообщение есть', [toasts(), chatMessages.focusReq?.seq], [[], 3]);
    const n = chatMessages.focusReq?.n;
    await ui.settle();
    eq('V4', 'переход один', chatMessages.focusReq?.n, n);
  });

  await guard('V5', async () => {
    const view = await openThread({ draft: draftOf(A, 'Черновик') });
    await until(() => ui.seen('Composer').length === 1);
    await view.close();
    eq(
      'V5',
      'сторы',
      [
        openContext.conversation,
        threadEvents.conversationId,
        chatMessages.conversationId,
        chatRead.conversationId,
        D.conversationId,
      ],
      [null, null, null, null, null],
    );
    eq('V5', 'подписки', [H.ws.size, H.resync.size], [0, 0]);
    eq('V5', 'im_list', names().includes('im_list'), false);
  });

  await guard('V6', async () => {
    const pin = { id: 1, seq: 1, authorFullName: 'Иванов И.И.', preview: 'Важное' };
    const c = conv(A, { pinnedMessage: pin });
    await openThread({ conversation: c, summary: c });
    const bars = () => [ui.seen('PinnedBar').length, ui.seen('StateBar')[0]?.compact];
    await setHeight(600);
    eq('V6', 'обычная высота', bars(), [1, false]);
    await setHeight(300);
    eq('V6', 'низкая', bars(), [0, true]);
    eq('V6', 'закреп в полосе', ui.one('StateBar').pinned, { text: 'Важное' });
    await reset();
    await openThread({ conversation: c, summary: c, stateBar: undefined });
    await setHeight(300);
    eq('V6', 'полосы нет', [ui.seen('StateBar').length, ui.seen('PinnedBar').length], [0, 1]);
  });

  await guard('V7', async () => {
    const peopleSource = { load: async () => [], emptyText: '', groups: ['', ''] };
    await openThread({ canForward: false, peopleSource });
    await until(() => ui.seen('Composer').length === 1);
    eq(
      'V7',
      'без пересылки',
      [ui.seen('ForwardModal').length, ui.one('Feed').canForward],
      [0, false],
    );
    eq('V7', 'упоминания', ui.one('Composer').mentions, true);
    eq('V7', '«Информация»', ui.one('MessageInfoModal').conversations[0].id, A);
    await reset();
    await openThread();
    eq('V7', 'с пересылкой', ui.one('ForwardModal').note, 'Кому видно');
    eq('V7', 'тосты', ui.seen('ChatToastHost').length, 1);
  });

  const group = stripComments(read(GROUP)).replace(/\s+/g, ' ');
  if (
    !group.includes(
      'if (wasWritable && !now) { menu = null; reactPop = null; deleting = null; } wasWritable = now;',
    )
  )
    bad.push('[V8] MessageGroup не закрывает меню, облачко и подтверждение удаления');

  await guard('V11', async () => {
    const cur = changing({ conversation: conv(A), summary: conv(A), draft: null });
    await openThread(cur.props);
    await until(() => ui.seen('Composer').length === 1);
    H.on.im_draft_put = async () => {
      throw new Error('сеть');
    };
    drafts.setText(A, 'Без связи');
    await new Promise((r) => setTimeout(r, drafts.DRAFT_DEBOUNCE_MS + 100));
    H.on = {};
    H.calls = [];
    for (const h of [...H.resync]) h();
    await ui.settle();
    eq('V11', 'до сводки', names().includes('im_draft_put'), false);
    cur.set({ conversation: conv(A) });
    await ui.settle();
    eq(
      'V11',
      'после сводки',
      H.calls.filter((c) => c.n === 'im_draft_put').map((c) => c.a.body),
      ['Без связи'],
    );
    eq('V11', 'в поле', D.editorValue, 'Без связи');
  });

  await guard('V9', async () => {
    const item = {
      clientMsgId: 'c1',
      conversationId: A,
      previewText: 'Не ушло',
      status: 'failed',
      createdAtSec: 1,
    };
    const open = await ui.open(abs(PENDING), { item });
    eq('V9', 'писать можно', open.labels(), ['Повторить', 'Удалить']);
    await open.close();
    const closed = await ui.open(abs(PENDING), { item, closedText: TEXTS.closedPending });
    eq('V9', 'писать нельзя', closed.labels(), ['Удалить']);
    eq('V9', 'подпись', closed.text().includes(TEXTS.closedPending), true);
    await closed.close();
    await openThread();
    eq('V9', 'лента получает подпись', ui.one('Feed').closedPending, TEXTS.closedPending);
  });

  const thread = read(THREAD);
  if (/заявк|объявлен|request_chat/i.test(thread) || /\bkind\s*[!=]==?/.test(thread))
    bad.push('[V10] Thread.svelte знает, к чему относится ветка');
  // После перерисовки запомненная правка уже сброшена.
  if (!/\$effect\.pre\(\(\) => \{\s*const own = id;/.test(thread))
    bad.push('[V2] закрытие замечено после перерисовки: правка уже отменена');
  if (!read(CHAT_TOASTS).includes('bottom: calc(var(--lk-space-4) + var(--toast-stack-h, 0px));'))
    bad.push('[V12] стопка чата не учитывает общую');
  const kit = read(KIT_TOASTS);
  if (
    !/setProperty\('--toast-stack-h', height > 0/.test(kit) ||
    !kit.includes('bind:offsetHeight={height}')
  )
    bad.push('[V12] общая стопка не сообщает свою высоту');
  await ui.closeAll();
  return bad;
}

const MUTANTS = [
  {
    name: 'прежний черновик в новой сводке не замечен',
    file: THREAD,
    from: '(next === lastDraft && from === lastDraftFrom)',
    to: 'next === lastDraft',
    expect: 'V11',
  },
  {
    name: 'сверка забыла, что беседа вне списка',
    file: CHAT + 'stores/pending.svelte.ts',
    from: 'const later = !opening && known === undefined && missing.some((r) => r.out);',
    to: 'const later = false;',
    expect: 'T8',
  },
  {
    name: 'открытие беседы не сверяет отложенное',
    file: SES,
    from: 'awaitReconcile(RECONCILE_WAIT_MS, id)',
    to: 'awaitReconcile(RECONCILE_WAIT_MS)',
    expect: 'V2',
  },
  {
    name: 'черновик открыт раньше сверки',
    file: SES,
    edits: [
      ['    await awaitReconcile(RECONCILE_WAIT_MS, id);\n', ''],
      [
        '    emit({ draftReady: true });',
        '    await awaitReconcile(RECONCILE_WAIT_MS, id);\n    emit({ draftReady: true });',
      ],
    ],
    expect: 'T1',
  },
  {
    name: 'сверка раньше черновика не видит его',
    file: SES,
    from: '    if (opts.draft !== undefined) applyServerDraft(id, opts.draft);\n',
    to: '',
    expect: 'T1',
  },
  {
    name: 'поздний ответ первой беседы не отброшен',
    file: SES,
    from: 'mine !== sel || !cfg.isAlive()',
    to: '!cfg.isAlive()',
    expect: 'T2',
  },
  {
    name: 'закрытие не отменяет открытие',
    file: SES,
    from: '      sel += 1;\n      opts = {};',
    to: '      opts = {};',
    expect: 'T3',
  },
  {
    name: 'снятие в прямом порядке',
    file: SES,
    from: 'stops.reverse()',
    to: 'stops',
    expect: 'T4',
  },
  {
    name: 'слушатель фокуса не снят',
    file: SES,
    from: "    window.removeEventListener('focus', onFg);\n",
    to: '',
    expect: 'T4',
  },
  {
    name: 'ветка запускает список бесед',
    file: SES,
    from: 'if (cfg.withConversations) stops',
    to: 'stops',
    expect: 'T5',
  },
  {
    name: 'ветка читает список черновиков',
    file: SES,
    from: '{ list: cfg.withConversations }',
    to: '{}',
    expect: 'T5',
  },
  {
    name: 'сверка ветки читает список черновиков',
    file: SES,
    from: 'if (cfg.withConversations) await loadDrafts();',
    to: 'await loadDrafts();',
    expect: 'T5',
  },
  {
    name: 'возврат текста ветки читает список черновиков',
    file: CHAT + 'stores/pending.svelte.ts',
    from: ' && missing.some((r) => !r.out)) await loadDrafts();',
    to: ') await loadDrafts();',
    expect: 'T5',
  },
  {
    name: 'сигнал черновика ветки читает список',
    file: CHAT + 'stores/drafts.svelte.ts',
    from: 'void (withList > 0 && loadDrafts())',
    to: 'void loadDrafts()',
    expect: 'T5',
  },
  {
    name: 'конец отправки ветки читает список',
    file: CHAT + 'stores/drafts.svelte.ts',
    from: 'if (!outside.has(conv)) void loadDrafts();\n    return;',
    to: 'void loadDrafts();\n    return;',
    expect: 'T5',
  },
  {
    name: 'копии чужих бесед уходят вслепую',
    file: CHAT + 'stores/drafts.svelte.ts',
    from: '.filter(isOutside)',
    to: '',
    expect: 'T5',
  },
  {
    name: 'ветка просит список при открытии',
    file: THREAD,
    from: 'withConversations: false',
    to: 'withConversations: true',
    expect: 'V5',
  },
  {
    name: 'ресинк переоткрывает и удачно открытую',
    file: SES,
    from: 'if (phase.failed) retry();',
    to: 'retry();',
    expect: 'T6',
  },
  {
    name: 'свежий черновик проигрывает исходному',
    file: SES,
    edits: [
      ['      opts.draft = draft;\n', ''],
      ['server: opts.draft', 'server: next.draft && { ...next.draft, updatedAtUtc: 1901 }'],
    ],
    expect: 'T7',
  },
  {
    name: 'события заданы после открытия',
    file: THREAD,
    edits: [
      ['    setThreadEvents(opened, events, readAuditId);\n', ''],
      ['      if (opened !== null) setThreadEvents(opened, list, upTo);\n', ''],
    ],
    expect: 'V1',
  },
  {
    name: 'закрытие без тоста о черновике',
    file: THREAD,
    from: "if (hadDraft) showChatToast('info', texts.closedDraft);",
    to: '',
    expect: 'V2',
  },
  {
    name: 'правка спрошена при закрытии, когда поле её уже отменило',
    file: THREAD,
    from: 'const hadEdit = wasEditing;',
    to: 'const hadEdit = isEditing(own);',
    expect: 'V2',
  },
  {
    name: 'стопка чата под общей',
    file: CHAT_TOASTS,
    from: 'calc(var(--lk-space-4) + var(--toast-stack-h, 0px))',
    to: 'var(--lk-space-4)',
    expect: 'V12',
  },
  {
    name: 'общая стопка молчит о высоте',
    file: KIT_TOASTS,
    from: ' bind:offsetHeight={height}',
    to: '',
    expect: 'V12',
  },
  {
    name: 'тост и при пустом поле',
    file: THREAD,
    from: 'if (hadDraft) showChatToast',
    to: 'if (hadDraft || !hadEdit) showChatToast',
    expect: 'V2',
  },
  {
    name: 'черновик остаётся после закрытия',
    file: THREAD,
    from: '    dropDraft(own);\n',
    to: '',
    expect: 'V2',
  },
  {
    name: 'файлы остаются после закрытия',
    file: THREAD,
    from: '    dropDraftFiles(own);\n',
    to: '',
    expect: 'V2',
  },
  {
    name: 'закрытие замечено после перерисовки',
    file: THREAD,
    from: '$effect.pre(',
    to: '$effect(',
    expect: 'V2',
  },
  {
    name: 'открытая закрытой считается закрывшейся',
    file: THREAD,
    from: 'own === wasId && readOnly',
    to: 'readOnly',
    expect: 'V2',
  },
  {
    name: 'новая сводка не доходит до сторов',
    file: THREAD,
    from: '      lastConversation = next;\n      setOpenContext(next);',
    to: '      lastConversation = next;',
    expect: 'V3',
  },
  {
    name: 'черновик с другого ПК не доходит',
    file: THREAD,
    from: '      session.setDraft(next);\n',
    to: '',
    expect: 'V3',
  },
  {
    name: 'нет тоста о событии',
    file: THREAD,
    from: "if (!ok) showChatToast('error', EVENT_JUMP_ERROR);",
    to: '',
    expect: 'V4',
  },
  {
    name: 'нет тоста о сообщении',
    file: THREAD,
    from: 'if (!ok && mine === jumpToken && alive)',
    to: 'if (false)',
    expect: 'V4',
  },
  {
    name: 'контекст не очищен',
    file: THREAD,
    from: '    clearOpenContext();\n',
    to: '',
    expect: 'V5',
  },
  {
    name: 'фоновые части не остановлены',
    file: THREAD,
    from: '      stopRuntime();\n',
    to: '',
    expect: 'V5',
  },
  {
    name: 'закреп пропал вместе с полосой',
    file: THREAD,
    from: 'compact && stateBar !== undefined',
    to: 'compact',
    expect: 'V6',
  },
  {
    name: 'пересылка есть всегда',
    file: THREAD,
    from: '{#if canForward}',
    to: '{#if true}',
    expect: 'V7',
  },
  {
    name: '«Информация» без сводки',
    file: THREAD,
    from: 'conversations={[live]}',
    to: 'conversations={[]}',
    expect: 'V7',
  },
  {
    name: 'подтверждение удаления не закрывается',
    file: GROUP,
    from: '        deleting = null;\n      }',
    to: '      }',
    expect: 'V8',
  },
  {
    name: '«Повторить» в закрытой ветке',
    file: PENDING,
    from: '{#if closedText === null}',
    to: '{#if true}',
    expect: 'V9',
  },
  {
    name: 'сравнение вида в Thread',
    file: THREAD,
    from: 'typingWithNames(live.kind)',
    to: "live.kind !== 'dialog'",
    expect: 'V10',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
