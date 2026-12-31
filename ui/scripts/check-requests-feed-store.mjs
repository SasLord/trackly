#!/usr/bin/env node
// [check-requests-feed-store] Поведенческий гейт ленты заявок (фаза 57, план 16: D-07, D-08, D-09, D-26).
//
// Исполняет НАСТОЯЩИЕ feed.svelte.ts + api.ts + shape.ts + labels.ts + userScoped.svelte.ts через
// _rune-harness.mjs; заглушены WS и apiCall, часы подменные. Сервер в стенде отвечает, как настоящий:
// группа, курсор `(активность, номер)`, `requestIds` без группы и курсора.
//
// Кейсы:
//   [FS1] порядок по активности, при равенстве - больший номер;
//   [FS2] сообщение поднимает строку без перечитывания списка; прочтение и черновик меняют её на месте;
//         все виды событий заявки перечитывают строку, набор текста - нет;
//   [FS3] поздний ответ прежнего фильтра отброшен; «Активные» при входе;
//   [FS4] подгрузка доходит до последней заявки без повторов и пропусков, хотя заявки поднимаются между
//         порциями и во время порции; строка за границей загруженного раньше своей порции не появляется;
//         подгрузка, отменённая ресинком, продолжается;
//   [FS5] ушла из фильтра - исчезла, вошла - появилась; request_removed, access_changed и номер, которого
//         нет в ответе, убирают строку; поздний ответ удалённую не возвращает;
//   [FS6] 20 событий за 150 мс - один запрос по затронутым номерам; больше 50 номеров - порциями;
//         события во время запроса ждут его конца;
//   [FS7] ad_register: событие не вызывает запроса, строка не попадает в список;
//   [FS8] ошибка обновления не стирает список и не показывается, следующее событие повторяет;
//         ошибка подгрузки - отдельная, повтор по кнопке; ресинк перечитывает весь загруженный объём
//         без спиннера и не удлиняет его;
//   [FS9] смена пользователя очищает ленту и отменяет ответ в пути и отложенное чтение;
//         подписка одна на всех, после последней остановки снята;
//   [FS10] 404 старого сервера и страница вместо JSON - ошибка первой загрузки; «Повторить» загружает.
//
// Не проверяется: вид, прокрутка, настоящий сервер.
//
// Usage: node scripts/check-requests-feed-store.mjs [--selftest]

import { installFakeClock } from './_fake-clock.mjs';
import { gateMain, installHarness, pkgUrl } from './_rune-harness.mjs';

const TAG = '[check-requests-feed-store]';
const FEED = '../../packages/requests/src/feed.svelte.ts';
const OPEN = new Set(['open', 'in_progress', 'in_repair']);

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
  '@trackly/transport/client': `export const apiCall = (n, a) => {
    if (n !== 'requests_feed') throw new Error('неожиданная команда ' + n);
    return globalThis.__h.call(a);
  };`,
};

const row = (id, activityAtUtc, status = 'open', requestType = 'repair') => ({
  request: { id, requestType, status },
  activityAtUtc,
  last: null,
  unread: 0,
  mentions: 0,
  reactions: 0,
  muted: false,
  involved: true,
  draft: null,
});

const order = (a, b) => b.activityAtUtc - a.activityAtUtc || b.request.id - a.request.id;

