#!/usr/bin/env node
// [check-request-chat-tab] Гейт вкладки «Чат» в карточке заявки (Фаза 56, план 28; RCH-01, RCH-05,
// T-56-28-01).
//
// Исполняет НАСТОЯЩИЕ RequestsPage, RequestDetail, ChatMuteToggle, DetailPanel, Tabs, requestTarget,
// tabStore, unreadStore и requestChatApi. Вместо RequestThread - проба ThreadProbe; заглушены сокет,
// apiCall, роутер, вход и остальные компоненты (_component-harness).
//
//   [L1] ссылка: без seq прежняя, с seq несёт номер; разбор отбрасывает мусор и seq без чата;
//   [J1] номер из ссылки получает только чат своей заявки; повторный переход к тому же сообщению
//        чат видит (между двумя номерами был null); ссылка без номера не переводит;
//   [J2] после ухода с вкладки или к другой заявке прежний переход не повторяется;
//   [K1] смена состояния заявки (событие, своё действие) чат не пересоздаёт, но данные в нём новые;
//   [P1] что получает чат: заявка, ремонт из карточки, isAdmin; у «Регистрации в AD» чата нет;
//   [M1] колокольчика нет до переноса и до ответа; подпись и подсказка в обоих состояниях;
//   [B1] счётчик на вкладке - из unreadStore, открытие вкладки его не меняет.
// Ограничение: вид, высота и фокус проверяются в приложении.
//
// Usage: node scripts/check-request-chat-tab.mjs [--selftest]

import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { installComponents } from './_component-harness.mjs';
import { gateMain, pkgUrl, SRC, srcUrl, UI, until } from './_rune-harness.mjs';

