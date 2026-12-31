#!/usr/bin/env node
// [check-link-requests-lifecycle] Сквозные случаи вкладки «Заявки» в Link (Фаза 57, план 33; D-09,
// LRQ-01, LRQ-05, LRQ-06, T-57-33-01..03).
//
// Части вкладки проверены порознь (check-link-requests, check-link-request-notify, гейты сторов).
// Здесь - стыки: одно событие обязано отразиться сразу в списке, карточке, чате, поиске, счётчиках и
// уведомлениях. Исполняются НАСТОЯЩИЕ App, экраны заявок, навигация, уведомитель и все сторы пакетов;
// сервер - модель в памяти с ролями, доступом, перепиской и журналом. Заглушены Tauri, сокет, раздел
// «Чат» (ChatShell), лента (Feed), поле ввода (Composer) и мелкие компоненты дизайна.
//
//   [LL1] обрыв при открытой карточке, форме и поиске: загруженное на месте, действия неактивны,
//         набранное цело; событие, чьё чтение сорвалось, ничего не стирает;
//   [LL2] восстановление: список, карточка, чат и счётчики перечитаны без индикатора загрузки, видимые
//         строки, прокрутка, выбор и черновик прежние; находки перечитаны; открытое без связи
//         загрузилось само;
//   [LL3] доступ отобран: строка, карточка, чат, уведомление, счётчик и находки поиска исчезли;
//         остальные заявки на месте; поздний ответ поиска отобранного не возвращает;
//   [LL4] заявку удалили - при связи и во время обрыва: то же самое;
//   [LL5] роль понижена до Сотрудника: чужие заявки ушли отовсюду, строка D-24 и «Новые заявки»
//         скрыты, свои остались;
//   [LL6] выход и смена пользователя, когда все ответы в пути: ни в сторах, ни на экране, ни в
//         «Чате» у следующего нет данных прежнего, своё у него загружается;
//   [LL7] старый сервер (404 и страница вместо JSON): «Не удалось загрузить заявки.» и «Повторить»,
//         ни одного тоста, беседы, их счётчик и уведомления работают; после обновления сервера
//         «Повторить» загружает список;
//   [LL8] переписка не перенесена: список, карточка, поиск по заявкам и подача работают, заглушения нет;
//   [LL9] тысяча заявок: порции не больше 50, без повторов и пропусков, хотя заявки по ходу поднимаются;
//         перечитывание после обрыва длину списка и место не меняет.
// Ограничение: раскладка подставная (строка 73px), настоящих Feed, Composer, фокуса и WebView2 здесь нет.
//
// Usage: node scripts/check-link-requests-lifecycle.mjs [--selftest]

import path from 'node:path';
import { installComponents } from '../../ui/scripts/_component-harness.mjs';
import {
  gateMain,
  pkgUrl,
  SRC,
  srcUrl,
  until as untilMs,
} from '../../ui/scripts/_rune-harness.mjs';

const TAG = '[check-link-requests-lifecycle]';
const LINK = '../../link-ui/src/';
const REQ = '../../packages/requests/src/';
const APP = LINK + 'App.svelte';
const UI = LINK + 'components/requests/';
const SIDEBAR = UI + 'RequestsSidebar.svelte';
const CARD = UI + 'RequestCard.svelte';
const MUTE = UI + 'RequestMuteButton.svelte';
const INFO = UI + 'RequestInfo.svelte';
const CREATE = UI + 'RequestCreateModal.svelte';
const SEARCH = UI + 'RequestSearch.svelte';
const REASONS = LINK + 'components/NotifyReasons.svelte';
const BOOT = LINK + 'lib/chatBoot.svelte.ts';
const CARD_STORE = LINK + 'lib/requestCard.svelte.ts';
const FEED = REQ + 'feed.svelte.ts';
const FOUND = REQ + 'search.svelte.ts';
const UNREAD = REQ + 'chat/unreadStore.svelte.ts';
const THREAD_STORE = REQ + 'chat/requestThreadStore.svelte.ts';
const NOTIFY = REQ + 'notify/source.svelte.ts';
const abs = (rel) => path.join(SRC, rel);
const until = (cond) => untilMs(cond, 4000);
const pause = (ms) => new Promise((r) => setTimeout(r, ms));

const REAL = [
  APP,
  LINK + 'components/ChatView.svelte',
  LINK + 'components/SettingsModal.svelte',
  REASONS,
  UI + 'RequestsView.svelte',
  SIDEBAR,
  UI + 'RequestRow.svelte',
  CARD,
  MUTE,
  INFO,
  UI + 'RequestHistory.svelte',
  UI + 'LkAttachments.svelte',
  UI + 'RequestThread.svelte',
  CREATE,
  SEARCH,
  '../../packages/chat/src/components/Thread.svelte',
  '../../packages/chat/src/components/SearchBar.svelte',
  '../../packages/chat/src/components/ComposeButton.svelte',
  '../../packages/link-design/src/LkSegment.svelte',
  '../../packages/link-design/src/LkSwitch.svelte',
];

