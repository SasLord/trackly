#!/usr/bin/env node
// [check-request-search-store] Поведенческий гейт поиска раздела «Заявки» (фаза 57, план 17: D-10, D-26;
// T-57-17-01, T-57-17-02).
//
// Исполняет НАСТОЯЩИЕ search.svelte.ts, api.ts, requestChatApi.ts, shape.ts, feed.svelte.ts,
// unreadStore.svelte.ts и userScoped.svelte.ts через _rune-harness.mjs; заглушены WS и apiCall, часы
// подменные. Q* - случаи прежней секции «Заявки» в поиске чата (убрана планом 27), S* - новые.
//
//   [Q1] поздний ответ прежнего запроса отброшен; серия ввода - один запрос после паузы 250 мс;
//   [Q2] «Показать ещё» продолжает с места, которое назвал сервер (заявки - курсор, сообщения -
//        beforeId), без повторов; к новому запросу не относится, хотя прежние находки ещё видны;
//        сорвавшаяся страница просится с того же места, показанное остаётся;
//   [Q4] пороги: один знак ищет заявки и не ищет сообщения, пустая строка снимает поиск;
//   [Q6] «Ничего не найдено»: только когда обе секции ответили и пусты;
//   [Q8] HTML вместо JSON и чужая форма - ошибка секции, «Повторить» работает и не ждёт паузы;
//   [Q9] пустая страница сообщений с hasMore: «ещё» не предлагается, стоит partial; непустая
//        догрузку не останавливает;
//   [Q10] смена пользователя и сброс стирают находки, отменяют ответ в пути и отложенный запрос;
//   [Q11] пока запрос стоит, находки следуют за правами (план 33): удалённая заявка уходит сразу и с
//        поздним ответом не возвращается; изменение доступа и обрыв тихо перечитывают показанное
//        вместе с догруженным, «Показать ещё» и новый запрос этому не мешают; сбой ничего не стирает;
//        без запроса сокет не слушается;
//   [S1] сбой и медленный ответ одной секции не трогают другую;
//   [S2] переписка не перенесена - секции сообщений нет и запроса нет; пока это неизвестно, ищем;
//   [S3] includeAdRegister уходит, только если попросили, в том числе с «Показать ещё» и «Повторить».
//
// Не проверяется: вид, подсветка и переход (экранов ещё нет), настоящий сервер.
//
// Usage: node scripts/check-request-search-store.mjs [--selftest]

import { installFakeClock } from './_fake-clock.mjs';
import { gateMain, installHarness, pkgUrl } from './_rune-harness.mjs';

const STORE = '../../packages/requests/src/search.svelte.ts';
const API = '../../packages/requests/src/chat/requestChatApi.ts';
const REQ = 'requests_search';
const MSG = 'request_chat_search';

const STUBS = {
  '@trackly/transport/ws': `export const onWsEvent = (h) => { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); };
  export const onWsResync = (h) => { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); };`,
  '@trackly/transport/client': `export const apiCall = (name, args) => globalThis.__h.call(name, args);`,
};

const cur = (id) => ({ activityAtUtc: id * 10, id });
const hit = (id) => ({
  row: {
    request: { id, requestType: 'repair', status: 'open' },
    activityAtUtc: id * 10,
    last: null,
    unread: 0,
    mentions: 0,
    reactions: 0,
    muted: false,
    involved: true,
    draft: null,
  },
  field: 'description',
  snippet: 'тонер',
  matchStart: 0,
  matchLen: 5,
});
const msg = (messageId, extra = {}) => ({
  messageId,
  requestId: 23,
  requestType: 'repair',
  seq: messageId * 10,
  authorName: 'Петров П.П.',
  createdAtUtc: 1_000_000,
  snippet: 'тонер',
  matchStart: 0,
  matchLen: 5,
  ...extra,
});

