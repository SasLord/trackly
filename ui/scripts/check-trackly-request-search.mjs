#!/usr/bin/env node
// [check-trackly-request-search] Поиск раздела «Заявки» в Trackly (Фаза 57, план 26; LRQ-07, D-02,
// D-12, D-13, DSN-05, T-57-26-01, T-57-26-02).
//
// Исполняет НАСТОЯЩИЕ RequestsPage, RequestsMasterDetail, RequestsSearchAndTabs,
// RequestSearchResults, RequestsList, RequestListRow, Tabs, Input и стор поиска
// (_component-harness). Заглушены сеть, сокет, роутер, вход и остальные компоненты.
//
//   [TS1] «Заявки», затем «Сообщения»; «Показать ещё» просит свою секцию и не теряет фокус; пусто,
//         ожидание и часть истории названы;
//   [TS2] при запросе вкладки статусов неактивны и выбрана «Все»; после Esc и пустой строки прежний
//         статус на месте, список не перечитан; поиск снимают поданная заявка и уход из раздела;
//   [TS3] заявка открывается на «Информации», сообщение - в «Чате» на своём номере, повторно тоже;
//         поиск и открытая карточка остаются, статус находки свежий;
//   [TS4] где совпало: на месте или фрагментом в «Описании»; чужая разметка - текст; слова типов;
//   [TS5] includeAdRegister уходит только у Администратора, в том числе с «Показать ещё»;
//   [TS6] сбой одной секции не трогает другую; без связи поиска нет, после неё он уходит сам;
//   [TS7] без запроса раздел прежний: вкладки, таблица, порядок и параметры requests_list.
// Паузу, пороги и страницы стора стережёт check-request-search-store.
// Ограничение: ширины колонок и вид проверяются в браузере (57-26-SUMMARY.md).
//
// Usage: node scripts/check-trackly-request-search.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { installComponents } from './_component-harness.mjs';
import { installFakeClock } from './_fake-clock.mjs';
import { gateMain, pkgUrl, SRC } from './_rune-harness.mjs';

const REQ = 'features/requests/';
const PAGE = REQ + 'RequestsPage.svelte';
const BAR = REQ + 'RequestsSearchAndTabs.svelte';
const RESULTS = REQ + 'RequestSearchResults.svelte';
const ROW = REQ + 'RequestListRow.svelte';
const MATCH = '../../packages/requests/src/searchMatch.ts';
const KIT = '../../packages/kit/src/components/';
const INPUT = KIT + 'Input.svelte';
const abs = (rel) => path.join(SRC, rel);
const REAL = [
  PAGE,
  BAR,
  RESULTS,
  ROW,
  REQ + 'RequestsList.svelte',
  REQ + 'RequestsMasterDetail.svelte',
  INPUT,
  KIT + 'Tabs.svelte',
  KIT + 'TableRow.svelte',
];

const STUBS = {
  '@trackly/transport/ws': `const h = globalThis.__h;
  export const onWsEvent = (f) => { h.ws.add(f); return () => h.ws.delete(f); };
  export const onWsResync = (f) => { h.resync.add(f); return () => h.resync.delete(f); };
  export const connectWs = async () => () => {};`,
  '@trackly/transport/client': `export const apiCall = (n, a) => globalThis.__h.call(n, a);`,
  '$lib/stores/auth.svelte': `export const authStore = { get user() { return globalThis.__h.user; } };`,
  'svelte-spa-router': `import { createSubscriber } from 'svelte/reactivity';
  let bump = () => {};
  const subscribe = createSubscriber((update) => { bump = update; });
  let query = '';
  globalThis.__h.leave = () => { query = ''; };
  export const router = { get querystring() { subscribe(); return query; } };
  export const push = async (href) => { query = href.split('?')[1] ?? ''; bump(); };`,
};

