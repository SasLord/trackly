#!/usr/bin/env node
// [check-request-search] Гейт секции «Заявки» в поиске раздела «Чат» (Фаза 56, план 32; RCH-12,
// D-16, T-56-32-01, T-56-32-02).
//
// Исполняет НАСТОЯЩИЕ SidebarPanel, MessageSearchResults, RequestSearchResults, сторы поиска,
// chatHost.ts Trackly и requestTarget. Поле поиска - проба SearchProbe; заглушены сеть, роутер,
// вход и остальные компоненты (_component-harness), часы подменные (_fake-clock).
//
//   [Q1] поздний ответ прежнего запроса отброшен; серия ввода - один запрос;
//   [Q2] «Показать ещё» продолжает с beforeId последнего, страница дописана без повторов;
//        «ещё» не относится к новому запросу; сорвавшаяся страница просится с того же места;
//   [Q3] сбой одной секции не прячет другую и не даёт «Ничего не найдено»;
//   [Q4] запрос из одного знака не уходит;
//   [Q5] хост без requestSearch: вызовов нет, секции нет, «Ничего не найдено» работает;
//   [Q6] «Ничего не найдено»: только когда пусты все секции и никто не грузится, и один раз;
//   [Q7] щелчок передаёт requestId и seq, повторный тоже; хост в браузере ведёт в чат заявки с
//        новой ссылкой каждый раз, в десктопе поля нет;
//   [Q8] HTML вместо JSON и чужая форма - ошибка секции, «Повторить» работает;
//   [Q9] пустая страница с hasMore: «ещё» не предлагается, сказано о частичном просмотре; непустая
//        страница с hasMore догрузку не останавливает;
//   [Q10] смена пользователя и уход из раздела стирают находки и отменяют ответ в пути;
//   [Q11] порядок секций, слова типов как в labels.ts пакета заявок, автор, подсветка, разметка в тексте
//        остаётся текстом;
//   [Q12] секция «Сообщения» в тупике ведёт себя как Q9: «ещё» не повторяет тот же запрос;
//   [L1] в link-ui прежнего поиска чата нет: ни стора, ни секции, ни поля хоста. Слово requestSearch
//        разрешено только стору раздела «Заявки» (@trackly/requests/search.svelte).
// Секция живёт в чате до плана 57-27: он уберёт её и перенацелит этот гейт. Те же случаи на новом сторе
// раздела «Заявки» стережёт check-request-search-store.
// Ограничение: вид, фокус и сам переход к сообщению проверяются в приложении.
//
// Usage: node scripts/check-request-search.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { installComponents } from './_component-harness.mjs';
import { installFakeClock } from './_fake-clock.mjs';
import { REPO, walk } from './_roots.mjs';
import { gateMain, PKGS, pkgUrl, srcUrl, UI } from './_rune-harness.mjs';

const CHAT = '../../packages/chat/src/';
const PANEL = CHAT + 'components/SidebarPanel.svelte';
const ROWS = CHAT + 'components/RequestSearchResults.svelte';
const STORE = CHAT + 'stores/requestSearch.svelte.ts';
const MESSAGES = CHAT + 'stores/messageSearch.svelte.ts';
const HOST = 'features/chat/chatHost.ts';
const PROBE = path.join(UI, 'scripts/fixtures/request-search/SearchProbe.svelte');
const comp = (name) => path.join(PKGS, 'chat/src/components', name);

const STUBS = {
  '@trackly/transport/ws': `export const onWsEvent = () => () => {};
  export const onWsResync = () => () => {};`,
  '@trackly/transport/client': `export const apiCall = async () => ({});`,
  '$lib/stores/auth.svelte': `export const authStore = { user: { id: 1, role: 'admin' } };`,
  'svelte-spa-router': `export const push = async (href) => { globalThis.__h.pushed.push(href); };`,
  './SearchBar.svelte': `export { default } from ${JSON.stringify(pathToFileURL(PROBE).href)};`,
};

const NOTHING = 'Ничего не найдено';
const FAIL = 'Не удалось выполнить поиск по заявкам.';
const PARTIAL = 'Просмотрена только часть истории';

