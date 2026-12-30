#!/usr/bin/env node
// [check-link-two-threads] Гейт «одна живая лента на две вкладки» (Фаза 57, план 10; RCH-07, LRQ-01,
// T-57-10-01, T-57-10-02, T-57-10-03).
//
// Сторы @trackly/chat держат одну открытую беседу, а «Чат» в Link не выгружается, когда открыт чат
// заявки. Исполняются НАСТОЯЩИЕ сторы, threadSession, readObserver, ChatShell, Thread, Feed и
// MessageGroup. Заглушены сокет, вложения, host.call и остальные компоненты: поле ввода заменяет вызов
// тех же сторов, что зовёт Composer. Чат заявки ведёт себя как обёртка Link: Thread монтируется после
// takeThread('request'), releaseThread - после размонтирования.
//
//   [TT1] черновики беседы и заявки целы после перехода туда и обратно и сохранены каждый в своей;
//   [TT2] im_send каждой ленты уходит в свою беседу;
//   [TT3] скрытая лента не шлёт im_mark_read, видимая шлёт, хотя «Чат» скрыт;
//   [TT4] место в ленте: то же верхнее сообщение с тем же сдвигом - из середины, далеко вверху, после
//        появления поля ввода, при открытии скрытой ленты, после сбоя сети; у низа - к низу;
//   [TT5] быстрые переключения до ответа сети и любой порядок «взять» и «отдать»: владелец один,
//        двух живых лент не бывает; смена пользователя сбрасывает владельца;
//   [TT6] беседа, пропавшая из списка за время приостановки, закрыта и ленту заявки не задела;
//        openById во время приостановки меняет запомненную беседу;
//   [TT7] неотправленное сообщение, правка и ответ в другую ленту не переезжают.
// Ограничение: раскладка здесь вычисленная (высота строк по номеру). Вид, настоящий Composer, фокус и
// поведение WebView2 этот гейт не проверяет.
//
// Usage: node scripts/check-link-two-threads.mjs [--selftest]

import path from 'node:path';
import { installComponents } from '../../ui/scripts/_component-harness.mjs';
import { gateMain, pkgUrl, SRC, until as untilMs } from '../../ui/scripts/_rune-harness.mjs';

const TAG = '[check-link-two-threads]';
const CHAT = '../../packages/chat/src/';
const SHELL = CHAT + 'components/ChatShell.svelte';
const THREAD = CHAT + 'components/Thread.svelte';
const FEED = CHAT + 'components/Feed.svelte';
const GROUP = CHAT + 'components/MessageGroup.svelte';
const OWNER = CHAT + 'stores/threadOwner.svelte.ts';
const TRACKER = CHAT + 'stores/readTracker.svelte.ts';
const SESSION = CHAT + 'threadSession.ts';
const abs = (rel) => path.join(SRC, rel);
const until = (cond) => untilMs(cond, 5000);
const pause = (ms) => new Promise((r) => setTimeout(r, ms));

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
  '@trackly/attachments/api': `export const attachments = { list: async () => ({ items: [], maxSizeBytes: 1, maxVideoBytes: 1 }), remove: async () => {} };
  export const uploadAttachment = async () => ({ attachment: null, rejectCode: 'network' });`,
};

const A = 10;
const B = 11;
const R = 501;
const LAST = 120;
const PAGE = 40;
const VIEW_TOP = 100;

const TEXTS = {
  feedLabel: 'Переписка',
  divider: 'Новое',
  placeholder: 'Написать…',
  emptyTitle: 'Сообщений пока нет',
  loading: 'Загрузка…',
  loadError: 'Не загрузилось',
  closedDraft: 'Закрыто',
  closedEdit: 'Закрыто',
  closedPending: 'Закрыто',
};

