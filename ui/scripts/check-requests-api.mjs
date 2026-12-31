#!/usr/bin/env node
// [check-requests-api] Форма ответов заявок (фаза 57, план 13; T-57-13-01).
//
// Исполняет НАСТОЯЩИЕ api.ts и chat/requestChatApi.ts пакета @trackly/requests; заглушен apiCall.
//
//   [F1] requestsFeed: имя команды и аргументы, верный ответ отдаётся как есть;
//   [F2] лента не той формы (HTML, битое поле строки, чужая роль) - ошибка, а не пустой список;
//   [Q1] requestsSearch: то же для поиска;
//   [U1] request_chat_unread старого сервера: полей фазы 57 нет - нули, а не ошибка;
//   [U2] поля нового сервера доходят без изменений; поле чужого типа - ошибка.
//
// Usage: node scripts/check-requests-api.mjs [--selftest]

import { gateMain, installHarness, pkgUrl } from './_rune-harness.mjs';

const TAG = '[check-requests-api]';
const API = '../../packages/requests/src/api.ts';
const CHAT = '../../packages/requests/src/chat/requestChatApi.ts';
const STUBS = {
  '@trackly/transport/client': `export const apiCall = async (name, args) => {
    globalThis.__h.calls.push([name, args]);
    return globalThis.__h.answer;
  };`,
};

const EVENT = { auditId: 9, action: 'create', atUtc: 1000 };
const MESSAGE = {
  kind: 'message',
  authorUserId: 2,
  authorName: 'Петров П.П.',
  atUtc: 1100,
  bodyText: 'Готово',
  deleted: false,
  files: [{ name: 'акт.pdf', mime: 'application/pdf' }],
  event: null,
};
const DRAFT = { conversationId: 700, body: 'Текст', format: 'text', updatedAtUtc: 1200 };
const row = (extra = {}) => ({
  request: { id: 5, requestType: 'repair', status: 'open' },
  activityAtUtc: 1100,
  last: MESSAGE,
  unread: 1,
  mentions: 0,
  reactions: 0,
  muted: false,
  involved: true,
  draft: null,
  ...extra,
});
const CURSOR = { activityAtUtc: 1100, id: 5 };
const feed = (extra = {}) => ({
  role: 'manager',
  migrated: true,
  items: [
    row(),
    row({ last: { ...MESSAGE, kind: 'event', event: EVENT }, draft: DRAFT }),
    row({ last: null }),
  ],
  nextCursor: CURSOR,
  ...extra,
});
const hit = (extra = {}) => ({
  row: row(),
  field: 'number',
  snippet: '5',
  matchStart: 0,
  matchLen: 1,
  ...extra,
});
const search = (extra = {}) => ({ items: [hit()], nextCursor: null, ...extra });

