#!/usr/bin/env node
// [check-request-search] Поиск раздела «Чат» без заявок (Фаза 57, план 27; LRQ-07, D-11, D-12,
// T-57-27-01, T-57-27-02). Прежде гейт стерёг секцию «Заявки» в этом поиске (Фаза 56, план 32).
//
// Исполняет НАСТОЯЩИЕ SidebarPanel, MessageSearchResults, сторы поиска чата и chatHost.ts обоих
// приложений. Поле поиска - проба SearchProbe; заглушены сеть, вход, соседи хоста Link и остальные
// компоненты (_component-harness), часы подменные (_fake-clock).
//
//   [Q3] сбой секции «Сообщения» виден, не прячет беседы и людей и не даёт «Ничего не найдено»;
//        «Повторить» работает;
//   [Q4] один знак сообщения не ищет, снова один знак поиск снимает;
//   [Q6] «Ничего не найдено»: только когда пусты все секции чата и ни одна не грузится, и один раз;
//   [Q12] секция «Сообщения» в тупике: «ещё» не повторяет тот же запрос, о частичном просмотре
//        сказано;
//   [Q13] при любом ответе сервера чат не зовёт поиск заявок и не показывает их, в обоих хостах;
//   [L1] в пакете чата, ChatView и хостах чата нет requestSearch.
// Поиск по заявкам стерегут check-request-search-store, check-trackly-request-search и
// check-link-requests (LR39-LR44); куда ушёл каждый прежний случай - в 57-27-SUMMARY.md.
// Ограничение: вид, фокус и сам переход к сообщению проверяются в приложении.
//
// Usage: node scripts/check-request-search.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { installComponents } from './_component-harness.mjs';
import { installFakeClock } from './_fake-clock.mjs';
import { REPO, walk } from './_roots.mjs';
import { gateMain, PKGS, pkgUrl, SRC, srcUrl, UI } from './_rune-harness.mjs';

const CHAT = '../../packages/chat/src/';
const PANEL = CHAT + 'components/SidebarPanel.svelte';
const RESULTS = CHAT + 'components/MessageSearchResults.svelte';
const MESSAGES = CHAT + 'stores/messageSearch.svelte.ts';
const CONTRACT = CHAT + 'host.ts';
const HOST = 'features/chat/chatHost.ts';
const LINK = path.join(REPO, 'link-ui/src');
const LINK_HOST = '../../link-ui/src/lib/chatHost.ts';
const LINK_VIEW = '../../link-ui/src/components/ChatView.svelte';
const PROBE = path.join(UI, 'scripts/fixtures/request-search/SearchProbe.svelte');
const comp = (name) => path.join(PKGS, 'chat/src/components', name);

const CALL = '(name, args) => globalThis.__h.call(name, args)';
const STUBS = {
  '@trackly/transport/ws': `export const onWsEvent = () => () => {};
  export const onWsResync = () => () => {};`,
  '@trackly/transport/client': `export const apiCall = ${CALL};
  export const setApiTransport = () => {};
  export const setApiHooks = () => {};`,
  '$lib/stores/auth.svelte': `export const authStore = { user: { id: 1, role: 'admin' } };`,
  './SearchBar.svelte': `export { default } from ${JSON.stringify(pathToFileURL(PROBE).href)};`,
  // Соседи хоста Link: сеть и окно приложения.
  './linkApi': `export const api = ${CALL};
  export const openUrl = async () => {};
  export const revealPath = async () => {};
  export const saveAttachmentNative = async () => null;`,
  './linkState': `export const linkStore = { refresh: async () => {} };`,
  './linkUser.svelte': `export const linkUserId = () => 1;
  export const startLinkUser = () => {};`,
  './moderation.svelte': `export const moderation = { canModerate: true };
  export const onModerationForbidden = () => {};`,
  './avatarHost': `export const linkAvatarHost = {};`,
  './requestsHost': `export const installLinkRequestsHost = () => {};`,
  './sounds': `export const initSounds = () => {};`,
};

