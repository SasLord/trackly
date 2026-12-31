#!/usr/bin/env node
// [check-my-requests-compact] Место для открытой заявки у сотрудника (quick 261230-r56).
//
// Исполняет НАСТОЯЩИЕ RequestsPage, RequestsMasterDetail, RequestsList, RequestListRow и
// StatWidget (_component-harness). Заглушены сокет, apiCall, вход и остальные компоненты.
//
//   [C1] заявка не открыта: сводка «Мои заявки» обычная; открыта - сжатая; вернулись к списку
//        (сменили статус) - снова обычная;
//   [C2] в сжатой сводке те же название, числа и подписи;
//   [C4] поиск заявок сводку не меняет: она сжата, пока заявка открыта;
//   [C3] у специалиста сводки нет ни до, ни после открытия;
//   [L1] список на экране и при открытой заявке: другую открывают щелчок и Enter;
//   [L2] выбранная строка прокручена в видимую часть один раз на выбор, в том числе по ссылке.
// Ограничение: высоты меряются в браузере на стенде (261230-r56-SUMMARY.md).
//
// Usage: node scripts/check-my-requests-compact.mjs [--selftest]

import path from 'node:path';
import { installComponents } from './_component-harness.mjs';
import { gateMain, PKGS, pkgUrl, SRC } from './_rune-harness.mjs';

const TAG = '[check-my-requests-compact]';
const REQ = 'features/requests/';
const PAGE = REQ + 'RequestsPage.svelte';
const LIST = REQ + 'RequestsList.svelte';
const ROW = REQ + 'RequestListRow.svelte';
const WIDGET = 'features/dashboard/StatWidget.svelte';
const abs = (rel) => path.join(SRC, rel);

const STUBS = {
  '@trackly/transport/ws': `export const onWsEvent = () => () => {};
  export const onWsResync = () => () => {};
  export const connectWs = async () => () => {};`,
  '@trackly/transport/client': `export const apiCall = async () => ({
    request_counts_open: 4, request_counts_in_progress: 3, request_counts_completed: 9,
  });`,
  '$lib/stores/auth.svelte': `export const authStore = { get user() { return globalThis.__h.user; } };`,
  './requestToastPrefs.svelte': `export const requestToastAllowed = async () => true;`,
  '@trackly/requests/chat/unreadStore.svelte': `export const unreadFor = () => 0;`,
  'svelte-spa-router': `export const router = { get querystring() { return globalThis.__h.query; } };
  export const push = async () => {};`,
  '@trackly/requests/api': `export const requests = {
    list: async () => ({ items: globalThis.__h.items }),
    statusCounts: async () => ({}),
    get: async (id) => ({ id, status: 'in_progress' }),
  };`,
};