const FIND = 'requests_search';
const FIND_TEXT = 'request_chat_search';
const NOTHING = 'Ничего не найдено';
const FAIL = 'Не удалось выполнить поиск по заявкам.';
const FAIL_TEXT = 'Не удалось выполнить поиск по сообщениям.';
const OFFLINE = 'Поиск недоступен без связи с сервером.';
const NOW = 1000;

const request = (id, extra = {}) => ({
  id,
  version: 1,
  requestType: 'repair',
  status: 'open',
  requestedByUserId: 1,
  requesterName: 'Иванов И.И.',
  printerName: `Ноутбук ${id}`,
  description: `Описание-${id}`,
  resolutionNotes: null,
  createdAtUtc: 40,
  adSubtype: null,
  ...extra,
});
const hit = (id, field, snippet, word, extra = {}) => ({
  row: {
    request: request(id, extra),
    activityAtUtc: NOW,
    last: null,
    unread: 0,
    mentions: 0,
    reactions: 0,
    muted: false,
    involved: true,
    draft: null,
  },
  field,
  snippet,
  // Сервер считает знаки Unicode, а не единицы UTF-16.
  matchStart: [...snippet.slice(0, snippet.indexOf(word))].length,
  matchLen: [...word].length,
});
const said = (messageId, extra = {}) => ({
  messageId,
  requestId: 23,
  requestType: 'cartridge_replace',
  seq: messageId * 10,
  authorName: 'Петров П.П.',
  createdAtUtc: NOW,
  snippet: `слово-${messageId}`,
  matchStart: 0,
  matchLen: 5,
  ...extra,
});
const found = (items, nextCursor = null) => ({ value: { items, nextCursor } });
const texts = (items, hasMore = false) => ({ value: { items, hasMore } });
const cursor = (id) => ({ activityAtUtc: 77, id });
const broken = { error: { code: 'Internal', message: 'сбой' } };