const NOTHING = 'Ничего не найдено';
const FAIL = 'Не удалось выполнить поиск.';
const PARTIAL = 'Просмотрена только часть истории';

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
/** То, что ответил бы сервер, если бы чат спросил о заявках. */
const REQUEST_HITS = {
  request_chat_search: {
    items: [
      {
        messageId: 5,
        requestId: 23,
        requestType: 'repair',
        seq: 50,
        authorName: 'Петров П.П.',
        createdAtUtc: 1_000_000,
        snippet: 'тонер в заявке',
        matchStart: 0,
        matchLen: 5,
      },
    ],
    hasMore: false,
  },
  requests_search: { items: [], nextCursor: null },
};
const page = (items, hasMore = false) => ({ value: { items, hasMore } });

/** Прежний стор, секция или поле хоста. Стор раздела «Заявки» чату тоже не нужен. */
const chatSearchIn = (src) => /requestSearch/i.test(src);
const L1_SAMPLES = [
  ["import { chatRequestSearch } from '../stores/requestSearch.svelte';", true],
  ["import RequestSearchResults from './RequestSearchResults.svelte';", true],
  ['requestSearch?: { open(requestId: number, seq: number): void };', true],
  ['host.requestSearch = { open };', true],
  ["import { requestSearch } from '@trackly/requests/search.svelte';", true],
  ["const BACKGROUND = ['requests_search', 'request_chat_open'];", false],
  ["import { chatMessageSearch } from '../stores/messageSearch.svelte';", false],
];