/** Одни и те же случаи для обеих секций: чем они отличаются на проводе. */
const KINDS = [
  {
    key: 'requests',
    cmd: REQ,
    idOf: (h) => h.row.request.id,
    page: (ids, more = false) => ({
      items: ids.map(hit),
      // Место за показанными, но не последняя строка: так сервер отвечает на точный номер.
      nextCursor: more ? cur(ids.at(-1) + 5) : null,
    }),
    from: (id) => ({ cursor: cur(id + 5) }),
    broken: {
      'нет строки': { items: [{ ...hit(5), row: undefined }], nextCursor: null },
      'нет курсора': { items: [] },
    },
  },
  {
    key: 'messages',
    cmd: MSG,
    idOf: (h) => h.messageId,
    page: (ids, hasMore = false) => ({ items: ids.map((id) => msg(id)), hasMore }),
    from: (id) => ({ beforeId: id }),
    broken: {
      'без номера заявки': { items: [msg(5, { requestId: undefined })], hasMore: false },
      'hasMore не признак': { items: [], hasMore: 'нет' },
      'нет items': { hasMore: false },
    },
  },
];

async function runCases(overrides) {
  const H = {
    ws: new Set(),
    resync: new Set(),
    calls: [],
    answers: {},
    call: async (name, args) => {
      H.calls.push([name, args]);
      if (name !== REQ && name !== MSG) throw new Error(`неожиданная команда ${name}`);
      const empty = name === REQ ? { items: [], nextCursor: null } : { items: [], hasMore: false };
      const next = H.answers[name]?.shift() ?? { value: empty };
      if (next.hold) await next.hold;
      if (next.error) throw next.error;
      return next.value;
    },
  };
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const f = await import(pkgUrl('requests', 'search.svelte.ts'));
  const { requestsFeed } = await import(pkgUrl('requests', 'feed.svelte.ts'));
  const { unreadStore } = await import(pkgUrl('requests', 'chat/unreadStore.svelte.ts'));
  const S = f.requestSearch;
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
  const sent = (cmd) => H.calls.filter(([name]) => name === cmd).map(([, args]) => args);
  const base = (query, extra = {}) => ({ query, limit: 20, ...extra });
  const start = (answers = {}) => {
    scoped.resetUserScoped();
    unreadStore.loaded = true;
    unreadStore.migrated = true;
    H.calls = [];
    H.answers = answers;
  };
  const type = async (q, ms = 300, opts = undefined) => {
    f.searchRequests(q, opts);
    await clock.advance(ms);
  };
  const more = async (key) => {
    f.loadMoreHits(key);
    await clock.flush();
  };
  const retry = async (key) => {
    f.retrySearch(key);
    await clock.flush();
  };
  const held = () => {
    let release;
    const hold = new Promise((r) => (release = r));
    return { hold, release };
  };
  const fail = () => ({ error: new Error('обрыв') });

  for (const { key, cmd, idOf, page, from, broken } of KINDS) {
    const sec = S[key];
    const ids = () => sec.items.map(idOf);
    const value = (...args) => ({ value: page(...args) });

    // Q1
    {
      const old = held();
      start({ [cmd]: [{ hold: old.hold, ...value([1]) }, value([2])] });
      await type('то', 100);
      await type('тон', 100);
      await type(' тоне ', 249);
      eq('Q1', `${key}: запрос раньше паузы`, sent(cmd), []);
      ok('Q1', sec.loading, `${key}: ожидание паузы не показано`);
      await clock.advance(1);
      eq('Q1', `${key}: серия ввода`, sent(cmd), [base('тоне')]);
      await type('тонер');
      old.release();
      await clock.flush();
      eq('Q1', `${key}: поздний ответ`, ids(), [2]);
    }

    // Q2
    {
      start({ [cmd]: [value([30, 20], true), fail(), value([20, 10])] });
      await type('тонер');
      ok('Q2', sec.hasMore, `${key}: нет «ещё»`);
      await more(key);
      ok('Q2', sec.error && !sec.loadingMore, `${key}: ошибка страницы не показана`);
      eq('Q2', `${key}: после сбоя страницы`, ids(), [30, 20]);
      await retry(key);
      eq('Q2', `${key}: запросы`, sent(cmd), [
        base('тонер'),
        base('тонер', from(20)),
        base('тонер', from(20)),
      ]);
      eq('Q2', `${key}: страницы`, ids(), [30, 20, 10]);
      ok('Q2', !sec.hasMore && !sec.error, `${key}: конец выдачи`);
    }
    {
      const next = held();
      start({ [cmd]: [value([30], true), { hold: next.hold, ...value([9]) }] });
      await type('тонер');
      await type('тонера');
      eq('Q2', `${key}: прежние находки до ответа`, ids(), [30]);
      ok('Q2', !sec.hasMore, `${key}: «ещё» прежней выдачи при новом запросе`);
      await more(key);
      eq('Q2', `${key}: запросов до ответа`, sent(cmd).length, 2);
      next.release();
      await clock.flush();
      eq('Q2', `${key}: новая выдача`, ids(), [9]);
    }
    {
      const late = held();
      start({
        [cmd]: [value([30], true), { hold: late.hold, ...value([20]) }, value([9])],
      });
      await type('тонер');
      await more(key);
      await more(key);
      eq('Q2', `${key}: двойное «ещё»`, sent(cmd).length, 2);
      await type('тонера');
      late.release();
      await clock.flush();
      eq('Q2', `${key}: страница прежнего запроса`, ids(), [9]);
    }

    // Q8
    for (const [name, wrong] of Object.entries({
      HTML: '<!doctype html><html></html>',
      ...broken,
    })) {
      start({ [cmd]: [value([4]), { value: wrong }, value([6])] });
      await type('тон');
      await type('тонер');
      ok('Q8', sec.error && !sec.loading && !f.nothingFound(), `${key}, ${name}: нет ошибки`);
      eq('Q8', `${key}, ${name}: находки прежнего запроса`, ids(), []);
      await retry(key);
      eq('Q8', `${key}, ${name}: повтор`, ids(), [6]);
      ok('Q8', !sec.error, `${key}, ${name}: ошибка осталась`);
    }

    // Q11
    {
      const tell = async (ev) => {
        for (const h of [...H.ws]) h(ev);
        await clock.flush();
      };
      const resync = async () => {
        for (const h of [...H.resync]) h();
        await clock.flush();
      };
      const lost = { type: 'access_changed', userId: 1 };
      // У сообщений заявка одна на все находки (23), у заявок - своя у каждой.
      const removedId = key === 'requests' ? 20 : 23;
      const rest = (...all) => (key === 'requests' ? all.filter((id) => id !== 20) : []);

      start({ [cmd]: [value([30, 20], true), value([10])] });
      eq('Q11', `${key}: подписки без запроса`, [H.ws.size, H.resync.size], [0, 0]);
      await type('тонер');
      await type('тонера');
      eq('Q11', `${key}: подписок`, [H.ws.size, H.resync.size], [1, 1]);
      f.clearRequestSearch();
      eq('Q11', `${key}: подписки после сброса`, [H.ws.size, H.resync.size], [0, 0]);

      // Перечитываются обе страницы, прежнее видно до конца.
      const slow = held();
      start({
        [cmd]: [
          value([30, 20], true),
          value([10]),
          { hold: slow.hold, ...value([40, 30], true) },
          value([10]),
        ],
      });
      await type('тонер');
      await more(key);
      await tell(lost);
      eq('Q11', `${key}: до ответа`, [ids(), sec.loading], [[30, 20, 10], false]);
      slow.release();
      await clock.flush();
      eq('Q11', `${key}: перечитано`, [ids(), sec.hasMore], [[40, 30, 10], false]);
      eq('Q11', `${key}: запросы`, sent(cmd).slice(2), [base('тонер'), base('тонер', from(30))]);

      // Сбой; следующий ресинк повторяет.
      start({ [cmd]: [value([30, 20]), fail(), value([30])] });
      await type('тонер');
      await resync();
      eq('Q11', `${key}: сбой`, [ids(), sec.error], [[30, 20], false]);
      await resync();
      eq('Q11', `${key}: повтор после сбоя`, ids(), [30]);

      // «Ещё», нажатое до и во время перечитывания.
      for (const early of [true, false]) {
        const first = held();
        const again = held();
        const page2 = early ? [{ hold: first.hold, ...value([1]) }] : [];
        start({
          [cmd]: [
            value([30, 20], true),
            ...page2,
            { hold: again.hold, ...value([30, 20], true) },
            value([10]),
          ],
        });
        await type('тонер');
        if (early) await more(key);
        await tell(lost);
        if (!early) await more(key);
        first.release();
        again.release();
        await clock.flush();
        eq('Q11', `${key}: «ещё» (${early})`, [ids(), sec.loadingMore], [[30, 20, 10], false]);
      }

      // Удаление: сразу, и поздний ответ прежней страницы заявку не возвращает.
      const late = held();
      start({ [cmd]: [value([30, 20], true), { hold: late.hold, ...value([20, 10]) }] });
      await type('тонер');
      await more(key);
      await tell({ type: 'request_removed', requestId: removedId });
      eq('Q11', `${key}: удалена`, ids(), rest(30, 20));
      late.release();
      await clock.flush();
      eq('Q11', `${key}: поздний ответ после удаления`, ids(), rest(30, 20, 10));

      // Событие, пока ждём первую страницу: спрашивается заново; новый запрос главнее перечитывания.
      const stale = held();
      start({ [cmd]: [{ hold: stale.hold, ...value([5]) }, value([6])] });
      await type('тонер');
      await tell(lost);
      stale.release();
      await clock.flush();
      eq('Q11', `${key}: собранное до события`, ids(), [6]);
      const old = held();
      start({ [cmd]: [value([30]), { hold: old.hold, ...value([31]) }, value([9])] });
      await type('тонер');
      await tell(lost);
      await type('тонера');
      old.release();
      await clock.flush();
      eq('Q11', `${key}: перечитывание прежнего запроса`, ids(), [9]);
    }

    // Q10
    {
      start({ [cmd]: [value([5], true)] });
      await type('тонер');
      scoped.resetUserScoped();
      ok(
        'Q10',
        ids().length === 0 && S.query === '' && !S.active && !sec.hasMore,
        `${key}: находки пережили смену пользователя`,
      );
      for (const [name, reset] of [
        ['смена пользователя', scoped.resetUserScoped],
        ['сброс', f.clearRequestSearch],
        ['пустая строка', () => f.searchRequests('  ')],
      ]) {
        const late = held();
        start({ [cmd]: [{ hold: late.hold, ...value([5]) }] });
        await type('тонер');
        reset();
        late.release();
        await clock.flush();
        ok('Q10', ids().length === 0 && !sec.loading, `${key}, ${name}: принят поздний ответ`);
        start();
        await type('тонер', 100);
        reset();
        await clock.advance(300);
        eq('Q10', `${key}, ${name}: отложенный запрос`, sent(cmd), []);
      }
    }

    // S1
    {
      const other = KINDS.find((k) => k.key !== key);
      start({
        [cmd]: [fail(), value([7])],
        [other.cmd]: [{ value: other.page([30], true) }, { value: other.page([20]) }],
      });
      await type('тонер');
      const near = S[other.key];
      const state = () => [near.items.map(other.idOf), near.error, near.hasMore, near.loading];
      ok('S1', sec.error, `${key}: сбой не показан`);
      eq('S1', `сбой ${key} и соседняя секция`, state(), [[30], false, true, false]);
      await more(other.key);
      eq('S1', `сбой ${key} и «ещё» соседней`, state(), [[30, 20], false, false, false]);
      ok('S1', sec.error, `${key}: «ещё» соседней сняло ошибку`);
      await retry(key);
      eq('S1', `повтор ${key}: своя выдача`, ids(), [7]);
      eq('S1', `повтор ${key}: запросы соседней`, sent(other.cmd).length, 2);
      const slow = held();
      start({
        [cmd]: [{ hold: slow.hold, ...fail() }, value([7])],
        [other.cmd]: [{ value: other.page([30]) }],
      });
      await type('тонер');
      eq('S1', `ожидание ${key} и соседняя секция`, state(), [[30], false, false, false]);
      ok('S1', sec.loading, `${key}: загрузка снята чужим ответом`);
      slow.release();
      await clock.flush();
      ok('S1', sec.error, `${key}: поздний сбой не показан`);
      eq('S1', `поздний сбой ${key} и соседняя секция`, state(), [[30], false, false, false]);
      await retry(key);
      eq('S1', `${key} после ожидания`, ids(), [7]);
    }

    // Q6: находка, ожидание и сбой любой секции - не «ничего».
    {
      const wait = held();
      start({ [cmd]: [{ hold: wait.hold, ...value([]) }] });
      ok('Q6', !f.nothingFound(), 'сказано без запроса');
      f.searchRequests('тонер');
      ok('Q6', !f.nothingFound(), 'сказано во время паузы');
      await clock.advance(300);
      ok('Q6', !f.nothingFound(), `сказано до ответа ${key}`);
      wait.release();
      await clock.flush();
      ok('Q6', f.nothingFound(), `обе пусты, ${key} ответила последней`);
      f.searchRequests('тонера');
      ok('Q6', !f.nothingFound(), 'осталось при новом запросе');
      start({ [cmd]: [value([5])] });
      await type('тонер');
      ok('Q6', !f.nothingFound(), `${key}: находка есть`);
      start({ [cmd]: [fail()] });
      await type('тонер');
      ok('Q6', !f.nothingFound(), `${key}: сбой`);
    }
  }

  // Q4
  {
    start({ [REQ]: [{ value: KINDS[0].page([5]) }], [MSG]: [{ value: KINDS[1].page([5]) }] });
    await type('т😀');
    eq('Q4', 'два знака: сообщения', sent(MSG), [base('т😀')]);
    for (const q of [' 7 ', '😀']) {
      H.calls = [];
      await type(q);
      eq('Q4', `«${q}»: заявки`, sent(REQ), [base(q.trim())]);
      eq('Q4', `«${q}»: сообщения`, sent(MSG), []);
      ok('Q4', S.messages.hidden && S.messages.items.length === 0, `«${q}»: секция сообщений`);
      ok('Q4', f.nothingFound(), `«${q}»: «Ничего не найдено» ждёт сообщений`);
    }
    H.calls = [];
    await type('   ');
    eq('Q4', 'пробелы', H.calls, []);
    ok('Q4', !S.active && S.query === '', 'пробелы не сняли поиск');
  }

  // Q9
  {
    const page = (...args) => ({ value: KINDS[1].page(...args) });
    const sec = S.messages;
    start({ [MSG]: [page([], true)] });
    await type('ъщ');
    ok('Q9', sec.partial && !sec.hasMore && !f.nothingFound(), 'пустая первая страница');
    const next = held();
    start({
      [MSG]: [page([30], true), page([20], true), page([], true), { hold: next.hold, ...page([]) }],
    });
    await type('ъщ');
    await more('messages');
    ok('Q9', sec.hasMore && !sec.partial, 'догрузка остановлена раньше');
    await more('messages');
    await more('messages');
    eq(
      'Q9',
      'выдача',
      sec.items.map((i) => i.messageId),
      [30, 20],
    );
    ok('Q9', sec.partial && !sec.hasMore, 'тупик не назван');
    eq(
      'Q9',
      'курсоры',
      sent(MSG).map((a) => a.beforeId ?? null),
      [null, 30, 20],
    );
    await type('ъщё');
    ok('Q9', !sec.partial, 'пометка прежнего запроса осталась');
    next.release();
    await clock.flush();
  }

  // S2: [лента загружена, перенесена], [непрочитанное загружено, перенесена], ищем ли сообщения.
  for (const [feed, unread, want] of [
    [[true, false], [false, false], false],
    [[false, false], [true, false], false],
    [[true, false], [true, false], false],
    [[false, false], [false, false], true],
    [[true, true], [true, false], true],
    [[true, false], [true, true], true],
  ]) {
    start();
    [requestsFeed.loaded, requestsFeed.migrated] = feed;
    [unreadStore.loaded, unreadStore.migrated] = unread;
    await type('тонер');
    const name = `лента ${feed}, непрочитанное ${unread}`;
    eq('S2', `${name}: запросов по сообщениям`, sent(MSG).length, want ? 1 : 0);
    eq('S2', `${name}: секции нет`, S.messages.hidden, !want);
    eq('S2', `${name}: запросов по заявкам`, sent(REQ).length, 1);
    ok('S2', f.nothingFound(), `${name}: «Ничего не найдено»`);
  }

  // S3
  {
    const page = (...args) => ({ value: KINDS[0].page(...args) });
    const flags = () =>
      sent(REQ).map((a) => ('includeAdRegister' in a ? a.includeAdRegister : '-'));
    start({ [REQ]: [page([30], true), fail(), page([20])] });
    await type('тонер', 300, { includeAdRegister: true });
    await more('requests');
    await retry('requests');
    eq('S3', 'попросили', flags(), [true, true, true]);
    ok('S3', !('includeAdRegister' in (sent(MSG)[0] ?? {})), 'флаг ушёл в поиск по сообщениям');
    H.calls = [];
    await type('тонер');
    await type('тонера', 300, { includeAdRegister: false });
    await type('тонеру', 300, {});
    eq('S3', 'не просили', flags(), ['-', '-', '-']);
  }

  return bad;
}