/** Раскладка для подставного DOM: лента, её строки и наблюдатели браузера. */
function installLayout(view) {
  const proto = globalThis.HTMLElement.prototype;
  const all = (node) => node.childNodes.flatMap((n) => [n, ...all(n)]);
  const isList = (el) => el.getAttribute?.('role') === 'log';
  // Строки пересчитываются только после изменения дерева: замеров на порядки больше.
  let version = 0;
  for (const name of ['insertAt', 'remove']) {
    const orig = globalThis.Node.prototype[name];
    globalThis.Node.prototype[name] = function (...a) {
      version += 1;
      return orig.apply(this, a);
    };
  }
  const known = new WeakMap();
  const rowsOf = (el) => {
    const was = known.get(el);
    if (was?.version === version) return was.rows;
    const rows = all(el).filter((n) => n.attrs?.has('data-seq'));
    known.set(el, { version, rows });
    return rows;
  };
  const heightOf = (row) => 40 + (Number(row.getAttribute('data-seq')) % 4) * 25;
  const listOf = (el) => {
    for (let n = el; n; n = n.parentNode) if (isList(n)) return n;
    return null;
  };
  const viewOf = (list) => (list.isConnected ? view.height(list) : 0);
  /** Верх каждой строки в содержимом ленты и общая высота. */
  const placesOf = (list) => {
    const rows = rowsOf(list);
    let c = known.get(rows);
    if (c) return c;
    c = { tops: new Map(), total: 0 };
    for (const r of rows) {
      c.tops.set(r, c.total);
      c.total += heightOf(r);
    }
    known.set(rows, c);
    return c;
  };
  const contentOf = (list) => placesOf(list).total;
  const topOf = (list) => Math.max(0, Math.min(list.__top ?? 0, contentOf(list) - viewOf(list)));
  const rect = (top, height) => ({ top, height, bottom: top + height });
  const props = {
    dataset: {
      get() {
        const seq = this.getAttribute('data-seq');
        return seq === null ? {} : { seq };
      },
    },
    clientHeight: {
      get() {
        return isList(this) ? viewOf(this) : 600;
      },
    },
    scrollHeight: {
      get() {
        return isList(this) ? contentOf(this) : 600;
      },
    },
    scrollTop: {
      get() {
        return isList(this) ? topOf(this) : 0;
      },
      // Как в браузере: событие scroll приходит позже и только если лента сдвинулась.
      set(v) {
        if (!isList(this) || viewOf(this) === 0) return;
        const was = topOf(this);
        this.__top = v;
        this.__top = topOf(this);
        if (this.__top !== was)
          setTimeout(() => this.fire({ type: 'scroll', target: this }, false));
      },
    },
  };
  for (const [name, d] of Object.entries(props))
    Object.defineProperty(proto, name, { configurable: true, ...d });
  proto.getBoundingClientRect = function () {
    const list = listOf(this);
    if (list === null || viewOf(list) === 0) return rect(0, 0);
    if (list === this) return rect(VIEW_TOP, viewOf(list));
    const top = placesOf(list).tops.get(this);
    if (top === undefined) return rect(0, 0);
    return rect(VIEW_TOP - topOf(list) + top, heightOf(this));
  };
  proto.querySelectorAll = function (sel) {
    if (!sel.startsWith('[data-seq')) return [];
    const one = /^\[data-seq="(\d+)"\]$/.exec(sel);
    return rowsOf(this).filter((r) => !one || r.getAttribute('data-seq') === one[1]);
  };
  proto.querySelector = function (sel) {
    return this.querySelectorAll(sel)[0] ?? null;
  };

  // Svelte сверяется с этим классом, вешая слушатель.
  globalThis.HTMLMediaElement = class extends globalThis.HTMLElement {};

  const live = new Set();
  class Watch {
    els = new Map();
    constructor(cb, opts) {
      this.cb = cb;
      this.opts = opts;
      live.add(this);
    }
    observe(el) {
      this.els.set(el, this.first?.(el));
    }
    unobserve(el) {
      this.els.delete(el);
    }
    disconnect() {
      live.delete(this);
    }
  }
  globalThis.ResizeObserver = class extends Watch {
    poll() {
      for (const [el, was] of this.els) {
        if (el.clientHeight === was) continue;
        this.els.set(el, el.clientHeight);
        this.cb([{ target: el }]);
      }
    }
  };
  globalThis.MutationObserver = class extends Watch {
    first(el) {
      return rowsOf(el);
    }
    poll() {
      for (const [el, was] of this.els) {
        const now = rowsOf(el);
        const addedNodes = now.filter((r) => !was.includes(r));
        const removedNodes = was.filter((r) => !now.includes(r));
        this.els.set(el, now);
        if (addedNodes.length + removedNodes.length > 0) this.cb([{ addedNodes, removedNodes }]);
      }
    }
  };
  globalThis.IntersectionObserver = class extends Watch {
    poll() {
      const v = this.opts.root.getBoundingClientRect();
      const entries = [];
      for (const [el, was] of this.els) {
        const r = el.getBoundingClientRect();
        const h = Math.max(0, Math.min(r.bottom, v.bottom) - Math.max(r.top, v.top));
        if (h === (was ?? -1)) continue;
        this.els.set(el, h);
        entries.push({
          target: el,
          isIntersecting: h > 0,
          intersectionRect: { height: h },
          boundingClientRect: r,
        });
      }
      if (entries.length > 0) this.cb(entries);
    }
  };
  setInterval(() => {
    for (const w of [...live]) w.poll();
    view.tick();
  }, 10);
  /** Живые ленты: контейнер и беседа, которую он показывает. */
  const lists = () => all(globalThis.document.body).filter(isList);
  /** Верхняя видимая строка. */
  const topRow = (list) => {
    const row = rowsOf(list).find((r) => r.getBoundingClientRect().bottom > VIEW_TOP);
    if (!row) return null;
    const { top } = row.getBoundingClientRect();
    return [Number(row.getAttribute('data-seq')), Math.round(top - VIEW_TOP)];
  };
  return { lists, topRow, rowsOf };
}