const STUBS = {
  './transport.svelte': 'export const isTauri = true;',
  '@trackly/kit/stores/theme.svelte': `export const themeStore = { preference: 'system', resolved: 'light' };
  export const setTheme = () => {};`,
  '@trackly/chat/soundAssets': 'export const SOUND_URLS = {};',
  '@tauri-apps/api/core': `export const invoke = (cmd, args) => globalThis.__h.invoke(cmd, args);
  export const convertFileSrc = (p) => p;`,
  '@tauri-apps/api/event': `export const listen = async (name, fn) => {
    const m = globalThis.__h.native; if (!m.has(name)) m.set(name, new Set()); m.get(name).add(fn);
    return () => m.get(name).delete(fn); };`,
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }
  export const connectWs = async () => () => {};`,
};

const PITCH = 73;
const VIEW_PX = 500;
const CLOSED = ['completed', 'rejected', 'cancelled'];
/** Команды, которых на старом сервере нет. */
const NEW_ROUTES = /^(requests_feed|requests_search|request_chat_\w+)$/;

async function runCases(overrides) {
  const bad = [];
  // Мутанту хватает своего случая и первого нарушения в нём.
  const only = MUTANTS[Number(process.env.RUNE_HARNESS_MUTANT ?? -1)]?.expect;
  const CAUGHT = Symbol('мутант пойман');
  let code = '';
  const fail = (msg) => {
    bad.push(`[${code}] ${msg}`);
    if (code === only) throw CAUGHT;
  };
  const eq = (name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      fail(`${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const ok = (cond, msg) => {
    if (!cond) fail(msg);
  };

  // ---------------------------------------------------------------- сервер
  const S = {};
  const H = { ws: new Set(), resync: new Set(), native: new Map(), calls: [], tray: [] };
  globalThis.__h = H;
  const resetServer = () =>
    Object.assign(S, {
      me: 1,
      roles: { 1: 'admin', 2: 'employee' },
      requests: new Map(),
      clock: 100_000,
      audit: 100,
      migrated: true,
      /** null, '404' или 'html'. */
      old: null,
      offline: false,
      hold: null,
      chatUnread: 0,
      chatMessage: false,
      posts: [],
    });
  /** Слово, по которому видно, чьи это данные. */
  const mark = (me) => `метка-${me}`;
  const add = (id, more = {}) => {
    const r = {
      id,
      type: 'free_form',
      status: 'open',
      by: 3,
      members: [],
      text: `Заявка ${id}`,
      at: ++S.clock,
      messages: [],
      read: 0,
      muted: false,
      draft: null,
      events: [{ auditId: ++S.audit, action: 'create', actorUserId: 3 }],
      ...more,
    };
    S.requests.set(id, r);
    return r;
  };
  const say = (id, bodyText = `Сообщение заявки ${id}`) => {
    const r = S.requests.get(id);
    r.messages.push({ seq: r.messages.length + 1, bodyText });
    r.at = ++S.clock;
  };
  const sees = (me, r) => S.roles[me] !== 'employee' || r.by === me || r.members.includes(me);
  const visible = (me) => [...S.requests.values()].filter((r) => sees(me, r));
  const gone = () => ({ code: 'NOT_FOUND', message: 'не найдено' });
  const find = (me, id) => {
    const r = S.requests.get(id);
    if (!r || !sees(me, r)) throw gone();
    return r;
  };
  const dto = (r) => ({
    id: r.id,
    requestType: r.type,
    status: r.status,
    requestedByUserId: r.by,
    requesterName: `Автор ${mark(S.me)}`,
    printerDeviceId: null,
    printerName: null,
    description: `${r.text} ${mark(S.me)}`,
    categoryName: null,
    resolutionNotes: null,
    createdAtUtc: 1000,
    version: 1,
  });
  const unread = (r) => r.messages.length - r.read;
  const rowOf = (me, r) => ({
    request: dto(r),
    activityAtUtc: r.at,
    last: null,
    unread: unread(r),
    mentions: 0,
    reactions: 0,
    muted: r.muted,
    involved: r.by === me || r.members.includes(me),
    draft: null,
  });
  const convOf = (r) => ({
    id: 7000 + r.id,
    kind: 'request',
    requestId: r.id,
    title: null,
    lastSeq: r.messages.length,
    lastReadSeq: r.read,
    readOnly: false,
    readOnlyReason: null,
    leftSeq: null,
    unreadCount: unread(r),
    memberNames: [],
    pinnedMessage: null,
    muted: r.muted,
  });
  const messageOf = (r, m) => ({
    id: r.id * 1000 + m.seq,
    conversationId: 7000 + r.id,
    seq: m.seq,
    rev: m.seq,
    kind: 'text',
    authorUserId: 3,
    authorFullName: 'Сидоров С.С.',
    clientMsgId: null,
    isOwn: false,
    bodyJson: '{}',
    bodyText: `${m.bodyText} ${mark(S.me)}`,
    createdAtUtc: 1000,
    attention: null,
  });
  const eventsOf = (r) =>
    r.events.map((e) => ({
      atUtc: 1000,
      actorName: 'Сидоров С.С.',
      notes: null,
      relatedRequestId: null,
      placePath: null,
      showNotes: false,
      resolutionNotes: null,
      attachment: null,
      ...e,
    }));
  const dialog = (me) => ({
    id: 40 + me,
    kind: 'dialog',
    title: null,
    peerUserId: 9,
    peerFullName: `Собеседник ${mark(me)}`,
    lastSeq: 5,
    lastRev: 5 + (S.chatMessage ? 1 : 0),
    lastReadSeq: 5,
    readOnly: false,
    leftSeq: null,
    unreadCount: S.chatUnread,
    unreadMentionCount: 0,
    unreadReactionCount: 0,
    muted: false,
    memberNames: [],
    pinnedMessage: null,
  });
  const key = (r) => [r.at, r.id];
  const above = (a, b) => a[0] - b[0] || a[1] - b[1];
  const page = (rows, cursor, limit) => {
    const sorted = [...rows].sort((a, b) => above(key(b), key(a)));
    const from = cursor
      ? sorted.filter((r) => above(key(r), [cursor.activityAtUtc, cursor.id]) < 0)
      : sorted;
    const items = from.slice(0, limit);
    const last = items.at(-1);
    return {
      items,
      nextCursor: from.length > limit ? { activityAtUtc: last.at, id: last.id } : null,
    };
  };
  const matches = (r, query) => r.text.toLowerCase().includes(query.toLowerCase());
  const mini = (i) => ({ snippet: `заявка ${mark(S.me)}`, matchStart: 0, matchLen: 6, ...i });
  const API = {
    requests_feed(me, { group, cursor, limit = 50, requestIds }) {
      const meta = { role: S.roles[me], migrated: S.migrated };
      const all = visible(me);
      if (requestIds) {
        const items = all.filter((r) => requestIds.includes(r.id)).map((r) => rowOf(me, r));
        return { items, nextCursor: null, ...meta };
      }
      const fits = (r) => group === 'all' || CLOSED.includes(r.status) === (group === 'closed');
      const { items, nextCursor } = page(all.filter(fits), cursor, limit);
      return { items: items.map((r) => rowOf(me, r)), nextCursor, ...meta };
    },
    requests_search(me, { query, cursor, limit }) {
      const hits = visible(me).filter((r) => matches(r, query));
      const { items, nextCursor } = page(hits, cursor, limit);
      const out = items.map((r) => mini({ row: rowOf(me, r), field: 'description' }));
      return { items: out, nextCursor };
    },
    request_chat_search: (me, { beforeId = Infinity, limit }) => {
      if (!S.migrated) return { items: [], hasMore: false };
      const all = visible(me)
        .flatMap((r) => r.messages.map((m) => ({ r, m, id: r.id * 1000 + m.seq })))
        .filter((x) => x.id < beforeId)
        .sort((a, b) => b.id - a.id);
      const items = all.slice(0, limit).map(({ r, m, id }) =>
        mini({
          messageId: id,
          requestId: r.id,
          requestType: r.type,
          seq: m.seq,
          authorName: 'Сидоров С.С.',
          createdAtUtc: 1000,
        }),
      );
      return { items, hasMore: all.length > limit };
    },
    request_chat_unread(me) {
      const all = S.migrated ? visible(me) : [];
      return {
        migrated: S.migrated,
        maxAuditId: S.audit,
        items: all
          .filter((r) => unread(r) > 0)
          .map((r) => ({
            requestId: r.id,
            count: unread(r),
            requestType: r.type,
            involved: true,
            mentions: 0,
            reactions: 0,
            lastSeq: r.messages.length,
            lastAuditId: r.events.at(-1).auditId,
          })),
        mutedRequestIds: all.filter((r) => r.muted).map((r) => r.id),
      };
    },
    request_chat_open(me, { requestId }) {
      const r = find(me, requestId);
      const events = eventsOf(r);
      const readAuditId = S.audit;
      if (!S.migrated) return { state: 'not_migrated', conversation: null, events, readAuditId };
      const { draft } = r;
      return { state: 'ok', conversation: convOf(r), events, readAuditId, draft };
    },
    request_chat_events: (me, { requestId }) => ({
      events: eventsOf(find(me, requestId)),
      readAuditId: 0,
    }),
    request_chat_events_read: () => null,
    request_chat_mute(me, { requestId, muted }) {
      find(me, requestId).muted = muted;
      return null;
    },
    requests_get: (me, { id }) => dto(find(me, id)),
    requests_get_history(me, { id }) {
      find(me, id);
      return [];
    },
    requests_create(me, { dto: d }) {
      S.posts.push(d);
      return dto(add(5000 + S.posts.length, { by: me, text: d.description }));
    },
    requests_cancel(me, { id }) {
      const r = find(me, id);
      r.status = 'cancelled';
      return dto(r);
    },
    request_printer_options: () => [],
    requests_list_categories: () => [],
    attachments_list(me, { parentId }) {
      find(me, parentId);
      return {
        items: [],
        deleted: [],
        maxSizeBytes: 1,
        maxVideoBytes: 1,
        canAttach: true,
        canDeleteAny: false,
        canManageDeleted: false,
        readonly: false,
      };
    },
    attachments_history: () => [],
    im_list: (me) => ({ conversations: [dialog(me)] }),
    im_draft_list: (me) => ({
      drafts: [
        {
          conversationId: 40 + me,
          body: `Черновик ${mark(me)}`,
          format: 'plain',
          updatedAtUtc: 5,
        },
      ],
    }),
    im_draft_put(me, { conversationId, body }) {
      const r = S.requests.get(conversationId - 7000);
      const draft = { conversationId, body, format: 'doc', updatedAtUtc: ++S.clock };
      if (r) r.draft = body === '' ? null : draft;
      return { updatedAtUtc: draft.updatedAtUtc };
    },
    im_history(me, { conversationId }) {
      const r = find(me, conversationId - 7000);
      return {
        messages: r.messages.map((m) => messageOf(r, m)),
        hasOlder: false,
        hasNewer: false,
      };
    },
    im_sync: (me, { cursors }) => ({
      conversations: cursors.flatMap(({ conversationId, rev }) => {
        if (conversationId < 7000) {
          const fresh = { ...messageOf({ id: 1 }, { seq: 6, bodyText: 'Из беседы' }) };
          const messages = S.chatMessage ? [{ ...fresh, id: 1, conversationId }] : [];
          return [{ conversation: { ...dialog(me), lastSeq: 6 }, messages, reload: false }];
        }
        const r = S.requests.get(conversationId - 7000);
        if (!r || !sees(me, r)) return [];
        const messages = r.messages.filter((m) => m.seq > rev).map((m) => messageOf(r, m));
        return [{ conversation: convOf(r), messages, reload: false }];
      }),
    }),
    im_reactions_unread: () => ({ items: [] }),
    link_prefs_get: () => ({}),
    chatmod_mode_get(me) {
      if (S.roles[me] !== 'admin') throw { code: 'FORBIDDEN', message: 'нет прав' };
      return { active: true, expiresAtUtc: Math.floor(Date.now() / 1000) + 3600, via: 'link' };
    },
  };

  const event = (state) => ({
    state,
    tray_available: true,
    secrets_persistent: true,
    platform: 'windows',
    reset_available: false,
    update_required: false,
  });
  const connected = (id) => ({
    kind: 'connected',
    user: {
      id,
      display_name: `Пользователь ${id}`,
      login: `u${id}`,
      can_moderate: S.roles[id] === 'admin',
    },
    method: 'password',
    server: 's',
  });
  const OFFLINE = { kind: 'offline', server: 's' };
  const loggedOut = {
    kind: 'needs_login',
    reason: null,
    can_retry_sso: false,
    after_logout: true,
    server: 's',
  };
  let state = loggedOut;
  H.invoke = async (cmd, args) => {
    if (cmd === 'link_get_state') return event(state);
    if (cmd === 'link_set_unread') H.tray.push(args.count);
    if (cmd !== 'link_api') return null;
    const { name } = args;
    H.calls.push([name, args.args]);
    if (S.offline) throw { code: 'NETWORK_ERROR', message: 'Нет связи с сервером' };
    if (S.old && NEW_ROUTES.test(name)) {
      if (S.old === 'html') return '<!doctype html><title>Trackly</title>';
      throw { code: 'HTTP_404', message: 'нет маршрута' };
    }
    // Ответ собран для того, кто спросил, и таким, каким он был в ту минуту.
    let answer;
    let error = null;
    try {
      answer = globalThis.structuredClone(API[name]?.(S.me, args.args ?? {}) ?? {});
    } catch (e) {
      error = e;
    }
    const { hold } = S;
    if (hold && (hold.names === null || hold.names.includes(name))) await hold.wait;
    if (error) throw error;
    return answer;
  };

  // ---------------------------------------------------------------- стенд
  const ui = await installComponents({
    real: REAL.map(abs),
    stubs: STUBS,
    overrides,
    roots: [path.resolve(abs(LINK))],
  });
  globalThis.window.__TAURI_INTERNALS__ = {};
  const doc = globalThis.document;
  const proto = globalThis.HTMLElement.prototype;
  // Обход повторяется только после изменения дерева: иначе тысяча строк шла бы минуты.
  let version = 0;
  const walked = new WeakMap();
  const nodes = (root = doc.body) => {
    const was = walked.get(root);
    if (was?.version === version) return was.all;
    const all = [];
    const walk = (n) => {
      all.push(n);
      for (const x of n.childNodes) walk(x);
    };
    walk(root);
    walked.set(root, { version, all });
    return all;
  };
  for (const name of ['insertAt', 'remove']) {
    const orig = globalThis.Node.prototype[name];
    globalThis.Node.prototype[name] = function (...a) {
      version += 1;
      // Убранный узел теряет фокус, как в браузере.
      if (name === 'remove' && this.parentNode !== null && this.contains(doc.activeElement))
        doc.activeElement = doc.body;
      return orig.apply(this, a);
    };
  }
  const isOption = (n) => n.attrs?.get('role') === 'option';
  const known = new WeakMap();
  const rowsIn = (el) => {
    const was = known.get(el);
    if (was?.version === version) return was;
    const rows = nodes(el).filter(isOption);
    const now = { version, rows, at: new Map(rows.map((r, i) => [r, i])) };
    known.set(el, now);
    return now;
  };
  const prop = (name, get, set) =>
    Object.defineProperty(proto, name, { configurable: true, get, set });
  prop(
    'hidden',
    function () {
      return this.__hidden === true;
    },
    function (v) {
      this.__hidden = v;
    },
  );
  const onScreen = (el) => {
    for (let n = el; n; n = n.parentNode) if (n.hidden === true) return false;
    return el.isConnected;
  };
  const isBody = (n) => n.className === 'body';
  const heightOf = (el) => rowsIn(el).rows.length * PITCH + 60;
  prop('clientHeight', function () {
    return isBody(this) && onScreen(this) ? VIEW_PX : 0;
  });
  prop('scrollHeight', function () {
    return isBody(this) && onScreen(this) ? heightOf(this) : 0;
  });
  prop('offsetHeight', function () {
    return isOption(this) ? PITCH - 1 : 0;
  });
  prop('offsetTop', function () {
    return isOption(this) ? 1 + PITCH * (rowsIn(this.parentNode).at.get(this) ?? 0) : 0;
  });
  const limit = (el, v) => Math.min(Math.max(0, v), Math.max(0, heightOf(el) - VIEW_PX));
  prop(
    'scrollTop',
    function () {
      return isBody(this) && onScreen(this) ? (this.__top = limit(this, this.__top ?? 0)) : 0;
    },
    function (v) {
      if (isBody(this) && onScreen(this)) this.__top = limit(this, v);
    },
  );
  prop('dataset', function () {
    return { request: this.getAttribute('data-request') ?? undefined };
  });
  proto.querySelectorAll = function (sel) {
    if (sel === '[data-message]') return nodes(this).filter((n) => n.attrs?.has('data-message'));
    return sel === '[role="option"]' ? rowsIn(this).rows : [];
  };
  proto.querySelector = function (sel) {
    if (sel === 'input') return nodes(this).find((n) => n.localName === 'input') ?? null;
    if (sel !== '[aria-selected="true"]') return null;
    return nodes(this).find((n) => n.attrs?.get('aria-selected') === 'true') ?? null;
  };
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  globalThis.HTMLMediaElement ??= class {};
  const memory = new Map();
  const { setStorage } = await import(pkgUrl('chat', 'storage.ts'));
  setStorage({
    get: (k) => memory.get(k) ?? null,
    set: (k, v) => void memory.set(k, v),
    remove: (k) => void memory.delete(k),
  });

  const nav = await import(srcUrl(LINK + 'lib/requestsNav.svelte.ts'));
  const mod = await import(srcUrl(LINK + 'lib/moderation.svelte.ts'));
  const { requestsNav } = nav;
  const { requestCard } = await import(srcUrl(CARD_STORE));
  const { setTab } = await import(pkgUrl('requests', 'chat/tabStore.svelte.ts'));
  const { requestsFeed, setFeedGroup, loadMoreFeed } = await import(
    pkgUrl('requests', 'feed.svelte.ts')
  );
  const { requestSearch } = await import(pkgUrl('requests', 'search.svelte.ts'));
  const { requestThread } = await import(pkgUrl('requests', 'chat/requestThreadStore.svelte.ts'));
  const { unreadStore } = await import(pkgUrl('requests', 'chat/unreadStore.svelte.ts'));
  const { getNotifyStack } = await import(pkgUrl('chat', 'stores/notifier.svelte.ts'));
  const { chatConversations } = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const { chatMessages } = await import(pkgUrl('chat', 'stores/messages.svelte.ts'));
  const { chatPending } = await import(pkgUrl('chat', 'stores/pending.svelte.ts'));
  const drafts = await import(pkgUrl('chat', 'stores/drafts.svelte.ts'));
  const { bodyPlain } = await import(pkgUrl('chat', 'policies/draftDoc.ts'));
  const { chatToasts } = await import(pkgUrl('chat', 'toast.svelte.ts'));
  const { modeStore } = await import(pkgUrl('chatmod', 'modeStore.svelte.ts'));
  const { chatDrafts } = drafts;

  const squash = (n) => (n ? n.textContent.replace(/\s+/g, ' ').trim() : null);
  const byId = (id) => nodes().find((n) => n.attrs?.get('id') === id);
  const panel = () => byId('link-panel-requests');
  const part = (cls) => nodes(panel()).find((n) => n.className === cls);
  const list = () => part('body');
  const ids = (el = list()) => rowsIn(el).rows.map((n) => Number(n.getAttribute('data-request')));
  const card = () => nodes(panel()).find((n) => n.attrs?.get('aria-label') === 'Заявка');
  const buttons = (el = panel()) => nodes(el).filter((n) => n.localName === 'button');
  const label = (b) => b.getAttribute('aria-label') ?? squash(b);
  /** Отключённые кнопки с такими подписями; без подписи - кнопки нет. */
  const disabled = (names, el) =>
    names.map((name) => buttons(el).find((b) => label(b) === name)?.disabled ?? `нет «${name}»`);
  const input = () => nodes(panel()).find((n) => n.localName === 'input');
  const spinners = () => ui.seen('LkSpinner').map((p) => p.label);
  const toasts = () => chatToasts.items.map((t) => t.text);
  const cards = () => getNotifyStack().map((i) => i.request?.id ?? i.kind);
  const foundRequests = () => (part('found') ? ids(part('found')) : null);
  const foundMessages = () => requestSearch.messages.items.map((m) => m.requestId);
  const pill = () => squash(byId('link-tab-requests')).replace('Заявки', '').trim();
  /** Видимые строки и их место. */
  const seen = () =>
    rowsIn(list())
      .rows.map((n) => [Number(n.getAttribute('data-request')), n.offsetTop - list().scrollTop])
      .filter(([, top]) => top + PITCH > 1 && top < VIEW_PX);

  const fire = async (el, type) => {
    const chain = [];
    for (let x = el; x; x = x.parentNode) chain.push(x);
    chain.push(doc, globalThis.window);
    const e = {
      type,
      target: el,
      cancelBubble: false,
      composedPath: () => chain,
      preventDefault() {},
      stopPropagation() {
        this.cancelBubble = true;
      },
    };
    for (const [capture, way] of [
      [true, [...chain].reverse()],
      [false, chain],
    ])
      for (const node of way) {
        if (e.cancelBubble) break;
        Object.defineProperty(e, 'currentTarget', { configurable: true, value: node });
        node.fire(e, capture);
      }
    await ui.settle();
  };
  const scrollTo = async (px) => {
    list().scrollTop = px;
    await fire(list(), 'scroll');
  };
  const setState = async (next) => {
    state = next;
    if (next.kind === 'connected') S.me = next.user.id;
    for (const fn of H.native.get('link-event') ?? []) fn({ payload: event(next) });
    await ui.settle();
  };
  const send = async (ev) => {
    for (const h of [...H.ws]) h(ev);
    await ui.settle();
  };
  const goOffline = async () => {
    S.offline = true;
    await setState(OFFLINE);
  };
  const goOnline = async () => {
    S.offline = false;
    await setState(connected(S.me));
    for (const h of [...H.resync]) h();
    await ui.settle();
  };
  /** Держит ответы; возвращает функцию, которая их отпускает. */
  const holdAll = (names = null) => {
    let release;
    S.hold = { names, wait: new Promise((done) => (release = done)) };
    return async () => {
      release();
      await pause(30);
      await ui.settle();
    };
  };
  const asked = (name) => H.calls.filter(([n]) => n === name).length;
  /** Ждёт, пока `name` спросят ещё раз; `what` - зачем. */
  const askedAgain = async (what, names, act) => {
    const was = names.map(asked);
    await act();
    ok(
      await until(() => names.every((n, i) => asked(n) > was[i])),
      `${what}: не перечитано ${names.filter((n, i) => asked(n) === was[i])}`,
    );
  };
  const typeQuery = async (q) => {
    input().value = q;
    await fire(input(), 'input');
  };
  const search = async (q) => {
    await typeQuery(q);
    const done = () =>
      requestSearch.query === q &&
      !requestSearch.requests.loading &&
      !requestSearch.messages.loading;
    ok(await until(done), `поиск «${q}» не ответил`);
    await ui.settle();
  };
  const openCard = async (id, tab) => {
    nav.openRequest(id, { tab });
    if (!(await until(() => requestCard.request?.id === id && requestCard.history !== null)))
      throw new Error(`карточка №${id} не загрузилась`);
    if (tab === 'chat' && !(await until(() => ui.seen('Composer').length === 1)))
      throw new Error(`чат заявки №${id} не открылся: ${requestThread.phase}`);
    await ui.settle();
  };
  const access = (me = S.me) => ({ type: 'access_changed', userId: me });
  const changed = (id) => ({
    type: 'request_chat_changed',
    requestId: id,
    conversationId: 7000 + id,
    rev: S.requests.get(id).messages.length,
    actorUserId: 3,
    requestedByUserId: 3,
    participantUserIds: [],
  });
  /** Новое сообщение в заявке, о котором Link показал карточку. */
  const notifyAbout = async (id) => {
    say(id);
    await send(changed(id));
    ok(await until(() => cards().includes(id)), `стенд: карточки о заявке ${id} нет`);
  };
  const FORM = 'Новая заявка';
  const form = () => ui.seen('LkModal').find((p) => p.title === FORM) ?? null;
  const formField = () => ui.seen('LkTextarea').find((p) => p.id === 'request-new-description');
  const openForm = async (value) => {
    await app.click('Создать заявку');
    await app.click('Свободная форма');
    formField().oninput(value);
    await ui.settle();
  };
  const submitButton = () => ui.seen('LkButton').find((p) => p.id === 'request-new-submit');

  const app = await ui.open(abs(APP));

  const focusWindow = async (on) => {
    doc.hasFocus = () => on;
    await fire(globalThis.window, on ? 'focus' : 'blur');
  };

  /** `fill` наполняет сервер до входа. */
  const guard = async (name, fill, f, { waitFeed = true } = {}) => {
    if (only !== undefined && only !== name) return;
    code = '';
    try {
      S.hold = null;
      S.offline = false;
      doc.activeElement = doc.body;
      mod.leaveModeration();
      await setState(loggedOut);
      await pause(20);
      resetServer();
      memory.clear();
      chatToasts.items.length = 0;
      setTab('info');
      await focusWindow(true);
      fill();
      H.calls = [];
      await setState(connected(1));
      if (waitFeed && !(await until(() => requestsFeed.loaded && unreadStore.loaded)))
        throw new Error('лента не загрузилась');
      if (!(await until(() => chatConversations.loaded))) throw new Error('беседы не загрузились');
      nav.showTab('requests');
      await ui.settle();
      code = name;
      await f();
    } catch (e) {
      if (e === CAUGHT) return;
      bad.push(`[${name}] кейс бросил ${e && e.stack ? e.stack : JSON.stringify(e)}`);
    } finally {
      code = '';
    }
  };
  const many = (n, more = () => ({})) => {
    for (let id = 1; id <= n; id++) add(id, more(id));
  };

  // ---------------------------------------------------------------- случаи
  const ACTIONS = ['Отменить заявку', 'Отключить оповещения по этой заявке'];
  await guard(
    'LL1',
    () => {
      many(30, (id) => (id === 20 ? { by: 1 } : {}));
      say(20);
    },
    async () => {
      await scrollTo(400);
      await openCard(20, 'info');
      const before = { ids: ids(), seen: seen(), card: squash(card()) };
      eq('стенд: действия доступны', disabled(ACTIONS, card()), [false, false]);
      const now = () => ({ ids: ids(), seen: seen(), card: squash(card()) });
      await goOffline();
      eq('загруженное на месте', now(), before);
      eq('действия карточки', disabled(ACTIONS, card()), [true, true]);
      eq('«Создать»', disabled(['Нет связи с сервером']), [true]);
      ok(
        buttons(card())
          .filter((b) => /Прикрепить|Добавить/.test(squash(b)))
          .every((b) => b.disabled),
        'файл можно приложить без связи',
      );
      // Событие дошло, а чтение по нему - нет.
      await askedAgain('событие без связи', ['requests_get', 'requests_feed'], () =>
        send({ type: 'request_status_changed', requestId: 20, newStatus: 'in_progress' }),
      );
      await pause(30);
      await ui.settle();
      eq('сорвавшееся чтение ничего не стёрло', now(), before);
      eq('тостов нет', toasts(), []);

      // Чат с набранным.
      await goOnline();
      await openCard(20, 'chat');
      drafts.setText(7020, 'Недописанное');
      await goOffline();
      await askedAgain('чат без связи', ['request_chat_open'], () =>
        send({ type: 'request_status_changed', requestId: 20, newStatus: 'in_progress' }),
      );
      await pause(30);
      eq(
        'чат и черновик',
        [requestThread.requestId, bodyPlain(chatDrafts.editorValue)],
        [20, 'Недописанное'],
      );

      // Окно поверх экрана.
      await goOnline();
      setTab('info');
      await openForm('Не включается монитор');
      eq('стенд: форму можно отправить', submitButton().disabled, false);
      await goOffline();
      eq(
        'форма',
        [form()?.open, formField().value, submitButton().disabled],
        [true, 'Не включается монитор', true],
      );
      await submitButton().onclick();
      eq('без связи ничего не ушло', asked('requests_create'), 0);
      form().onClose();
      await goOnline();

      // Поиск: находки прячет §7, запрос и сами находки остаются.
      await search('заявка 2');
      const hits = foundRequests();
      ok(hits.length > 1, `стенд: находок ${hits.length}`);
      await goOffline();
      eq(
        'запрос в поле',
        [input().value, requestSearch.requests.items.length],
        ['заявка 2', hits.length],
      );
      ok(squash(part('found')).startsWith('Поиск недоступен без связи'), squash(part('found')));
      await goOnline();
      ok(await until(() => foundRequests()?.length === hits.length), 'находки не вернулись');
    },
  );

  await guard(
    'LL2',
    () => {
      many(80, (id) => (id === 50 ? { by: 1 } : {}));
    },
    async () => {
      loadMoreFeed();
      ok(await until(() => ids().length === 80), 'стенд: вторая порция не пришла');
      await openCard(50, 'chat');
      drafts.setText(7050, 'Недописанное');
      await scrollTo(1500);
      const before = { count: ids().length, seen: seen() };
      const { summary } = requestThread;
      await goOffline();
      // За время обрыва: новая заявка, чужое сообщение и смена статуса открытой.
      add(81);
      say(10);
      say(50);
      S.requests.get(50).status = 'in_progress';
      S.requests.get(50).events.push({
        auditId: ++S.audit,
        action: 'custom:accept',
        actorUserId: 3,
      });
      const release = holdAll();
      await goOnline();
      const READ = ['requests_feed', 'requests_get', 'request_chat_open', 'request_chat_unread'];
      ok(await until(() => READ.every((n) => asked(n) > 0)), 'после связи не перечитано');
      eq('пока ответов нет', [seen(), requestCard.request?.id, spinners()], [before.seen, 50, []]);
      eq('чат при перечитывании', [requestThread.phase, ui.seen('Composer').length], ['ready', 1]);
      S.hold = null;
      await release();
      ok(await until(() => ids()[0] === 50), `новое не поднялось: ${ids().slice(0, 4)}`);
      ok(await until(() => requestCard.request.status === 'in_progress'), 'карточка не перечитана');
      ok(await until(() => requestThread.events.length === 2), 'события чата не перечитаны');
      // Открытый чат в счётчике вкладки не считается: остаётся заявка 10.
      ok(await until(() => pill() === '1'), `счётчик вкладки: «${pill()}»`);
      eq('длина списка', ids().length, before.count);
      // Ушедшая наверх заявка своё место на экране освобождает, остальные стоят, где стояли.
      const moved = [10, 50];
      const kept = before.seen.filter(([id]) => !moved.includes(id));
      const after = new Map(seen());
      eq(
        'видимые строки на месте',
        kept.slice(1, -2).filter(([id, top]) => Math.abs((after.get(id) ?? 1e6) - top) > PITCH),
        [],
      );
      eq('выбор', [requestsNav.requestId, nav.currentTab()], [50, 'requests']);
      eq(
        'черновик и лента',
        [bodyPlain(chatDrafts.editorValue), requestThread.summary?.id === summary.id],
        ['Недописанное', true],
      );

      // Заявку открыли без связи: после неё она загружается сама.
      setTab('info');
      await goOffline();
      nav.openRequest(30);
      ok(await until(() => requestCard.error), 'стенд: ошибки карточки нет');
      await ui.settle();
      ok(squash(card()).includes('Не удалось загрузить заявку.'), squash(card()));
      await goOnline();
      ok(await until(() => requestCard.request?.id === 30), 'карточка не загрузилась после связи');
      await ui.settle();
      ok(!squash(card()).includes('Не удалось'), `ошибка осталась: ${squash(card())}`);

      // Находки тоже устаревают за время обрыва.
      await search('заявка 7');
      const hits = foundRequests();
      await goOffline();
      add(700);
      await askedAgain('находки', ['requests_search', 'request_chat_search'], goOnline);
      ok(
        await until(() => foundRequests()?.includes(700)),
        `новой находки нет: ${foundRequests()}`,
      );
      eq(
        'прежние находки',
        hits.filter((id) => !foundRequests().includes(id)),
        [],
      );
    },
  );

  /** Всё, что может говорить о заявке `id`. */
  const traces = (id) => ({
    row: requestsFeed.items.some((r) => r.request.id === id),
    card: requestCard.id === id || requestsNav.requestId === id,
    chat: requestThread.requestId === id || chatMessages.conversationId === 7000 + id,
    notify: cards().includes(id),
    unread: unreadStore.byRequest[id] !== undefined,
    found: requestSearch.requests.items.some((h) => h.row.request.id === id),
    said: foundMessages().includes(id),
  });
  const every = (value) => Object.fromEntries(Object.keys(traces(0)).map((k) => [k, value]));
  /** Заявка `id` видна во всех частях вкладки сразу. */
  const showEverywhere = async (id) => {
    await openCard(id, 'chat');
    // Открытая заявка свою карточку снимает (IN-B2): рядом они живут, только пока Link без фокуса.
    await focusWindow(false);
    await notifyAbout(id);
    await search('заявка');
    ok(await until(() => Object.values(traces(id)).every(Boolean)), 'стенд: заявка видна не везде');
    eq('стенд: заявка везде', traces(id), every(true));
  };
  const vanished = async (what, id) => {
    const clean = () => !Object.values(traces(id)).some(Boolean);
    await until(clean);
    await ui.settle();
    eq(what, traces(id), every(false));
    eq(`${what}: чата нет на экране`, ui.seen('Composer').length, 0);
    ok(!squash(panel()).includes(`№${id}`), `${what}: номер остался на экране`);
  };
  /** Ответ поиска, собранный раньше, доходит после того, как заявки не стало. */
  const lateSearch = async (what, id, act) => {
    const release = holdAll(['requests_search', 'request_chat_search']);
    const was = asked('requests_search');
    await typeQuery('заявк');
    ok(await until(() => asked('requests_search') > was), 'стенд: поиск не ушёл');
    S.hold = null;
    await act();
    await release();
    await until(() => !requestSearch.requests.loading && !requestSearch.messages.loading);
    await pause(250);
    await ui.settle();
    const { found, said } = traces(id);
    eq(`${what}: поздний ответ поиска`, [found, said], [false, false]);
  };

  await guard(
    'LL3',
    () => {
      S.roles[1] = 'employee';
      for (const id of [1, 2, 3, 4]) add(id, { members: [1] });
      say(2);
    },
    async () => {
      await showEverywhere(3);
      chatToasts.items.length = 0;
      const lose = async (id) => {
        S.requests.get(id).members = [];
        await send(access());
      };
      await lose(3);
      await vanished('доступ отобран', 3);
      eq('по событию тоста нет', toasts(), []);
      eq(
        'остальные на месте',
        [requestsFeed.items.length, foundRequests(), foundMessages()],
        [3, [2, 4, 1], [2]],
      );
      ok(squash(card()).includes('Выберите заявку'), `карточка: ${squash(card())}`);
      await lateSearch('доступ отобран', 4, () => lose(4));
      await vanished('отобрана не открытая', 4);
    },
  );

  await guard(
    'LL4',
    () => {
      many(5);
      say(2);
    },
    async () => {
      const remove = async (id, told = true) => {
        S.requests.delete(id);
        if (told) await send({ type: 'request_removed', requestId: id });
      };
      await showEverywhere(3);
      chatToasts.items.length = 0;
      await remove(3);
      await vanished('удалена', 3);
      eq('по событию тоста нет', toasts(), []);
      eq('остальные на месте', [requestsFeed.items.length, foundMessages()], [4, [2]]);

      await showEverywhere(4);
      chatToasts.items.length = 0;
      await goOffline();
      await remove(4, false);
      await goOnline();
      await vanished('удалена во время обрыва', 4);
      eq('после обрыва тоста нет', toasts(), []);
      await lateSearch('удалена', 5, () => remove(5));
    },
  );

  const HANDLING = 'Обработка заявки пока в Trackly';
  await guard(
    'LL5',
    () => {
      many(3);
      add(4, { by: 1 });
      say(2);
      say(4);
    },
    async () => {
      const newRows = () => ui.seen('LkModal').some((p) => p.title === 'Настройки' && p.open);
      const settings = () =>
        nodes()
          .filter((n) => n.attrs?.get('role') === 'switch')
          .map((n) => n.getAttribute('aria-label'));
      ui.one('AccountMenu').onsettings();
      ok(await until(newRows), 'стенд: «Настройки» не открылись');
      await app.click('Уведомления');
      ok(settings().includes('Новые заявки'), `стенд: ${settings()}`);

      await showEverywhere(3);
      const down = async () => {
        S.roles[1] = 'employee';
        await send(access());
      };
      await openCard(4, 'info');
      ok(squash(card()).includes(HANDLING), 'стенд: строки D-24 нет');
      await openCard(3, 'info');
      await down();
      await vanished('роль понижена', 3);
      ok(await until(() => requestsFeed.items.length === 1), 'чужие заявки остались в списке');
      await ui.settle();
      eq('свои остались', [ids(), foundRequests(), foundMessages()], [[4], [4], [4]]);
      eq('счётчики', Object.keys(unreadStore.byRequest), ['4']);
      ok(!settings().includes('Новые заявки'), '«Новые заявки» остались в «Настройках»');
      ok(settings().includes('Смена статуса'), `поводы заявок пропали: ${settings()}`);
      await openCard(4, 'info');
      ok(!squash(card()).includes(HANDLING), 'строка D-24 осталась');
    },
  );

  await guard(
    'LL6',
    () => {
      many(3, () => ({ by: 1 }));
      add(4, { by: 2 });
      say(2);
      say(3);
    },
    async () => {
      const stores = () => ({
        feed: requestsFeed.items,
        search: requestSearch,
        card: requestCard,
        thread: requestThread,
        notify: getNotifyStack(),
        conversations: chatConversations.list,
        drafts: chatDrafts,
        messages: chatMessages.items ?? chatMessages,
        pending: chatPending.items,
      });
      /** Где осталось чужое. */
      const left = (me) => {
        const word = mark(me);
        const out = Object.entries(stores())
          .filter(([, v]) => JSON.stringify(v).includes(word))
          .map(([k]) => k);
        if (nodes().some((n) => n.childNodes.length === 0 && n.data?.includes?.(word)))
          out.push('экран');
        for (const id of [1, 2, 3]) if (unreadStore.byRequest[id]) out.push(`непрочитанное ${id}`);
        if (requestsNav.requestId !== null) out.push('открытая заявка');
        if (form() !== null) out.push('форма');
        if (modeStore.state === 'on') out.push('режим расследования');
        if (mod.moderation.open) out.push('экран «Модерация»');
        return out;
      };
      const fillAll = async () => {
        await showEverywhere(3);
        await openForm('Текст первого');
        ok(await until(() => modeStore.state === 'on'), 'стенд: режим расследования не включён');
        const { conversations, drafts: d } = stores();
        eq(
          'стенд: у первого всё есть',
          [conversations, d].map((v) => JSON.stringify(v).includes(mark(1))),
          [true, true],
        );
      };
      /** Всё перечитывается, и ни один ответ ещё не пришёл. */
      const inFlight = async () => {
        const release = holdAll();
        void submitButton().onclick();
        mod.openModeration();
        H.calls = [];
        for (const h of [...H.resync]) h();
        await send(changed(2));
        await typeQuery('заявк');
        const NAMES = [
          'requests_feed',
          'requests_get',
          'requests_search',
          'request_chat_open',
          'request_chat_unread',
          'im_list',
        ];
        const all = () => NAMES.every((n) => asked(n) > 0);
        ok(await until(all), `стенд: в пути не всё: ${NAMES.filter((n) => asked(n) === 0)}`);
        S.hold = null;
        return release;
      };
      for (const [how, away] of [
        ['выход', () => setState(loggedOut)],
        ['смена сразу', async () => {}],
      ]) {
        await fillAll();
        const lateFirst = await inFlight();
        await away();
        if (how === 'выход') {
          await lateFirst();
          eq('выход: поздние ответы никому', left(1), []);
        }
        // Следующий вошёл, а его ответов ещё нет: на экране не должно быть и прежних.
        const answerSecond = holdAll();
        await setState(connected(2));
        eq(`${how}: до ответов второму`, left(1), []);
        await lateFirst();
        eq(`${how}: поздние ответы первому`, left(1), []);
        S.hold = null;
        await answerSecond();
        ok(
          await until(() => requestsFeed.items.length === 1 && chatConversations.list.length === 1),
          `${how}: у второго не загрузилось своё`,
        );
        ok(await until(() => chatDrafts.loaded), `${how}: черновики второго не загружены`);
        await ui.settle();
        eq(`${how}: второй видит своё`, [requestsFeed.items[0].request.id, left(1)], [4, []]);
        eq(`${how}: беседа второго`, chatConversations.list[0].id, 42);
        eq(`${how}: экран`, nav.currentTab(), 'chat');
        eq(`${how}: чужих тостов нет`, toasts(), []);
        // Вернулся первый: стенд для второй части.
        S.requests.delete(5001);
        await setState(loggedOut);
        await setState(connected(1));
        ok(await until(() => requestsFeed.items.length >= 3), 'стенд: первый не вернулся');
        S.requests.get(3).read = S.requests.get(3).messages.length;
        nav.showTab('requests');
        await until(() => unreadStore.loaded);
        await pause(200);
        await ui.settle();
      }
    },
  );

  const FAILED = 'Не удалось загрузить заявки.';
  for (const old of ['404', 'html'])
    await guard(
      'LL7',
      () => {
        many(3);
        S.old = old;
        S.chatUnread = 2;
      },
      async () => {
        ok(await until(() => requestsFeed.error), `${old}: ошибки нет`);
        await ui.settle();
        ok(squash(list()).includes(FAILED), `${old}: на экране «${squash(list())}»`);
        ok(!squash(list()).includes('заявок нет'), `${old}: пустой список вместо ошибки`);
        await askedAgain(`${old}: «Повторить»`, ['requests_feed'], () => app.click('Повторить'));
        ok(await until(() => requestsFeed.error), `${old}: вторая ошибка не показана`);
        eq(`${old}: тосты`, toasts(), []);

        nav.showTab('chat');
        await ui.settle();
        const { chatHidden, suspended } = ui.one('ChatShell');
        eq(`${old}: «Чат» открыт`, [chatHidden, suspended], [false, false]);
        eq(`${old}: беседы`, chatConversations.list.length, 1);
        eq(`${old}: трей`, H.tray.at(-1), 1);
        // Обрыв: догонка бесед не ждёт заявок, которых у сервера нет.
        await goOffline();
        S.chatMessage = true;
        await goOnline();
        ok(await until(() => cards().includes('summary')), `${old}: сводки бесед нет: ${cards()}`);

        nav.showTab('requests');
        S.old = null;
        ok(await until(() => requestsFeed.error), `${old}: после обрыва ошибки нет`);
        await ui.settle();
        await app.click('Повторить');
        ok(await until(() => ids().length === 3), `${old}: после обновления сервера списка нет`);
      },
      { waitFeed: false },
    );

  await guard(
    'LL8',
    () => {
      many(3, () => ({ by: 1 }));
      S.migrated = false;
    },
    async () => {
      eq('список', ids(), [3, 2, 1]);
      await openCard(2, 'info');
      eq('заглушать нечего', disabled([ACTIONS[1]], card()), [`нет «${ACTIONS[1]}»`]);
      setTab('chat');
      ok(await until(() => requestThread.phase === 'not_migrated'), requestThread.phase);
      await ui.settle();
      eq('ленты нет', ui.seen('Composer').length, 0);
      ok(!squash(card()).includes('Не удалось'), `чат: ${squash(card())}`);
      await search('заявка 3');
      eq('поиск', [foundRequests(), requestSearch.messages.hidden], [[3], true]);
      setTab('info');
      await openForm('Нужен доступ');
      void submitButton().onclick();
      ok(await until(() => requestCard.request?.id === 5001), 'поданная заявка не открылась');
      ok(await until(() => ids()[0] === 5001), `её нет в списке: ${ids()}`);
      eq('окно закрылось', form(), null);
    },
  );

  await guard(
    'LL9',
    () => many(1000),
    async () => {
      const feedCalls = () => H.calls.filter(([n, a]) => n === 'requests_feed' && !a.requestIds);
      const unique = () => new Set(ids()).size;
      eq('первая порция', ids().length, 50);
      let turns = 0;
      while (requestsFeed.hasMore && turns++ < 40) {
        const n = ids().length;
        await scrollTo(1e9);
        // Заявка из ещё не загруженного хвоста поднимается наверх, пока грузится порция.
        if (turns % 5 === 0) {
          for (const id of [10 + turns, 990 - turns]) {
            say(id);
            await send(changed(id));
            ok(await until(() => ids()[0] === id), `№${id} не поднялась`);
          }
        }
        ok(await until(() => ids().length > n), `порция ${turns} не пришла: ${n}`);
        await until(() => !requestsFeed.loadingMore);
      }
      eq('все и без повторов', [ids().length, unique()], [1000, 1000]);
      ok(
        feedCalls().every(([, a]) => a.limit >= 1 && a.limit <= 50),
        'порция больше 50',
      );
      ok(feedCalls().length <= 24, `запросов ${feedCalls().length}`);

      await scrollTo(30_000);
      const before = seen();
      H.calls = [];
      await goOffline();
      await goOnline();
      ok(await until(() => feedCalls().length >= 20), `перечитано порций: ${feedCalls().length}`);
      await pause(100);
      await ui.settle();
      eq('после обрыва', [ids().length, unique(), feedCalls().length], [1000, 1000, 20]);
      eq('место прежнее', seen(), before);
      setFeedGroup('closed');
      ok(await until(() => requestsFeed.loaded && ids().length === 0), 'фильтр не сменился');
    },
  );
  return bad;
}

