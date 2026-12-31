#!/usr/bin/env node
// [check-new-request-toast] Тост «Новая заявка: …» в разделе «Заявки» Trackly (Фаза 57, план 32;
// D-20, D-21; UI-SPEC §10.3).
//
// Исполняет НАСТОЯЩИЕ RequestsPage и requestToastPrefs (_component-harness). Заглушены сокет,
// apiCall, тост, вход, список заявок и остальные компоненты.
//
//   [C1] включено: один тост с прежним текстом у Администратора и у Менеджера;
//   [C2] «Новые заявки» выключены: тоста нет, а список перечитан; другие поводы и заглушение на
//        него не влияют;
//   [C3] «Показывать уведомления» выключено: тоста нет (DSN-14);
//   [C4] своя заявка: тоста нет, список перечитан; подавший не назван (прежний сервер) - тост есть;
//   [C5] `ad_register` у Администратора - как раньше, с теми же выключателями;
//   [C6] настройки ещё грузятся: решение их ждёт; сбой загрузки тоста не отнимает; пользователь
//        сменился - события прежнего нет;
//   [C7] Сотруднику тоста нет.
// Ограничение: кому сервер шлёт new_request (ad_register - только Администратору), проверяют тесты
// dto/printer.rs.
//
// Usage: node scripts/check-new-request-toast.mjs [--selftest]

import path from 'node:path';
import { installComponents } from './_component-harness.mjs';
import { gateMain, pkgUrl, SRC, srcUrl } from './_rune-harness.mjs';