async function runCases(overrides) {
  const H = { ws: new Set(), resync: new Set(), calls: [], on: {}, user: 1 };
  globalThis.__h = H;
  const ui = await installComponents({
    real: [SHELL, THREAD, FEED, GROUP].map(abs),
    stubs: STUBS,
    overrides,
  });
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };

  // Экран: «Чат» скрыт или виден, поле ввода отнимает у ленты высоту.
  const screen = { chatHidden: false, code: 'TT5', twice: false };
  let shellRoot = null;
  const inShell = (list) => shellRoot !== null && shellRoot.contains(list);
  const layout = installLayout({
    height: (list) => {
      const own = inShell(list);
      if (own && screen.chatHidden) return 0;
      const typed = ui.seen('Composer').some((c) => (c.conversationId === R) !== own);
      return typed ? 300 : 380;
    },
    // Инвариант каждого кейса: двух лент или двух полей ввода одновременно не бывает.
    tick: () => {
      if (screen.twice) return;
      const shown = layout.lists().filter((l) => layout.rowsOf(l).length > 0).length;
      if (shown < 2 && ui.seen('Composer').length < 2) return;
      screen.twice = true;
      bad.push(`[TT5] ${screen.code}: две живые ленты одновременно`);
    },
  });

  const mem = new Map();
  const st = await import(pkgUrl('chat', 'storage.ts'));
  st.setStorage({
    get: (k) => mem.get(k) ?? null,
    set: (k, v) => void mem.set(k, v),
    remove: (k) => void mem.delete(k),
  });

  // Сервер: беседы, сообщения, черновики.
  const S = { convs: new Map(), drafts: new Map(), last: new Map() };
  const conv = (id, extra = {}) => ({
    id,
    kind: id === R ? 'request' : 'dialog',
    requestId: id === R ? 1 : null,
    title: null,
    peerUserId: id === R ? null : 2,
    peerFullName: id === R ? null : 'Петров П.П.',
    lastSeq: LAST,
    lastReadSeq: LAST,
    readOnly: false,
    readOnlyReason: null,
    leftSeq: null,
    unreadCount: 0,
    memberNames: [],
    pinnedMessage: null,
    ...extra,
  });
  const msg = (conversationId, seq, extra = {}) => ({
    id: conversationId * 1000 + seq,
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
    ...extra,
  });
  const history = (a) => {
    const last = S.last.get(a.conversationId);
    let from = last - PAGE + 1;
    if (a.aroundSeq !== undefined) from = a.aroundSeq - PAGE / 2;
    if (a.beforeSeq !== undefined) from = a.beforeSeq - PAGE;
    if (a.afterSeq !== undefined) from = a.afterSeq + 1;
    let to = from + PAGE - 1;
    if (a.beforeSeq !== undefined) to = a.beforeSeq - 1;
    from = Math.max(1, from);
    to = Math.min(last, to);
    const messages = [];
    for (let s = from; s <= to; s++) messages.push(msg(a.conversationId, s));
    return { messages, hasOlder: from > 1, hasNewer: to < last };
  };
  const host = await import(pkgUrl('chat', 'host.ts'));
  host.setChatHost({
    userId: () => H.user,
    now: () => 2000,
    call: async (n, a) => {
      H.calls.push({ n, a });
      if (H.on[n]) return H.on[n](a);
      if (n === 'im_history') return history(a);
      if (n === 'im_list')
        return { conversations: [...S.convs.values()].filter((c) => c.id !== R) };
      if (n === 'im_draft_list')
        return { drafts: [...S.drafts.values()].filter((d) => d.conversationId !== R) };
      if (n === 'im_draft_put') {
        S.drafts.set(a.conversationId, { ...a, updatedAtUtc: 2000 });
        return { updatedAtUtc: 2000 };
      }
      if (n === 'im_mark_read') {
        const c = { ...S.convs.get(a.conversationId), lastReadSeq: a.upToSeq, unreadCount: 0 };
        S.convs.set(a.conversationId, c);
        return c;
      }
      if (n === 'im_send') {
        const seq = S.last.get(a.conversationId) + 1;
        S.last.set(a.conversationId, seq);
        return msg(a.conversationId, seq, { clientMsgId: a.clientMsgId, isOwn: true });
      }
      if (n === 'im_reactions_unread') return { items: [] };
      if (n === 'im_sync') return { conversations: [] };
      return {};
    },
  });

  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const store = (name) => import(pkgUrl('chat', `stores/${name}.svelte.ts`));
  const { chatMessages } = await store('messages');
  const { chatConversations, loadConversations } = await store('conversations');
  const { chatRead } = await store('readTracker');
  const drafts = await store('drafts');
  const edit = await store('edit');
  const reply = await store('reply');
  const pending = await store('pending');
  const own = await store('threadOwner');
  const { bodyPlain } = await import(pkgUrl('chat', 'policies/draftDoc.ts'));
  const { SvelteMap } = await import('svelte/reactivity');
  const D = drafts.chatDrafts;

  // Настоящий Composer, уходя с экрана, отменяет правку своей беседы.
  const seenStub = globalThis.__ui.seen;
  globalThis.__ui.seen = (name, props) => {
    const gone = seenStub(name, props);
    if (name !== 'Composer') return gone;
    const id = props.conversationId;
    return () => {
      if (edit.isEditing(id)) edit.cancelEdit();
      gone();
    };
  };

  /** Приложение: «Чат» смонтирован всегда, чат заявки - пока открыт. */
  let shellProps = null;
  let shellApp = null;
  const { default: Shell } = await import(new URL(`file://${abs(SHELL)}`).href);
  const svelte = await import('svelte');
  const setShell = (next) => {
    if ('chatHidden' in next) screen.chatHidden = next.chatHidden;
    for (const [k, v] of Object.entries(next)) shellProps.set(k, v);
  };
  const openShell = async (initial = A) => {
    shellProps = new SvelteMap([
      ['chatHidden', false],
      ['suspended', false],
    ]);
    const props = { externalToasts: true, initialConversationId: initial };
    for (const k of ['chatHidden', 'suspended'])
      Object.defineProperty(props, k, { get: () => shellProps.get(k), enumerable: true });
    shellRoot = globalThis.document.createElement('div');
    globalThis.document.body.append(shellRoot);
    shellApp = svelte.mount(Shell, { target: shellRoot, props });
    await until(() => chatConversations.loaded);
    if (initial !== null) await ready(initial);
  };
  const closeShell = async () => {
    if (shellApp !== null) await svelte.unmount(shellApp);
    shellRoot?.remove();
    shellApp = null;
    shellRoot = null;
    screen.chatHidden = false;
  };

  let reqTurn = 0;
  let reqView = null;
  let reqPlace;
  const openReq = async () => {
    const mine = ++reqTurn;
    if (!(await own.takeThread('request')) || mine !== reqTurn) return;
    const summary = S.convs.get(R);
    const draft = S.drafts.get(R) ?? null;
    const props = {
      conversation: summary,
      summary,
      draft,
      texts: TEXTS,
      externalToasts: true,
      restoreAt: reqPlace,
      onanchor: (at) => (reqPlace = at),
    };
    const view = await ui.open(abs(THREAD), props);
    if (mine !== reqTurn) await view.close();
    else reqView = view;
  };
  const closeReq = async () => {
    reqTurn += 1;
    const view = reqView;
    reqView = null;
    if (view) await view.close();
    own.releaseThread('request');
  };

  /** Беседа открыта в сторах, лента на экране, черновик готов. */
  const ready = async (id) => {
    const ok = await until(
      () =>
        chatMessages.conversationId === id &&
        !chatMessages.loading &&
        ui.seen('Composer').some((c) => c.conversationId === id),
    );
    if (!ok) throw new Error(`беседа ${id} не открылась, в сторах ${chatMessages.conversationId}`);
    await pause(60);
  };
  const toRequest = async () => {
    setShell({ chatHidden: true, suspended: true });
    await openReq();
    await ready(R);
  };
  const toChat = async (id = A) => {
    setShell({ chatHidden: false, suspended: false });
    await closeReq();
    await ready(id);
  };
  const shellList = () => layout.lists().find(inShell);
  const reqList = () => layout.lists().find((l) => !inShell(l));
  const scrollTo = async (list, seq, shift) => {
    const row = list.querySelector(`[data-seq="${seq}"]`);
    if (!row) throw new Error(`строки ${seq} нет в ленте`);
    list.scrollTop += row.getBoundingClientRect().top - VIEW_TOP + shift;
    await pause(60);
  };
  const type = (id, text) => drafts.setText(id, text);
  const field = () => [D.conversationId, bodyPlain(D.editorValue)];
  const callsOf = (n) => H.calls.filter((c) => c.n === n);
  const saved = (id) => bodyPlain(S.drafts.get(id)?.body ?? '');

  const guard = async (code, f) => {
    try {
      await closeReq();
      await closeShell();
      await ui.closeAll();
      scoped.resetUserScoped();
      mem.clear();
      H.on = {};
      reqPlace = undefined;
      S.drafts.clear();
      S.convs = new Map([A, B, R].map((id) => [id, conv(id)]));
      S.last = new Map([A, B, R].map((id) => [id, LAST]));
      await pause(30);
      H.calls = [];
      screen.code = code;
      screen.twice = false;
      await f();
    } catch (e) {
      bad.push(`[${code}] кейс бросил ${e && e.stack ? e.stack : e}`);
    }
  };

  await guard('TT1', async () => {
    await openShell();
    type(A, 'Черновик беседы');
    // Уход раньше, чем черновик ушёл на сервер.
    await toRequest();
    eq('TT1', 'поле заявки', field(), [R, '']);
    type(R, 'Черновик заявки');
    await toChat();
    eq('TT1', 'поле беседы', field(), [A, 'Черновик беседы']);
    await until(() => saved(A) !== '' && saved(R) !== '');
    eq('TT1', 'на сервере', [saved(A), saved(R)], ['Черновик беседы', 'Черновик заявки']);
    await toRequest();
    eq('TT1', 'снова заявка', field(), [R, 'Черновик заявки']);
    await toChat();
    eq('TT1', 'снова беседа', field(), [A, 'Черновик беседы']);
    const mixed = callsOf('im_draft_put').filter(
      (c) => bodyPlain(c.a.body).includes('заявки') !== (c.a.conversationId === R),
    );
    eq('TT1', 'черновик записан в чужую беседу', mixed.length, 0);
  });

  await guard('TT2', async () => {
    await openShell();
    const sendFrom = async (text) => {
      const id = ui.one('Composer').conversationId;
      type(id, text);
      pending.send(id);
      await until(() => callsOf('im_send').some((c) => bodyPlain(c.a.doc) === text));
    };
    await sendFrom('В беседу 1');
    await toRequest();
    await sendFrom('В заявку');
    await toChat();
    await sendFrom('В беседу 2');
    eq(
      'TT2',
      'куда ушло',
      callsOf('im_send').map((c) => [c.a.conversationId, bodyPlain(c.a.doc)]),
      [
        [A, 'В беседу 1'],
        [R, 'В заявку'],
        [A, 'В беседу 2'],
      ],
    );
  });

  await guard('TT3', async () => {
    S.convs.set(A, conv(A, { lastReadSeq: LAST - 2, unreadCount: 2 }));
    S.convs.set(R, conv(R, { lastReadSeq: LAST - 3, unreadCount: 3 }));
    const marks = () => callsOf('im_mark_read').map((c) => c.a);
    await openShell(null);
    setShell({ chatHidden: true });
    // Беседу открыли, пока «Чат» скрыт карточкой «Информация»: на экране её нет.
    shellApp.openById(A);
    await ready(A);
    await pause(1200);
    eq('TT3', 'скрытая лента беседы', marks(), []);
    eq('TT3', 'скрытая беседа считается открытой', chatConversations.openId, null);
    await toRequest();
    await until(() => marks().length > 0);
    eq('TT3', 'видимая лента заявки', marks(), [{ conversationId: R, upToSeq: LAST }]);
    H.calls = [];
    await pause(700);
    eq('TT3', 'лишние отметки', marks(), []);
    await toChat();
    await until(() => marks().length > 0);
    eq('TT3', 'показанная лента беседы', marks(), [{ conversationId: A, upToSeq: LAST }]);
    await until(() => chatConversations.openId === A);
    eq('TT3', 'открытая беседа', chatConversations.openId, A);
  });

  await guard('TT4', async () => {
    await openShell();
    await scrollTo(shellList(), 100, 17);
    const middle = layout.topRow(shellList());
    eq('TT4', 'стенд: место до ухода', middle, [100, -17]);
    await toRequest();
    await scrollTo(reqList(), 95, 5);
    const inReq = layout.topRow(reqList());
    await toChat();
    eq('TT4', 'из середины', layout.topRow(shellList()), middle);
    eq('TT4', 'подсветки нет', chatMessages.focusReq, null);
    await toRequest();
    eq('TT4', 'место в заявке', layout.topRow(reqList()), inReq);
    await toChat();

    // Далеко вверху: сообщения нет на последней странице.
    for (const seq of [82, 45]) {
      await scrollTo(shellList(), seq, 0);
      await until(() => chatMessages.items[0].seq < seq - 10);
      await pause(60);
    }
    await scrollTo(shellList(), 45, 9);
    const far = layout.topRow(shellList());
    await toRequest();
    await toChat();
    eq('TT4', 'далеко вверху', layout.topRow(shellList()), far);

    // Рядом с низом: пока поля ввода нет, такой прокрутки ещё не хватает.
    await toRequest();
    await toChat();
    shellApp.openById(B);
    await ready(B);
    const list = shellList();
    list.scrollTop = list.scrollHeight - list.clientHeight - 60;
    await pause(60);
    const near = layout.topRow(list);
    await toRequest();
    await toChat(B);
    eq('TT4', 'в 60 px от низа', layout.topRow(shellList()), near);

    // Лента вернулась скрытой («Информация» заявки), показали позже.
    await toRequest();
    setShell({ suspended: false });
    await closeReq();
    await ready(B);
    setShell({ chatHidden: false });
    await pause(80);
    eq('TT4', 'открыта скрытой', layout.topRow(shellList()), near);

    // Сети нет в момент возврата.
    await toRequest();
    H.on.im_history = async () => {
      throw new Error('сеть');
    };
    setShell({ chatHidden: false, suspended: false });
    await closeReq();
    await until(() => chatMessages.error);
    H.on = {};
    for (const h of [...H.resync]) h();
    await ready(B);
    eq('TT4', 'после сбоя сети', layout.topRow(shellList()), near);

    // У низа: туда же, хотя пришли новые сообщения.
    list.scrollTop = 0;
    const down = shellList();
    down.scrollTop = down.scrollHeight;
    await pause(60);
    await toRequest();
    S.last.set(B, LAST + 5);
    S.convs.set(B, conv(B, { lastSeq: LAST + 5, unreadCount: 5 }));
    await loadConversations();
    await toChat(B);
    const end = shellList();
    eq(
      'TT4',
      'у низа',
      [chatMessages.items.at(-1).seq, end.scrollTop],
      [LAST + 5, end.scrollHeight - end.clientHeight],
    );
  });

  await guard('TT5', async () => {
    await openShell();
    await scrollTo(shellList(), 100, 17);
    const was = layout.topRow(shellList());
    // Заявка просит ленту раньше, чем «Чат» узнал о приостановке.
    const asked = openReq();
    await pause(80);
    eq(
      'TT5',
      'лента занята: заявка ждёт',
      [own.threadOwner.current, chatMessages.conversationId, reqList() !== undefined],
      ['shell', A, false],
    );
    setShell({ chatHidden: true, suspended: true });
    await asked;
    await ready(R);
    eq('TT5', 'владелец', own.threadOwner.current, 'request');
    // «Чат» возвращается раньше, чем заявка закрылась.
    setShell({ chatHidden: false, suspended: false });
    await pause(80);
    eq(
      'TT5',
      'заявка ещё открыта: «Чат» ждёт',
      [own.threadOwner.current, chatMessages.conversationId],
      ['request', R],
    );
    await closeReq();
    await ready(A);
    eq('TT5', 'владелец после возврата', own.threadOwner.current, 'shell');

    // Быстро туда и обратно, ответы сети приходят потом и в обратном порядке.
    const held = [];
    H.on.im_history = (a) => new Promise((res) => held.push(() => res(history(a))));
    for (let i = 0; i < 6; i++) {
      setShell({ chatHidden: true, suspended: true });
      void openReq();
      await pause(i % 3 === 0 ? 0 : 15);
      setShell({ chatHidden: false, suspended: false });
      void closeReq();
      await pause(i % 2 === 0 ? 0 : 15);
    }
    await pause(50);
    H.on = {};
    for (const answer of held.reverse()) answer();
    await ready(A);
    eq(
      'TT5',
      'после переключений',
      [own.threadOwner.current, chatRead.conversationId, field()[0], layout.lists().length],
      ['shell', A, A, 1],
    );
    eq(
      'TT5',
      'чужих сообщений нет',
      new Set(chatMessages.items.map((m) => m.conversationId)).size,
      1,
    );
    eq('TT5', 'место после переключений', layout.topRow(shellList()), was);

    // «Чат» выгрузили, пока лента у заявки: её беседа остаётся открытой.
    await toRequest();
    await closeShell();
    await pause(50);
    eq(
      'TT5',
      'выгрузка «Чата»',
      [own.threadOwner.current, chatMessages.conversationId, chatRead.conversationId],
      ['request', R, R],
    );
    // Смена пользователя: владельца нет, ожидание снято.
    const waits = own.takeThread('shell');
    scoped.resetUserScoped();
    const waited = await Promise.race([waits, pause(200).then(() => 'ждёт')]);
    eq('TT5', 'смена пользователя', [own.threadOwner.current, waited], [null, false]);
  });

  await guard('TT6', async () => {
    await openShell();
    await toRequest();
    S.convs.delete(A);
    await loadConversations();
    await pause(50);
    eq(
      'TT6',
      'лента заявки цела',
      [chatMessages.conversationId, chatRead.conversationId, D.conversationId],
      [R, R, R],
    );
    setShell({ chatHidden: false, suspended: false });
    await closeReq();
    await pause(100);
    eq(
      'TT6',
      'беседа закрыта',
      [
        chatMessages.conversationId,
        D.conversationId,
        ui.one('SidebarPanel').selectedId,
        ui.seen('Composer').length,
      ],
      [null, null, null, 0],
    );

    // Из пустого «Чата» в заявку, и пока она открыта, нажали на уведомление о беседе.
    await toRequest();
    H.calls = [];
    shellApp.openById(B);
    await pause(80);
    eq(
      'TT6',
      'openById во время приостановки',
      [
        ui.one('SidebarPanel').selectedId,
        callsOf('im_history').length,
        chatMessages.conversationId,
      ],
      [B, 0, R],
    );
    eq('TT6', 'открытая для счётчика', chatConversations.openId, null);
    await toChat(B);
    eq('TT6', 'после возврата', field()[0], B);
  });

  await guard('TT7', async () => {
    await openShell();
    H.on.im_send = async () => {
      throw { code: 'VALIDATION', message: 'x' };
    };
    type(A, 'Не ушло');
    pending.send(A);
    await until(() => pending.chatPending.items[0]?.status === 'failed');
    reply.setReply(A, msg(A, 118));
    edit.startEdit(msg(A, 119, { isOwn: true, authorUserId: 1 }));
    eq('TT7', 'стенд: правка начата', edit.isEditing(A), true);
    const unsent = () => ui.seen('PendingMessage').map((p) => p.item.conversationId);
    await until(() => unsent().length === 1);
    H.calls = [];
    await toRequest();
    eq('TT7', 'в ленте заявки', unsent(), []);
    eq('TT7', 'правка и ответ в заявке', [edit.isEditing(R), reply.currentReply(R)], [false, null]);
    eq('TT7', 'поле заявки', field(), [R, '']);
    await toChat();
    eq('TT7', 'неотправленное вернулось', unsent(), [A]);
    eq('TT7', 'ответ вернулся', reply.currentReplyId(A), msg(A, 118).id);
    eq('TT7', 'правка молча не сохранена', callsOf('im_edit').length, 0);
  });

  await closeReq();
  await closeShell();
  return bad;
}