async function runCases(overrides) {
  const H = { calls: [], answer: null };
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const { requestsFeed, requestsSearch } = await import(pkgUrl('requests', 'api.ts'));
  const { requestChat } = await import(pkgUrl('requests', 'chat/requestChatApi.ts'));
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const ask = async (fn, answer) => {
    H.answer = answer;
    try {
      return await fn();
    } catch (e) {
      return e.message;
    }
  };
  const both = [
    {
      code: 'F1',
      wrong: 'F2',
      name: 'requests_feed',
      args: { group: 'active', cursor: CURSOR, limit: 50 },
      fn: requestsFeed,
      good: feed(),
      bads: {
        'чужая роль': feed({ role: 'guest' }),
        'нет migrated': feed({ migrated: undefined }),
        'битый курсор': feed({ nextCursor: { id: 5 } }),
      },
      withRow: (r) => feed({ items: [row(), r] }),
    },
    {
      code: 'Q1',
      wrong: 'Q1',
      name: 'requests_search',
      args: { query: '5', includeAdRegister: true },
      fn: requestsSearch,
      good: search(),
      bads: {
        'нет отрывка': search({ items: [hit({ snippet: undefined })] }),
        'нет начала совпадения': search({ items: [hit({ matchStart: undefined })] }),
        'битый курсор': search({ nextCursor: { id: 5 } }),
      },
      withRow: (r) => search({ items: [hit({ row: r })] }),
    },
  ];
  const badRows = {
    'нет заявки': row({ request: null }),
    'заявка без номера': row({ request: { requestType: 'repair', status: 'open' } }),
    'нет времени': row({ activityAtUtc: null }),
    'счётчик строкой': row({ unread: '1' }),
    'нет признака участия': row({ involved: undefined }),
    'нет признака тишины': row({ muted: undefined }),
    'нет упоминаний': row({ mentions: undefined }),
    'нет реакций': row({ reactions: undefined }),
    'событие без кода': row({ last: { ...MESSAGE, kind: 'event', event: {} } }),
    'неизвестный вид': row({ last: { ...MESSAGE, kind: 'x' } }),
    'файлы не списком': row({ last: { ...MESSAGE, files: null } }),
    'битый черновик': row({ draft: {} }),
  };
  for (const c of both) {
    H.calls.length = 0;
    eq(c.code, `${c.name}: ответ`, await ask(() => c.fn(c.args), c.good), c.good);
    eq(c.code, `${c.name}: вызов`, H.calls, [[c.name, c.args]]);
    const wrong = {
      HTML: '<!doctype html>',
      null: null,
      'нет items': { ...c.good, items: undefined },
      ...c.bads,
      ...Object.fromEntries(Object.entries(badRows).map(([k, r]) => [k, c.withRow(r)])),
    };
    for (const [name, answer] of Object.entries(wrong))
      eq(c.wrong, name, await ask(() => c.fn(c.args), answer), `${c.name}: неверный ответ`);
  }

  const old = {
    migrated: true,
    items: [{ requestId: 5, count: 2 }],
    mutedRequestIds: [5],
  };
  const zero = { requestType: '', involved: false };
  const zeros = { mentions: 0, reactions: 0, lastSeq: 0, lastAuditId: 0 };
  const got = await ask(requestChat.unread, old);
  eq('U1', 'строка', got.items, [{ ...zero, ...zeros, requestId: 5, count: 2 }]);
  eq('U1', 'остальное', [got.migrated, got.mutedRequestIds, got.maxAuditId], [true, [5], 0]);
  const item = {
    requestType: 'repair',
    involved: true,
    mentions: 1,
    reactions: 2,
    lastSeq: 7,
    lastAuditId: 90,
    requestId: 5,
    count: 2,
  };
  const fresh = await ask(requestChat.unread, { ...old, items: [item], maxAuditId: 91 });
  eq('U2', 'новый сервер', [fresh.items, fresh.maxAuditId], [[item], 91]);
  for (const [name, answer] of Object.entries({
    'упоминания строкой': { ...old, items: [{ ...item, mentions: '1' }] },
    'граница строкой': { ...old, maxAuditId: '91' },
    HTML: '<!doctype html>',
  }))
    eq('U2', name, await ask(requestChat.unread, answer), 'request_chat_unread: неверный ответ');
  return bad;
}

await gateMain({
  tag: TAG,
  scriptUrl: import.meta.url,
  runCases,
  mutants: [
    {
      name: 'строки ленты не проверяются',
      file: API,
      from: '  listOf(v.items, isRow) &&',
      to: '  Array.isArray(v.items) &&',
      expect: 'F2',
    },
    {
      name: 'роль не проверяется',
      file: API,
      from: "(v.role === 'admin' || v.role === 'manager' || v.role === 'employee')",
      to: 'isStr(v.role)',
      expect: 'F2',
    },
    {
      name: 'аргументы ленты потеряны',
      file: API,
      from: "apiCall<unknown>('requests_feed', { ...params })",
      to: "apiCall<unknown>('requests_feed', {})",
      expect: 'F1',
    },
    {
      name: 'строка поиска не проверяется',
      file: API,
      from: '      isRow(h.row) &&\n',
      to: '',
      expect: 'Q1',
    },
    {
      name: 'старый сервер - без нулей',
      file: CHAT,
      from: '({ ...ITEM_DEFAULTS, ...i })',
      to: '({ ...i })',
      expect: 'U1',
    },
    {
      name: 'новые поля затёрты нулями',
      file: CHAT,
      from: '({ ...ITEM_DEFAULTS, ...i })',
      to: '({ ...i, ...ITEM_DEFAULTS })',
      expect: 'U2',
    },
    {
      name: 'новые поля обязательны',
      file: CHAT,
      from: 'i[key] === undefined || ',
      to: '',
      expect: 'U1',
    },
    {
      name: 'тип новых полей не проверяется',
      file: CHAT,
      from: 'i[key] === undefined || typeof i[key] === typeof zero',
      to: 'key !== zero',
      expect: 'U2',
    },
  ],
});
