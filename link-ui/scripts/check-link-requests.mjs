#!/usr/bin/env node
// [check-link-requests] Вкладка «Заявки» в Link (Фаза 57; D-04, D-15, DSN-15, T-57-18-01, T-57-18-03).
//
// Исполняются НАСТОЯЩИЕ App, ChatView, RequestsView, ModerationScreen, навигация, запуск сторов и
// сторы @trackly/requests. Заглушены Tauri, сокет, ответы сервера и остальные компоненты.
//
//   [LR1] обе вкладки смонтированы всегда и не пересоздаются, на экране ровно одна; прячет их hidden с
//         правилом CSS; роли, связи и клавиши вкладок; ChatShell знает, что он скрыт и что лента нужна
//         чату заявки;
//   [LR2] навигация: без вкладки - последняя открытая, с вкладкой - названная, повторный переход к
//         тому же сообщению заметен; возврат из «Модерации» - туда, откуда пришли; своя беседа и
//         уведомление ведут на «Чат»;
//   [LR3] выход и смена пользователя убирают ленту, находки, непрочитанное, чат и выбранную заявку, а
//         поздние ответы прежнему не возвращают их; следующему его лента загружается;
//   [LR4] роль вложений и хоста заявок приходит с лентой, а не постоянная;
//   [LR5] в link-ui/src нет includeAdRegister и имён маршрутов, закрытых прокси;
//   [LR6] счётчик вкладки: число заявок, «99+», подпись; открытая не считается, только пока её чат на
//         экране активного окна.
// Ограничение: вида, настоящего фокуса и WebView2 здесь нет. Поведение ленты чата при suspended
// держит check-link-two-threads.
//
// Usage: node scripts/check-link-requests.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { installComponents } from '../../ui/scripts/_component-harness.mjs';
import { gateMain, pkgUrl, SRC, srcUrl, until } from '../../ui/scripts/_rune-harness.mjs';

const TAG = '[check-link-requests]';
const LINK = '../../link-ui/src/';
const REQ = '../../packages/requests/src/';
const APP = LINK + 'App.svelte';
const VIEW = LINK + 'components/ChatView.svelte';
const REQUESTS = LINK + 'components/requests/RequestsView.svelte';
const SCREEN = LINK + 'components/moderation/ModerationScreen.svelte';
const NAV = LINK + 'lib/requestsNav.svelte.ts';
const BOOT = LINK + 'lib/chatBoot.svelte.ts';
const HOST = LINK + 'lib/requestsHost.ts';
const CHAT_HOST = LINK + 'lib/chatHost.ts';
const MODERATION = LINK + 'lib/moderation.svelte.ts';
const UNREAD = REQ + 'chat/unreadStore.svelte.ts';
const REPO = path.resolve(SRC, '..', '..');
const PROXY = path.join(REPO, 'crates/link-app/src/api_proxy.rs');
const abs = (rel) => path.join(SRC, rel);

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

/** Имена маршрутов из REQUESTS_CLOSED прокси. */
function closedRoutes() {
  const src = fs.readFileSync(PROXY, 'utf8');
  const list = /pub const REQUESTS_CLOSED: &\[&str\] = &\[([^\]]*)\]/.exec(src)?.[1] ?? '';
  return [...list.matchAll(/"([a-z_]+)"/g)].map((m) => m[1]);
}

/** Исходники Link без комментариев; порча мутанта применяется и к ним. */
function linkSources(overrides) {
  const out = [];
  const walk = (dir) => {
    for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
      const p = path.join(dir, e.name);
      if (e.isDirectory()) walk(p);
      else if (/\.(svelte|ts)$/.test(e.name)) {
        let src = fs.readFileSync(p, 'utf8');
        for (const [from, to] of overrides[p] ?? []) src = src.replace(from, () => to);
        out.push([
          path.relative(REPO, p),
          src.replace(/<!--[\s\S]*?-->|\/\*[\s\S]*?\*\/|(^|\s)\/\/[^\n]*/g, '$1'),
        ]);
      }
    }
  };
  walk(abs(LINK));
  return out;
}