async function runCases(overrides) {
  const H = { ws: new Set(), resync: new Set(), user: null, calls: [], answers: {}, list: [] };
  H.call = async (name, args) => {
    H.calls.push([name, args]);
    if (name === FIND || name === FIND_TEXT) {
      const next = H.answers[name]?.shift() ?? (name === FIND ? found([]) : texts([]));
      if (next.hold) await next.hold;
      if (next.error) throw next.error;
      return next.value;
    }
    if (name === 'requests_list') return { items: H.list, total: H.list.length };
    if (name === 'requests_get') return H.list.find((r) => r.id === args.id) ?? request(args.id);
    if (name === 'requests_counts') return { inRepair: 1 };
    if (name === 'dashboard_get_all_widgets') return {};
    throw new Error(`неожиданная команда ${name}`);
  };
  globalThis.__h = H;
  const ui = await installComponents({ real: REAL.map(abs), stubs: STUBS, overrides });
  const { requestSearch } = await import(pkgUrl('requests', 'search.svelte.ts'));
  const { tabStore, setTab } = await import(pkgUrl('requests', 'chat/tabStore.svelte.ts'));
  const { watchServerLink } = await import(
    new URL('../src/features/profile/profileState.svelte.ts', import.meta.url).href
  );
  const clock = installFakeClock();
  watchServerLink();

  const bad = [];
  const ok = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };
  const eq = (code, name, got, want) =>
    ok(
      code,
      JSON.stringify(got) === JSON.stringify(want),
      `${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`,
    );

  const body = globalThis.document.body;
  const nodes = (n = body) => [n, ...n.childNodes.flatMap((c) => nodes(c))];
  const attr = (n, name) => n.getAttribute?.(name) ?? null;
  const squash = (n) => n.textContent.replace(/\s+/g, ' ').trim();
  // Стенд селекторов не знает: ровно те два, которыми экран ищет находки.
  globalThis.Element.prototype.querySelectorAll = function (selector) {
    const is = {
      'td[role="button"]': (n) => n.localName === 'td' && attr(n, 'role') === 'button',
      '[data-message]': (n) => attr(n, 'data-message') !== null,
    }[selector];
    if (!is) throw new Error(`селектор ${selector}`);
    return nodes(this).filter(is);
  };

  const input = () => nodes().find((n) => n.localName === 'input');
  const rows = () => nodes().filter((n) => n.localName === 'tr');
  const cells = (row) => nodes(row).filter((n) => n.localName === 'td');
  const messages = () => nodes().filter((n) => attr(n, 'data-message') !== null);
  const marks = (n = body) =>
    nodes(n)
      .filter((x) => x.localName === 'mark')
      .map((x) => x.textContent);
  const tabs = () => nodes().filter((n) => attr(n, 'role') === 'tab');
  const activeTab = () =>
    tabs()
      .filter((t) => attr(t, 'aria-selected') === 'true')
      .map(squash);
  const lists = () => H.calls.filter(([n]) => n === 'requests_list').map(([, a]) => a);
  const sent = (name = FIND) => H.calls.filter(([n]) => n === name).map(([, a]) => a);
  const detail = () => ui.one('RequestDetail');

  /** svelte слушает корень и сам ищет обработчик по composedPath. */
  const fire = async (el, init) => {
    if (!el) throw new Error(`нет элемента для ${init.type}`);
    const chain = [];
    for (let x = el; x; x = x.parentNode) chain.push(x);
    chain.push(globalThis.document);
    const e = { target: el, cancelBubble: false, composedPath: () => chain, ...init };
    e.preventDefault = e.stopPropagation = () => {};
    for (const node of chain) {
      Object.defineProperty(e, 'currentTarget', { configurable: true, value: node });
      node.fire(e, false);
    }
    await settle();
  };
  const settle = async () => {
    await clock.flush();
    await ui.settle();
  };
  const click = (el) => fire(el, { type: 'click' });
  const type = async (value) => {
    const el = input();
    el.value = value;
    await fire(el, { type: 'input' });
    await clock.advance(300);
    await settle();
  };

  let app;
  const start = async (role, list = [request(1), request(2)]) => {
    await ui.closeAll();
    Object.assign(H, { user: { id: 9, role }, list, answers: {}, calls: [] });
    setTab('info');
    H.leave?.();
    app = await ui.open(abs(PAGE));
  };
  const answer = (requests, chat) => {
    H.answers = { [FIND]: requests, [FIND_TEXT]: chat };
  };
  const has = (t) => app.text().includes(t);
  /** Упавший случай - нарушение, а не падение гейта. */
  const guard = async (code, run) => {
    try {
      await run();
    } catch (e) {
      bad.push(`[${code}] случай сорвался: ${e?.message ?? JSON.stringify(e)}`);
    }
  };

  await guard('TS7', async () => {
    for (const [role, mine] of [
      ['admin', null],
      ['manager', null],
      ['employee', 9],
    ]) {
      await start(role, [request(2), request(5, { status: 'completed' }), request(1)]);
      eq('TS7', `${role}: параметры списка`, lists().at(-1), {
        filter: {
          status: null,
          requestType: null,
          assignedToUserId: null,
          requestedByUserId: mine,
        },
        pagination: { offset: 0, limit: 100 },
      });
      eq('TS7', `${role}: вкладки`, tabs().map(squash), [
        'Все',
        'Созданные',
        'В работе',
        'В ремонте 1',
        'Выполненные',
        'Отклонённые',
        'Отменённые',
      ]);
      ok(
        'TS7',
        tabs().every((t) => !t.disabled),
        `${role}: вкладки неактивны без запроса`,
      );
      eq('TS7', `${role}: таблица`, ui.seen('Table').length, 1);
      eq(
        'TS7',
        `${role}: строки`,
        rows().map((r) => cells(r).map(squash)),
        [
          ['Иванов И.И. 16 мин. назад', 'Ремонт', 'Описание-2', 'Создана'],
          ['Иванов И.И. 16 мин. назад', 'Ремонт', 'Описание-5', 'Выполнена'],
          ['Иванов И.И. 16 мин. назад', 'Ремонт', 'Описание-1', 'Создана'],
        ],
      );
      eq('TS7', `${role}: подсветки нет`, marks(), []);
      eq('TS7', `${role}: поиск сам не уходит`, [...sent(), ...sent(FIND_TEXT)], []);
      const el = input();
      eq(
        'TS7',
        `${role}: поле`,
        ['type', 'placeholder', 'maxlength'].map((a) => attr(el, a)),
        ['search', 'Номер, описание, устройство, автор или текст сообщения', '200'],
      );
      const label = nodes().find((n) => n.localName === 'label');
      eq(
        'TS7',
        `${role}: подпись поля`,
        [squash(label), attr(label, 'for')],
        ['Поиск по заявкам', attr(el, 'id')],
      );
    }
    await start('admin', []);
    eq('TS7', 'пустой список', ui.one('Table').emptyTitle, 'Заявок пока нет');
  });

  await guard('TS1', async () => {
    await start('manager');
    answer(
      [found([hit(7, 'description', 'слово', 'слово'), hit(8, 'number', '8', '8')], cursor(6))],
      [texts([said(40), said(30)], true)],
    );
    await type(' слово ');
    eq(
      'TS1',
      'запросы',
      [sent(), sent(FIND_TEXT)],
      [[{ query: 'слово', limit: 20 }], [{ query: 'слово', limit: 20 }]],
    );
    eq('TS1', 'таблица убрана', ui.seen('Table').length, 0);
    eq(
      'TS1',
      'порядок',
      nodes()
        .filter((n) => ['h2', 'tr'].includes(n.localName) || attr(n, 'data-message') !== null)
        .map((n) => (n.localName === 'tr' ? squash(cells(n)[2]) : squash(n).slice(0, 10))),
      ['Заявки', 'Описание: слово', 'Номер: 8', 'Сообщения', 'Заявка №23', 'Заявка №23'],
    );
    ok(
      'TS1',
      /^Заявка №23 · Замена картриджа сегодня, \d\d:\d\d Петров П\.П\. слово-40$/.test(
        squash(messages()[0]),
      ),
      `сообщение: ${squash(messages()[0])}`,
    );

    const more = () =>
      nodes().filter((n) => n.localName === 'button' && squash(n) === 'Показать ещё');
    eq('TS1', '«ещё» у обеих секций', more().length, 2);
    H.answers = { [FIND_TEXT]: [texts([said(20)])] };
    await click(more()[1]);
    eq(
      'TS1',
      'страница сообщений',
      [sent().length, sent(FIND_TEXT).at(-1)],
      [1, { query: 'слово', limit: 20, beforeId: 30 }],
    );
    eq('TS1', 'сообщений', messages().length, 3);
    eq('TS1', 'фокус после «ещё»', attr(document.activeElement, 'data-message'), '30');
    H.answers = { [FIND]: [found([hit(5, 'number', '5', '5')])] };
    await click(more()[0]);
    eq('TS1', 'страница заявок', sent().at(-1), { query: 'слово', limit: 20, cursor: cursor(6) });
    eq('TS1', 'заявок', rows().length, 3);
    eq('TS1', 'фокус на заявке', attr(document.activeElement, 'id'), 'request-row-8');
    eq('TS1', 'больше просить нечего', more().length, 0);

    let release;
    answer([{ hold: new Promise((r) => (release = r)), ...found([]) }], []);
    await type('ъъ');
    ok('TS1', ui.seen('Spinner').length === 1 && !has(NOTHING), `ожидание: ${app.text()}`);
    release();
    await settle();
    ok('TS1', has(NOTHING) && ui.seen('Spinner').length === 0, `пусто: ${app.text()}`);
    ok('TS1', !has('Сообщения'), 'заголовок пустой секции');
    answer([], [texts([], true)]);
    await type('ъщ');
    ok(
      'TS1',
      has('В недавних сообщениях заявок совпадений нет') &&
        has('Просмотрена только часть истории.') &&
        !has(NOTHING),
      `часть истории: ${app.text()}`,
    );
  });

  await guard('TS2', async () => {
    await start('employee');
    await app.click('Созданные');
    eq(
      'TS2',
      'статус до поиска',
      [activeTab(), lists().at(-1).filter.status],
      [['Созданные'], 'open'],
    );
    const before = lists().length;
    const searching = async () => {
      await type('слово');
      eq('TS2', 'при запросе выбрана «Все»', activeTab(), ['Все']);
      ok(
        'TS2',
        tabs().every((t) => t.disabled),
        'вкладки активны при запросе',
      );
    };
    const back = (how) => {
      eq(
        'TS2',
        how,
        [activeTab(), input().value, requestSearch.active],
        [['Созданные'], '', false],
      );
      ok(
        'TS2',
        tabs().every((t) => !t.disabled),
        `${how}: вкладки неактивны`,
      );
      eq('TS2', `${how}: таблица`, ui.seen('Table').length, 1);
      eq('TS2', `${how}: список не перечитан`, lists().length, before);
    };
    await searching();
    await fire(input(), { type: 'keydown', key: 'Enter' });
    ok('TS2', requestSearch.active, 'поиск снят другой клавишей');
    await fire(input(), { type: 'keydown', key: 'Escape' });
    back('Esc');
    await searching();
    await type('');
    back('пустая строка');

    await searching();
    ui.one('RequestFormModal').onSuccess(request(3));
    await settle();
    eq(
      'TS2',
      'поданная заявка',
      [requestSearch.active, input().value, detail().request?.id],
      [false, '', 3],
    );
    await searching();
    await app.close();
    eq('TS2', 'ушли из раздела', requestSearch.active, false);
  });

  await guard('TS3', async () => {
    for (const role of ['admin', 'employee']) {
      await start(role);
      await click(cells(rows()[1])[0]);
      eq('TS3', `${role}: до поиска`, detail().request?.id, 2);
      answer([found([hit(7, 'number', '7', '7')])], [texts([said(40, { seq: 812 })])]);
      setTab('chat');
      await type('слово');
      eq('TS3', `${role}: карточка осталась`, detail().request?.id, 2);
      const at = () => [detail().request?.id, tabStore.active, detail().jumpSeq];
      await click(cells(rows()[0])[2]);
      eq('TS3', `${role}: заявка`, at(), [7, 'info', null]);
      ok('TS3', /\bselected\b/.test(rows()[0].className), 'открытая заявка не выделена');
      await click(messages()[0]);
      eq('TS3', `${role}: сообщение`, at(), [23, 'chat', 812]);
      await fire(cells(rows()[0])[0], { type: 'keydown', key: 'Enter' });
      eq('TS3', `${role}: Enter`, at(), [7, 'info', null]);
      await click(messages()[0]);
      eq('TS3', `${role}: сообщение повторно`, at(), [23, 'chat', 812]);
      eq('TS3', `${role}: поиск на месте`, [input().value, sent().length], ['слово', 1]);
    }
    // Статус сменили в открытой карточке: снимок в находке уже старый.
    await click(cells(rows()[0])[0]);
    H.list = [request(7, { status: 'completed' })];
    detail().onTransition();
    await settle();
    eq('TS3', 'статус находки', squash(cells(rows()[0])[3]), 'Выполнена');
  });

  await guard('TS4', async () => {
    await start('admin');
    const view = async (item) => {
      answer([found([item])], []);
      await type(`запрос ${(view.n = (view.n ?? 0) + 1)}`);
      const [author, , desc] = cells(rows()[0]);
      return [
        squash(author).replace(' 16 мин. назад', ''),
        squash(desc),
        attr(desc, 'title'),
        marks(),
      ];
    };
    const WHO = 'Иванов И.И.';
    const TEXT = '…😀 до <b>жир</b> после';
    for (const [field, word] of [
      ['subject', 'Устройство'],
      ['author', 'Автор'],
      ['inventory', 'Инв. №'],
      ['category', 'Категория'],
      ['resolution', 'Итог'],
    ])
      eq('TS4', field, await view(hit(7, field, TEXT, 'жир')), [
        WHO,
        `${word}: ${TEXT}`,
        `${word}: ${TEXT}`,
        ['жир'],
      ]);
    eq('TS4', 'номер', await view(hit(118, 'number', '118', '11')), [
      WHO,
      'Номер: 118',
      'Номер: 118',
      ['11'],
    ]);
    eq('TS4', 'фамилия', await view(hit(7, 'author', WHO, 'Иван')), [
      WHO,
      'Описание-7',
      'Описание-7',
      ['Иван'],
    ]);
    eq('TS4', 'инициалы', (await view(hit(7, 'author', WHO, 'И.И.')))[1], `Автор: ${WHO}`);
    const near = 'Экран <i> мигает и гудит';
    eq(
      'TS4',
      'начало описания',
      await view(hit(7, 'description', near, 'мигает', { description: near })),
      [WHO, near, near, ['мигает']],
    );
    const long = 'Не открывается общая папка';
    eq(
      'TS4',
      'дальше начала',
      await view(hit(7, 'description', '…общая папка', 'общая', { description: long })),
      [WHO, 'Описание: …общая папка', long, ['общая']],
    );
    const cart = {
      requestType: 'cartridge_replace',
      printerName: 'Принтер 2',
      description: 'Принтер бледный',
    };
    eq('TS4', 'принтер', await view(hit(7, 'subject', 'Принтер 2', 'Прин', cart)), [
      WHO,
      'Принтер 2',
      'Принтер 2',
      ['Прин'],
    ]);
    eq(
      'TS4',
      'дальше в названии',
      (await view(hit(7, 'subject', '…(цех)', 'цех', cart)))[1],
      'Принтер: …(цех)',
    );
    eq(
      'TS4',
      'описание картриджа не видно',
      (await view(hit(7, 'description', cart.description, 'Принтер', cart)))[1],
      'Описание: Принтер бледный',
    );
    answer([], [texts([said(5, { snippet: '😀 до <b>жир</b>', matchStart: 8, matchLen: 3 })])]);
    await type('жир');
    ok('TS4', squash(messages()[0]).endsWith('😀 до <b>жир</b>'), squash(messages()[0]));
    eq('TS4', 'подсветка сообщения', marks(), ['жир']);
    const types = ['cartridge_replace', 'repair', 'free_form', 'new_kind'];
    answer(
      [],
      [texts(types.map((requestType, i) => said(9 - i, { requestType, authorName: null })))],
    );
    await type('слово');
    eq(
      'TS4',
      'слова типов и сообщения без автора',
      messages().map((m) => squash(m).replace(/сегодня, \d\d:\d\d /, '')),
      ['Замена картриджа', 'Ремонт', 'Свободная форма', 'Свободная форма'].map(
        (word, i) => `Заявка №23 · ${word} слово-${9 - i}`,
      ),
    );
    for (const f of [RESULTS, ROW]) {
      let src = fs.readFileSync(abs(f), 'utf8');
      for (const [from, to] of overrides[abs(f)] ?? []) src = src.replace(from, () => to);
      ok('TS4', !/\{@html/.test(src), `{@html} в ${f}`);
    }
  });

  await guard('TS5', async () => {
    for (const role of ['admin', 'manager', 'employee']) {
      await start(role);
      answer([found([hit(7, 'number', '7', '7')], cursor(7))], []);
      await type('слово');
      await app.click('Показать ещё');
      eq(
        'TS5',
        role,
        sent().map((a) => ('includeAdRegister' in a ? a.includeAdRegister : 'нет')),
        [...Array(2).fill(role === 'admin' ? true : 'нет')],
      );
    }
  });

  await guard('TS6', async () => {
    await start('manager');
    answer([broken, found([hit(7, 'number', '7', '7')])], [texts([said(40)])]);
    await type('слово');
    ok(
      'TS6',
      has(FAIL) && !has(FAIL_TEXT) && has('слово-40') && !has(NOTHING),
      `сбой заявок: ${app.text()}`,
    );
    await app.click('Повторить');
    ok('TS6', !has(FAIL) && rows().length === 1, `повтор заявок: ${app.text()}`);
    eq('TS6', 'сообщения не перечитаны', sent(FIND_TEXT).length, 1);
    answer([found([hit(7, 'number', '7', '7')])], [broken]);
    await type('слова');
    ok('TS6', has(FAIL_TEXT) && !has(FAIL) && rows().length === 1, `сбой сообщений: ${app.text()}`);

    answer([broken, found([hit(8, 'number', '8', '8')])], [broken, texts([said(41)])]);
    for (const f of [...H.ws]) f({ type: 'ws_lost' });
    await type('связь');
    ok('TS6', has(OFFLINE) && !has(FAIL) && !has('Повторить'), `без связи: ${app.text()}`);
    for (const f of [...H.resync]) f();
    await settle();
    ok(
      'TS6',
      !has(OFFLINE) && has('Номер: 8') && has('слово-41') && !has('Не удалось'),
      `связь вернулась: ${app.text()}`,
    );
  });

  await ui.closeAll();
  return bad;
}

