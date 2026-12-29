#!/usr/bin/env node
// [check-thread-events] Гейт ленты с событиями (Фаза 56, план 22; RCH-01, D-05, D-06, D-09, DSN-09).
// Исполняет НАСТОЯЩИЕ policies/threadEvents.ts и policies/feed.ts через _rune-harness. Время
// локальное, имена вымышленные.
//
//   [E1] при равном времени событие стоит раньше сообщения;
//   [E2] выше окна есть сообщения (hasOlder): события раньше первого загруженного не видны;
//   [E3] ниже окна есть сообщения (hasNewer): события позже последнего загруженного не видны;
//   [E4] событие разрывает группу: у частей свои ключи и границы, сообщения не теряются;
//   [E5] день без сообщений получает разделитель дня, общий день - один разделитель;
//   [E6] «Новое» стоит перед первым чужим непрочитанным сообщением или событием, своё событие и
//        событие без auditId разделителя не дают;
//   [E7] ключи ленты уникальны, даже если у событий без auditId они совпали;
//   [E8] пустая лента: без сообщений видны все события, без событий лента buildFeed прежняя.
// Ограничение: чистые функции; вид, прокрутку и прочтение проверять в приложении.
//
// Usage: node scripts/check-thread-events.mjs [--selftest]

import { gateMain, installHarness, pkgUrl } from './_rune-harness.mjs';

const TAG = '[check-thread-events]';
const POL = '../../packages/chat/src/policies/threadEvents.ts';
const FEED = '../../packages/chat/src/policies/feed.ts';

/** Секунды: день декабря, час, минута. */
const at = (d, h, m = 0) => Math.floor(new Date(2026, 11, d, h, m, 0).getTime() / 1000);

const msg = (id, t, author = 2, kind = 'text') => ({
  id,
  conversationId: 1,
  seq: id,
  rev: 0,
  kind,
  authorUserId: author,
  authorFullName: author === 2 ? 'Петров П.П.' : 'Иванов И.И.',
  clientMsgId: null,
  isOwn: author === 1,
  bodyJson: '',
  bodyText: 'x',
  createdAtUtc: t,
});

const ev = (auditId, t, extra = {}) => ({
  key: `evt:${auditId}`,
  auditId,
  atUtc: t,
  own: false,
  level: 'plain',
  tone: 'info',
  icon: 'info',
  text: 'Создана',
  actor: 'Петров П.П.',
  second: null,
  comment: null,
  file: null,
  request: null,
  ...extra,
});