const mut = (expect, name, from, to, file = STORE) => ({ name, file, from, to, expect });

await gateMain({
  tag: '[check-request-search-store]',
  scriptUrl: import.meta.url,
  runCases,
  mutants: [
    mut(
      'Q1',
      'поздний ответ принимается',
      '    }\n    if (mine !== token) return;\n    sec.loading = false;',
      '    }\n    sec.loading = false;',
    ),
    mut('Q1', 'паузы ввода нет', 'DEBOUNCE_MS = 250', 'DEBOUNCE_MS = 0'),
    mut(
      'Q1',
      'каждый знак ставит свой запрос',
      '  stopTimer();\n  includeAdRegister = opts',
      '  includeAdRegister = opts',
    ),
    mut('Q2', 'курсор заявок не передаётся', '        ...(cursor && { cursor }),\n', ''),
    mut('Q2', 'beforeId не передаётся', '        ...(beforeId !== null && { beforeId }),\n', ''),
    mut('Q2', 'страница заменяет прежнюю', '[...sec.items, ...fresh]', 'fresh'),
    mut('Q2', 'повторы не убираются', '!shown.has(idOf(item))', 'shown'),
    mut('Q2', '«Повторить» начинает заново', '      if (next !== null) return loadMore();\n', ''),
    mut(
      'Q2',
      '«ещё» прежней выдачи при новом запросе',
      'items: sec.items, loading: true',
      'items: sec.items, hasMore: sec.hasMore, loading: true',
    ),
    mut(
      'Q2',
      'прежние находки пропадают до ответа',
      'items: sec.items, loading: true',
      'loading: true',
    ),
    mut('Q2', 'двойное «ещё»', 'sec.loading || sec.loadingMore ||', 'sec.loading ||'),
    mut('Q4', 'порог сообщений снят', '[...query].length >= MESSAGE_SEARCH_MIN', 'true'),
    mut('Q4', 'порог в единицах UTF-16', '[...query].length', 'query.length'),
    mut('Q4', 'порог сообщений и у заявок', "  if (query === '') {", '  if (query.length < 2) {'),
    mut('Q6', 'сказано до ответа', 'sec.answered && !sec.error', '!sec.error'),
    mut(
      'Q6',
      'сообщения не учитываются',
      'isEmpty(requestSearch.requests) && isEmpty(requestSearch.messages)',
      'isEmpty(requestSearch.requests)',
    ),
    mut(
      'Q6',
      'заявки не учитываются',
      'isEmpty(requestSearch.requests) && isEmpty(requestSearch.messages)',
      'isEmpty(requestSearch.messages)',
    ),
    mut(
      'Q8',
      'форма сообщений не проверяется',
      "checked('request_chat_search', { ...params }, isFound)",
      "checked('request_chat_search', { ...params }, (v): v is RequestChatSearchResponseDto => true)",
      API,
    ),
    mut(
      'Q8',
      'совпадение без номера заявки',
      '      isNum(i.requestId) &&\n      isStr',
      '      isStr',
      API,
    ),
    mut(
      'Q8',
      'находки прежнего запроса рядом с ошибкой',
      '      if (from === null) sec.items = [];\n',
      '',
    ),
    mut(
      'Q9',
      '«ещё» после пустой страницы',
      'res.hasMore && last ? last.messageId : null',
      'res.hasMore ? (last?.messageId ?? 0) : null',
    ),
    mut('Q9', 'о частичном просмотре не сказано', 'more && next === null', 'false'),
    mut('Q9', 'частичный просмотр назван пустым', '!sec.partial && ', ''),
    mut(
      'Q11',
      'после доступа не перечитано',
      "if (ev.type === 'access_changed') rereadHits();",
      '',
    ),
    mut('Q11', 'после обрыва не перечитано', '    onWsResync(rereadHits),\n', ''),
    mut('Q11', 'подписки копятся', '  if (offs.length > 0) return;\n', ''),
    mut('Q11', 'подписки не сняты', '  for (const off of offs) off();\n', ''),
    mut('Q11', 'удалённая вернулась', ' && alive(item)', ''),
    mut('Q11', 'удалённая осталась', 'if (!sec.items.every(alive))', 'if (false)'),
    mut('Q11', 'перечитана одна страница', 'page.next !== null && found.size < want', 'false'),
    mut('Q11', '«ещё» параллельно', 'if (!rereading) void run(next);', 'void run(next);'),
    mut('Q11', '«ещё» потеряно', '    else void run(next);\n', ''),
    mut(
      'Q11',
      'первая страница до события',
      '      token += 1;\n      return run(null);',
      '      return;',
    ),
    mut(
      'Q11',
      'перечитывание прежнего запроса принято',
      '        if (mine !== token) return;\n        for',
      '        for',
    ),
    mut(
      'Q10',
      'смена пользователя не стирает',
      'registerUserScopedReset(clearRequestSearch);\n',
      '',
    ),
    mut(
      'Q10',
      'сброс не отменяет ответ в пути',
      'clear(hidden = false): void {\n      token += 1;',
      'clear(hidden = false): void {',
    ),
    mut(
      'Q10',
      'сброс не отменяет отложенный запрос',
      'export function clearRequestSearch(): void {\n  stopTimer();',
      'export function clearRequestSearch(): void {',
    ),
    mut(
      'S1',
      'сбой заявок отменяет сообщения',
      '    if (!page) {\n',
      '    if (!page) {\n      requestSearch.messages.items = [];\n',
    ),
    mut(
      'S1',
      'сбой сообщений отменяет заявки',
      '    if (!page) {\n',
      '    if (!page) {\n      requestSearch.requests.items = [];\n',
    ),
    mut(
      'S1',
      '«Повторить» повторяет обе секции',
      '  sections[section].retry();',
      '  sections[section].retry();\n  sections.messages.start();\n  sections.requests.start();',
    ),
    mut('S2', 'неперенесённая переписка ищется', ' && !notMigrated()', ''),
    mut(
      'S2',
      'неизвестное считается неперенесённым',
      'return requestsFeed.loaded || unreadStore.loaded;',
      'return true;',
    ),
    mut('S2', 'лента не спрашивается', 'return requestsFeed.loaded || ', 'return '),
    mut(
      'S2',
      'непрочитанное не спрашивается',
      'requestsFeed.loaded || unreadStore.loaded',
      'requestsFeed.loaded',
    ),
    mut(
      'S2',
      'устаревший ответ главнее нового',
      'requestsFeed.migrated || unreadStore.migrated',
      'requestsFeed.migrated',
    ),
    mut(
      'S3',
      'флаг уходит всегда',
      '...(includeAdRegister && { includeAdRegister })',
      'includeAdRegister: true',
    ),
    mut(
      'S3',
      'флаг уходит как false',
      '...(includeAdRegister && { includeAdRegister })',
      'includeAdRegister',
    ),
    mut('S3', 'флаг потерян', '        ...(includeAdRegister && { includeAdRegister }),\n', ''),
    mut(
      'S3',
      'флаг липнет',
      'includeAdRegister = opts.includeAdRegister === true;',
      'includeAdRegister ||= opts.includeAdRegister === true;',
    ),
  ],
});