const TAG = '[check-request-chat-tab]';
const REQ = 'features/requests/';
const PAGE = REQ + 'RequestsPage.svelte';
const DETAIL = REQ + 'RequestDetail.svelte';
const MUTE = REQ + 'chat/ChatMuteToggle.svelte';
const TARGET = '../../packages/requests/src/requestTarget.ts';
const OPEN = REQ + 'requestTarget.ts';
const KIT = '../../packages/kit/src/components/';
const PROBE = path.join(UI, 'scripts/fixtures/request-chat-tab/ThreadProbe.svelte');
const abs = (rel) => path.join(SRC, rel);
const REAL = [
  PAGE,
  DETAIL,
  MUTE,
  REQ + 'RequestsMasterDetail.svelte',
  KIT + 'DetailPanel.svelte',
  KIT + 'Tabs.svelte',
];

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }
  export const connectWs = async () => () => {};`,
  '@trackly/transport/client': `export const apiCall = async (n, a) => {
    if (n === 'request_chat_unread') return globalThis.__h.unread;
    return {};
  };`,
  '@trackly/attachments/api': `export const attachments = { history: async () => [] };`,
  '$lib/stores/auth.svelte': `export const authStore = { user: globalThis.__h.user };`,
  'svelte-spa-router': `import { createSubscriber } from 'svelte/reactivity';
  let bump = () => {};
  const subscribe = createSubscriber((update) => { bump = update; });
  let query = '';
  export const router = { get querystring() { subscribe(); return query; } };
  export const push = async (href) => { query = href.split('?')[1] ?? ''; bump(); };`,
  '@trackly/requests/api': `const h = globalThis.__h;
  export const requests = {
    list: async () => ({ items: [...h.requests.values()] }),
    statusCounts: async () => ({}),
    get: (id) => h.get(id),
    getHistory: async () => [],
    transition: async () => ({}),
  };
  export const repairs = { getState: async (id) => h.repair(id) };`,
  './chat/RequestThread.svelte': `export { default } from ${JSON.stringify(pathToFileURL(PROBE).href)};`,
};

const A = 5;
const B = 6;
const AD = 7;

async function runCases(overrides) {
  const request = (id, extra = {}) => ({
    id,
    version: 1,
    requestType: 'repair',
    status: 'in_progress',
    printerDeviceId: 1,
    requestedByUserId: 2,
    requesterName: 'Петров П.П.',
    createdAtUtc: 1000,
    ...extra,
  });
  const H = {
    ws: new Set(),
    resync: new Set(),
    user: { id: 1, login: 'ivanov', fullName: 'Иванов И.И.', role: 'admin' },
    unread: { migrated: true, items: [], mutedRequestIds: [] },
    requests: new Map([
      [A, request(A)],
      [B, request(B, { requestType: 'free_form', printerDeviceId: null })],
      [AD, request(AD, { requestType: 'ad_register', status: 'open' })],
    ]),
    get: async (id) => ({ ...H.requests.get(id) }),
    repair: (id) => ({ requestId: id, moved: false, visits: [], currentPlacePath: 'Склад' }),
    threads: [],
    mounts: 0,
    jumps: [],
    thread(props) {
      H.mounts += 1;
      H.threads.push(props);
      return () => (H.threads = H.threads.filter((x) => x !== props));
    },
  };
  globalThis.__h = H;
  const ui = await installComponents({
    real: [...REAL.map(abs), PROBE],
    stubs: STUBS,
    overrides,
  });
  const T = await import(srcUrl(TARGET));
  const { openRequestTarget } = await import(srcUrl(OPEN));
  const { tabStore, setTab } = await import(pkgUrl('requests', 'chat/tabStore.svelte.ts'));
  const U = await import(pkgUrl('requests', 'chat/unreadStore.svelte.ts'));

  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const go = async (...target) => {
    openRequestTarget(...target);
    await ui.settle();
  };
  const thread = () => {
    if (H.threads.length !== 1) throw new Error(`чатов на экране ${H.threads.length}, нужен один`);
    return H.threads[0];
  };
  const select = async (id) => {
    ui.one('RequestsList').onSelect(id);
    await ui.settle();
  };
  const emit = async (ev) => {
    for (const h of [...H.ws]) h(ev);
    await ui.settle();
  };

  // ---------- [L1] ----------
  const href = T.requestTargetHref(5, 'chat');
  eq('L1', 'без seq', /^#\/requests\?id=5&tab=chat&n=\w+$/.test(href), true);
  const deep = T.requestTargetHref(5, 'chat', 12);
  eq('L1', 'с seq', /^#\/requests\?id=5&tab=chat&seq=12&n=\w+$/.test(deep), true);
  eq('L1', 'ссылки уникальны', T.requestTargetHref(5, 'chat', 12) === deep, false);
  const parse = (q) => Object.values(T.parseRequestTarget(q));
  eq('L1', 'разбор своей ссылки', parse(deep.split('?')[1]), [5, 'chat', 12]);
  for (const v of ['0', '-3', '1.5', 'abc', '', '1e400', '99999999999999999999'])
    eq('L1', `seq=${v}`, parse(`id=5&tab=chat&seq=${v}`), [5, 'chat', null]);
  eq('L1', 'seq не на чате', parse('id=5&tab=info&seq=3'), [5, 'info', null]);
  eq('L1', 'seq без вкладки', parse('id=5&seq=3'), [5, null, null]);
  eq('L1', 'seq без заявки', parse('id=x&tab=chat&seq=3'), [null, 'chat', null]);
  eq('L1', 'чужая вкладка', parse('id=5&tab=admin'), [5, null, null]);
  eq('L1', 'пустой адрес', parse(undefined), [null, null, null]);

  const app = await ui.open(abs(PAGE));

  // ---------- [J1] ----------
  await go(A, 'chat', 12);
  eq('J1', 'номер дошёл', [thread().request.id, thread().jumpSeq], [A, 12]);
  H.jumps.length = 0;
  await go(A, 'chat', 12);
  eq('J1', 'повтор: null и снова номер', H.jumps, [
    [A, null],
    [A, 12],
  ]);
  H.jumps.length = 0;
  await go(B, 'chat', 3);
  eq('J1', 'номер другой заявки', [thread().request.id, thread().jumpSeq], [B, 3]);
  eq(
    'J1',
    'прежняя заявка его не видела',
    H.jumps.filter((j) => j[0] === A && j[1] === 3),
    [],
  );
  await go(B, 'chat');
  eq('J1', 'ссылка без номера', thread().jumpSeq, null);

  // ---------- [J2] ----------
  await go(A, 'chat', 12);
  await app.click('Информация');
  eq('J2', 'на «Информации» чата нет', H.threads.length, 0);
  await app.click('Чат');
  eq('J2', 'вернулись на вкладку', thread().jumpSeq, null);
  await go(A, 'chat', 12);
  await select(B);
  await select(A);
  eq('J2', 'вернулись к заявке', [thread().request.id, thread().jumpSeq], [A, null]);

  // ---------- [K1] ----------
  await go(A, 'chat', 12);
  let mounts = H.mounts;
  // Ответ задержан: пока он идёт, чат обязан оставаться на экране.
  let release;
  const slow = (dto) => (H.get = () => new Promise((r) => (release = () => r(dto))));
  slow(request(A, { version: 2, status: 'completed' }));
  await emit({ type: 'request_status_changed', requestId: A, newStatus: 'completed' });
  eq('K1', 'чат на месте, пока карточка перечитывается', H.threads.length, 1);
  release();
  await ui.settle();
  eq('K1', 'после события', [H.mounts - mounts, thread().request.status], [0, 'completed']);
  slow(request(A, { version: 3, status: 'rejected' }));
  ui.one('RepairCompleteModal').onSuccess({ state: H.repair(A) });
  await ui.settle();
  eq('K1', 'чат на месте после своего действия', H.threads.length, 1);
  release();
  await ui.settle();
  eq('K1', 'после действия', [H.mounts - mounts, thread().request.status], [0, 'rejected']);
  // Другая заявка: прежнюю переписку при загрузке не показываем.
  slow(request(B, { requestType: 'free_form' }));
  await select(B);
  eq('K1', 'при загрузке другой заявки чата нет', H.threads.length, 0);
  release();
  H.get = async (id) => ({ ...H.requests.get(id) });
  await ui.settle();

  // ---------- [P1] ----------
  await go(A, 'chat');
  await until(() => H.threads[0]?.repair !== null, 500);
  eq('P1', 'ремонт и роль', [thread().repair?.requestId, thread().isAdmin], [A, true]);
  await go(B, 'chat');
  eq('P1', 'не ремонт', thread().repair, null);
  await go(AD, 'chat');
  eq(
    'P1',
    'у регистрации в AD чата нет',
    [H.threads.length, app.labels().includes('Чат')],
    [0, false],
  );

  // ---------- [M1] ----------
  const nodes = (n) => [n, ...n.childNodes.flatMap(nodes)];
  /** Подпись колокольчика и его подсказка. */
  const bell = () => {
    const el = nodes(globalThis.document.body).find((n) => /\bmute\b/.test(n.className ?? ''));
    return el ? [el.getAttribute('aria-label'), el.getAttribute('title')] : null;
  };
  const OFF = 'Отключить оповещения по этой заявке';
  const ON = 'Включить оповещения по этой заявке';
  await go(A, 'chat');
  eq('M1', 'до ответа сервера', bell(), null);
  H.unread = { migrated: false, items: [], mutedRequestIds: [] };
  await U.refreshUnread();
  await ui.settle();
  eq('M1', 'до переноса', bell(), null);
  H.unread = { migrated: true, items: [{ requestId: A, count: 5 }], mutedRequestIds: [] };
  await U.refreshUnread();
  await ui.settle();
  eq('M1', 'после переноса', bell(), [OFF, OFF]);
  await app.click(OFF);
  eq('M1', 'заглушили', bell(), [ON, `${ON}. Упоминания и ответы вам приходят всегда`]);
  await U.refreshUnread();

  // ---------- [B1] ----------
  await ui.settle();
  setTab('info');
  await ui.settle();
  eq('B1', 'счётчик на вкладке', app.labels().includes('Чат, непрочитанных: 5'), true);
  await app.click('Чат, непрочитанных: 5');
  eq(
    'B1',
    'открыли',
    [tabStore.active, U.unreadFor(A), U.unreadStore.requestsWithUnread],
    ['chat', 5, 1],
  );
  eq('B1', 'счётчик остался', app.labels().includes('Чат, непрочитанных: 5'), true);
  await app.close();
  return bad;
}

await gateMain({
  tag: TAG,
  scriptUrl: import.meta.url,
  runCases,
  mutants: [
    {
      name: 'seq не попадает в ссылку',
      file: TARGET,
      from: "seq === null ? '' : `&seq=${Number(seq)}`",
      to: "''",
      expect: 'L1',
    },
    {
      name: 'seq не проверяется',
      file: TARGET,
      from: 'return Number.isSafeInteger(n) && n > 0 ? n : null;',
      to: 'return n;',
      expect: 'L1',
    },
    {
      name: 'seq действует и на «Информации»',
      file: TARGET,
      from: "requestId !== null && tab === 'chat' ?",
      to: 'requestId !== null ?',
      expect: 'L1',
    },
    {
      name: 'переход теряет номер сообщения',
      file: OPEN,
      from: 'requestTargetHref(requestId, tab, seq)',
      to: 'requestTargetHref(requestId, tab)',
      expect: 'J1',
    },
    {
      name: 'страница не передаёт номер карточке',
      file: PAGE,
      from: '? chatJump.seq',
      to: '? null',
      expect: 'J1',
    },
    {
      name: 'номер уходит в чат прежней заявки',
      file: PAGE,
      from: 'chatJump !== null && chatJump.requestId === selectedRequest?.id',
      to: 'chatJump !== null',
      equivalent: true,
      reason: 'на время загрузки другой заявки чата на экране нет: это держит кейс K1',
    },
    {
      name: 'повторный переход без null',
      file: PAGE,
      from: '    chatJump = null;\n    if (requestId === null',
      to: '    if (requestId === null',
      expect: 'J1',
    },
    {
      name: 'номер остаётся после ухода с вкладки',
      file: PAGE,
      from: "tabStore.active !== 'chat' ||",
      to: 'false ||',
      expect: 'J2',
    },
    {
      name: 'номер остаётся после ухода к другой заявке',
      file: PAGE,
      from: '(chatJump !== null && chatJump.requestId !== selectedId);',
      to: 'false;',
      expect: 'J2',
    },
    {
      name: 'открытый чат пересоздаётся при перечитывании',
      file: PAGE,
      from: 'if (!silent && !keepChat)',
      to: 'if (!silent)',
      expect: 'K1',
    },
    {
      name: 'чат прежней заявки остаётся при загрузке другой',
      file: PAGE,
      from: "tabStore.active === 'chat' && selectedRequest?.id === id;",
      to: "tabStore.active === 'chat' && selectedRequest !== null;",
      expect: 'K1',
    },
    {
      name: 'карточка теряет jumpSeq',
      file: DETAIL,
      from: '{isAdmin} {jumpSeq} />',
      to: '{isAdmin} jumpSeq={null} />',
      expect: 'J1',
    },
    {
      name: 'чат не получает состояние ремонта',
      file: DETAIL,
      from: '<RequestThread {request} repair={curState}',
      to: '<RequestThread {request} repair={null}',
      expect: 'P1',
    },
    {
      name: 'колокольчик показан до переноса',
      file: MUTE,
      from: '{#if unreadStore.migrated}',
      to: '{#if true}',
      expect: 'M1',
    },
    {
      name: 'подсказка не говорит об упоминаниях',
      file: MUTE,
      from: 'title={hint}',
      to: 'title={label}',
      expect: 'M1',
    },
    {
      name: 'открытие вкладки обнуляет счётчик',
      file: DETAIL,
      from: 'badge: unreadFor(request.id)',
      to: "badge: activeTab === 'chat' ? 0 : unreadFor(request.id)",
      expect: 'B1',
    },
  ],
});