const mutants = [
  [
    'сообщения выше заявок',
    RESULTS,
    '    {#if requests.items.length > 0}\n',
    '    {#each messages.items as m (m.messageId)}<h2>{m.snippet}</h2>{/each}\n    {#if requests.items.length > 0}\n',
    'TS1',
  ],
  [
    '«ещё» просит не ту секцию',
    RESULTS,
    'run(section, loadMoreHits)',
    "run('requests', loadMoreHits)",
    'TS1',
  ],
  ['«ещё» теряет фокус', RESULTS, '(last ?? box)?.focus(', '(last ?? box)?.contains(', 'TS1'],
  ['«Ничего не найдено» нет', RESULTS, 'nothingFound()}', 'false}', 'TS1'],
  ['поиска не видно', RESULTS, '{#if requests.loading || messages.loading}', '{#if false}', 'TS1'],
  ['о части истории не сказано', RESULTS, '{#if messages.partial}', '{#if false}', 'TS1'],
  [
    'таблица остаётся на экране',
    PAGE,
    '        {:else}\n          <RequestsList',
    '        {/if}\n        {#if true}\n          <RequestsList',
    'TS1',
  ],
  ['вкладки при запросе активны', BAR, '      disabled: requestSearch.active,\n', '', 'TS2'],
  [
    'выбран прежний статус',
    BAR,
    "requestSearch.active ? 'null' : String(filter.status)",
    'String(filter.status)',
    'TS2',
  ],
  [
    'поиск сбрасывает статус',
    BAR,
    '    searchRequests(value,',
    '    onFilterChange({ ...filter, status: null });\n    searchRequests(value,',
    'TS2',
  ],
  ['Esc не очищает', BAR, "if (e.key !== 'Escape' ||", 'if (true ||', 'TS2'],
  ['очищает любая клавиша', BAR, "e.key !== 'Escape' || ", '', 'TS2'],
  ['поле хранит прежний запрос', BAR, "if (!requestSearch.active) query = '';", '', 'TS2'],
  [
    'поданная заявка поиск не снимает',
    PAGE,
    '    // Среди находок её не видно.\n    clearRequestSearch();\n',
    '',
    'TS2',
  ],
  [
    'уход из раздела поиск не снимает',
    PAGE,
    '      disposed = true;\n      clearRequestSearch();\n',
    '      disposed = true;\n',
    'TS2',
  ],
  [
    'заявка открывается на чате',
    RESULTS,
    "openRequestTarget(id, 'info')",
    "openRequestTarget(id, 'chat')",
    'TS3',
  ],
  [
    'сообщение теряет номер',
    RESULTS,
    "openRequestTarget(it.requestId, 'chat', it.seq)",
    "openRequestTarget(it.requestId, 'chat', it.messageId)",
    'TS3',
  ],
  [
    'щелчок снимает поиск',
    RESULTS,
    "onclick={() => openRequestTarget(id, 'info')}",
    "onclick={() => { openRequestTarget(id, 'info'); requestSearch.active = false; }}",
    'TS3',
  ],
  ['статус находки старый', RESULTS, 'fresh(id) ?? hit.row.request', 'hit.row.request', 'TS3'],
  [
    'открытая заявка не выделена',
    RESULTS,
    'selected={id === selectedId}',
    'selected={false}',
    'TS3',
  ],
  ['фрагмента скрытого поля нет', ROW, '{#if elsewhere !== null && found}', '{#if false}', 'TS4'],
  ['поле не названо', MATCH, "author: 'Автор'", "author: ''", 'TS4'],
  [
    'принтер назван устройством',
    MATCH,
    "requestType === 'cartridge_replace' ? 'Принтер' : ",
    '',
    'TS4',
  ],
  ['подсветка обрезанного имени', ROW, " && found.before === ''", '', 'TS4'],
  [
    'дальнее описание «видно»',
    MATCH,
    '!text.startsWith(upTo)',
    '!text.includes(found.match)',
    'TS4',
  ],
  [
    'описание картриджа «видно»',
    ROW,
    "request.requestType === 'cartridge_replace' ? 'subject' : 'description'",
    "'description'",
    'TS4',
  ],
  [
    'слово типа своё',
    RESULTS,
    '{requestTypeLabel(it.requestType)}',
    "{it.requestType === 'repair' ? 'Починка' : requestTypeLabel(it.requestType)}",
    'TS4',
  ],
  ['нет подсветки', ROW, "{#if parts.match !== ''}", '{#if false}', 'TS4'],
  [
    'разметка исполняется',
    RESULTS,
    '>{parts.before}',
    '>{#if false}{@html parts.before}{/if}{parts.before}',
    'TS4',
  ],
  [
    'AD ищет и Менеджер',
    BAR,
    "_identity?.role === 'admin'",
    "_identity?.role !== 'employee'",
    'TS5',
  ],
  ['AD не ищет Администратор', BAR, "_identity?.role === 'admin'", 'false', 'TS5'],
  [
    'сбой сообщений прячет заявки',
    RESULTS,
    '    {#if requests.items.length > 0}\n',
    '    {#if requests.items.length > 0 && !messages.error}\n',
    'TS6',
  ],
  [
    'сбой назван чужим',
    RESULTS,
    "'Не удалось выполнить поиск по сообщениям.'",
    "'Не удалось выполнить поиск по заявкам.'",
    'TS6',
  ],
  ['без связи видны сбои', RESULTS, '{#if serverLink.lost}', '{#if false}', 'TS6'],
  ['после связи не повторён', RESULTS, 'if (wasLost && !serverLink.lost)', 'if (false)', 'TS6'],
  ['находки и без запроса', PAGE, '{#if requestSearch.active}', '{#if true}', 'TS7'],
  ['вкладки неактивны всегда', BAR, 'disabled: requestSearch.active', 'disabled: true', 'TS7'],
  [
    'порядок списка изменён',
    PAGE,
    'items = resp.items;',
    'items = [...resp.items].sort((a, b) => a.id - b.id);',
    'TS7',
  ],
  ['предела ввода нет', INPUT, '    {maxlength}\n', '', 'TS7'],
  ['поле без подписи', BAR, 'for="requests-search-input"', 'for="x"', 'TS7'],
].map(([name, file, from, to, expect]) => ({ name, file, from, to, expect }));

await gateMain({
  tag: '[check-trackly-request-search]',
  scriptUrl: import.meta.url,
  runCases,
  mutants,
});