const hit = (id, extra = {}) => ({
  messageId: id,
  requestId: 23,
  requestType: 'repair',
  seq: id * 10,
  authorName: 'Петров П.П.',
  createdAtUtc: 1_000_000,
  snippet: `найдено-${id}`,
  matchStart: 0,
  matchLen: 7,
  ...extra,
});
const msg = (id) => ({
  messageId: id,
  conversationId: 7,
  seq: id,
  createdAtUtc: 1_000_000,
  authorFullName: 'Иванов И.И.',
  conversationTitle: 'Склад',
  snippet: `беседа-${id}`,
  matchStart: 0,
  matchLen: 6,
});
/** Прежний поиск чата в исходнике Link. */
function chatSearchIn(src) {
  if (/chatRequestSearch|RequestSearchResults|stores\/requestSearch/.test(src)) return true;
  if (!/\brequestSearch\b/.test(src)) return false;
  const own = /import \{[^}]*\brequestSearch\b[^}]*\} from '@trackly\/requests\/search\.svelte'/;
  return (
    !own.test(src) || /\.requestSearch\b|\brequestSearch\s*\??:|\brequestSearch\s*=[^=]/.test(src)
  );
}
const NEW_IMPORT =
  "import { clearRequestSearch, requestSearch } from '@trackly/requests/search.svelte';\n";
const L1_SAMPLES = [
  [`${NEW_IMPORT}const on = requestSearch.active;`, false],
  ["import { chatRequestSearch } from '@trackly/chat/stores/requestSearch.svelte';", true],
  ["import { searchRequests } from '@trackly/chat/stores/requestSearch.svelte';", true],
  ["import R from '@trackly/chat/components/RequestSearchResults.svelte';", true],
  ['setChatHost({ requestSearch: { open } });', true],
  [`${NEW_IMPORT}setChatHost({ requestSearch: { open } });`, true],
  [`${NEW_IMPORT}host.requestSearch = { open };`, true],
  ['const on = requestSearch.active;', true],
];
const page = (items, hasMore = false) => ({ value: { items, hasMore } });