async function runCases(overrides) {
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const ok = (code, cond, msg) => {
    if (!cond) bad.push(`[${code}] ${msg}`);
  };

  const user = (id) => ({
    id,
    display_name: `Иванов И.И. ${id}`,
    login: `u${id}`,
    can_moderate: true,
  });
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
    user: user(id),
    method: 'password',
    server: 's',
  });
  const loggedOut = {
    kind: 'needs_login',
    reason: null,
    can_retry_sso: false,
    after_logout: true,
    server: 's',
  };

  // Сервер: у каждого пользователя своя роль, лента, непрочитанное и находки.
  const S = { me: 1, unread: [], hold: null };
  const H = { ws: new Set(), resync: new Set(), native: new Map(), calls: [] };
  globalThis.__h = H;
  const row = (id) => ({
    request: { id, requestType: 'repair', status: 'open' },
    activityAtUtc: 1000 + id,
    last: null,
    unread: 0,
    mentions: 0,
    reactions: 0,
    muted: false,
    involved: true,
    draft: null,
  });
  const hit = (id) => ({
    row: row(id),
    field: 'description',
    snippet: 'картридж',
    matchStart: 0,
    matchLen: 8,
  });
  const unreadRow = (requestId, count = 3) => ({
    requestId,
    count,
    requestType: 'repair',
    involved: true,
    mentions: 0,
    reactions: 0,
    lastSeq: count,
    lastAuditId: 1,
  });
  const reply = {
    requests_feed: (me) => ({
      items: [row(me * 100)],
      nextCursor: null,
      role: me === 1 ? 'admin' : 'employee',
      migrated: true,
    }),
    request_chat_unread: () => ({
      migrated: true,
      maxAuditId: 5,
      items: S.unread,
      mutedRequestIds: [],
    }),
    requests_search: (me) => ({ items: [hit(me * 100)], nextCursor: null }),
  };
  H.invoke = async (cmd, args) => {
    if (cmd === 'link_get_state') return event(connected(S.me));
    if (cmd !== 'link_api') return null;
    const { name } = args;
    H.calls.push(name);
    // Ответ собран для того, кто спросил, даже если придёт позже.
    const answer = reply[name]?.(S.me) ?? {};
    if (S.hold?.names.includes(name)) await S.hold.wait;
    return answer;
  };

  const ui = await installComponents({
    real: [APP, VIEW, REQUESTS, SCREEN].map(abs),
    stubs: STUBS,
    overrides,
    roots: [path.resolve(abs(LINK))],
  });
  globalThis.window.__TAURI_INTERNALS__ = {};
  const doc = globalThis.document;
  const nodes = (n = doc.body) => [n, ...n.childNodes.flatMap((x) => nodes(x))];
  const byId = (id) => nodes().find((n) => n.attrs?.get('id') === id);
  globalThis.HTMLElement.prototype.querySelector = function (sel) {
    if (sel !== '[aria-selected="true"]') return null;
    return nodes(this).find((n) => n.attrs?.get('aria-selected') === 'true') ?? null;
  };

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

  const nav = await import(srcUrl(NAV));
  const mod = await import(srcUrl(MODERATION));
  const { requestsNav } = nav;
  const { tabStore, setTab } = await import(pkgUrl('requests', 'chat/tabStore.svelte.ts'));
  const { unreadStore } = await import(pkgUrl('requests', 'chat/unreadStore.svelte.ts'));
  const { requestsFeed, setFeedGroup } = await import(pkgUrl('requests', 'feed.svelte.ts'));
  const search = await import(pkgUrl('requests', 'search.svelte.ts'));
  const thread = await import(pkgUrl('requests', 'chat/requestThreadStore.svelte.ts'));
  const { getRequestsHost } = await import(pkgUrl('requests', 'host.ts'));
  const { currentUser } = await import(pkgUrl('attachments', 'host.ts'));

  /** Событие по цепочке от узла к window, как в браузере. */
  const fire = async (el, type, props = {}) => {
    const chain = [];
    for (let x = el; x; x = x.parentNode) chain.push(x);
    if (el !== globalThis.window) chain.push(doc, globalThis.window);
    const e = {
      type,
      target: el,
      cancelBubble: false,
      defaultPrevented: false,
      composedPath: () => chain,
      preventDefault() {
        this.defaultPrevented = true;
      },
      stopPropagation() {
        this.cancelBubble = true;
      },
      ...props,
    };
    for (const [capture, list] of [
      [true, [...chain].reverse()],
      [false, chain],
    ])
      for (const node of list) {
        if (e.cancelBubble) break;
        Object.defineProperty(e, 'currentTarget', { configurable: true, value: node });
        node.fire(e, capture);
      }
    await ui.settle();
    return e;
  };
  const setState = async (state) => {
    if (state.kind === 'connected') S.me = state.user.id;
    for (const fn of H.native.get('link-event') ?? []) fn({ payload: event(state) });
    await ui.settle();
  };

  const NAMES = ['chat', 'requests'];
  const tabEl = (name) => byId(`link-tab-${name}`);
  const panel = (name) => byId(`link-panel-${name}`);
  const onScreen = () => NAMES.filter((n) => !panel(n).hidden);
  const selected = () => NAMES.filter((n) => tabEl(n).getAttribute('aria-selected') === 'true');
  const stops = () => NAMES.filter((n) => tabEl(n).getAttribute('tabindex') === '0');
  const shell = () => {
    const { chatHidden, suspended } = ui.one('ChatShell');
    return [chatHidden, suspended];
  };
  const label = (name) => tabEl(name).getAttribute('aria-label');
  const pill = () => tabEl('requests').textContent.replace('Заявки', '').trim();

  const app = await ui.open(abs(APP));
  const loaded = (id) => until(() => requestsFeed.items[0]?.request.id === id * 100);

  const guard = async (code, f) => {
    try {
      S.hold = null;
      S.unread = [];
      doc.visibilityState = 'visible';
      doc.hasFocus = () => true;
      mod.leaveModeration();
      await setState(loggedOut);
      setTab('info');
      await setState(connected(1));
      if (!(await loaded(1))) throw new Error('лента не загрузилась');
      await until(() => unreadStore.loaded);
      await ui.settle();
      H.calls = [];
      await f();
    } catch (e) {
      bad.push(`[${code}] кейс бросил ${e && e.stack ? e.stack : e}`);
    }
  };

  await guard('LR1', async () => {
    eq('LR1', 'вход', [onScreen(), selected(), stops()], [['chat'], ['chat'], ['chat']]);
    for (const n of NAMES) {
      const [t, p] = [tabEl(n), panel(n)];
      eq(
        'LR1',
        `связи «${n}»`,
        [t.getAttribute('role'), t.getAttribute('aria-controls'), p.getAttribute('role')],
        ['tab', `link-panel-${n}`, 'tabpanel'],
      );
      eq('LR1', `подпись панели «${n}»`, p.getAttribute('aria-labelledby'), `link-tab-${n}`);
    }
    eq('LR1', 'ChatShell на «Чате»', shell(), [false, false]);
    const list = panel('requests').childNodes.find((n) => n.nodeType === 1);
    const chat = ui.seen('ChatShell')[0];
    ok('LR1', list !== undefined, 'RequestsView не смонтирован до первого показа');

    await fire(tabEl('requests'), 'click');
    eq(
      'LR1',
      'щелчок',
      [onScreen(), selected(), stops()],
      [['requests'], ['requests'], ['requests']],
    );
    eq('LR1', 'ChatShell под списком заявок', shell(), [true, false]);
    nav.openRequest(7, { tab: 'chat' });
    await ui.settle();
    eq('LR1', 'ChatShell под чатом заявки', shell(), [true, true]);
    mod.openModeration();
    await ui.settle();
    eq('LR1', '«Модерация»', [onScreen(), selected()], [[], []]);
    eq('LR1', 'ChatShell под «Модерацией»', shell(), [true, false]);
    await fire(tabEl('chat'), 'click');
    eq('LR1', 'обратно', [onScreen(), selected(), shell()], [['chat'], ['chat'], [false, false]]);
    ok('LR1', panel('requests').childNodes.includes(list), 'RequestsView пересоздан');
    ok('LR1', ui.seen('ChatShell')[0] === chat, 'ChatShell пересоздан');

    for (const [key, want] of [
      ['ArrowRight', 'requests'],
      ['ArrowRight', 'chat'],
      ['ArrowLeft', 'requests'],
      ['Home', 'chat'],
      ['End', 'requests'],
    ]) {
      const e = await fire(tabEl(selected()[0]), 'keydown', { key });
      eq('LR1', key, [selected(), e.defaultPrevented], [[want], true]);
      ok('LR1', doc.activeElement === tabEl(want), `${key}: фокус не на вкладке «${want}»`);
    }
    const e = await fire(tabEl('requests'), 'keydown', { key: 'Tab' });
    eq('LR1', 'чужая клавиша', [selected(), e.defaultPrevented], [['requests'], false]);

    const css = linkSources(overrides).find(([f]) => f.endsWith('src/App.svelte'))[1];
    ok(
      'LR1',
      /\.pane \{[^}]*&\[hidden\]\s*\{\s*display: none;/.test(css) &&
        nodes().filter((n) => n.className === 'pane').length === 2,
      'скрытая вкладка остаётся на экране: нет .pane[hidden] { display: none }',
    );
  });

  await guard('LR2', async () => {
    const at = () => [requestsNav.requestId, tabStore.active, selected()[0]];
    setTab('chat');
    nav.openRequest(7);
    await ui.settle();
    eq('LR2', 'без вкладки', at(), [7, 'chat', 'requests']);
    eq('LR2', 'без места', requestsNav.jump, null);
    nav.openRequest(8, { tab: 'info' });
    nav.openRequest(9);
    await ui.settle();
    eq('LR2', 'названная вкладка стала последней', at(), [9, 'info', 'requests']);
    getRequestsHost().openRequest(9, 'chat', 12);
    await ui.settle();
    eq('LR2', 'место из хоста', [...at(), requestsNav.jump.seq], [9, 'chat', 'requests', 12]);
    const { n } = requestsNav.jump;
    getRequestsHost().openRequest(9, 'chat', 12);
    ok('LR2', requestsNav.jump.n !== n, 'повторный переход к тому же сообщению незаметен');
    setTab('info');
    nav.openRequest(9, { auditId: 3 });
    eq('LR2', 'к событию', [tabStore.active, requestsNav.jump.auditId], ['chat', 3]);
    eq('LR2', 'чат заявки виден', nav.requestThreadVisible(), true);
    setTab('info');
    eq('LR2', 'на «Информации» чата не видно', nav.requestThreadVisible(), false);
    setTab('chat');
    nav.closeRequest();
    eq('LR2', 'закрыта', [requestsNav.requestId, requestsNav.jump], [null, null]);
    eq('LR2', 'без заявки чата нет', nav.requestThreadVisible(), false);

    nav.openRequest(9);
    for (const [from, back] of [
      ['requests', 'К заявкам'],
      ['chat', 'К чату'],
    ]) {
      nav.showTab(from);
      mod.openModeration();
      await ui.settle();
      eq('LR2', 'на «Модерации»', [nav.currentTab(), nav.requestThreadVisible()], [null, false]);
      await app.click(back);
      eq('LR2', `«${back}»`, [selected(), mod.moderation.open], [[from], false]);
    }
    // ChatShell здесь заглушка: вместо его openById беседу принимает стенд.
    const opened = [];
    const off = mod.setConversationOpener((id) => opened.push([id, nav.currentTab()]));
    for (const [name, go] of [
      ['своя беседа', () => mod.openOwnConversation(5)],
      [
        'тост беседы',
        () => ui.one('NotifyToastHost').onOpen({ kind: 'message', convId: 5, key: 'k' }),
      ],
      [
        'тост-сводка',
        () => ui.one('NotifyToastHost').onOpen({ kind: 'summary', convId: null, key: 'k' }),
      ],
      ['действие тоста чата', () => ui.one('ChatShell').onreveal()],
    ]) {
      nav.showTab('requests');
      mod.openModeration();
      go();
      await ui.settle();
      eq('LR2', name, [selected(), mod.moderation.open], [['chat'], false]);
    }
    off();
    eq('LR2', 'беседу открывают на «Чате»', opened, [
      [5, 'chat'],
      [5, 'chat'],
    ]);
    nav.showTab('requests');
    mod.openModeration();
    nav.openRequest(9);
    await ui.settle();
    eq('LR2', 'заявка с «Модерации»', [selected(), mod.moderation.open], [['requests'], false]);
  });

  await guard('LR3', async () => {
    const seen = () => ({
      rows: requestsFeed.items.map((r) => r.request.id),
      unread: Object.keys(unreadStore.byRequest),
      group: requestsFeed.group,
      query: requestSearchState(),
      open: [requestsNav.requestId, requestsNav.jump, thread.requestThread.requestId],
      tab: requestsNav.tab,
    });
    const requestSearchState = () => [
      search.requestSearch.query,
      search.requestSearch.requests.items.length,
    ];
    const CLEAN = { group: 'active', query: ['', 0], open: [null, null, null], tab: 'chat' };
    const fill = async () => {
      S.unread = [unreadRow(100)];
      for (const h of H.ws) h({ type: 'request_chat_state', requestId: 100, scope: 'read' });
      setFeedGroup('all');
      search.searchRequests('картридж');
      nav.openRequest(100, { tab: 'chat', seq: 3 });
      thread.openRequestThread(100);
      const full = await until(
        () =>
          unreadStore.byRequest[100] !== undefined &&
          search.requestSearch.requests.items.length > 0 &&
          requestsFeed.items.length > 0,
      );
      ok('LR3', full, `стенд не наполнил сторы: ${JSON.stringify(seen())}`);
      S.unread = [];
    };

    /** Просит всё заново и держит ответы, собранные для прежнего пользователя. */
    const holdAnswers = async () => {
      let release;
      S.unread = [unreadRow(100)];
      S.hold = {
        names: ['requests_feed', 'request_chat_unread', 'requests_search'],
        wait: new Promise((done) => (release = done)),
      };
      H.calls = [];
      for (const h of H.resync) h();
      search.searchRequests('тонер');
      const asked = await until(() => S.hold.names.every((n) => H.calls.includes(n)));
      ok('LR3', asked, `стенд: ответов в пути не хватает: ${H.calls}`);
      S.hold = null;
      S.unread = [];
      H.calls = [];
      return release;
    };

    await fill();
    let release = await holdAnswers();
    await setState(loggedOut);
    eq('LR3', 'после выхода', seen(), { rows: [], unread: [], ...CLEAN });
    release();
    await ui.settle();
    eq('LR3', 'поздний ответ после выхода', seen(), { rows: [], unread: [], ...CLEAN });
    eq('LR3', 'роль после выхода', requestsFeed.role, 'employee');
    eq(
      'LR3',
      'запросы после выхода',
      H.calls.filter((c) => /^request/.test(c)),
      [],
    );
    eq('LR3', 'подписки после выхода', H.ws.size, 0);
    await setState(connected(2));
    await loaded(2);
    eq('LR3', 'вошёл другой', seen(), { rows: [200], unread: [], ...CLEAN });

    // Состояние «вошёл» сменилось сразу на другого.
    await setState(connected(1));
    await loaded(1);
    await fill();
    release = await holdAnswers();
    await setState(connected(2));
    eq('LR3', 'смена без выхода', { ...seen(), rows: [] }, { rows: [], unread: [], ...CLEAN });
    ok('LR3', await loaded(2), 'лента следующего не загружена');
    release();
    await ui.settle();
    eq('LR3', 'поздний ответ прежнему', seen(), { rows: [200], unread: [], ...CLEAN });
    H.calls = [];
    for (const h of H.ws) h({ type: 'access_changed' });
    await until(() => H.calls.includes('requests_feed') && H.calls.includes('request_chat_unread'));
    eq(
      'LR3',
      'после смены события доходят по одному разу',
      ['requests_feed', 'request_chat_unread'].map((n) => H.calls.filter((c) => c === n).length),
      [1, 1],
    );
  });

  await guard('LR4', async () => {
    const roles = () => [currentUser(), getRequestsHost().role()];
    eq('LR4', 'первый', roles(), [{ id: 1, role: 'admin' }, 'admin']);
    eq('LR4', 'id хоста', getRequestsHost().userId(), 1);
    await setState(connected(2));
    await loaded(2);
    eq('LR4', 'второй', roles(), [{ id: 2, role: 'employee' }, 'employee']);
    getRequestsHost().toast('success', 'Готово');
    getRequestsHost().toast('error', 'Сбой');
    const { chatToasts } = await import(pkgUrl('chat', 'toast.svelte.ts'));
    eq(
      'LR4',
      'тосты',
      chatToasts.items.slice(-2).map((t) => t.kind),
      ['info', 'error'],
    );
  });

  // LR5
  const closed = closedRoutes();
  const files = linkSources(overrides);
  ok('LR5', closed.length >= 20, `в REQUESTS_CLOSED найдено ${closed.length} имён`);
  ok('LR5', files.length > 30, `в link-ui/src найдено ${files.length} файлов`);
  const banned = new RegExp(`\\b(includeAdRegister|${closed.join('|')})\\b`);
  for (const [file, src] of files) {
    const hit = banned.exec(src);
    ok('LR5', hit === null, `${file}: ${hit?.[1]}`);
  }

  await guard('LR6', async () => {
    const show = async (rows) => {
      S.unread = rows;
      for (const h of H.resync) h();
      await until(() => Object.keys(unreadStore.byRequest).length === rows.length);
      await ui.settle();
    };
    eq('LR6', 'пусто', [pill(), label('requests')], ['', 'Заявки']);
    await show([unreadRow(7), unreadRow(8, 5)]);
    // Заявок две, сообщений восемь.
    eq('LR6', 'две заявки', [pill(), label('requests')], ['2', 'Заявки, с непрочитанным: 2']);
    nav.openRequest(7, { tab: 'info' });
    await ui.settle();
    eq('LR6', 'открыта «Информация»', pill(), '2');
    setTab('chat');
    await ui.settle();
    eq('LR6', 'открыт «Чат»', pill(), '1');
    doc.hasFocus = () => false;
    await fire(globalThis.window, 'blur');
    eq('LR6', 'окно без фокуса', pill(), '2');
    doc.hasFocus = () => true;
    await fire(globalThis.window, 'focus');
    eq('LR6', 'фокус вернулся', pill(), '1');
    doc.visibilityState = 'hidden';
    await fire(doc, 'visibilitychange');
    eq('LR6', 'окно скрыто', pill(), '2');
    doc.visibilityState = 'visible';
    await fire(doc, 'visibilitychange');
    nav.showTab('chat');
    await ui.settle();
    eq('LR6', 'ушли на «Чат»', pill(), '2');
    const many = (n) => Array.from({ length: n }, (_, i) => unreadRow(i + 1));
    await show(many(99));
    eq('LR6', '99', pill(), '99');
    await show(many(100));
    eq('LR6', '100', [pill(), label('requests')], ['99+', 'Заявки, с непрочитанным: 100']);
  });

  await app.close();
  return bad;
}

