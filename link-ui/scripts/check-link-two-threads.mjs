#!/usr/bin/env node
// [check-link-two-threads] Гейт «одна живая лента на две вкладки» (Фаза 57, план 10; RCH-07, LRQ-01,
// T-57-10-01, T-57-10-02, T-57-10-03).
//
// Сторы @trackly/chat держат одну открытую беседу, а «Чат» в Link не выгружается, когда открыт чат
// заявки. Исполняются НАСТОЯЩИЕ сторы, threadSession, readObserver, ChatShell, Thread, Feed и
// MessageGroup. Заглушены сокет, вложения, host.call и остальные компоненты: поле ввода заменяет вызов
// тех же сторов, что зовёт Composer. Чат заявки - настоящий RequestThread Link с настоящей навигацией.
// В TT1-TT7 рядом с ним стоит один ChatShell, и порядок его признаков можно нарушить; TT8-TT11 идут в
// настоящем App: вкладки, «Модерация» и карточка заявки меняются так, как у пользователя.
//
//   [TT1] черновики беседы и заявки целы после перехода туда и обратно и сохранены каждый в своей;
//   [TT2] im_send каждой ленты уходит в свою беседу;
//   [TT3] скрытая лента не шлёт im_mark_read, видимая шлёт, хотя «Чат» скрыт;
//   [TT4] место в ленте: то же верхнее сообщение с тем же сдвигом - из середины, далеко вверху, после
//        появления поля ввода, при открытии скрытой ленты, после сбоя сети; у низа - к низу;
//   [TT5] быстрые переключения до ответа сети и любой порядок «взять» и «отдать»: владелец один,
//        двух живых лент не бывает; смена пользователя сбрасывает владельца;
//   [TT6] беседа, пропавшая из списка за время приостановки, закрыта и ленту заявки не задела;
//        openById во время приостановки меняет запомненную беседу, а в той же ведёт к непрочитанному
//        или к реакции вместо прежнего места;
//   [TT7] неотправленное сообщение, правка и ответ в другую ленту не переезжают;
//   [TT8] App: «Чат» - чат заявки - «Модерация» - назад - «Чат»: владелец, черновики, места и прочтение;
//   [TT9] App: из заявки в заявку - черновик, место, отправка и поздний ответ остаются у своей;
//   [TT10] App: «Информация» заявки беседу не закрывает и не перечитывает, правка в ней цела;
//   [TT11] App: меню и вопрос «Чата» не остаются поверх «Заявок» и «Модерации», вопрос возвращается.
// Ограничение: раскладка здесь вычисленная (высота строк по номеру). Вид, настоящий Composer, фокус и
// поведение WebView2 этот гейт не проверяет.
//
// Usage: node scripts/check-link-two-threads.mjs [--selftest]

import path from 'node:path';
import { installComponents } from '../../ui/scripts/_component-harness.mjs';
import {
  gateMain,
  pkgUrl,
  SRC,
  srcUrl,
  until as untilMs,
} from '../../ui/scripts/_rune-harness.mjs';