const TAG = '[check-new-request-toast]';
const PAGE = 'features/requests/RequestsPage.svelte';
const PREFS = 'features/requests/requestToastPrefs.svelte.ts';
const abs = (rel) => path.join(SRC, rel);

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export const onWsResync = () => () => {};
  export const connectWs = async () => () => {};`,
  '@trackly/transport/client': `export const apiCall = (n, a) => globalThis.__h.call(n, a);`,
  '@trackly/kit/stores/toast.svelte': `export const pushToast = (kind, text) => {
    globalThis.__h.toasts.push([kind, text]);
  };`,
  '$lib/stores/auth.svelte': `export const authStore = globalThis.__h.auth;`,
  '$lib/stores/sessionAccess': `export const refreshSessionAccess = async () => {};`,
  'svelte-spa-router': `export const router = { querystring: '' };
  export const push = async () => {};`,
  '@trackly/requests/api': `const h = globalThis.__h;
  export const requests = {
    list: async () => { h.lists += 1; return { items: [] }; },
    statusCounts: async () => ({}),
    get: async (id) => ({ id }),
  };`,
};

const deferred = () => {
  const d = {};
  d.promise = new Promise((resolve, reject) => Object.assign(d, { resolve, reject }));
  d.promise.catch(() => {});
  return d;
};

async function runCases(overrides) {
  const H = {
    ws: new Set(),
    toasts: [],
    lists: 0,
    auth: { user: null },
    prefs: {},
    muted: [],
    load: null,
    call: async (n) => {
      if (n === 'link_prefs_get') return H.load ? H.load() : H.prefs;
      if (n === 'request_chat_unread')
        return { migrated: true, items: [], mutedRequestIds: H.muted, maxAuditId: 0 };
      return {};
    },
  };
  globalThis.__h = H;
  const ui = await installComponents({ real: [abs(PAGE)], stubs: STUBS, overrides });
  const prefs = await import(srcUrl(PREFS));
  const unread = await import(pkgUrl('requests', 'chat/unreadStore.svelte.ts'));
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));

  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  /** Новая заявка; возвращает тосты и то, перечитан ли список. */
  const arrive = async (extra = {}) => {
    H.toasts = [];
    H.lists = 0;
    const ev = {
      type: 'new_request',
      requestId: 5,
      requestType: 'repair',
      requesterName: 'Петров П.П.',
      requestedByUserId: 2,
      ...extra,
    };
    for (const h of [...H.ws]) h(ev);
    await ui.settle();
    return [H.toasts, H.lists > 0];
  };
  const set = async (patch) => {
    H.prefs = patch;
    prefs.refreshRequestPrefs();
    await ui.settle();
  };
  const as = async (role) => {
    await ui.closeAll();
    H.auth.user = { id: 1, fullName: 'Иванов И.И.', role };
    H.prefs = {};
    H.load = null;
    scoped.resetUserScoped();
    await ui.open(abs(PAGE));
    eq('C1', `${role}: подписка на события`, H.ws.size, 1);
  };
  const REPAIR = ['info', 'Новая заявка: Ремонт от Петров П.П.'];

  for (const role of ['admin', 'manager']) {
    await as(role);
    eq('C1', role, await arrive(), [[REPAIR], true]);

    await set({ notifReqNew: false });
    eq('C2', `${role}: повод выключен`, await arrive(), [[], true]);
    await set({ notifReqStatus: false, notifReqOther: false, notifReqMessages: false });
    H.muted = [5];
    await unread.refreshUnread();
    eq('C2', `${role}: другие поводы и заглушение`, await arrive(), [[REPAIR], true]);
    H.muted = [];

    await set({ notifEnabled: false });
    eq('C3', role, await arrive(), [[], true]);

    await set({});
    eq('C4', `${role}: своя`, await arrive({ requestedByUserId: 1 }), [[], true]);
    for (const requestedByUserId of [null, undefined])
      eq('C4', `${role}: подавший ${requestedByUserId}`, await arrive({ requestedByUserId }), [
        [REPAIR],
        true,
      ]);
  }

  await as('admin');
  const register = { requestType: 'ad_register', requestedByUserId: null };
  eq('C5', 'включено', await arrive(register), [
    [['info', 'Новая заявка: Регистрация AD от Петров П.П.']],
    true,
  ]);
  for (const patch of [{ notifReqNew: false }, { notifEnabled: false }]) {
    await set(patch);
    eq('C5', JSON.stringify(patch), await arrive(register), [[], true]);
  }

  const late = async (name, answer, want) => {
    const d = deferred();
    H.load = () => d.promise;
    prefs.refreshRequestPrefs();
    eq('C6', `${name}: до ответа`, await arrive(), [[], true]);
    answer(d);
    await ui.settle();
    eq('C6', name, H.toasts, want);
    H.load = null;
  };
  await set({});
  await late('сбой', (d) => d.reject({ code: 'NETWORK_ERROR' }), [REPAIR]);
  await late('пришло «выключено»', (d) => d.resolve({ notifReqNew: false }), []);
  await late('пришло «включено»', (d) => d.resolve({}), [REPAIR]);
  await late(
    'сменился пользователь',
    (d) => {
      scoped.resetUserScoped();
      d.resolve({});
    },
    [],
  );

  await as('employee');
  eq('C7', 'Сотрудник', (await arrive())[0], []);
  await ui.closeAll();
  return bad;
}

const mutant = (name, expect, from, to, file = PAGE) => ({ name, expect, from, to, file });
await gateMain({
  tag: TAG,
  scriptUrl: import.meta.url,
  runCases,
  mutants: [
    mutant('тоста нет вовсе', 'C1', '      void announceNew(event);\n', ''),
    mutant(
      'Менеджеру не показывается',
      'C1',
      "(role === 'admin' || role === 'manager')",
      "role === 'admin'",
    ),
    mutant(
      'настройка не читается',
      'C2',
      "    if (!(await requestToastAllowed('created', event.requestId))) return;\n",
      '',
    ),
    mutant(
      'гаснет по чужому поводу',
      'C2',
      "requestToastAllowed('created'",
      "requestToastAllowed('status'",
    ),
    mutant(
      'заглушение гасит новую заявку',
      'C2',
      "  if (reason === 'created') return true;\n",
      '',
      PREFS,
    ),
    mutant(
      'список ждёт выключателя',
      'C2',
      '      void announceNew(event);\n      void refresh();',
      "      void announceNew(event);\n      void requestToastAllowed('created', 0).then((ok) => ok && refresh());",
    ),
    mutant('общий выключатель не читается', 'C3', '!enabled || ', '', PREFS),
    mutant(
      'своя заявка уведомляет',
      'C4',
      '    if (event.requestedByUserId != null && event.requestedByUserId === identity?.id) return;\n',
      '',
    ),
    mutant(
      'без имени подавшего молчит',
      'C4',
      'event.requestedByUserId != null && ',
      'event.requestedByUserId == null || ',
    ),
    mutant(
      'ad_register молчит',
      'C5',
      "event.type === 'new_request' && (",
      "event.type === 'new_request' && event.requestType !== 'ad_register' && (",
    ),
    mutant(
      'решение не ждёт настроек',
      'C6',
      '  const mine = epoch;\n  await requestPrefsReady();\n',
      '  const mine = epoch;\n',
      PREFS,
    ),
    mutant('событие прежнего пользователя показано', 'C6', 'if (mine !== epoch || ', 'if (', PREFS),
    mutant(
      'тост видит Сотрудник',
      'C7',
      "event.type === 'new_request' && (role === 'admin' || role === 'manager')",
      "event.type === 'new_request'",
    ),
  ],
});