const MUTANTS = [
  {
    name: 'приостановка не закрывает сессию',
    file: SHELL,
    from: '      if (selectedId !== null) session.close();\n',
    to: '',
    expect: 'TT5',
  },
  {
    name: 'takeThread не ждёт',
    file: OWNER,
    from: 'if (threadOwner.current === null) threadOwner.current = owner;',
    to: 'threadOwner.current = owner;',
    expect: 'TT5',
  },
  {
    name: 'место не запоминается',
    file: SHELL,
    from: 'id === selectedId) place = at;',
    to: 'id === selectedId) void at;',
    expect: 'TT4',
  },
  {
    name: 'прочтение без владельца',
    file: TRACKER,
    from: 'const shown = !hiddenBy[trackOwner];',
    to: 'const shown = !hiddenBy.shell && !hiddenBy.request;',
    expect: 'TT3',
  },
  {
    name: 'сессия ветки не называет владельца',
    file: THREAD,
    from: "    owner: 'request',\n",
    to: '',
    expect: 'TT3',
  },
  {
    name: 'приостановка снимает выбор',
    file: SHELL,
    from: 'if (!parked) selectedId = p.id;',
    to: 'selectedId = p.id;',
    expect: 'TT1',
  },
  {
    name: 'окно открывается не вокруг места',
    file: SESSION,
    from: 'aroundSeq: place ? (place.atBottom ? null : place.seq) : undefined,',
    to: 'aroundSeq: undefined,',
    expect: 'TT4',
  },
  {
    name: 'место не держится до появления поля ввода',
    file: FEED,
    from: '    held = { place, top: listEl.scrollTop };\n',
    to: '',
    expect: 'TT4',
  },
  {
    name: 'место скрытой ленты не ставится при показе',
    file: FEED,
    from: '          placeOnShow = restoreAt;\n',
    to: '',
    expect: 'TT4',
  },
  {
    name: 'пропавшая беседа закрывает чужую ленту',
    file: SHELL,
    from: 'if (parked) selectedId = null;\n    else session.close();',
    to: 'selectedId = null;\n    session.close();',
    expect: 'TT6',
  },
  {
    name: 'openById во время приостановки открывает сразу',
    file: SHELL,
    from: '      if (!suspended) await resume();\n      return;\n',
    to: '      await session.select(id);\n      return;\n',
    expect: 'TT6',
  },
  {
    name: 'выгрузка «Чата» закрывает чужую ленту',
    file: SHELL,
    from: 'if (!parked) session.close();\n      releaseThread',
    to: 'session.close();\n      releaseThread',
    expect: 'TT5',
  },
  {
    name: 'владелец переживает смену пользователя',
    file: OWNER,
    from: '  settle(false);\n  threadOwner.current = null;\n',
    to: '',
    expect: 'TT5',
  },
  {
    name: 'поле ввода заявки пишет в беседу',
    file: THREAD,
    from: 'conversationId={conversation.id}',
    to: 'conversationId={10}',
    expect: 'TT2',
  },
  {
    name: 'лента показывает чужое неотправленное',
    file: FEED,
    from: 'chatPending.items.filter((p) => p.conversationId === conversation.id)',
    to: 'chatPending.items.slice()',
    expect: 'TT7',
  },
  {
    name: 'черновик не закрывается вместе с беседой',
    file: SESSION,
    from: '      closeDraft();\n',
    to: '',
    expect: 'TT6',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