const RESYNC_CARD = '    onWsResync(reload),\n';
const MUTANTS = [
  ['отмена доступна без связи', INFO, 'disabled={offline}', 'disabled={false}', 'LL1'],
  ['заглушение доступно без связи', MUTE, 'disabled={offline}', 'disabled={false}', 'LL1'],
  [
    'сорвавшееся чтение стирает карточку',
    CARD_STORE,
    'else if (first) requestCard.error = true;',
    'else { requestCard.request = null; requestCard.error = true; }',
    'LL1',
  ],
  [
    'сорвавшееся чтение стирает список',
    FEED,
    '    // Остаются отмеченными: перечитает следующее событие или ресинк.\n',
    '    requestsFeed.items = [];\n',
    'LL1',
  ],
  ['форма отправляется без связи', CREATE, 'if (sending || offline) return;', '', 'LL1'],
  ['список не перечитан', FEED, ', onWsResync(() => void refreshFeed())', '', 'LL2'],
  [
    'список перечитан с индикатором',
    FEED,
    'return requestsFeed.loaded ? readAll() : readFirst();',
    'return readFirst();',
    'LL2',
  ],
  ['карточка не перечитана', CARD_STORE, RESYNC_CARD, '', 'LL2'],
  ['чат не перечитан', THREAD_STORE, ', onWsResync(() => void reloadSummary())', '', 'LL2'],
  ['место в списке потеряно', SIDEBAR, 'el.offsetTop - anchor.top', '0', 'LL2'],
  [
    'карточка не знает об отобранном доступе',
    CARD_STORE,
    '        reloadSelected: mark,\n',
    '        reloadSelected: () => {},\n',
    'LL3',
  ],
  [
    'список не знает об отобранном доступе',
    FEED,
    '      dirtyAll = true;\n      schedule();\n',
    '',
    'LL3',
  ],
  [
    'уведомление не знает об отобранном доступе',
    NOTIFY,
    "    case 'access_changed':\n      reconcileAll();\n",
    '',
    'LL3',
  ],
  ['счётчик не знает об отобранном доступе', UNREAD, "      case 'access_changed':\n", '', 'LL3'],
  [
    'карточка удалённой открыта',
    CARD_STORE,
    '        close,\n      });',
    '        close: () => {},\n      });',
    'LL4',
  ],
  ['строка удалённой', FEED, '      drop(ev.requestId);\n', '', 'LL4'],
  ['уведомление об удалённой после обрыва', NOTIFY, '      onWsResync(reconcileAll),\n', '', 'LL4'],
  [
    'роль берётся только из первого ответа',
    FEED,
    '  requestsFeed.role = page.role;',
    '  if (!requestsFeed.loaded) requestsFeed.role = page.role;',
    'LL5',
  ],
  [
    'строка D-24 у Сотрудника',
    INFO,
    "requestsFeed.role !== 'employee' && isActiveStatus(request.status)",
    'isActiveStatus(request.status)',
    'LL5',
  ],
  ['«Новые заявки» у Сотрудника', REASONS, ', staff: true }', ' }', 'LL5'],
  [
    'поздний ответ ленты',
    FEED,
    'export function resetRequestsFeed(): void {\n  clearList();',
    'export function resetRequestsFeed(): void {\n  requestsFeed.items = [];',
    'LL6',
  ],
  [
    'поздняя карточка',
    CARD_STORE,
    '    if (mine !== last.request) return;\n    requestCard.request = dto;',
    '    requestCard.request = dto;',
    'LL6',
  ],
  ['App никого не забывает', APP, '        resetUserData();\n', '', 'LL6'],
  ['сторы чата не сброшены', BOOT, '  resetUserScoped();\n', '', 'LL6'],
  [
    'у следующего ничего не загружается',
    BOOT,
    '  if (refs > 0 && linkUserId() !== null) start();\n',
    '',
    'LL6',
  ],
  ['находки после обрыва', FOUND, '    onWsResync(rereadHits),\n', '', 'LL2'],
  [
    'находки не знают об отобранном доступе',
    FOUND,
    "      if (ev.type === 'access_changed') rereadHits();\n",
    '',
    'LL3',
  ],
  ['находки удалённой', FOUND, '      sections.requests.dropRemoved();\n', '', 'LL4'],
  ['поздний ответ возвращает удалённую', FOUND, ' && alive(item)', '', 'LL4'],
  [
    'ошибка первой загрузки молчит',
    FEED,
    '    requestsFeed.error = true;\n',
    '    requestsFeed.loaded = true;\n',
    'LL7',
  ],
  ['заглушение до переноса', MUTE, 'unreadStore.migrated &&\n      !(', '!(false && ', 'LL8'],
  ['до переноса ищем и сообщения', FOUND, '&& !notMigrated()', '', 'LL8'],
  [
    'порция заменяет прежние',
    FEED,
    '    const rows = byId();\n    merge(rows, page.items);',
    '    const rows = new Map();\n    merge(rows, page.items);',
    'LL9',
  ],
  [
    'перечитывание укорачивает список',
    FEED,
    'const want = Math.max(PAGE, requestsFeed.items.length);',
    'const want = PAGE;',
    'LL9',
  ],
].map(([name, file, from, to, expect]) => ({ name, file, from, to, expect }));

await gateMain({
  tag: TAG,
  scriptUrl: import.meta.url,
  mutants: MUTANTS,
  runCases,
  workers: 6,
});
