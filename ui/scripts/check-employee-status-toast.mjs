#!/usr/bin/env node
// [check-employee-status-toast] Уведомление сотрудника о статусе его заявки (quick 261230-r56).
//
// Исполняет НАСТОЯЩИЕ EmployeeLayout и RequestsPage (_component-harness). Заглушены сокет, apiCall,
// тост, systemNotify, вход и остальные компоненты.
//
//   [T1] настоящая смена статуса (принята, отклонена, отменена): один тост со ссылкой на заявку;
//   [T2] вне фокуса окна - ещё и уведомление ОС;
//   [T3] статус прежний (statusChanged: false, объединение и другие правки заявки): ни тоста, ни
//        уведомления ОС;
//   [T4] событие без признака (прежняя форма) уведомляет, как раньше;
//   [R1] при прежнем статусе открытый список и карточка всё равно перечитываются.
// Ограничение: какой признак ставит сервер, проверяют repair_merge и repair_ws_signals.
//
// Usage: node scripts/check-employee-status-toast.mjs [--selftest]

import path from 'node:path';
import { installComponents } from './_component-harness.mjs';
import { gateMain, SRC } from './_rune-harness.mjs';

const TAG = '[check-employee-status-toast]';
const LAYOUT = 'features/layout/EmployeeLayout.svelte';
const PAGE = 'features/requests/RequestsPage.svelte';
const MASTER = 'features/requests/RequestsMasterDetail.svelte';
const abs = (rel) => path.join(SRC, rel);

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export const onWsResync = () => () => {};
  export const connectWs = async () => () => {};`,
  '@trackly/transport/client': `export const apiCall = async () => ({});`,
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
  '@trackly/requests/chat/unreadStore.svelte': `export const unreadStore = { requestsWithUnread: 0, loaded: true };
  export const isMuted = () => false;
  export const refreshUnread = async () => {};`,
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
  const H = { ws: new Set(), toasts: [], sys: [], reads: [], focus: true };
  globalThis.__h = H;
  const ui = await installComponents({
    real: [LAYOUT, PAGE, MASTER].map(abs),
    stubs: STUBS,
    overrides,
  });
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