async function runCases(overrides) {
  const H = { calls: [], pushed: [], opened: [], answers: {}, type: null };
  globalThis.__h = H;
  const ui = await installComponents({
    real: [
      comp('SidebarPanel.svelte'),
      comp('MessageSearchResults.svelte'),
      comp('RequestSearchResults.svelte'),
      PROBE,
    ],
    stubs: STUBS,
    overrides,
  });
  const { setChatHost, getChatHost } = await import(pkgUrl('chat', 'host.ts'));
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const { chatRequestSearch: S } = await import(pkgUrl('chat', 'stores/requestSearch.svelte.ts'));
  const { installChatHost } = await import(srcUrl(HOST));
  const clock = installFakeClock();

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

  const empty = {
    im_search: page([]),
    request_chat_search: page([]),
    im_people_search: { value: [] },
    im_everyone_overview: { value: { memberCount: 3, left: [] } },
  };
  const host = (requestSearch) => ({
    userId: () => 1,
    now: () => 1_000_000,
    call: async (name, args) => {
      H.calls.push({ name, args });
      const next = H.answers[name]?.shift() ?? empty[name] ?? { value: null };
      if (next.hold) await next.hold;
      if (next.error) throw next.error;
      return next.value;
    },
    ...(requestSearch ? { requestSearch } : {}),
  });
  const open = { open: (...a) => H.opened.push(a) };
  const sent = (name = 'request_chat_search') =>
    H.calls.filter((c) => c.name === name).map((c) => c.args);

  /** Чистый экран: свои ответы сервера по очереди для каждой операции. */
  const start = async (answers = {}, requestSearch = open) => {
    await ui.closeAll();
    scoped.resetUserScoped();
    Object.assign(H, { calls: [], opened: [], pushed: [], answers });
    setChatHost(host(requestSearch));
    const v = await ui.open(comp('SidebarPanel.svelte'), {
      conversations: [],
      meId: 1,
      onopen() {},
      oncompose() {},
      onjump: async () => {},
    });
    const settle = async () => {
      await clock.flush();
      await ui.settle();
    };
    return {
      ...v,
      settle,
      /** Нет кнопки - нарушение кейса, а не падение гейта. */
      press: (code, label) => v.click(label).catch((e) => ok(code, false, e.message)),
      has: (t) => v.text().includes(t),
      count: (t) => v.text().split(t).length - 1,
      type: async (q, ms = 300) => {
        H.type(q);
        await ui.settle();
        await clock.advance(ms);
        await settle();
      },
    };
  };
  const held = () => {
    let release;
    const hold = new Promise((r) => (release = r));
    return { hold, release };
  };
  const ids = () => S.items.map((i) => i.messageId);

  // Q1
  {
    const old = held();
    const v = await start({
      request_chat_search: [{ hold: old.hold, ...page([hit(1)]) }, page([hit(2)])],
    });
    await v.type('то', 50);
    await v.type('тон', 50);
    eq('Q1', 'запрос раньше паузы', sent(), []);
    await v.type('тоне');
    eq('Q1', 'серия ввода', sent(), [{ query: 'тоне' }]);
    await v.type('тонер');
    old.release();
    await v.settle();
    eq('Q1', 'поздний ответ', ids(), [2]);
    ok('Q1', !v.has('найдено-1') && v.has('найдено-2'), `на экране: ${v.text()}`);
  }

  // Q2
  {
    const v = await start({
      request_chat_search: [
        page([hit(30), hit(20)], true),
        { error: new Error('обрыв') },
        page([hit(10)]),
      ],
    });
    await v.type('тонер');
    await v.press('Q2', 'Показать ещё');
    ok('Q2', v.has(FAIL) && v.has('найдено-30'), `после сбоя страницы: ${v.text()}`);
    await v.press('Q2', 'Повторить');
    eq('Q2', 'запросы', sent(), [
      { query: 'тонер' },
      { query: 'тонер', beforeId: 20 },
      { query: 'тонер', beforeId: 20 },
    ]);
    eq('Q2', 'страницы', ids(), [30, 20, 10]);
    ok('Q2', !v.has('Показать ещё') && !v.has(FAIL), `конец выдачи: ${v.text()}`);
  }
  {
    const next = held();
    const v = await start({
      request_chat_search: [page([hit(30)], true), { hold: next.hold, ...page([hit(9)]) }],
    });
    await v.type('тонер');
    await v.type('тонера');
    ok('Q2', !v.has('Показать ещё'), '«ещё» прежней выдачи при новом запросе');
    next.release();
    await v.settle();
    eq('Q2', 'новая выдача', ids(), [9]);
  }

  // Q3
  {
    const v = await start({
      im_search: [page([msg(5)])],
      request_chat_search: [{ error: new Error('сбой') }],
    });
    await v.type('тонер');
    ok('Q3', v.has('беседа-5') && v.has(FAIL), `сбой заявок: ${v.text()}`);
    const w = await start({
      im_search: [{ error: new Error('сбой') }],
      request_chat_search: [page([hit(5)])],
    });
    await w.type('тонер');
    ok('Q3', w.has('найдено-5') && w.has('Не удалось выполнить поиск.'), `сбой бесед: ${w.text()}`);
    const x = await start({ request_chat_search: [{ error: new Error('сбой') }] });
    await x.type('тонер');
    ok('Q3', x.has(FAIL) && !x.has(NOTHING), `сбой при пустых беседах: ${x.text()}`);
  }

  // Q4
  {
    const v = await start();
    await v.type(' т ');
    eq('Q4', 'один знак', sent(), []);
    await v.type('то');
    eq('Q4', 'два знака', sent(), [{ query: 'то' }]);
    await v.type('т');
    ok('Q4', sent().length === 1 && S.query === '', 'снова один знак: поиск не снят');
  }

  // Q5
  {
    const v = await start({ request_chat_search: [page([hit(5)])] }, null);
    await v.type('тонер');
    eq('Q5', 'вызовы без возможности хоста', sent(), []);
    ok('Q5', sent('im_search').length === 1, 'поиск по беседам не ушёл');
    ok('Q5', !v.has('Заявк') && v.count(NOTHING) === 1, `на экране: ${v.text()}`);
  }

  // Q6
  {
    const v = await start({ request_chat_search: [page([hit(5)])] });
    await v.type('тонер');
    ok('Q6', v.has('найдено-5') && !v.has(NOTHING), `заявка найдена: ${v.text()}`);
    const w = await start({ im_search: [page([msg(5)])] });
    await w.type('тонер');
    ok('Q6', w.has('беседа-5') && !w.has(NOTHING), `беседа найдена: ${w.text()}`);
    const wait = held();
    const x = await start({ request_chat_search: [{ hold: wait.hold, ...page([]) }] });
    await x.type('тонер');
    ok('Q6', !x.has(NOTHING), 'сказано до ответа заявок');
    wait.release();
    await x.settle();
    eq('Q6', 'пусто везде', x.count(NOTHING), 1);
  }

  // Q7
  {
    const v = await start({ request_chat_search: [page([hit(5, { requestId: 41, seq: 812 })])] });
    await v.type('тонер');
    const row = v.labels().find((l) => l.includes('найдено-5'));
    await v.press('Q7', row);
    await v.press('Q7', row);
    eq('Q7', 'что получил хост', H.opened, [
      [41, 812],
      [41, 812],
    ]);
    installChatHost();
    const inBrowser = getChatHost().requestSearch;
    inBrowser?.open(41, 812);
    inBrowser?.open(41, 812);
    ok(
      'Q7',
      H.pushed.length === 2 &&
        H.pushed.every((h) => h.startsWith('#/requests?id=41&tab=chat&seq=812&')),
      `ссылки: ${JSON.stringify(H.pushed)}`,
    );
    ok('Q7', H.pushed[0] !== H.pushed[1], 'повторный щелчок даёт ту же ссылку');
    globalThis.window.__TAURI_INTERNALS__ = {};
    installChatHost();
    ok('Q7', getChatHost().requestSearch === undefined, 'в десктопе поле задано');
    delete globalThis.window.__TAURI_INTERNALS__;
  }

  // Q8
  for (const [name, value] of [
    ['HTML', '<!doctype html><html></html>'],
    ['без номера заявки', { items: [hit(5, { requestId: undefined })], hasMore: false }],
    ['hasMore не признак', { items: [], hasMore: 'нет' }],
    ['нет items', { hasMore: false }],
  ]) {
    const v = await start({ request_chat_search: [{ value }, page([hit(6)])] });
    await v.type('тонер');
    ok('Q8', S.error && v.has(FAIL) && !v.has(NOTHING), `${name}: ${v.text()}`);
    await v.press('Q8', 'Повторить');
    await clock.advance(300);
    await v.settle();
    ok('Q8', v.has('найдено-6') && !v.has(FAIL), `${name}, повтор: ${v.text()}`);
  }

  // Q9
  {
    const v = await start({ request_chat_search: [page([], true)] });
    await v.type('ъщ');
    ok('Q9', v.has(PARTIAL) && !v.has(NOTHING) && !v.has('Показать ещё'), `сразу: ${v.text()}`);
    const w = await start({
      request_chat_search: [page([hit(30)], true), page([hit(20)], true), page([], true)],
    });
    await w.type('ъщ');
    await w.press('Q9', 'Показать ещё');
    ok('Q9', w.has('Показать ещё') && !w.has(PARTIAL), `догрузка остановлена раньше: ${w.text()}`);
    await w.press('Q9', 'Показать ещё');
    eq('Q9', 'выдача', ids(), [30, 20]);
    ok('Q9', w.has(PARTIAL) && !w.has('Показать ещё'), `тупик не назван: ${w.text()}`);
    eq(
      'Q9',
      'курсоры',
      sent().map((a) => a.beforeId ?? null),
      [null, 30, 20],
    );
  }

  // Q12
  {
    const v = await start({ im_search: [page([], true)] });
    await v.type('ъщ');
    ok('Q12', v.has(PARTIAL) && !v.has(NOTHING) && !v.has('Показать ещё'), `сразу: ${v.text()}`);
    const late = held();
    const w = await start({
      im_search: [
        page([msg(30)], true),
        page([msg(20)], true),
        page([], true),
        { hold: late.hold, ...page([]) },
      ],
    });
    await w.type('ъщ');
    await w.press('Q12', 'Показать ещё');
    ok('Q12', w.has('Показать ещё') && !w.has(PARTIAL), `догрузка остановлена раньше: ${w.text()}`);
    await w.press('Q12', 'Показать ещё');
    ok('Q12', w.has('беседа-30') && w.has('беседа-20'), `находки пропали: ${w.text()}`);
    ok(
      'Q12',
      w.has('Более старые сообщения не просмотрены') && w.has(PARTIAL) && !w.has('Показать ещё'),
      `тупик не назван: ${w.text()}`,
    );
    eq(
      'Q12',
      'курсоры',
      sent('im_search').map((a) => a.beforeId ?? null),
      [null, 30, 20],
    );
    // Новый запрос снимает пометку, не дожидаясь ответа.
    await w.type('ъщё');
    ok('Q12', !w.has(PARTIAL), `пометка прежнего запроса осталась: ${w.text()}`);
    late.release();
    await w.settle();
  }

  // Q10
  {
    const v = await start({ request_chat_search: [page([hit(5)])] });
    await v.type('тонер');
    scoped.resetUserScoped();
    ok('Q10', S.items.length === 0 && S.query === '', 'находки пережили смену пользователя');
    const late = held();
    const w = await start({ request_chat_search: [{ hold: late.hold, ...page([hit(5)]) }] });
    await w.type('тонер');
    scoped.resetUserScoped();
    late.release();
    await w.settle();
    ok('Q10', S.items.length === 0, 'принят ответ прежнего пользователя');
    const x = await start({ request_chat_search: [page([hit(5)])] });
    await x.type('тонер');
    await x.close();
    ok('Q10', S.items.length === 0, 'находки остались после ухода из раздела');
  }

  // Q11
  {
    const { REQUEST_TYPE_LABELS } = await import(pkgUrl('requests', 'labels.ts'));
    const words = Object.entries(REQUEST_TYPE_LABELS).filter(([type]) => type !== 'ad_register');
    eq('Q11', 'типов в REQUEST_TYPE_LABELS', words.length, 3);
    const list = [
      ...words.map(([requestType], i) => hit(9 - i, { requestType, requestId: 60 + i })),
      hit(2, { requestType: 'new_kind', requestId: 70, authorName: null }),
      hit(1, { requestId: 71, snippet: 'до <b>жир</b>', matchStart: 3, matchLen: 3 }),
    ];
    const v = await start({ im_search: [page([msg(5)])], request_chat_search: [page(list)] });
    await v.type('тонер');
    words.forEach(([type, word], i) =>
      ok('Q11', v.has(`Заявка №${60 + i} · ${word}`), `слово для ${type}: ${v.text()}`),
    );
    ok('Q11', v.has('Заявка №70') && !v.has('Заявка №70 ·'), 'незнакомый тип: только номер');
    ok('Q11', v.has('до <b>жир</b>'), `разметка: ${v.text()}`);
    ok('Q11', v.has('Петров П.П.'), 'нет автора');
    const t = v.text();
    ok('Q11', t.indexOf('беседа-5') < t.indexOf('Заявки'), '«Заявки» выше «Сообщений»');
  }
  if (/\{@html/.test(fs.readFileSync(comp('RequestSearchResults.svelte'), 'utf8')))
    bad.push('[Q11] в RequestSearchResults {@html}');

  // L1
  const link = walk({
    exts: ['.ts', '.svelte'],
    roots: [path.join(REPO, 'link-ui/src')],
  });
  ok('L1', link.length > 0, 'в link-ui/src нет файлов');
  for (const f of link)
    ok('L1', !chatSearchIn(fs.readFileSync(f, 'utf8')), `прежний поиск заявок в ${f}`);
  for (const [src, bad] of L1_SAMPLES) eq('L1', `образец «${src}»`, chatSearchIn(src), bad);

  await ui.closeAll();
  return bad;
}

await gateMain({
  tag: '[check-request-search]',
  scriptUrl: import.meta.url,
  runCases,
  mutants: [
    {
      name: 'поздний ответ принимается',
      file: STORE,
      from: '  if (mine !== token) return;\n',
      to: '',
      expect: 'Q1',
    },
    {
      name: 'паузы ввода нет',
      file: STORE,
      from: 'REQUEST_SEARCH_DEBOUNCE_MS = 250',
      to: 'REQUEST_SEARCH_DEBOUNCE_MS = 0',
      expect: 'Q1',
    },
    {
      name: 'beforeId не передаётся',
      file: STORE,
      from: '    if (more) args.beforeId = beforeId;\n',
      to: '',
      expect: 'Q2',
    },
    {
      name: 'страница заменяет прежнюю',
      file: STORE,
      from: 'more ? [...chatRequestSearch.items, ...res.items] : res.items',
      to: 'res.items',
      expect: 'Q2',
    },
    {
      name: '«Повторить» начинает выдачу заново',
      file: STORE,
      from: '  if (chatRequestSearch.hasMore) loadMoreRequests();\n  else ',
      to: '  ',
      expect: 'Q2',
    },
    {
      name: '«ещё» прежней выдачи остаётся при новом запросе',
      file: STORE,
      from: '  chatRequestSearch.hasMore = false;\n  chatRequestSearch.partial = false;\n  chatRequestSearch.loading = true;',
      to: '  chatRequestSearch.partial = false;\n  chatRequestSearch.loading = true;',
      expect: 'Q2',
    },
    {
      name: 'сбой заявок прячет «Сообщения»',
      file: PANEL,
      from: '{#if inMessages}\n        <MessageSearchResults',
      to: '{#if inMessages && !chatRequestSearch.error}\n        <MessageSearchResults',
      expect: 'Q3',
    },
    {
      name: 'сбой «Сообщений» прячет заявки',
      file: PANEL,
      from: '{#if inRequests}\n',
      to: '{#if inRequests && !chatMessageSearch.error}\n',
      expect: 'Q3',
    },
    {
      name: 'порог поиска снят',
      file: PANEL,
      from: '    if (messageSearchEnabled(v)) {',
      to: '    if (v) {',
      expect: 'Q4',
    },
    {
      name: 'запрос уходит без возможности хоста',
      file: STORE,
      from: "query === '' || !getChatHost().requestSearch",
      to: "query === ''",
      expect: 'Q5',
    },
    {
      name: 'пустое состояние ждёт заявок и там, где их нет',
      file: PANEL,
      from: '(!inRequests ||',
      to: '(false ||',
      expect: 'Q5',
    },
    {
      name: '«Ничего не найдено» не смотрит на заявки',
      file: PANEL,
      from: '(!inRequests ||',
      to: '(true ||',
      expect: 'Q6',
    },
    {
      name: 'щелчок теряет номер сообщения',
      file: ROWS,
      from: 'open(it.requestId, it.seq)',
      to: 'open(it.requestId, it.messageId)',
      expect: 'Q7',
    },
    {
      name: 'хост открывает чат без сообщения',
      file: HOST,
      from: "openRequestTarget(requestId, 'chat', seq)",
      to: "openRequestTarget(requestId, 'chat', seq * 0 || null)",
      expect: 'Q7',
    },
    {
      name: 'поле задано и в десктопе',
      file: HOST,
      from: '  } else {\n',
      to: '  }\n  {\n',
      expect: 'Q7',
    },
    {
      name: 'HTML принимается как пустой ответ',
      file: STORE,
      from: "  if (!r || !Array.isArray(r.items) || typeof r.hasMore !== 'boolean') return null;",
      to: "  if (!r || !Array.isArray(r.items) || typeof r.hasMore !== 'boolean') return { items: [], hasMore: false };",
      expect: 'Q8',
    },
    {
      name: 'совпадения не проверяются',
      file: STORE,
      from: '  if (!r.items.every(isItem)) return null;\n',
      to: '',
      expect: 'Q8',
    },
    {
      name: '«ещё» после пустой страницы: тот же запрос по кругу',
      file: STORE,
      from: 'res.hasMore && found;',
      to: 'res.hasMore;',
      expect: 'Q9',
    },
    {
      name: 'о частичном просмотре не сказано',
      file: STORE,
      from: 'res.hasMore && !found;',
      to: 'false;',
      expect: 'Q9',
    },
    {
      name: 'догрузка останавливается после первой страницы',
      file: STORE,
      from: 'res.hasMore && found;',
      to: 'res.hasMore && found && !more;',
      expect: 'Q9',
    },
    {
      name: '«Сообщения»: «ещё» после пустой страницы повторяет запрос',
      file: MESSAGES,
      from: 'res.hasMore && found;',
      to: 'res.hasMore;',
      expect: 'Q12',
    },
    {
      name: '«Сообщения»: о частичном просмотре не сказано',
      file: MESSAGES,
      from: 'res.hasMore && !found;',
      to: 'false;',
      expect: 'Q12',
    },
    {
      name: '«Сообщения»: догрузка останавливается после первой страницы',
      file: MESSAGES,
      from: 'res.hasMore && found;',
      to: 'res.hasMore && found && !more;',
      expect: 'Q12',
    },
    {
      name: '«Сообщения»: пометка переживает новый запрос',
      file: MESSAGES,
      from: '  chatMessageSearch.partial = false;\n  chatMessageSearch.loading = true;',
      to: '  chatMessageSearch.loading = true;',
      expect: 'Q12',
    },
    {
      name: 'смена пользователя находки не стирает',
      file: STORE,
      from: 'registerUserScopedReset(clearRequestSearch);\n',
      to: '',
      expect: 'Q10',
    },
    {
      name: 'уход из раздела находки не стирает',
      file: PANEL,
      from: '  onDestroy(clearRequestSearch);\n',
      to: '',
      expect: 'Q10',
    },
    {
      name: 'слово типа расходится со списком заявок',
      file: ROWS,
      from: "repair: 'Ремонт'",
      to: "repair: 'Починка'",
      expect: 'Q11',
    },
  ],
});