const shape = (items) =>
  items.map((it) => {
    if (it.type === 'group') return `grp:${it.firstId}-${it.lastId}`;
    return it.type === 'day' ? `day:${it.dayKey.slice(-2)}` : it.key;
  });

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const pol = await import(pkgUrl('chat', 'policies/threadEvents.ts'));
  const feed = await import(pkgUrl('chat', 'policies/feed.ts'));
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const build = (msgs) => feed.buildFeed(msgs, { meId: 1, nowSec: at(9, 12), kind: 'request' });
  const ALL = { hasOlder: false, hasNewer: false };
  const merge = (msgs, events, win = {}) =>
    pol.mergeEvents(build(msgs), events, { ...ALL, ...win });

  // E1
  const two = [msg(1, at(8, 10)), msg(2, at(8, 11))];
  eq('E1', 'равно второму сообщению', shape(merge(two, [ev(50, at(8, 11))])), [
    'day:08',
    'grp:1-1',
    'evt:50',
    'grp:2-2',
  ]);
  eq('E1', 'равно первому сообщению', shape(merge(two, [ev(50, at(8, 10))])), [
    'day:08',
    'evt:50',
    'grp:1-1',
    'grp:2-2',
  ]);
  const sys = [msg(1, at(8, 10)), msg(2, at(8, 11), null, 'system')];
  eq('E1', 'равно системной строке', shape(merge(sys, [ev(50, at(8, 11))])), [
    'day:08',
    'grp:1-1',
    'evt:50',
    'sys:2',
  ]);

  // E2, E3: события до окна, на его краях, внутри и после.
  const spread = [
    ev(50, at(8, 9)),
    ev(51, at(8, 10)),
    ev(52, at(8, 10, 30)),
    ev(53, at(8, 11)),
    ev(54, at(8, 12)),
  ];
  const seen = (win) =>
    merge(two, spread, win)
      .filter((i) => i.type === 'event')
      .map((i) => i.event.auditId);
  eq('E2', 'выше есть сообщения', seen({ hasOlder: true }), [51, 52, 53, 54]);
  eq('E3', 'ниже есть сообщения', seen({ hasNewer: true }), [50, 51, 52, 53]);
  eq('E3', 'всё загружено', seen({}), [50, 51, 52, 53, 54]);

  // E4
  const run = [1, 2, 3, 4].map((n) => msg(n, at(8, 10, n)));
  const split = merge(run, [ev(50, at(8, 10, 2)), ev(51, at(8, 10, 2)), ev(52, at(8, 10, 4))]);
  eq('E4', 'порядок', shape(split), [
    'day:08',
    'grp:1-1',
    'evt:50',
    'evt:51',
    'grp:2-3',
    'evt:52',
    'grp:4-4',
  ]);
  const groups = split.filter((i) => i.type === 'group');
  eq(
    'E4',
    'ключи частей',
    groups.map((g) => g.key),
    ['grp:1', 'grp:2', 'grp:4'],
  );
  eq(
    'E4',
    'сообщения целы',
    groups.map((g) => g.messages.map((m) => m.id)),
    [[1], [2, 3], [4]],
  );
  eq(
    'E4',
    'подпись автора у каждой части',
    groups.map((g) => g.continued),
    [false, false, false],
  );

  // E5
  const days = [msg(1, at(7, 10)), msg(2, at(9, 10))];
  const dayFeed = merge(days, [ev(50, at(6, 10)), ev(51, at(8, 10)), ev(52, at(9, 9))]);
  eq('E5', 'свой день у события, общий - один раз', shape(dayFeed), [
    'day:06',
    'evt:50',
    'day:07',
    'grp:1-1',
    'day:08',
    'evt:51',
    'day:09',
    'evt:52',
    'grp:2-2',
  ]);
  eq('E5', 'после последнего сообщения', shape(merge([msg(1, at(7, 10))], [ev(50, at(8, 10))])), [
    'day:07',
    'grp:1-1',
    'day:08',
    'evt:50',
  ]);

  // E6
  const divided = (events, readSeq, readAudit) =>
    shape(feed.placeNewDivider(merge(two, events), readSeq, readAudit));
  const mid = at(8, 10, 30);
  eq('E6', 'событие раньше сообщения', divided([ev(50, mid)], 1, 49), [
    'day:08',
    'grp:1-1',
    'new',
    'evt:50',
    'grp:2-2',
  ]);
  eq('E6', 'сообщение раньше события', divided([ev(50, mid)], 0, 49), [
    'day:08',
    'new',
    'grp:1-1',
    'evt:50',
    'grp:2-2',
  ]);
  const noDivider = ['day:08', 'grp:1-1', 'evt:50', 'grp:2-2'];
  eq('E6', 'своё событие', divided([ev(50, mid, { own: true })], 2, 49), noDivider);
  eq('E6', 'событие прочитано', divided([ev(50, mid)], 2, 50), noDivider);
  eq('E6', 'курсора событий нет', divided([ev(50, mid)], 2, null), noDivider);
  const file = ev(null, mid, { key: 'evt:50' });
  eq('E6', 'без auditId', divided([file], 2, 0), noDivider);
  const mixed = [ev(50, mid, { own: true }), file, ev(51, mid), ev(52, mid)];
  eq('E6', 'firstUnreadAuditId', pol.firstUnreadAuditId(mixed, 49), 51);
  eq('E6', 'firstUnreadAuditId: всё прочитано', pol.firstUnreadAuditId(mixed, 52), null);

  // E7
  const twin = (t) => ev(null, t, { key: 'evt:att:7' });
  const twins = merge(two, [twin(at(8, 9)), twin(at(8, 9)), twin(at(9, 9))]);
  const keys = twins.map((i) => i.key);
  eq('E7', 'повторов нет', new Set(keys).size, keys.length);
  eq('E7', 'первое сохраняет ключ', keys[1], 'evt:att:7');

  // E8
  eq('E8', 'только события', shape(merge([], spread, { hasOlder: true, hasNewer: true })), [
    'day:08',
    'evt:50',
    'evt:51',
    'evt:52',
    'evt:53',
    'evt:54',
  ]);
  eq('E8', 'нет ничего', merge([], []), []);
  eq('E8', 'без событий лента прежняя', merge(run, []), build(run));
  return bad;
}

const MUTANTS = [
  {
    name: 'при равном времени событие после сообщения',
    file: POL,
    from: 'queue[next].atUtc <= untilSec',
    to: 'queue[next].atUtc < untilSec',
    expect: 'E1',
  },
  {
    name: 'верхняя граница окна не учитывается',
    file: POL,
    from: '  if (win.hasOlder && firstAtUtc !== null && atUtc < firstAtUtc) return false;\n',
    to: '',
    expect: 'E2',
  },
  {
    name: 'нижняя граница окна не учитывается',
    file: POL,
    from: '  if (win.hasNewer && lastAtUtc !== null && atUtc > lastAtUtc) return false;\n',
    to: '',
    expect: 'E3',
  },
  {
    name: 'событие не разрывает группу',
    file: POL,
    from: 'if (pushEvents(m.createdAtUtc) && run.length > 0) {',
    to: 'if (pushEvents(m.createdAtUtc) && run.length < 0) {',
    expect: 'E4',
  },
  {
    name: 'событие не открывает день',
    file: POL,
    from: '      openDay(event.atUtc, key);\n',
    to: '',
    expect: 'E5',
  },
  {
    name: 'своё событие считается непрочитанным',
    file: POL,
    from: 'e.auditId > readAuditId && !e.own;',
    to: 'e.auditId > readAuditId;',
    expect: 'E6',
  },
  {
    name: 'непрочитанное событие не даёт разделителя',
    file: FEED,
    from: '      done = isUnreadEvent(it.event, readAuditId);\n',
    to: '',
    expect: 'E6',
  },
  {
    name: 'ключ повторяется',
    file: POL,
    from: 'for (let n = 2; used.has(key); n += 1) key = `${event.key}#${n}`;',
    to: '',
    expect: 'E7',
  },
  {
    name: 'без сообщений событий не видно',
    file: POL,
    from: '  if (queue.length === 0) return items;\n',
    to: '  if (queue.length === 0 || all.length === 0) return items;\n',
    expect: 'E8',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