async function runCases(overrides) {
  const H = { calls: [], answers: {}, type: null };
  H.call = async (name, args) => {
    H.calls.push({ name, args });
    const next = H.answers[name]?.shift() ?? empty[name] ?? { value: null };
    if (next.hold) await next.hold;
    if (next.error) throw next.error;
    return next.value;
  };
  const empty = {
    im_search: page([]),
    im_people_search: { value: [] },
    im_everyone_overview: { value: { memberCount: 3, left: [] } },
    ...Object.fromEntries(Object.entries(REQUEST_HITS).map(([name, value]) => [name, { value }])),
  };
  globalThis.__h = H;
  const ui = await installComponents({
    real: [comp('SidebarPanel.svelte'), comp('MessageSearchResults.svelte'), PROBE],
    stubs: STUBS,
    overrides,
    roots: [LINK],
  });
  const { setChatHost, getChatHost } = await import(pkgUrl('chat', 'host.ts'));
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const { chatMessageSearch: S } = await import(pkgUrl('chat', 'stores/messageSearch.svelte.ts'));
  const { installChatHost } = await import(srcUrl(HOST));
  const { installLinkChatHost } = await import(srcUrl(LINK_HOST));
  const HOSTS = {};
  for (const [name, install] of [
    ['Trackly', installChatHost],
    ['Link', installLinkChatHost],
  ]) {
    setChatHost(null);
    install();
    HOSTS[name] = getChatHost();
  }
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
  const sent = () => H.calls.filter((c) => c.name === 'im_search').map((c) => c.args);

  /** Чистый экран: свои ответы сервера по очереди для каждой операции. */
  const start = async (answers = {}, { host = 'Trackly', conversations = [] } = {}) => {
    await ui.closeAll();
    scoped.resetUserScoped();
    Object.assign(H, { calls: [], answers });
    setChatHost(HOSTS[host]);
    const v = await ui.open(comp('SidebarPanel.svelte'), {
      conversations,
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

  // Q3
  {
    const people = { value: [{ userId: 2, fullName: 'Тонеров Т.Т.' }] };
    const conversations = [{ id: 7, kind: 'room', title: 'Тонер' }];
    const v = await start(
      { im_search: [{ error: new Error('сбой') }, page([msg(5)])], im_people_search: [people] },
      { conversations },
    );
    await v.type('тонер');
    ok('Q3', v.has(FAIL) && !v.has(NOTHING), `сбой не виден: ${v.text()}`);
    ok('Q3', v.has('Беседы') && v.has('Тонеров Т.Т.'), `сбой спрятал секции: ${v.text()}`);
    await v.press('Q3', 'Повторить');
    await clock.advance(300);
    await v.settle();
    ok('Q3', v.has('беседа-5') && !v.has(FAIL), `повтор: ${v.text()}`);
    const w = await start({ im_search: [{ error: new Error('сбой') }] });
    await w.type('тонер');
    ok('Q3', w.has(FAIL) && !w.has(NOTHING), `сбой, остальное пусто: ${w.text()}`);
  }

  // Q4
  {
    const v = await start();
    await v.type(' т ');
    eq('Q4', 'один знак', sent(), []);
    ok('Q4', v.count(NOTHING) === 1, `один знак, пусто: ${v.text()}`);
    await v.type('то');
    eq('Q4', 'два знака', sent(), [{ query: 'то' }]);
    await v.type('т');
    ok('Q4', sent().length === 1 && S.query === '', 'снова один знак: поиск не снят');
  }

  // Q6
  {
    const v = await start({ im_search: [page([msg(5)])] });
    await v.type('тонер');
    ok('Q6', v.has('беседа-5') && !v.has(NOTHING), `сообщение найдено: ${v.text()}`);
    const p = await start({
      im_people_search: [{ value: [{ userId: 2, fullName: 'Тонеров Т.Т.' }] }],
    });
    await p.type('тонер');
    ok('Q6', p.has('Тонеров Т.Т.') && !p.has(NOTHING), `человек найден: ${p.text()}`);
    for (const [name, value] of [
      ['im_search', { items: [], hasMore: false }],
      ['im_people_search', []],
    ]) {
      const wait = held();
      const x = await start({ [name]: [{ hold: wait.hold, value }] });
      await x.type('тонер');
      ok('Q6', !x.has(NOTHING), `сказано до ответа ${name}`);
      wait.release();
      await x.settle();
      eq('Q6', `пусто везде, ${name} последним`, x.count(NOTHING), 1);
    }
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
      sent().map((a) => a.beforeId ?? null),
      [null, 30, 20],
    );
    // Новый запрос снимает пометку, не дожидаясь ответа.
    await w.type('ъщё');
    ok('Q12', !w.has(PARTIAL), `пометка прежнего запроса осталась: ${w.text()}`);
    late.release();
    await w.settle();
  }

  // Q13
  for (const host of Object.keys(HOSTS)) {
    for (const [name, answer] of [
      ['найдено', page([msg(5)])],
      ['пусто', page([])],
      ['часть истории', page([], true)],
      ['сбой', { error: new Error('сбой') }],
      ['HTML', { value: '<!doctype html><html></html>' }],
    ]) {
      const v = await start({ im_search: [answer] }, { host });
      await v.type('тонер');
      eq('Q13', `${host}, ${name}: запрос по беседам`, sent(), [{ query: 'тонер' }]);
      eq(
        'Q13',
        `${host}, ${name}: запросы о заявках`,
        H.calls.map((c) => c.name).filter((n) => n.startsWith('request')),
        [],
      );
      ok('Q13', !/заявк/i.test(v.text()), `${host}, ${name}: ${v.text()}`);
    }
  }

  // L1
  const read = (f) => {
    let src = fs.readFileSync(f, 'utf8');
    for (const [from, to] of overrides[f] ?? []) src = src.replace(from, () => to);
    return src;
  };
  const chat = walk({
    exts: ['.ts', '.svelte'],
    roots: [path.join(PKGS, 'chat/src'), path.join(SRC, 'features/chat')],
  });
  for (const need of [PANEL, CONTRACT, HOST])
    ok('L1', chat.includes(path.join(SRC, need)), `обход не дошёл до ${need}`);
  for (const f of [...chat, path.join(SRC, LINK_VIEW), path.join(SRC, LINK_HOST)])
    ok('L1', !chatSearchIn(read(f)), `прежний поиск заявок в ${path.relative(REPO, f)}`);
  for (const [src, want] of L1_SAMPLES) eq('L1', `образец «${src}»`, chatSearchIn(src), want);

  await ui.closeAll();
  return bad;
}

const ASK = "void getChatHost().call('request_chat_search', { query: v }).catch(() => {});";
const SECTION =
  '{#if inMessages}\n        <div class="sec">Заявки</div>\n      {/if}\n      {#if nothing}';

await gateMain({
  tag: '[check-request-search]',
  scriptUrl: import.meta.url,
  runCases,
  mutants: [
    {
      name: 'о сбое сообщений не сказано',
      file: RESULTS,
      from: '{#if chatMessageSearch.error}',
      to: '{#if false}',
      expect: 'Q3',
    },
    {
      name: 'сбой сообщений прячет людей',
      file: PANEL,
      from: '{#if foundPeople.length > 0}',
      to: '{#if foundPeople.length > 0 && !chatMessageSearch.error}',
      expect: 'Q3',
    },
    {
      name: 'сбой сообщений назван «Ничего не найдено»',
      file: PANEL,
      from: '(chatMessageSearch.answered &&',
      to: '((chatMessageSearch.answered || chatMessageSearch.error) &&',
      expect: 'Q3',
    },
    {
      name: 'порог поиска снят',
      file: PANEL,
      from: '    if (messageSearchEnabled(v)) searchMessages(v);',
      to: '    if (v) searchMessages(v);',
      expect: 'Q4',
    },
    {
      name: 'снова один знак: прежний поиск жив',
      file: PANEL,
      from: '    else clearMessageSearch();\n',
      to: '',
      expect: 'Q4',
    },
    {
      name: '«Ничего не найдено» не смотрит на сообщения',
      file: PANEL,
      from: '(!inMessages ||',
      to: '(true ||',
      expect: 'Q6',
    },
    {
      name: '«Ничего не найдено» не ждёт людей',
      file: PANEL,
      from: '      !chatPeople.loading &&\n',
      to: '',
      expect: 'Q6',
    },
    {
      name: '«Ничего не найдено» не смотрит на людей',
      file: PANEL,
      from: '      foundPeople.length === 0 &&\n',
      to: '',
      expect: 'Q6',
    },
    {
      name: '«Ничего не найдено» сказано дважды',
      file: PANEL,
      from: '<span>Проверьте написание',
      to: '<b>Ничего не найдено</b><span>Проверьте написание',
      expect: 'Q6',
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
      name: 'секция возвращена',
      file: PANEL,
      from: '{#if nothing}',
      to: SECTION,
      expect: 'Q13',
    },
    {
      name: 'чат снова ищет по заявкам',
      file: PANEL,
      from: "    notice = '';\n    searchPeople(v);",
      to: `    notice = '';\n    ${ASK}\n    searchPeople(v);`,
      expect: 'Q13',
    },
    {
      name: 'по заявкам ищет только Link',
      file: PANEL,
      from: "    notice = '';\n    searchPeople(v);",
      to: `    notice = '';\n    if (getChatHost().isLink) ${ASK}\n    searchPeople(v);`,
      expect: 'Q13',
    },
    {
      name: 'по заявкам ищет только Trackly',
      file: PANEL,
      from: "    notice = '';\n    searchPeople(v);",
      to: `    notice = '';\n    if (!getChatHost().isLink) ${ASK}\n    searchPeople(v);`,
      expect: 'Q13',
    },
    {
      name: 'поле вернулось в договор хоста',
      file: CONTRACT,
      from: '  isAdmin?(): boolean;\n',
      to: '  isAdmin?(): boolean;\n  requestSearch?: { open(requestId: number, seq: number): void };\n',
      expect: 'L1',
    },
    {
      name: 'поле вернулось в хост Trackly',
      file: HOST,
      from: '  setChatHost(host);\n',
      to: '  Object.assign(host, { requestSearch: { open() {} } });\n  setChatHost(host);\n',
      expect: 'L1',
    },
    {
      name: 'поле вернулось в хост Link',
      file: LINK_HOST,
      from: '  setChatHost(host);\n',
      to: '  Object.assign(host, { requestSearch: { open() {} } });\n  setChatHost(host);\n',
      expect: 'L1',
    },
    {
      name: 'ChatView берёт поиск заявок',
      file: LINK_VIEW,
      from: '<script lang="ts">\n',
      to: '<script lang="ts">\n  import { requestSearch } from \'@trackly/requests/search.svelte\';\n',
      expect: 'L1',
    },
  ],
});