async function runCases(overrides) {
  const H = {
    ws: new Set(),
    resync: new Set(),
    db: new Map(),
    role: 'manager',
    calls: [],
    /** Задержанные запросы: ответ собран в момент запроса, отдаётся вручную. */
    held: [],
    hold: false,
    fail: null,
    call: async (args) => {
      H.calls.push(args);
      const { fail, hold } = H;
      const answer = fail ? null : serve(args);
      if (hold) await new Promise((go) => H.held.push(go));
      if (fail) throw fail;
      return answer;
    },
  };
  function serve({ group, cursor, limit, requestIds }) {
    let rows = [...H.db.values()].sort(order);
    if (requestIds) {
      if (requestIds.length > 50) throw new Error('больше 50 номеров');
      rows = rows.filter((r) => requestIds.includes(r.request.id));
      return globalThis.structuredClone({
        role: H.role,
        migrated: true,
        items: rows,
        nextCursor: null,
      });
    }
    if (!(limit >= 1 && limit <= 50)) throw new Error(`limit ${limit}`);
    if (group !== 'all')
      rows = rows.filter((r) => OPEN.has(r.request.status) === (group === 'active'));
    if (cursor)
      rows = rows.filter(
        (r) => order({ activityAtUtc: cursor.activityAtUtc, request: { id: cursor.id } }, r) < 0,
      );
    const items = rows.slice(0, limit);
    const end = items.at(-1);
    const nextCursor =
      rows.length > limit ? { activityAtUtc: end.activityAtUtc, id: end.request.id } : null;
    return globalThis.structuredClone({ role: H.role, migrated: true, items, nextCursor });
  }

  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const f = await import(pkgUrl('requests', 'feed.svelte.ts'));
  const s = f.requestsFeed;
  const clock = installFakeClock();

  const bad = [];
  const expect = (code, cond, msg) => {
    if (!cond) bad.push(`[${code}] ${msg}`);
  };
  const ids = () => s.items.map((r) => r.request.id);
  const same = (code, want, msg) =>
    expect(code, ids().join() === want.join(), `${msg}: ${ids()}; ожидалось ${want}`);
  const put = (...rows) => rows.forEach((r) => H.db.set(r.request.id, r));
  const range = (from, to) => Array.from({ length: from - to + 1 }, (_, i) => from - i);
  const emit = (ev) => [...H.ws].forEach((h) => h(ev));
  const chat = (requestId) => emit({ type: 'request_chat_changed', requestId });
  const state = (requestId, scope) => emit({ type: 'request_chat_state', requestId, scope });
  const resync = () => [...H.resync].forEach((h) => h());
  const settle = () => clock.advance(200);
  const release = async () => {
    H.hold = false;
    H.held.splice(0).forEach((go) => go());
    await clock.flush();
  };
  /** Чистая лента с этими заявками на сервере. */
  let stop = () => {};
  const open = async (...rows) => {
    stop();
    H.fail = null;
    await release();
    scoped.resetUserScoped();
    H.db.clear();
    put(...rows);
    stop = f.startRequestsFeed();
    await settle();
    H.calls = [];
  };
  /** 120 заявок: номер равен активности. */
  const many = () => range(120, 1).map((n) => row(n, n));

  // FS1
  expect('FS3', s.group === 'active' && s.role === 'employee', `при входе: ${s.group}, ${s.role}`);
  await open(row(1, 50), row(2, 70), row(5, 60), row(9, 60), row(7, 60));
  same('FS1', [2, 9, 7, 5, 1], 'порядок');
  put(row(5, 70), row(1, 70));
  chat(5);
  chat(1);
  await settle();
  same('FS1', [5, 2, 1, 9, 7], 'равная активность после событий');
  expect('FS1', s.role === 'manager' && s.migrated && s.loaded && !s.loading, 'поля ответа');

  // FS2
  await open(row(1, 10), row(2, 20), row(3, 30));
  put({ ...row(1, 40), unread: 2 });
  chat(1);
  await settle();
  same('FS2', [1, 3, 2], 'сообщение');
  expect(
    'FS2',
    H.calls.length === 1 && H.calls[0].requestIds?.join() === '1',
    `запросы на сообщение: ${JSON.stringify(H.calls)}`,
  );
  put({
    ...row(2, 20),
    unread: 0,
    draft: { conversationId: 7, body: 'текст', updatedAtUtc: 99 },
    muted: true,
  });
  H.db.get(1).unread = 0;
  state(1, 'read');
  state(2, 'draft');
  await settle();
  same('FS2', [1, 3, 2], 'прочтение и черновик');
  expect('FS2', f.feedRow(1)?.unread === 0 && f.feedRow(2)?.muted, 'строка не обновилась на месте');
  const about = { requestId: 3 };
  for (const [ev, want] of [
    [{ type: 'new_request', requestType: 'repair', ...about }, 1],
    [{ type: 'request_status_changed', newStatus: 'open', ...about }, 1],
    [{ type: 'attachments_changed', parentKind: 'request', parentId: 3 }, 1],
    [{ type: 'attachments_changed', parentKind: 'device', parentId: 3 }, 0],
    ...['read', 'reaction', 'draft', 'mute', 'events'].map((scope) => [
      { type: 'request_chat_state', scope, ...about },
      1,
    ]),
    [{ type: 'request_chat_typing', ...about }, 0],
  ]) {
    H.calls = [];
    emit(ev);
    await settle();
    const got = H.calls.length;
    expect('FS2', got === want, `${JSON.stringify(ev)}: запросов ${got}, ожидалось ${want}`);
  }
  // Изменение на месте не затирает ответ, собранный раньше него.
  H.hold = true;
  chat(3);
  await settle();
  f.patchFeedRow(3, { muted: true });
  H.db.get(3).muted = true;
  await release();
  expect('FS2', f.feedRow(3)?.muted === true, 'ранний ответ отменил изменение на месте');

  // FS3
  await open(row(1, 10), row(2, 20, 'completed'), row(3, 30, 'rejected'));
  same('FS3', [1], '«Активные»');
  H.hold = true;
  f.setFeedGroup('closed');
  expect('FS3', s.loading && ids().length === 0, 'строки прежнего фильтра остались');
  await clock.flush();
  H.hold = false;
  f.setFeedGroup('all');
  await clock.flush();
  await release();
  same('FS3', [3, 2, 1], '«Все» после позднего ответа «Закрытых»');
  expect('FS3', s.group === 'all' && !s.loading, 'состояние после позднего ответа');

  // FS4
  await open(...many());
  same('FS4', range(120, 71), 'первая порция');
  expect('FS4', s.hasMore, 'hasMore после первой порции');
  put(row(30, 500)); // поднялась между порциями
  chat(30);
  put(row(40, 60)); // активность выросла, но осталась за границей
  chat(40);
  await settle();
  same('FS4', [30, ...range(120, 71)], 'после подъёма');
  H.hold = true;
  f.loadMoreFeed();
  f.loadMoreFeed();
  await clock.flush();
  expect('FS4', s.loadingMore && H.held.length === 1, `подгрузок сразу: ${H.held.length}`);
  put(row(10, 600)); // поднялась во время порции
  chat(10);
  await settle();
  await release();
  await settle();
  f.loadMoreFeed();
  await settle();
  const all = [...H.db.values()].sort(order).map((r) => r.request.id);
  same('FS4', all, 'весь список');
  expect('FS4', !s.hasMore && !s.loadingMore, 'после последней порции');
  // Последняя загруженная поднялась: заявка между нею и границей тоже должна быть видна.
  await open(...many());
  put(row(71, 700));
  chat(71);
  await settle();
  put(row(20, 71));
  H.db.set(20, { ...row(20, 71), request: { ...row(20, 71).request, id: 200 } });
  chat(200);
  await settle();
  expect('FS4', ids().at(-1) === 200, `новая у самой границы: последняя ${ids().at(-1)}`);
  // Ресинк отменил подгрузку: она продолжится.
  await open(...many());
  H.hold = true;
  f.loadMoreFeed();
  await clock.flush();
  resync();
  await release();
  await settle();
  same('FS4', range(120, 21), 'подгрузка после ресинка');
  expect('FS4', !s.loadingMore, 'спиннер подгрузки остался');

  // FS5
  await open(row(1, 10), row(2, 20), row(3, 30, 'completed'), row(4, 40));
  put(row(2, 50, 'completed'), row(3, 60, 'in_progress'));
  emit({ type: 'request_status_changed', requestId: 2 });
  emit({ type: 'request_status_changed', requestId: 3 });
  await settle();
  same('FS5', [3, 4, 1], 'смена статусов');
  H.db.delete(4);
  chat(4);
  await settle();
  same('FS5', [3, 1], 'номера нет в ответе');
  H.hold = true;
  resync();
  await clock.flush();
  H.db.delete(1);
  emit({ type: 'request_removed', requestId: 1 });
  same('FS5', [3], 'request_removed до ответа');
  await release();
  same('FS5', [3], 'поздний ответ вернул удалённую');
  put(row(6, 70), row(7, 80));
  await open(...H.db.values());
  H.db.delete(6);
  emit({ type: 'access_changed', userId: 1 });
  await settle();
  same('FS5', [7, 3], 'access_changed');

  // FS6
  await open(...range(80, 1).map((n) => row(n, n)));
  for (let i = 0; i < 20; i++) {
    chat(80 - (i % 4));
    await clock.advance(7);
  }
  await settle();
  const asked = H.calls.map((c) => c.requestIds?.toSorted().join());
  expect('FS6', asked.join('|') === '77,78,79,80', `запросы на 20 событий: ${asked.join('|')}`);
  H.calls = [];
  for (const n of range(80, 1)) chat(n);
  await settle();
  const sizes = H.calls.map((c) => c.requestIds?.length);
  expect('FS6', sizes.join() === '50,30', `порции номеров: ${sizes}`);
  H.calls = [];
  H.hold = true;
  chat(80);
  await settle();
  put(row(79, 900));
  chat(79);
  await settle();
  expect('FS6', H.calls.length === 1, `запросов одновременно: ${H.calls.length}`);
  await release();
  await settle();
  expect('FS6', ids()[0] === 79 && H.calls.length === 2, 'событие во время запроса потеряно');

  // FS7
  await open(row(1, 10), row(2, 20, 'open', 'ad_register'));
  same('FS7', [1], 'ad_register в первой загрузке');
  put(row(3, 30, 'open', 'ad_register'));
  emit({ type: 'new_request', requestId: 3, requestType: 'ad_register' });
  await settle();
  expect('FS7', H.calls.length === 0, `запросов на ad_register: ${H.calls.length}`);
  emit({ type: 'request_status_changed', requestId: 3 });
  await settle();
  same('FS7', [1], 'ad_register после смены статуса');

  // FS8
  await open(...many());
  f.loadMoreFeed();
  await settle();
  const shown = ids();
  const quiet = () => !s.error && !s.moreError && !s.loading && s.loaded;
  H.fail = new Error('сеть');
  chat(100);
  await settle();
  same('FS8', shown, 'ошибка по событию');
  expect('FS8', quiet(), 'ошибка по событию видна');
  resync();
  await settle();
  same('FS8', shown, 'ошибка ресинка');
  expect('FS8', quiet() && s.hasMore, 'ошибка ресинка видна');
  H.fail = null;
  put(row(100, 800));
  chat(5);
  await settle();
  expect('FS8', ids()[0] === 100, 'после сбоя событие не перечитало упущенное');
  await open(...many());
  f.loadMoreFeed();
  await settle();
  H.fail = new Error('сеть');
  put(row(100, 800));
  chat(100);
  await settle();
  H.fail = null;
  chat(99);
  await settle();
  expect('FS8', ids()[0] === 100, 'номер неудачного запроса забыт');
  put(row(121, 801));
  chat(121);
  await settle();
  H.calls = [];
  H.hold = true;
  resync();
  await clock.flush();
  expect('FS8', !s.loading && ids().length === 101, 'ресинк показал загрузку или очистил список');
  await release();
  await settle();
  expect('FS8', ids().length === 101, `после ресинка строк ${ids().length}, было 101`);
  const limits = H.calls.map((c) => c.limit);
  expect('FS8', limits.join() === '50,50,1', `порции ресинка: ${limits}`);
  H.fail = new Error('сеть');
  f.loadMoreFeed();
  await settle();
  expect('FS8', s.moreError && !s.error && !s.loadingMore, 'ошибка подгрузки');
  expect('FS8', ids().length === 101, 'ошибка подгрузки изменила список');
  H.calls = [];
  f.loadMoreFeed();
  await settle();
  expect('FS8', H.calls.length === 0, 'после ошибки подгрузка повторяется сама');
  H.fail = null;
  f.retryFeed();
  await settle();
  expect('FS8', ids().length === 121 && !s.moreError && !s.hasMore, 'повтор подгрузки');

  // FS9
  await open(row(1, 10), row(2, 20));
  f.setFeedGroup('all');
  await settle();
  H.hold = true;
  resync();
  await clock.flush();
  scoped.resetUserScoped();
  const empty = () =>
    ids().length === 0 && s.group === 'active' && s.role === 'employee' && !s.loaded && !s.migrated;
  expect('FS9', empty(), `после смены пользователя: ${JSON.stringify(s)}`);
  await release();
  expect('FS9', empty(), 'ответ прежнего пользователя принят');
  await open(row(1, 10));
  chat(1);
  f.resetRequestsFeed();
  await settle();
  expect('FS9', empty() && H.calls.length === 0, 'отложенное чтение прежнего пользователя');
  await open(row(1, 10));
  const second = f.startRequestsFeed();
  expect('FS9', H.ws.size === 1 && H.resync.size === 1, `подписок: ${H.ws.size}`);
  second();
  second();
  expect('FS9', H.ws.size === 1, 'повторная остановка сняла чужую подписку');
  chat(1);
  stop();
  await settle();
  expect('FS9', H.ws.size === 0 && H.resync.size === 0, 'подписка осталась после остановки');
  expect('FS9', H.calls.length === 0, 'чтение после остановки');

  // FS10
  for (const [name, fail] of [
    ['404', Object.assign(new Error('HTTP 404'), { status: 404 })],
    ['страница вместо JSON', null],
  ]) {
    await open();
    stop();
    scoped.resetUserScoped();
    put(row(1, 10));
    H.fail = fail;
    const { call } = H;
    if (!fail) H.call = async () => '<!doctype html>';
    stop = f.startRequestsFeed();
    expect('FS10', s.loading && !s.error, `${name}: первая загрузка не показана`);
    await settle();
    expect('FS10', s.error && !s.loading && !s.loaded && !s.moreError, `${name}: нет ошибки`);
    H.fail = null;
    H.call = call;
    f.retryFeed();
    expect('FS10', s.loading && !s.error, `${name}: «Повторить» не начал загрузку`);
    await settle();
    expect('FS10', s.loaded && ids().join() === '1', `${name}: «Повторить» не загрузил`);
  }
  stop();
  return bad;
}

