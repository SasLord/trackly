#!/usr/bin/env node
// [check-employee-status-toast] Уведомление сотрудника о статусе его заявки (quick 261230-r56).
//
// Исполняет НАСТОЯЩИЕ EmployeeLayout и RequestsPage (_component-harness). Настоящие также
// настройки тостов и счётчики непрочитанного. Заглушены сокет, apiCall, тост, systemNotify, вход и остальные компоненты.
//
//   [T1] настоящая смена статуса (принята, отклонена, отменена): один тост со ссылкой на заявку;
//   [T2] вне фокуса окна - ещё и уведомление ОС;
//   [T3] статус прежний (statusChanged: false, объединение и другие правки заявки): ни тоста, ни
//        уведомления ОС;
//   [T4] событие без признака (прежняя форма) уведомляет, как раньше;
//   [P1] «Смена статуса» выключена: ни тоста, ни уведомления ОС; другие поводы на неё не влияют
//        (Фаза 57, D-21; UI-SPEC §10.3);
//   [P2] заявка заглушена: молчит, соседняя - нет; список заглушённых ещё не пришёл - решение его
//        ждёт (D-16);
//   [P3] «Показывать уведомления» выключено: молчит (DSN-14);
//   [P4] своё действие молчит, чужое и без имени сделавшего уведомляет;
//   [P5] настройки ещё грузятся: решение ждёт последнюю загрузку; сбой оставляет прежние и
//        следующее решение читает снова;
//   [P6] пользователь сменился за время ожидания: событие прежнего не показано, настройки читаются
//        заново;
//   [R1] при прежнем статусе открытый список и карточка всё равно перечитываются.
// Ограничение: какой признак ставит сервер, проверяют repair_merge и repair_ws_signals.
//
// Usage: node scripts/check-employee-status-toast.mjs [--selftest]

import path from 'node:path';
import { installComponents } from './_component-harness.mjs';
import { gateMain, pkgUrl, SRC, srcUrl } from './_rune-harness.mjs';