const TAG = '[check-link-two-threads]';
const CHAT = '../../packages/chat/src/';
const SHELL = CHAT + 'components/ChatShell.svelte';
const THREAD = CHAT + 'components/Thread.svelte';
const FEED = CHAT + 'components/Feed.svelte';
const GROUP = CHAT + 'components/MessageGroup.svelte';
const CONV_MENU = CHAT + 'components/ConversationMenu.svelte';
const DESIGN = '../../packages/link-design/src/';
const WINDOWS = ['LkMenu', 'LkConfirm', 'LkModal'].map((n) => `${DESIGN}${n}.svelte`);
const OWNER = CHAT + 'stores/threadOwner.svelte.ts';
const TRACKER = CHAT + 'stores/readTracker.svelte.ts';
const SESSION = CHAT + 'threadSession.ts';
const LINK = '../../link-ui/src/';
const APP = LINK + 'App.svelte';
const VIEW = LINK + 'components/ChatView.svelte';
const REQUESTS = LINK + 'components/requests/RequestsView.svelte';
const CARD = LINK + 'components/requests/RequestCard.svelte';
const CHAT_TAB = LINK + 'components/requests/RequestThread.svelte';
const CARD_STORE = LINK + 'lib/requestCard.svelte.ts';
const STORE = '../../packages/requests/src/chat/requestThreadStore.svelte.ts';
const abs = (rel) => path.join(SRC, rel);
const until = (cond) => untilMs(cond, 5000);
const pause = (ms) => new Promise((r) => setTimeout(r, ms));

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }
  export const connectWs = async () => () => {};`,
  './transport.svelte': 'export const isTauri = true;',
  '@trackly/kit/stores/theme.svelte': `export const themeStore = { preference: 'system', resolved: 'light' };
  export const setTheme = () => {};`,
  '@trackly/chat/soundAssets': 'export const SOUND_URLS = {};',
  '@tauri-apps/api/core': `export const invoke = (cmd, args) => globalThis.__h.invoke(cmd, args);
  export const convertFileSrc = (p) => p;`,
  '@tauri-apps/api/event': 'export const listen = async () => () => {};',
  '@trackly/attachments/api': `export const attachments = { list: async () => ({ items: [], maxSizeBytes: 1, maxVideoBytes: 1 }), remove: async () => {}, history: async () => [] };
  export class AttachmentFetchError extends Error {}
  export const downloadAttachment = async () => {};
  export const uploadAttachment = async () => ({ attachment: null, rejectCode: 'network' });`,
};

const A = 10;
const B = 11;
// Беседа заявки №1 и №2.
const R = 501;
const R2 = 502;
const isReq = (id) => id > 500;
const LAST = 120;
const PAGE = 40;
const VIEW_TOP = 100;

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
    real: [
      SHELL,
      THREAD,
      FEED,
      GROUP,
      CHAT_TAB,
      APP,
      VIEW,
      REQUESTS,
      CARD,
      CONV_MENU,
      ...WINDOWS,
    ].map(abs),
    stubs: STUBS,
    overrides,
    roots: [path.resolve(abs(LINK))],
  });
  // Свойство, как в браузере: без него svelte пишет hidden="false" атрибутом.
  Object.defineProperty(globalThis.HTMLElement.prototype, 'hidden', {
    configurable: true,
    get() {
      return this.__hidden === true;
    },
    set(v) {
      this.__hidden = v;
    },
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
      for (let n = list; n; n = n.parentNode) if (n.hidden) return 0;
      const typed = ui.seen('Composer').some((c) => isReq(c.conversationId) !== own);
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
    kind: isReq(id) ? 'request' : 'dialog',
    requestId: isReq(id) ? id - 500 : null,
    title: null,
    peerUserId: isReq(id) ? null : 2,
    peerFullName: isReq(id) ? null : 'Петров П.П.',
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
  const dto = (id) => ({ id, requestType: 'free_form', status: 'open', requestedByUserId: 2 });
  const call = async (n, a) => {
    H.calls.push({ n, a });
    if (H.on[n]) return H.on[n](a);
    if (n === 'im_history') return history(a);
    if (n === 'im_list')
      return { conversations: [...S.convs.values()].filter((c) => !isReq(c.id)) };
    if (n === 'im_draft_list')
      return { drafts: [...S.drafts.values()].filter((d) => !isReq(d.conversationId)) };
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
    if (n === 'request_chat_open')
      return {
        state: 'ok',
        conversation: S.convs.get(500 + a.requestId),
        events: [],
        readAuditId: 0,
        draft: S.drafts.get(500 + a.requestId) ?? null,
        mergedIntoRequestId: null,
      };
    if (n === 'requests_get') return dto(a.id);
    if (n === 'requests_get_history') return [];
    if (n === 'requests_feed')
      return { items: [], nextCursor: null, role: 'admin', migrated: true };
    if (n === 'request_chat_unread')
      return { migrated: true, maxAuditId: 0, items: [], mutedRequestIds: [] };
    return {};
  };
  // App ставит свой хост: те же вызовы придут через invoke.
  const host = await import(pkgUrl('chat', 'host.ts'));
  host.setChatHost({ userId: () => H.user, now: () => 2000, call });
  (await import(pkgUrl('transport', 'client.ts'))).setApiTransport(call);
  globalThis.window.__TAURI_INTERNALS__ = {};
  const user = { id: 1, display_name: 'Иванов И.И.', login: 'ivanov', can_moderate: true };
  H.invoke = async (cmd, args) => {
    if (cmd === 'link_api') return call(args.name, args.args ?? {});
    if (cmd !== 'link_get_state') return null;
    return {
      state: { kind: 'connected', user, method: 'password', server: 's' },
      tray_available: true,
      secrets_persistent: true,
      platform: 'windows',
      reset_available: false,
      update_required: false,
    };
  };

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
  const nav = await import(srcUrl(LINK + 'lib/requestsNav.svelte.ts'));
  const mod = await import(srcUrl(LINK + 'lib/moderation.svelte.ts'));
  const { showRequest } = await import(srcUrl(CARD_STORE));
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

  /** Один ChatShell; признаки ставит кейс. */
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

  /** Чат заявки №1; скрытый, он остаётся смонтированным, как в карточке. */
  let reqView = null;
  const openReq = async () => {
    showRequest(1);
    nav.openRequest(1, { tab: 'chat' });
    reqView ??= ui.open(abs(CHAT_TAB), { request: dto(1) });
    await reqView;
    await ui.settle();
  };
  const closeReq = async () => {
    nav.showTab('chat');
    await ui.settle();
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

  // Мутанту хватает случая, который обязан покраснеть.
  const only = MUTANTS[Number(process.env.RUNE_HARNESS_MUTANT ?? -1)]?.expect;
  const guard = async (code, f) => {
    if (only !== undefined && only !== code) return;
    try {
      await closeReq();
      nav.closeRequest();
      mod.leaveModeration();
      reqView = null;
      // Панель App убирает сам App.
      if (shellApp === null) shellRoot = null;
      await closeShell();
      await ui.closeAll();
      scoped.resetUserScoped();
      mem.clear();
      H.on = {};
      S.drafts.clear();
      S.convs = new Map([A, B, R, R2].map((id) => [id, conv(id)]));
      S.last = new Map([A, B, R, R2].map((id) => [id, LAST]));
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

    // Та же беседа по уведомлению: к новому, а не к прежнему месту; без нового место прежнее.
    const around = () => callsOf('im_history').map((c) => c.a.aroundSeq);
    const again = async (ask, seq = 100) => {
      await scrollTo(shellList(), seq, 17);
      const was = layout.topRow(shellList());
      await toRequest();
      H.calls = [];
      await ask();
      await pause(50);
      await toChat(B);
      return JSON.stringify(layout.topRow(shellList())) === JSON.stringify(was);
    };
    eq('TT6', 'нового нет: место прежнее', await again(() => shellApp.openById(B)), true);
    const fresh = async (extra) => {
      S.convs.set(B, conv(B, extra));
      await loadConversations();
    };
    const byNotify = await again(async () => {
      S.last.set(B, LAST + 5);
      await fresh({ lastSeq: LAST + 5, unreadCount: 5 });
      shellApp.openById(B);
    });
    eq('TT6', 'к непрочитанному', [around()[0], byNotify], [LAST + 1, false]);
    H.on.im_reactions_unread = async () => ({
      items: [{ messageId: B * 1000 + 60, seq: 60, emoji: '👍', reactor: 'Петров П.П.' }],
    });
    await again(async () => {
      await fresh({ lastSeq: LAST + 5, lastReadSeq: LAST + 5, unreadReactionCount: 1 });
      ui.one('SidebarPanel').onopen(S.convs.get(B));
    }, LAST);
    eq('TT6', 'к реакции', await until(() => around().includes(60)), true);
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

  // --- Настоящий App ---
  const body = () => globalThis.document.body;
  const nodes = (n = body()) => [n, ...n.childNodes.flatMap((x) => nodes(x))];
  const byId = (id) => nodes().find((n) => n.attrs?.get('id') === id);
  const click = (el) => {
    const chain = [];
    for (let x = el; x; x = x.parentNode) chain.push(x);
    chain.push(globalThis.document, globalThis.window);
    const e = { type: 'click', target: el, composedPath: () => chain, preventDefault() {} };
    for (const node of chain) {
      Object.defineProperty(e, 'currentTarget', { configurable: true, value: node });
      node.fire(e, false);
    }
  };
  /** App на вкладке «Чат» с открытой беседой. */
  const openApp = async (id = A) => {
    await ui.open(abs(APP));
    if (!(await until(() => chatConversations.loaded && byId('link-panel-chat') !== undefined)))
      throw new Error('App не показал «Чат»');
    shellRoot = byId('link-panel-chat');
    ui.one('SidebarPanel').onopen(S.convs.get(id));
    await ready(id);
  };
  const toCard = async (id, opts) => {
    nav.openRequest(id, opts);
    await ready(500 + id);
  };
  const owner = () => [own.threadOwner.current, chatMessages.conversationId];
  const marks = () => callsOf('im_mark_read').map((c) => c.a.conversationId);

  await guard('TT8', async () => {
    await openApp();
    type(A, 'Черновик беседы');
    await scrollTo(shellList(), 100, 17);
    const inChat = layout.topRow(shellList());
    await toCard(1, { tab: 'chat' });
    eq(
      'TT8',
      'чат заявки',
      [owner(), field()],
      [
        ['request', R],
        [R, ''],
      ],
    );
    type(R, 'Черновик заявки');
    await scrollTo(reqList(), 95, 5);
    const inReq = layout.topRow(reqList());

    // Под «Модерацией» беседа открыта, но не показана: пришедшее в неё не прочитано.
    S.last.set(A, LAST + 1);
    S.convs.set(A, conv(A, { lastSeq: LAST + 1, unreadCount: 1 }));
    H.calls = [];
    mod.openModeration();
    await ready(A);
    eq('TT8', '«Модерация»', [owner(), reqList() === undefined], [['shell', A], true]);
    await pause(1200);
    eq('TT8', '«Модерация»: прочтение и открытая', [marks(), chatConversations.openId], [[], null]);
    mod.leaveModeration();
    await ready(R);
    eq(
      'TT8',
      'обратно в заявку',
      [owner(), field(), layout.topRow(reqList())],
      [['request', R], [R, 'Черновик заявки'], inReq],
    );
    for (let i = 0; i < 2; i++) {
      nav.showTab('chat');
      await ready(A);
      eq(
        'TT8',
        'обратно в «Чат»',
        [owner(), field(), layout.topRow(shellList())],
        [['shell', A], [A, 'Черновик беседы'], inChat],
      );
      nav.showTab('requests');
      await ready(R);
      eq(
        'TT8',
        'снова заявка',
        [field(), layout.topRow(reqList())],
        [[R, 'Черновик заявки'], inReq],
      );
    }
    await until(() => saved(A) !== '' && saved(R) !== '');
    eq('TT8', 'на сервере', [saved(A), saved(R)], ['Черновик беседы', 'Черновик заявки']);
  });

  await guard('TT9', async () => {
    await openApp();
    await toCard(1, { tab: 'chat' });
    type(R, 'Для первой');
    await scrollTo(reqList(), 95, 5);
    await toCard(2);
    const list = reqList();
    eq(
      'TT9',
      'вторая',
      [owner(), field()],
      [
        ['request', R2],
        [R2, ''],
      ],
    );
    eq('TT9', 'место первой не досталось', list.scrollTop, list.scrollHeight - list.clientHeight);
    type(R2, 'Во вторую');
    pending.send(R2);
    await until(() => callsOf('im_send').length > 0);
    await toCard(1);
    eq('TT9', 'черновик первой', field(), [R, 'Для первой']);
    pending.send(R);
    await until(() => callsOf('im_send').length > 1);
    eq(
      'TT9',
      'куда ушло',
      callsOf('im_send').map((c) => [c.a.conversationId, bodyPlain(c.a.doc)]),
      [
        [R2, 'Во вторую'],
        [R, 'Для первой'],
      ],
    );

    // Ответ первой приходит, когда открыта уже вторая.
    nav.showTab('chat');
    await ready(A);
    const held = new Map();
    H.on.request_chat_open = ({ requestId }) =>
      new Promise((done) =>
        held.set(requestId, () =>
          done({
            state: 'ok',
            conversation: S.convs.get(500 + requestId),
            events: [],
            readAuditId: 0,
            draft: null,
            mergedIntoRequestId: null,
          }),
        ),
      );
    nav.openRequest(1);
    await until(() => held.has(1));
    nav.openRequest(2);
    await until(() => held.has(2));
    held.get(1)();
    await pause(80);
    eq(
      'TT9',
      'поздний ответ первой',
      [reqList() === undefined, chatMessages.conversationId],
      [true, null],
    );
    held.get(2)();
    await ready(R2);
    eq('TT9', 'ответ второй', owner(), ['request', R2]);
  });

  await guard('TT10', async () => {
    await openApp();
    await scrollTo(shellList(), 100, 17);
    const was = layout.topRow(shellList());
    edit.startEdit(msg(A, 119, { isOwn: true, authorUserId: 1 }));
    await pause(60);
    const list = shellList();
    H.calls = [];
    for (const id of [1, 2]) {
      nav.openRequest(id, { tab: 'info' });
      await until(() => ui.seen('RequestInfo')[0]?.request.id === id);
      await pause(60);
      eq('TT10', `«Информация» №${id}`, [owner(), edit.isEditing(A)], [['shell', A], true]);
    }
    eq(
      'TT10',
      'лишние вызовы',
      H.calls.map((c) => c.n).filter((n) => /^im_(history|mark_read)$|^request_chat_open$/.test(n)),
      [],
    );
    nav.showTab('chat');
    await pause(60);
    eq(
      'TT10',
      'обратно',
      [shellList() === list, layout.topRow(shellList()), edit.isEditing(A)],
      [true, was, true],
    );
  });

  await guard('TT11', async () => {
    const seen = () =>
      ['menu', 'dialog'].map((role) => nodes().filter((n) => n.attrs?.get('role') === role).length);
    const openMenu = async () => {
      ui.one('SidebarPanel').oncontextmenu(S.convs.get(A), { clientX: 1, clientY: 1 });
      await ui.settle();
    };
    // Комната: «Покинуть комнату» спрашивает.
    S.convs.set(A, conv(A, { kind: 'room', title: 'Отдел', peerUserId: null }));
    await openApp();
    await openMenu();
    eq('TT11', 'меню', seen(), [1, 0]);
    nav.openRequest(1, { tab: 'info' });
    await ui.settle();
    eq('TT11', 'меню поверх «Заявок»', seen(), [0, 0]);
    nav.showTab('chat');
    await ui.settle();
    eq('TT11', 'меню не вернулось', seen(), [0, 0]);

    await openMenu();
    const leave = nodes().find(
      (n) => n.attrs?.get('role') === 'menuitem' && n.textContent.includes('Покинуть'),
    );
    click(leave);
    await until(() => seen()[1] === 1);
    eq('TT11', 'вопрос', seen(), [0, 1]);
    nav.openRequest(1, { tab: 'info' });
    await ui.settle();
    eq('TT11', 'вопрос поверх «Заявок»', seen(), [0, 0]);
    mod.openModeration();
    await ui.settle();
    eq('TT11', 'вопрос поверх «Модерации»', seen(), [0, 0]);
    nav.showTab('chat');
    await ui.settle();
    eq('TT11', 'вопрос вернулся', seen(), [0, 1]);
  });

  await closeShell();
  await ui.closeAll();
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
    name: 'уведомление ведёт к прежнему месту',
    file: SHELL,
    from: 'if (asked && (toReaction || (conversation?.unreadCount ?? 0) > 0)) place = null;',
    to: '',
    expect: 'TT6',
  },
  {
    name: 'выбор во время приостановки всегда теряет место',
    file: SHELL,
    from: 'if (asked && (toReaction || (conversation?.unreadCount ?? 0) > 0)) place = null;',
    to: 'if (asked) place = null;',
    expect: 'TT6',
  },
  {
    name: 'переход к реакции потерян',
    file: SHELL,
    from: 'const toReaction = asked?.toReaction ?? false;',
    to: 'const toReaction = false;',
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
  {
    name: 'чат заявки не уходит с экрана',
    file: CHAT_TAB,
    from: '$derived(requestThreadVisible())',
    to: '$derived(true)',
    expect: 'TT8',
  },
  {
    name: 'чат заявки не отдаёт ленту',
    file: CHAT_TAB,
    from: "      releaseThread('request');\n",
    to: '',
    expect: 'TT8',
  },
  {
    name: 'чат заявки берёт ленту без спроса',
    file: CHAT_TAB,
    from: '&& owned && visible}',
    to: '&& visible}',
    expect: 'TT5',
  },
  {
    name: '«Чат» не знает, что лента нужна заявке',
    file: VIEW,
    from: 'suspended={requestThreadVisible()}',
    to: 'suspended={false}',
    expect: 'TT8',
  },
  {
    name: 'под «Модерацией» беседа считается открытой',
    file: VIEW,
    from: "chatHidden={currentTab() !== 'chat'}",
    to: "chatHidden={currentTab() === 'requests'}",
    expect: 'TT8',
  },
  {
    name: 'место в чате заявки не запоминается',
    file: CHAT_TAB,
    from: 'restoreAt={chatPlaceIn(feed)}',
    to: '',
    expect: 'TT8',
  },
  {
    name: 'место одной заявки достаётся другой',
    file: CARD_STORE,
    edits: [
      ['chatPlace?.feed === feed ? chatPlace.place : null', 'chatPlace?.place ?? null'],
      ['  chatPlace = null;\n', ''],
    ],
    expect: 'TT9',
  },
  {
    name: 'поздний ответ прежней заявки принят',
    file: STORE,
    from: 'const res = await requestChat.open(id);\n    if (mine !== session || n < summaryDone) return;',
    to: 'const res = await requestChat.open(id);\n    if (n < summaryDone) return;',
    expect: 'TT9',
  },
  {
    name: '«Информация» отбирает ленту',
    file: VIEW,
    from: 'suspended={requestThreadVisible()}',
    to: "suspended={currentTab() === 'requests'}",
    expect: 'TT10',
  },
  {
    name: 'окна «Чата» остаются на экране',
    file: VIEW,
    from: "  setSurface(() => currentTab() === 'chat');\n",
    to: '',
    expect: 'TT11',
  },
  {
    name: 'окна «Чата» знают только про «Заявки»',
    file: VIEW,
    from: "setSurface(() => currentTab() === 'chat')",
    to: "setSurface(() => currentTab() !== 'requests')",
    expect: 'TT11',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