async function runCases(overrides) {
  const H = { user: null, query: '', scrolled: [] };
  H.items = [5, 6, 7].map((id) => ({
    id,
    status: 'in_progress',
    requestType: 'repair',
    requesterName: `Автор-${id}`,
    description: 'Не включается',
    createdAtUtc: 1000,
  }));
  globalThis.__h = H;
  const ui = await installComponents({
    real: [
      ...[PAGE, LIST, ROW, WIDGET, REQ + 'RequestsMasterDetail.svelte'].map(abs),
      path.join(PKGS, 'kit/src/components/TableRow.svelte'),
    ],
    stubs: STUBS,
    overrides,
  });
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const nodes = (n = globalThis.document.body) => [n, ...n.childNodes.flatMap((c) => nodes(c))];
  globalThis.document.getElementById = (id) => {
    const el = nodes().find((n) => n.getAttribute?.('id') === id);
    if (el) el.scrollIntoView = (o) => H.scrolled.push([id, o?.block]);
    return el ?? null;
  };
  const widget = () => nodes().filter((n) => /\bstat-widget\b/.test(n.className ?? ''));
  const compact = () => widget().map((n) => /\bcompact\b/.test(n.className));
  const rows = () => nodes().filter((n) => n.getAttribute?.('role') === 'button');
  const act = async (n, event) => {
    if (!rows()[n]) return bad.push(`[L1] нет строки ${n}: на экране ${rows().length}`);
    // svelte слушает корень и сам ищет обработчик по composedPath.
    const chain = [];
    for (let x = rows()[n]; x; x = x.parentNode) chain.push(x);
    chain.push(globalThis.document);
    const e = { target: chain[0], cancelBubble: false, composedPath: () => chain, ...event };
    e.preventDefault = e.stopPropagation = () => {};
    for (const node of chain) {
      Object.defineProperty(e, 'currentTarget', { configurable: true, value: node });
      node.fire(e, false);
    }
    await ui.settle();
  };
  const opened = () => ui.one('RequestDetail').request?.id ?? null;
  const TEXT = 'Мои заявки 7 активных заявок Новые: 4 В работе: 3 Выполнено: 9'.replace(/\s/g, '');
  const text = () => widget()[0]?.textContent.replace(/\s/g, '');

  H.user = { id: 1, role: 'employee' };
  const page = await ui.open(abs(PAGE));
  eq('C1', 'не открыта', compact(), [false]);
  eq('C2', 'обычная сводка', text(), TEXT);
  eq('L2', 'без выбора прокрутки нет', H.scrolled, []);
  await act(2, { type: 'click' });
  eq('L1', 'щелчок', opened(), 7);
  eq('C1', 'открыта', compact(), [true]);
  eq('C2', 'сжатая сводка', text(), TEXT);
  eq('L1', 'строк при открытой заявке', rows().length, 3);
  await act(0, { type: 'keydown', key: 'Enter' });
  eq('L1', 'Enter', opened(), 5);
  eq('L2', 'прокрутка к выбранной', H.scrolled, [
    ['request-row-7', 'nearest'],
    ['request-row-5', 'nearest'],
  ]);
  ui.one('RequestDetail').onTransition();
  await ui.settle();
  eq('L2', 'обновление списка прокрутку не повторяет', H.scrolled.length, 2);
  const search = await import(pkgUrl('requests', 'search.svelte.ts'));
  search.searchRequests('картридж');
  await ui.settle();
  eq('C4', 'при поиске', [compact(), text(), rows().length], [[true], TEXT, 0]);
  search.clearRequestSearch();
  await ui.settle();
  eq('C4', 'после поиска', [compact(), opened(), rows().length], [[true], 5, 3]);
  ui.one('RequestsSearchAndTabs').onFilterChange({ status: null });
  await ui.settle();
  eq('C1', 'вернулись к списку', compact(), [false]);
  await page.close();

  H.query = 'id=6&tab=info';
  H.scrolled.length = 0;
  const linked = await ui.open(abs(PAGE));
  eq('L2', 'по ссылке', H.scrolled, [['request-row-6', 'nearest']]);
  await linked.close();
  H.query = '';

  H.user = { id: 2, role: 'manager' };
  const staff = await ui.open(abs(PAGE));
  eq('C3', 'специалист', compact(), []);
  await act(1, { type: 'click' });
  eq('C3', 'специалист, заявка открыта', [opened(), compact()], [6, []]);
  await staff.close();
  return bad;
}

await gateMain({
  tag: TAG,
  scriptUrl: import.meta.url,
  runCases,
  mutants: [
    {
      name: 'сводка не сжимается',
      file: PAGE,
      from: 'id="my-requests"\n          compact={selectedId !== null}',
      to: 'id="my-requests"',
      expect: 'C1',
    },
    {
      name: 'сводка сжата всегда',
      file: PAGE,
      from: 'id="my-requests"\n          compact={selectedId !== null}',
      to: 'id="my-requests" compact',
      expect: 'C1',
    },
    {
      name: 'поиск разворачивает сводку',
      file: PAGE,
      from: 'id="my-requests"\n          compact={selectedId !== null}',
      to: 'id="my-requests"\n          compact={selectedId !== null && !requestSearch.active}',
      expect: 'C4',
    },
    {
      name: 'сжатая сводка теряет разбивку',
      file: WIDGET,
      from: '{#if breakdown.length > 0}',
      to: '{#if breakdown.length > 0 && !compact}',
      expect: 'C2',
    },
    {
      name: 'сводка показана и специалисту',
      file: PAGE,
      from: '    {#if isEmployee}\n',
      to: '    {#if true}\n',
      expect: 'C3',
    },
    {
      name: 'выбранная строка не прокручивается',
      file: LIST,
      from: "      el.scrollIntoView({ block: 'nearest' });\n",
      to: '',
      expect: 'L2',
    },
    {
      name: 'прокрутка дёргает список при каждом обновлении',
      file: LIST,
      from: '      scrolledToId = id;\n',
      to: '      scrolledToId = null;\n',
      expect: 'L2',
    },
  ],
});