const mut = (expect, name, from, to) => ({ name, file: FEED, from, to, expect });

const MUTANTS = [
  mut(
    'FS1',
    'порядок по возрастанию',
    'b.activityAtUtc - a.activityAtUtc ||',
    'a.activityAtUtc - b.activityAtUtc ||',
  ),
  mut('FS1', 'равная активность: меньший номер выше', '|| b.id - a.id', '|| a.id - b.id'),
  mut('FS2', 'сообщение не перечитывает', "    case 'request_chat_changed':\n", ''),
  mut('FS2', 'состояние чата не перечитывает', "    case 'request_chat_state':\n", ''),
  mut('FS2', 'смена статуса не перечитывает', "    case 'request_status_changed':\n", ''),
  mut('FS2', 'чужие вложения перечитывают', "if (ev.parentKind === 'request') ", ''),
  mut('FS2', 'изменение на месте затирается', '(patched.has(id) && feedRow(id)) || row', 'row'),
  mut(
    'FS3',
    'поздний ответ прежнего фильтра принят',
    '    if (mine !== op) return;\n    takeMeta(page);\n    const rows = new Map<number, RequestFeedRowDto>();',
    '    takeMeta(page);\n    const rows = new Map<number, RequestFeedRowDto>();',
  ),
  mut('FS3', 'вход не с «Активных»', "group: 'active' as FeedGroup", "group: 'all' as FeedGroup"),
  mut('FS4', 'строка за границей вставлена сразу', 'if (row && !beyondLoaded(row))', 'if (row)'),
  mut(
    'FS4',
    'граница берётся по последней строке',
    'cursor !== null && below(keyOf(row), cursor) > 0',
    'cursor !== null && below(keyOf(row), keyOf(requestsFeed.items.at(-1)!)) > 0',
  ),
  mut(
    'FS4',
    'порция заменяет список',
    '    const rows = byId();\n    merge(rows, page.items);',
    '    const rows = new Map<number, RequestFeedRowDto>();\n    merge(rows, page.items);',
  ),
  mut(
    'FS4',
    'курсор не сдвигается',
    '    setItems(rows.values());\n    setCursor(page.nextCursor);\n  } catch',
    '    setItems(rows.values());\n  } catch',
  ),
  mut('FS4', 'отменённая подгрузка забыта', 'if (requestsFeed.loadingMore) moreWanted = true;', ''),
  mut(
    'FS5',
    'фильтр не проверяется',
    "return isActiveStatus(row.request.status) === (requestsFeed.group === 'active');",
    'return true;',
  ),
  mut('FS5', 'нет в ответе, но осталась', '      else rows.delete(id);\n', ''),
  mut('FS5', 'поздний ответ возвращает удалённую', 'if (busy) gone.add(id);', ''),
  mut('FS5', 'request_removed не убирает', '      drop(ev.requestId);\n', ''),
  mut(
    'FS5',
    'access_changed не перечитывает',
    '      dirtyAll = true;\n      schedule();',
    '      schedule();',
  ),
  mut('FS6', 'события не собираются', 'const COLLECT_MS = 150', 'const COLLECT_MS = 0'),
  mut('FS6', 'номера не делятся по 50', '[...dirty].slice(0, PAGE)', '[...dirty]'),
  mut(
    'FS6',
    'остаток номеров забыт',
    '    if (dirty.size > 0 && timer === null) flushWanted = true;\n',
    '',
  ),
  mut(
    'FS6',
    'запрос не ждёт идущего',
    '  if (busy) {\n    flushWanted = true;\n    return;\n  }\n',
    '',
  ),
  mut(
    'FS4',
    'событие во время подгрузки потеряно',
    '    flushWanted = true;\n    return;',
    '    return;',
  ),
  mut('FS7', 'событие ad_register читается', "if (ev.requestType !== 'ad_register') ", ''),
  mut(
    'FS7',
    'строка ad_register показана',
    "  if (row.request.requestType === 'ad_register') return false;\n",
    '',
  ),
  mut(
    'FS8',
    'сбой ресинка стирает список',
    '    dirtyAll = true;\n  }\n  finish();',
    '    dirtyAll = true;\n    requestsFeed.items = [];\n  }\n  finish();',
  ),
  mut('FS8', 'сбой ресинка забыт', '    dirtyAll = true;\n  }\n  finish();', '  }\n  finish();'),
  mut('FS8', 'сбой по событию забыт', '    for (const id of ids) dirty.add(id);\n', ''),
  mut(
    'FS8',
    'ресинк как первая загрузка',
    'requestsFeed.loaded ? readAll() : readFirst()',
    'readFirst()',
  ),
  mut(
    'FS8',
    'ресинк читает одну порцию',
    'while (next !== null && rows.size < want)',
    'while (false)',
  ),
  mut('FS8', 'ресинк удлиняет список', 'Math.min(PAGE, want - rows.size)', 'PAGE'),
  mut('FS8', 'подгрузка повторяется сама', ' || requestsFeed.moreError) return;', ') return;'),
  mut('FS9', 'сброс не зарегистрирован', 'registerUserScopedReset(resetRequestsFeed);', ''),
  mut('FS9', 'фильтр прежнего пользователя', "  requestsFeed.group = 'active';\n", ''),
  mut('FS9', 'ответ в пути принят', '  op += 1;\n  busy = false;', '  busy = false;'),
  mut('FS9', 'подписка у каждого', 'if (started === 1) {', 'if (started > 0) {'),
  mut(
    'FS9',
    'отложенное чтение после остановки',
    '    offs = [];\n    stopTimer();',
    '    offs = [];',
  ),
  mut('FS10', 'ошибка первой загрузки скрыта', '    requestsFeed.error = true;\n', ''),
  mut(
    'FS10',
    '«Повторить» не читает',
    'if (requestsFeed.error) void readFirst();\n  else if',
    'if',
  ),
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