const TAG = '[check-employee-status-toast]';
const LAYOUT = 'features/layout/EmployeeLayout.svelte';
const PAGE = 'features/requests/RequestsPage.svelte';
const PREFS = 'features/requests/requestToastPrefs.svelte.ts';
const MASTER = 'features/requests/RequestsMasterDetail.svelte';
const abs = (rel) => path.join(SRC, rel);
const deferred = () => {
  const d = {};
  d.promise = new Promise((resolve, reject) => Object.assign(d, { resolve, reject }));
  d.promise.catch(() => {});
  return d;
};

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export const onWsResync = () => () => {};
  export const connectWs = async () => () => {};`,
  '@trackly/transport/client': `export const apiCall = (n, a) => globalThis.__h.call(n, a);`,
  '@trackly/transport/transport.svelte': `export const isTauri = false;`,
  '@trackly/kit/stores/toast.svelte': `export const pushToast = (kind, text, opts) => {
    globalThis.__h.toasts.push([kind, text, opts?.link?.label ?? null]);
  };`,
  '@trackly/kit/stores/theme.svelte': `export const themeStore = { preference: 'light' };
  export const setTheme = () => {};`,
  '@trackly/chat/storage': `export const forgetLocalUser = () => {};`,
  '$lib/stores/auth.svelte': `export const authStore = { user: { id: 7, fullName: 'Иванов И.И.', role: 'employee' } };`,
  '$lib/platform/systemNotify': `export const appHasFocus = () => globalThis.__h.focus;
  export const showSystemNotification = async (title, body) => { globalThis.__h.sys.push(body); };`,
  '../requests/chat/chatNotifications.svelte': `export const startChatRealtime = () => () => {};`,
  '../chat/chatBadge.svelte': `export const startChatBadge = () => {};
  export const stopChatBadge = () => {};
  export const chatUnreadTotal = () => 0;`,
  'svelte-spa-router/active': `export default () => {};`,
  'svelte-spa-router': `export const router = { querystring: '' };
  export const push = async () => {};`,
  '@trackly/requests/api': `const h = globalThis.__h;
  export const requests = {
    list: async () => { h.reads.push('list'); return { items: [{ id: 5 }] }; },
    statusCounts: async () => ({}),
    get: async (id) => { h.reads.push('get ' + id); return { id, status: 'in_progress' }; },
  };`,
};

async function runCases(overrides) {
  const H = {
    ws: new Set(),
    toasts: [],
    sys: [],
    reads: [],
    focus: true,
    on: {},
    prefs: {},
    muted: [],
    calls: [],
    call: async (n, a) => {
      H.calls.push(n);
      if (H.on[n]) return H.on[n](a);
      if (n === 'link_prefs_get') return H.prefs;
      if (n === 'request_chat_unread')
        return { migrated: true, items: [], mutedRequestIds: H.muted, maxAuditId: 0 };
      return {};
    },
  };
  globalThis.__h = H;
  const ui = await installComponents({
    real: [LAYOUT, PAGE, MASTER].map(abs),
    stubs: STUBS,
    overrides,
  });
  const prefs = await import(srcUrl(PREFS));
  const unread = await import(pkgUrl('requests', 'chat/unreadStore.svelte.ts'));
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const emit = async (newStatus, extra = {}) => {
    H.toasts.length = H.sys.length = H.reads.length = 0;
    const ev = { requestId: 5, newStatus, requestedByUserId: 7, participantUserIds: [], ...extra };
    for (const h of [...H.ws]) h({ type: 'request_status_changed', ...ev });
    await ui.settle();
  };
  const LINK = 'Открыть заявку';

  const layout = await ui.open(abs(LAYOUT));
  // Без подписки «тоста нет» было бы верно всегда.
  eq('T1', 'подписка на события', H.ws.size, 1);
  await emit('in_progress', { statusChanged: true });
  eq('T1', 'принята', H.toasts, [['success', 'Ваша заявка принята в работу', LINK]]);
  eq('T1', 'окно активно - без уведомления ОС', H.sys, []);
  await emit('rejected', { statusChanged: true });
  eq('T1', 'отклонена', H.toasts, [['info', 'Ваша заявка отклонена', LINK]]);
  H.focus = false;
  await emit('cancelled', { statusChanged: true });
  eq('T1', 'отменена', H.toasts, [['info', 'Ваша заявка отменена', LINK]]);
  eq('T2', 'уведомление ОС', H.sys, ['Ваша заявка отменена']);
  for (const status of ['in_progress', 'in_repair', 'open']) {
    await emit(status, { statusChanged: false });
    eq('T3', `прежний статус ${status}`, [H.toasts, H.sys], [[], []]);
  }
  await emit('completed');
  eq('T4', 'событие без признака', [H.toasts.length, H.sys.length], [1, 1]);

  // Выключатели и заглушение. Окно не активно: молчать должны оба канала.
  const DONE = 'Ваша заявка выполнена';
  const shown = () => [H.toasts.map((t) => t[1]), H.sys];
  const done = (extra) => emit('completed', { statusChanged: true, ...extra });
  const YES = [[DONE], [DONE]];
  const NO = [[], []];
  const set = async (patch) => {
    H.prefs = patch;
    prefs.refreshRequestPrefs();
    await ui.settle();
  };
  await set({ notifReqStatus: false });
  await done();
  eq('P1', 'повод выключен', shown(), NO);
  await set({
    notifReqNew: false,
    notifReqOther: false,
    notifReqMessages: false,
    notifReqMentions: false,
    notifReqReactions: false,
    notifChatMessages: false,
    notifChatMentions: false,
    notifChatReactions: false,
  });
  await done();
  eq('P1', 'выключены только другие поводы', shown(), YES);

  await set({ notifEnabled: false });
  await done();
  eq('P3', 'общий выключатель', shown(), NO);
  await set({});

  H.muted = [5];
  await unread.refreshUnread();
  await done();
  eq('P2', 'заглушена', shown(), NO);
  await done({ requestId: 6 });
  eq('P2', 'соседняя заявка', shown(), YES);
  scoped.resetUserScoped();
  await done();
  eq('P2', 'список заглушённых ещё не пришёл', shown(), NO);
  // Первый ответ вытеснило обновление по событию: он не применяется, нужен второй.
  scoped.resetUserScoped();
  await set({});
  const slowUnread = deferred();
  let asked = 0;
  H.on.request_chat_unread = async () => {
    if (++asked === 1) await slowUnread.promise;
    if (asked === 2) throw { code: 'NETWORK_ERROR' };
    return { migrated: true, items: [], mutedRequestIds: [5], maxAuditId: 0 };
  };
  await done();
  void unread.refreshUnread();
  slowUnread.resolve();
  await ui.settle();
  eq('P2', 'ответ вытеснен', shown(), NO);
  H.on = {};
  H.muted = [];
  await unread.refreshUnread();

  await done({ actorUserId: 7 });
  eq('P4', 'своё действие', shown(), NO);
  for (const actorUserId of [2, null]) {
    await done({ actorUserId });
    eq('P4', `сделал ${actorUserId}`, shown(), YES);
  }

  const late = async (code, name, answer, want) => {
    const d = deferred();
    H.on.link_prefs_get = () => d.promise;
    prefs.refreshRequestPrefs();
    await done();
    eq(code, `${name}: до ответа`, shown(), NO);
    answer(d);
    await ui.settle();
    eq(code, name, shown(), want);
    H.on = {};
  };
  await late('P5', 'пришло «выключено»', (d) => d.resolve({ notifReqStatus: false }), NO);
  await late('P5', 'пришло «включено»', (d) => d.resolve({}), YES);
  // Пока ждали, начата новая загрузка: решает она.
  const first = deferred();
  const second = deferred();
  const answers = [first, second];
  H.on.link_prefs_get = () => answers.shift().promise;
  prefs.refreshRequestPrefs();
  await done();
  prefs.refreshRequestPrefs();
  first.resolve({});
  await ui.settle();
  eq('P5', 'ждёт последнюю загрузку', shown(), NO);
  second.resolve({ notifReqStatus: false });
  await ui.settle();
  eq('P5', 'решила последняя', shown(), NO);
  await late('P5', 'сбой: прежнее «выключено»', (d) => d.reject({ code: 'NETWORK_ERROR' }), NO);
  H.prefs = {};
  await done();
  eq('P5', 'после сбоя прочитано снова', shown(), YES);

  await late(
    'P6',
    'сменился пользователь',
    (d) => {
      scoped.resetUserScoped();
      d.resolve({});
    },
    NO,
  );
  H.prefs = { notifReqStatus: false };
  await done();
  eq('P6', 'настройки нового пользователя', shown(), NO);
  H.prefs = {};
  await layout.close();

  const page = await ui.open(abs(PAGE));
  ui.one('RequestsList').onSelect(5);
  await ui.settle();
  await emit('in_progress', { statusChanged: false });
  eq(
    'R1',
    'список и карточка',
    [H.reads.includes('list'), H.reads.includes('get 5')],
    [true, true],
  );
  await page.close();
  return bad;
}

await gateMain({
  tag: TAG,
  scriptUrl: import.meta.url,
  runCases,
  mutants: [
    {
      name: 'настройка не читается',
      file: LAYOUT,
      from: "    if (!(await requestToastAllowed('status', event.requestId))) return;\n",
      to: '',
      expect: 'P1',
    },
    {
      name: 'статус гаснет по чужому поводу',
      file: LAYOUT,
      from: "requestToastAllowed('status'",
      to: "requestToastAllowed('created'",
      expect: 'P1',
    },
    {
      name: 'заглушение не читается',
      file: PREFS,
      from: ' && !isMuted(requestId)',
      to: '',
      expect: 'P2',
    },
    {
      name: 'неизвестное заглушение не ждут',
      file: PREFS,
      from: '  for (let i = 0; i < 2 && !unreadStore.loaded; i++) await refreshUnread();\n',
      to: '',
      expect: 'P2',
    },
    {
      name: 'вытесненный ответ о заглушении не повторяется',
      file: PREFS,
      from: 'i < 2 &&',
      to: 'i < 1 &&',
      expect: 'P2',
    },
    {
      name: 'общий выключатель не читается',
      file: PREFS,
      from: '!enabled || ',
      to: '',
      expect: 'P3',
    },
    {
      name: 'своё действие уведомляет',
      file: LAYOUT,
      from: '    if (event.actorUserId != null && event.actorUserId === authStore.user?.id) return;\n',
      to: '',
      expect: 'P4',
    },
    {
      name: 'решение не ждёт настроек',
      file: PREFS,
      from: '  const mine = epoch;\n  await requestPrefsReady();\n',
      to: '  const mine = epoch;\n',
      expect: 'P5',
    },
    {
      name: 'решение ждёт только первую загрузку',
      file: PREFS,
      from: 'while (load !== null',
      to: 'if (load !== null',
      expect: 'P5',
    },
    {
      name: 'сбой сбрасывает настройки',
      file: PREFS,
      from: '    if (mine === seq) load = null;',
      to: '    if (mine === seq) load = null;\n    requestPrefs.value = DEFAULT_PREFS;',
      expect: 'P5',
    },
    {
      name: 'после сбоя настройки не перечитываются',
      file: PREFS,
      from: '    if (mine === seq) load = null;\n',
      to: '',
      expect: 'P5',
    },
    {
      name: 'событие прежнего пользователя показано',
      file: PREFS,
      from: '  epoch += 1;\n',
      to: '',
      expect: 'P6',
    },
    {
      name: 'настройки прежнего пользователя остаются',
      file: PREFS,
      from: '  load = null;\n  requestPrefs',
      to: '  requestPrefs',
      expect: 'P6',
    },
    {
      name: 'признак не проверяется',
      file: LAYOUT,
      from: ' || event.statusChanged === false',
      to: '',
      expect: 'T3',
    },
    {
      name: 'событие без признака молчит',
      file: LAYOUT,
      from: 'event.statusChanged === false',
      to: '!event.statusChanged',
      expect: 'T4',
    },
    {
      name: 'страница пропускает событие с прежним статусом',
      file: PAGE,
      from: "} else if (event.type === 'request_status_changed') {",
      to: "} else if (event.type === 'request_status_changed' && event.statusChanged) {",
      expect: 'R1',
    },
  ],
});