const MUTANTS = [
  {
    name: '«Заявки» монтируются только на своей вкладке',
    file: APP,
    from: '<RequestsView />',
    to: "{#if tabNow === 'requests'}<RequestsView />{/if}",
    expect: 'LR1',
  },
  {
    name: '«Чат» выгружается на «Заявках»',
    file: APP,
    from: '<ChatView onprofile={openProfile} />',
    to: "{#if tabNow === 'chat'}<ChatView onprofile={openProfile} />{/if}",
    expect: 'LR1',
  },
  {
    name: '«Заявки» не прячутся',
    file: APP,
    from: "hidden={tabNow !== 'requests'}",
    to: 'hidden={false}',
    expect: 'LR1',
  },
  {
    name: 'hidden без правила CSS',
    file: APP,
    from: 'display: none;',
    to: 'display: flex;',
    expect: 'LR1',
  },
  {
    name: 'на «Модерации» вкладка выбрана',
    file: NAV,
    from: 'return moderationScreenOpen() ? null : requestsNav.tab;',
    to: 'return requestsNav.tab;',
    expect: 'LR1',
  },
  {
    name: 'две остановки Tab',
    file: APP,
    from: "tabindex={requestsNav.tab === 'requests' ? 0 : -1}",
    to: 'tabindex={0}',
    expect: 'LR1',
  },
  {
    name: 'панель без связи с вкладкой',
    file: APP,
    from: 'aria-labelledby="link-tab-requests"',
    to: '',
    expect: 'LR1',
  },
  {
    name: 'стрелка влево не по кругу',
    file: APP,
    from: '(at - 1 + TABS.length) % TABS.length',
    to: 'Math.max(0, at - 1)',
    expect: 'LR1',
  },
  {
    name: 'End не работает',
    file: APP,
    from: "else if (e.key === 'End') next = TABS.length - 1;",
    to: '',
    expect: 'LR1',
  },
  {
    name: 'фокус остаётся на прежней вкладке',
    file: APP,
    from: `tablist?.querySelector<HTMLButtonElement>('[aria-selected="true"]')?.focus();`,
    to: '',
    expect: 'LR1',
  },
  {
    name: 'ChatShell не знает, что скрыт «Заявками»',
    file: VIEW,
    from: "chatHidden={currentTab() !== 'chat'}",
    to: 'chatHidden={currentTab() === null}',
    expect: 'LR1',
  },
  {
    name: 'лента не отдаётся чату заявки',
    file: VIEW,
    from: 'suspended={requestThreadVisible()}',
    to: '',
    expect: 'LR1',
  },
  {
    name: 'лента отдаётся под «Модерацией»',
    file: NAV,
    from: "currentTab() === 'requests' && requestsNav.requestId",
    to: "requestsNav.tab === 'requests' && requestsNav.requestId",
    expect: 'LR1',
  },
  {
    name: 'лента отдаётся на «Информации»',
    file: NAV,
    from: " && tabStore.active === 'chat'",
    to: '',
    expect: 'LR2',
  },
  {
    name: 'лента отдаётся без открытой заявки',
    file: NAV,
    from: 'requestsNav.requestId !== null && ',
    to: '',
    expect: 'LR2',
  },
  {
    name: 'без вкладки всегда «Информация»',
    file: NAV,
    from: "(toPlace ? 'chat' : undefined)",
    to: "(toPlace ? 'chat' : 'info')",
    expect: 'LR2',
  },
  {
    name: 'названная вкладка не запоминается',
    file: NAV,
    from: 'if (target !== undefined) setTab(target);',
    to: '',
    expect: 'LR2',
  },
  {
    name: 'повторный переход неотличим',
    file: NAV,
    from: 'n: ++jumps',
    to: 'n: jumps',
    expect: 'LR2',
  },
  {
    name: 'событие открывает не «Чат»',
    file: NAV,
    from: 'seq !== undefined || auditId !== undefined',
    to: 'seq !== undefined',
    expect: 'LR2',
  },
  {
    name: 'хост теряет место',
    file: HOST,
    from: 'openRequest(id, { tab, seq })',
    to: 'openRequest(id, { tab })',
    expect: 'LR2',
  },
  {
    name: 'переход не закрывает «Модерацию»',
    file: NAV,
    from: '  leaveModeration();\n',
    to: '',
    expect: 'LR2',
  },
  {
    name: 'возврат подписан всегда «К чату»',
    file: SCREEN,
    from: "requestsNav.tab === 'requests' ? 'К заявкам' : 'К чату'",
    to: "'К чату'",
    expect: 'LR2',
  },
  {
    name: 'возврат всегда на «Чат»',
    file: SCREEN,
    from: 'onclick={leaveModeration}',
    to: "onclick={() => { requestsNav.tab = 'chat'; leaveModeration(); }}",
    expect: 'LR2',
  },
  {
    name: 'своя беседа не включает «Чат»',
    file: MODERATION,
    from: "showTab('chat');",
    to: 'leaveModeration();',
    expect: 'LR2',
  },
  {
    name: 'сводка не ведёт на «Чат»',
    file: APP,
    from: "else showTab('chat');",
    to: '',
    expect: 'LR2',
  },
  {
    name: 'действие тоста не показывает «Чат»',
    file: VIEW,
    from: "onreveal={() => showTab('chat')}",
    to: '',
    expect: 'LR2',
  },
  {
    name: 'App не сбрасывает заявки',
    file: APP,
    from: '        resetRequests();\n',
    to: '',
    expect: 'LR3',
  },
  ...[
    ['лента', 'resetRequestsFeed();'],
    ['находки', 'clearRequestSearch();'],
    ['непрочитанное', 'resetUnread();'],
    ['чат заявки', 'closeRequestThread();'],
    ['выбранная заявка', 'resetRequestsNav();'],
  ].map(([name, call]) => ({
    name: `сброс: остаётся ${name}`,
    file: BOOT,
    from: `  ${call}\n`,
    to: '',
    expect: 'LR3',
  })),
  {
    name: 'после сброса остаётся вкладка «Заявки»',
    file: NAV,
    from: "  closeRequest();\n  requestsNav.tab = 'chat';",
    to: '  closeRequest();',
    expect: 'LR3',
  },
  {
    name: 'у следующего лента не загружается',
    file: BOOT,
    from: '  if (running) startRequests();\n',
    to: '',
    expect: 'LR3',
  },
  {
    name: 'выход оставляет подписки заявок',
    file: BOOT,
    from: '  stopList = null;\n  stopRequests?.();',
    to: '  stopList = null;',
    expect: 'LR3',
  },
  {
    name: 'поздний ответ о непрочитанном',
    file: UNREAD,
    from: 'export function resetUnread(): void {\n  token += 1;',
    to: 'export function resetUnread(): void {',
    expect: 'LR3',
  },
  {
    name: 'роль вложений постоянная',
    file: CHAT_HOST,
    from: 'role: requestsFeed.role }',
    to: "role: 'employee' }",
    expect: 'LR4',
  },
  {
    name: 'роль хоста заявок постоянная',
    file: HOST,
    from: 'role: () => requestsFeed.role',
    to: "role: () => 'employee'",
    expect: 'LR4',
  },
  {
    name: 'ошибка показана как сообщение',
    file: HOST,
    from: "kind === 'error' ? 'error' : 'info'",
    to: "'info'",
    expect: 'LR4',
  },
  {
    name: 'закрытый маршрут',
    file: NAV,
    from: 'let jumps = 0;',
    to: "let jumps = 0;\nexport const LIST = 'requests_list';",
    expect: 'LR5',
  },
  {
    name: 'поиск заявок на регистрацию AD',
    file: NAV,
    from: 'let jumps = 0;',
    to: 'let jumps = 0;\nexport const opts = { includeAdRegister: true };',
    expect: 'LR5',
  },
  {
    name: 'открытая заявка считается',
    file: APP,
    from: 'windowActive && requestThreadVisible() ? requestsNav.requestId : null',
    to: 'null',
    expect: 'LR6',
  },
  {
    name: 'на «Информации» заявка не считается',
    file: APP,
    from: 'windowActive && requestThreadVisible() ?',
    to: 'windowActive ?',
    expect: 'LR6',
  },
  {
    name: 'фокус окна не учтён',
    file: APP,
    from: 'windowActive && requestThreadVisible() ?',
    to: 'requestThreadVisible() ?',
    expect: 'LR6',
  },
  {
    name: 'уход фокуса не замечен',
    file: APP,
    from: '  onblur={syncWindow}\n',
    to: '',
    expect: 'LR6',
  },
  {
    name: 'скрытие окна не замечено',
    file: APP,
    from: '<svelte:document onvisibilitychange={syncWindow} />',
    to: '',
    expect: 'LR6',
  },
  {
    name: '«99+» уже на 99',
    file: APP,
    from: "n > 99 ? '99+'",
    to: "n > 98 ? '99+'",
    expect: 'LR6',
  },
  {
    name: 'подпись без числа',
    file: APP,
    from: '`Заявки, с непрочитанным: ${unreadRequests}`',
    to: "'Заявки'",
    expect: 'LR6',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
