#!/usr/bin/env node
// [check-chat-messages] Поведенческий гейт ленты открытой беседы (фаза 48, план 16; CHT-08, D-06,
// ADR 0003 §6-§7). Исполняет НАСТОЯЩИЕ merge.ts (и messages.svelte.ts) через _rune-harness.
// Данные — fixtures/chat-messages/cases.json (вымышленные).
//
// Кейсы политик:
//   [M1] слияние по id: больший rev побеждает, сортировка по seq;
//   [M2] эхо с тем же clientMsgId вытесняет временную запись (без дубля);
//   [M3] потолок: обрезка старых только у низа; maxRev/lowestSeq/highestSeq.
// Кейсы стора (messages.svelte.ts, host.call и WS заглушены):
//   [S1] открытие с непрочитанным: im_history aroundSeq = lastReadSeq + 1, readSeqAtOpen, hasOlder/
//        hasNewer с сервера, await завершается после загрузки;
//   [S2] без непрочитанного (в т.ч. остались только свои сообщения) — последняя страница;
//   [S3] loadOlder/loadNewer: beforeSeq/afterSeq, повтор в полёте — нет-оп, hasOlder=false — нет-оп;
//   [S4] im_changed: im_sync с rev и conversationIds=[id]; hasNewer=true дельту не пишет, сводку
//        обновляет; чужая беседа не синхронизируется; rev кадра не сравнивается;
//   [S5] reload заменяет окно; пустой reload не затирает;
//   [S6] потолок 500 у низа, hasOlder=true;
//   [S7] закрытие/смена беседы/смена пользователя очищают ленту, поздний ответ отбрасывается;
//   [S8] сбой дельты оставляет ленту и тихо ставит syncError, сбой истории — olderError; после
//        неудачного открытия ресинк ленту не наполняет (её открывает заново оболочка);
//   [S9] ingestLocal сливает по clientMsgId;
//   [S10] своё сообщение не двигает курсор im_sync: чужие перед ним запрашиваются и видны (CR-01);
//   [S11] сигнал, пришедший за время запроса, не теряется при пустом ответе комнаты (WR-01);
//   [S12] reload при hasNewer окно не трогает; сигнал во время первой загрузки ждёт её (WR-02);
//   [S13] своё сообщение при hasNewer — переход в конец (WR-03); страница к прежнему окну не вливается;
//   [S14] новая беседа не затирается im_list, начатым раньше (WR-16);
//   [S15] jumpToMessage (цитата ответа, RTE-06): оригинал в окне — без запроса, просьба прокрутки;
//        вне окна — im_history aroundSeq=seq, окно заменено, потом просьба; нет в ответе — false,
//        окно прежнее.
//   [S16] изменённый или удалённый оригинал переписывает цитаты кэшированных ответов (дельта и
//        ingestLocal), прежний текст цитаты не остаётся в ленте, выбранный в ReplyBar удалённый
//        оригинал сбрасывается (D-04, D-06);
//   [S17] результат im_react/im_edit/im_delete при окне без хвоста обновляет сообщение на месте
//        (ingestUpdate): окно не заменяется, сообщение вне окна не добавляется (ревью 50, C-CR-01);
//   [S18] окно без хвоста: дельта вливает изменения сообщений окна (удаление, правка, реакции),
//        новые не дописывает (ревью 50, C-WR-04);
//   [S19] удаление из дельты или своего im_delete убирает хит поиска и закрывает «Информацию»
//        о нём (ревью 50, C-WR-05);
//   [S20] purged (Фаза 52, D-10/D-11): надгробие убирает строку из ленты без следа и независимо от
//        порядка в пачке, снимает ответ, правку, «Информацию», хит поиска; цитата в ответе на
//        стёртое становится «Сообщение удалено»; поле purged общей фикстуры сверено с types.ts;
//   [M4] поля golden-фикстуры dto-visibility.json (общей с Rust to_dto) есть в интерфейсах types.ts.
//
// Usage: node scripts/check-chat-messages.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, PKGS, SRC, until, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-messages]';
const MERGE_REL = '../../packages/chat/src/policies/merge.ts';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};

const conv = (id, lastSeq, lastReadSeq, unreadCount) => ({
  id,
  kind: 'dialog',
  title: null,
  lastSeq,
  lastReadSeq,
  readOnly: false,
  leftSeq: null,
  unreadCount,
  memberNames: ['Иванов И.И.', 'Петров П.П.'],
});
const seqs = (a, b, extra = {}) =>
  Array.from({ length: b - a + 1 }, (_, i) => msg({ id: a + i, seq: a + i, rev: 1, ...extra }));

const msg = (o) => ({
  conversationId: 1,
  kind: 'text',
  authorUserId: 2,
  clientMsgId: null,
  isOwn: false,
  bodyJson: '{}',
  bodyText: '',
  createdAtUtc: 0,
  ...o,
});

async function runCases(overrides) {
  const cases = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-messages/cases.json'), 'utf8'),
  );
  const H = { ws: new Set(), resync: new Set(), calls: [], handlers: {} };
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  hostMod.setChatHost({
    call: async (n, a) => {
      H.calls.push({ n, a });
      const h = H.handlers[n];
      if (!h) throw new Error('нет обработчика ' + n);
      return h(a);
    },
    userId: () => 1,
    now: () => 0,
  });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const cs = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const ms = await import(pkgUrl('chat', 'stores/messages.svelte.ts'));
  const mg = await import(pkgUrl('chat', 'policies/merge.ts'));
  const st = ms.chatMessages;

  const bad = [];
  const expect = (code, cond, msg_) => {
    if (!cond) bad.push(`[${code}] ${msg_}`);
  };
  const eq19 = (got, want, name) =>
    expect('S19', JSON.stringify(got) === JSON.stringify(want), `${name}: ${JSON.stringify(got)}`);

  for (const k of cases.merge) {
    const out = mg.mergeMessages(k.existing.map(msg), k.incoming.map(msg));
    const code = k.name.includes('clientMsgId') ? 'M2' : 'M1';
    expect(code, out.length === k.expect.length, `${k.name}: длина ${out.length}`);
    k.expect.forEach((e, i) => {
      for (const key of Object.keys(e)) {
        expect(code, out[i] && out[i][key] === e[key], `${k.name}: [${i}].${key}`);
      }
    });
  }
  for (const k of cases.trim) {
    const items = Array.from({ length: k.count }, (_, i) => msg({ id: i + 1, seq: i + 1, rev: 1 }));
    const r = mg.trimToCeiling(items, 500, k.atBottom);
    expect('M3', r.trimmedOlder === k.trimmed, `${k.name}: trimmedOlder ${r.trimmedOlder}`);
    expect('M3', r.items.length === k.len, `${k.name}: длина ${r.items.length}`);
    expect('M3', r.items[0].seq === k.firstSeq, `${k.name}: первый seq ${r.items[0].seq}`);
  }
  const some = [msg({ id: 4, seq: 8, rev: 2 }), msg({ id: 5, seq: 3, rev: 7 })];
  expect('M3', mg.maxRev(some) === 7, 'maxRev');
  expect('M3', mg.lowestSeq(some) === 3 && mg.highestSeq(some) === 8, 'lowestSeq/highestSeq');
  expect('M3', mg.lowestSeq([]) === null && mg.highestSeq([]) === null, 'пустое окно');

  // ---- стор ----
  const emit = (ev) => {
    for (const h of [...H.ws]) h(ev);
  };
  const tick = () => new Promise((res) => setTimeout(res, 30));
  const callsOf = (n) => H.calls.filter((c) => c.n === n);
  const reset = () => {
    scoped.resetUserScoped();
    H.calls = [];
    H.handlers = {};
  };
  const page = (messages, hasOlder = false, hasNewer = false) => ({ messages, hasOlder, hasNewer });
  const syncRes = (conversation, messages, reload = false) => ({
    conversations: [{ conversation, messages, reload }],
  });

  // S1
  reset();
  cs.upsertConversation(conv(1, 20, 10, 3));
  H.handlers.im_history = () => page(seqs(1, 15), true, true);
  const ok1 = await ms.openConversation(1);
  expect('S1', ok1 === true, 'openConversation не вернул true');
  const h1 = callsOf('im_history');
  expect(
    'S1',
    h1.length === 1 && h1[0].a.aroundSeq === 11,
    `args: ${JSON.stringify(h1.map((c) => c.a))}`,
  );
  expect(
    'S1',
    h1[0].a.beforeSeq === undefined && h1[0].a.afterSeq === undefined,
    'лишние указатели',
  );
  expect('S1', st.readSeqAtOpen === 10, `readSeqAtOpen ${st.readSeqAtOpen}`);
  expect(
    'S1',
    st.items.length === 15 && st.hasOlder === true && st.hasNewer === true,
    'окно/флаги',
  );
  expect('S1', st.loading === false && st.conversationId === 1, 'loading/conversationId');

  // S2
  for (const [name, c] of [
    ['нет непрочитанного', conv(2, 20, 20, 0)],
    ['остались свои', conv(2, 20, 12, 0)],
  ]) {
    reset();
    cs.upsertConversation(c);
    H.handlers.im_history = () => page(seqs(6, 20), true, false);
    await ms.openConversation(2);
    const a = callsOf('im_history')[0].a;
    expect(
      'S2',
      a.aroundSeq === undefined && a.beforeSeq === undefined && a.afterSeq === undefined,
      `${name}: ${JSON.stringify(a)}`,
    );
    expect('S2', st.readSeqAtOpen === c.lastReadSeq, `${name}: readSeqAtOpen ${st.readSeqAtOpen}`);
    expect('S2', st.hasNewer === false, `${name}: hasNewer`);
  }

  // S3
  reset();
  cs.upsertConversation(conv(1, 40, 40, 0));
  H.handlers.im_history = () => page(seqs(21, 40), true, true);
  await ms.openConversation(1);
  let release;
  const gate = new Promise((r) => (release = r));
  H.handlers.im_history = async () => {
    await gate;
    return page(seqs(11, 20), false, true);
  };
  const p1 = ms.loadOlder();
  const p2 = ms.loadOlder();
  release();
  await Promise.all([p1, p2]);
  const older = callsOf('im_history').slice(1);
  expect('S3', older.length === 1, `loadOlder в полёте: запросов ${older.length}`);
  expect(
    'S3',
    older[0] && older[0].a.beforeSeq === 21,
    `beforeSeq ${older[0] && older[0].a.beforeSeq}`,
  );
  expect('S3', st.items.length === 30 && st.items[0].seq === 11, 'старая страница не слита');
  expect('S3', st.hasOlder === false, 'hasOlder не из ответа');
  const n0 = callsOf('im_history').length;
  await ms.loadOlder();
  expect('S3', callsOf('im_history').length === n0, 'loadOlder при hasOlder=false послал запрос');
  H.handlers.im_history = () => page(seqs(41, 45), false, false);
  await ms.loadNewer();
  const nw = callsOf('im_history').at(-1);
  expect('S3', nw.a.afterSeq === 40, `afterSeq ${nw.a.afterSeq}`);
  expect('S3', st.hasNewer === false && st.items.at(-1).seq === 45, 'loadNewer не слит');
  const n1 = callsOf('im_history').length;
  await ms.loadNewer();
  expect('S3', callsOf('im_history').length === n1, 'loadNewer при hasNewer=false послал запрос');

  // S4
  reset();
  cs.upsertConversation(conv(1, 30, 30, 0));
  H.handlers.im_history = () =>
    page([...seqs(1, 29), msg({ id: 30, seq: 30, rev: 4 })], false, false);
  await ms.openConversation(1);
  H.handlers.im_sync = () => syncRes({ ...conv(1, 32, 30, 2) }, seqs(31, 32, { rev: 5 }));
  emit({ type: 'im_changed', conversationId: 7, rev: 99 });
  await new Promise((r) => setTimeout(r, 60));
  expect('S4', callsOf('im_sync').length === 0, 'чужая беседа вызвала im_sync');
  emit({ type: 'im_changed', conversationId: 1, rev: 0 });
  await until(() => callsOf('im_sync').length > 0 && st.items.length === 32);
  const sy = callsOf('im_sync')[0];
  expect(
    'S4',
    sy &&
      JSON.stringify(sy.a) ===
        JSON.stringify({ cursors: [{ conversationId: 1, rev: 4 }], conversationIds: [1] }),
    `args: ${JSON.stringify(sy && sy.a)}`,
  );
  expect('S4', st.items.length === 32 && st.items.at(-1).seq === 32, 'дельта не дописана');
  // hasNewer = true: дельта не пишется, сводка обновляется
  reset();
  cs.upsertConversation(conv(1, 30, 5, 4));
  H.handlers.im_history = () => page(seqs(1, 10), false, true);
  await ms.openConversation(1);
  H.handlers.im_sync = () => syncRes({ ...conv(1, 33, 5, 5) }, seqs(31, 33));
  emit({ type: 'im_changed', conversationId: 1, rev: 1 });
  await until(() => cs.chatConversations.list.find((c) => c.id === 1).lastSeq === 33);
  expect('S4', st.items.length === 10, `при hasNewer=true лента выросла до ${st.items.length}`);
  expect(
    'S4',
    cs.chatConversations.list.find((c) => c.id === 1).lastSeq === 33,
    'сводка не обновлена',
  );

  // S5
  reset();
  cs.upsertConversation(conv(1, 300, 300, 0));
  H.handlers.im_history = () => page(seqs(1, 5), false, false);
  await ms.openConversation(1);
  H.handlers.im_sync = () => syncRes(conv(1, 300, 300, 0), seqs(251, 300), true);
  await ms.syncOpen();
  expect('S5', st.items.length === 50 && st.items[0].seq === 251, `reload: ${st.items.length}`);
  expect('S5', st.hasOlder === true && st.hasNewer === false, 'флаги после reload');
  H.handlers.im_sync = () => syncRes(conv(1, 300, 300, 0), [], true);
  await ms.syncOpen();
  expect('S5', st.items.length === 50, 'пустой reload затёр окно');

  // S6
  reset();
  cs.upsertConversation(conv(1, 500, 500, 0));
  H.handlers.im_history = () => page(seqs(1, 500), false, false);
  await ms.openConversation(1);
  st.atBottom = true;
  H.handlers.im_sync = () => syncRes(conv(1, 503, 500, 0), seqs(501, 503, { rev: 2 }));
  await ms.syncOpen();
  expect(
    'S6',
    st.items.length === 500 && st.items[0].seq === 4,
    `потолок: ${st.items.length}/${st.items[0].seq}`,
  );
  expect('S6', st.hasOlder === true, 'hasOlder не выставлен после обрезки');
  ms.setAtBottom(false);
  H.handlers.im_sync = () => syncRes(conv(1, 505, 500, 0), seqs(504, 505, { rev: 3 }));
  await ms.syncOpen();
  expect('S6', st.items.length === 502, `вне низа не должно обрезать: ${st.items.length}`);

  // S7
  reset();
  cs.upsertConversation(conv(1, 10, 10, 0));
  cs.upsertConversation(conv(2, 10, 10, 0));
  H.handlers.im_history = () => page(seqs(1, 10), false, false);
  await ms.openConversation(1);
  expect('S7', H.ws.size === 1 && H.resync.size === 1, `подписок ${H.ws.size}/${H.resync.size}`);
  ms.closeConversation();
  expect(
    'S7',
    st.items.length === 0 && st.conversationId === null && st.readSeqAtOpen === 0,
    'close не очистил',
  );
  expect('S7', H.ws.size === 0 && H.resync.size === 0, 'close не снял подписки');
  let late;
  H.handlers.im_history = (a) =>
    new Promise((res) => {
      if (a.conversationId === 1) late = () => res(page(seqs(1, 3), false, false));
      else res(page(seqs(100, 102), false, false));
    });
  const pa = ms.openConversation(1);
  const okB = await ms.openConversation(2);
  late();
  const okA = await pa;
  expect('S7', okB === true && okA === false, `open B ${okB}, поздний A ${okA}`);
  expect(
    'S7',
    st.conversationId === 2 && st.items.length === 3 && st.items[0].seq === 100,
    'ответ чужой беседы попал в ленту',
  );
  scoped.resetUserScoped();
  expect(
    'S7',
    st.items.length === 0 && st.conversationId === null,
    'смена пользователя не очистила ленту',
  );
  expect('S7', H.ws.size === 0, 'смена пользователя не сняла подписки');
  H.handlers.im_history = () =>
    new Promise((res) => {
      late = () => res(page(seqs(1, 3), false, false));
    });
  const pu = ms.openConversation(1);
  scoped.resetUserScoped();
  late();
  await pu;
  expect('S7', st.items.length === 0, 'запоздавший ответ прежнего пользователя попал в ленту');

  // S8
  reset();
  cs.upsertConversation(conv(1, 10, 10, 0));
  H.handlers.im_history = () => page(seqs(1, 10), false, false);
  await ms.openConversation(1);
  H.handlers.im_sync = () => {
    throw new TypeError('Failed to fetch');
  };
  await ms.syncOpen();
  expect(
    'S8',
    st.items.length === 10 && st.syncError === true && !st.error && !st.olderError,
    `items ${st.items.length}, error ${st.error}, older ${st.olderError}`,
  );
  H.handlers.im_sync = () => ({ conversations: 'мусор' });
  await ms.syncOpen();
  expect('S8', st.items.length === 10, 'битый ответ затёр ленту');
  H.handlers.im_history = () => {
    throw new TypeError('Failed to fetch');
  };
  const okE = await ms.openConversation(1);
  expect('S8', okE === false && st.error === true, 'ошибка открытия');
  H.handlers.im_sync = () => syncRes(conv(1, 10, 10, 0), seqs(1, 10));
  H.calls = [];
  for (const h of [...H.resync]) h();
  await tick();
  expect('S8', st.items.length === 0 && st.error === true, 'ресинк наполнил неоткрытую беседу');
  reset();
  cs.upsertConversation(conv(1, 20, 20, 0));
  H.handlers.im_history = () => page(seqs(11, 20), true, false);
  await ms.openConversation(1);
  H.handlers.im_history = () => {
    throw new TypeError('Failed to fetch');
  };
  await ms.loadOlder();
  expect('S8', st.olderError && !st.syncError && !st.error, 'сбой истории вверх не в olderError');

  // S9
  reset();
  cs.upsertConversation(conv(1, 10, 10, 0));
  H.handlers.im_history = () => page(seqs(1, 10), false, false);
  await ms.openConversation(1);
  ms.ingestLocal(msg({ id: -1, seq: 11, rev: 1, clientMsgId: 'c-ivanov-1', isOwn: true }));
  ms.ingestLocal(msg({ id: 77, seq: 11, rev: 1, clientMsgId: 'c-ivanov-1', isOwn: true }));
  expect(
    'S9',
    st.items.length === 11 && st.items.at(-1).id === 77,
    `ingestLocal: ${st.items.length}`,
  );

  // Сервер с одной комнатой: дельта по курсору, пусто — беседы в ответе нет.
  const server = { all: [], reloadAt: 200 };
  const serverSync = (a) => {
    const d = server.all.filter((m) => m.rev > a.cursors[0].rev);
    if (d.length === 0) return { conversations: [] };
    const c = { ...conv(1, server.all.length, 0, 0), kind: 'room' };
    return d.length > server.reloadAt
      ? syncRes(c, server.all.slice(-50), true)
      : syncRes(c, d, false);
  };
  const full = (a, b, extra = {}) => seqs(a, b, extra).map((m) => ({ ...m, rev: m.seq }));
  const own = (seq) =>
    msg({ id: seq, seq, rev: seq, clientMsgId: 'c-' + seq, isOwn: true, authorUserId: 1 });
  const ids = () => st.items.map((m) => m.seq).join();

  // S10
  reset();
  server.all = [...full(1, 15), own(16)];
  cs.upsertConversation(conv(1, 10, 10, 0));
  H.handlers.im_history = () => page(full(1, 10), false, false);
  H.handlers.im_sync = serverSync;
  await ms.openConversation(1);
  ms.ingestLocal(own(16));
  for (const h of [...H.resync]) h();
  await tick();
  expect('S10', callsOf('im_sync')[0]?.a.cursors[0].rev === 10, 'курсор сдвинут своим сообщением');
  expect(
    'S10',
    ids() ===
      full(1, 16)
        .map((m) => m.seq)
        .join(),
    `лента: ${ids()}`,
  );

  // S11
  reset();
  server.all = full(1, 10);
  cs.upsertConversation(conv(1, 10, 10, 0));
  H.handlers.im_history = () => page(full(1, 10), false, false);
  await ms.openConversation(1);
  let free;
  const held = new Promise((res) => (free = res));
  H.handlers.im_sync = async (a) => {
    const out = serverSync(a);
    if (callsOf('im_sync').length === 1) await held;
    return out;
  };
  emit({ type: 'im_changed', conversationId: 1, rev: 10 });
  server.all = full(1, 11);
  emit({ type: 'im_changed', conversationId: 1, rev: 11 });
  free();
  await tick();
  expect('S11', st.items.at(-1).seq === 11, `сообщение за время запроса потеряно: ${ids()}`);
  expect('S11', st.syncError === false, 'пустой ответ комнаты посчитан сбоем');

  // S12
  reset();
  server.all = full(1, 301);
  cs.upsertConversation(conv(1, 300, 5, 295));
  H.handlers.im_history = () => page(full(1, 30), false, true);
  H.handlers.im_sync = serverSync;
  await ms.openConversation(1);
  await ms.syncOpen();
  expect('S12', st.items.length === 30 && st.hasNewer, 'reload выбросил из окна непрочитанного');
  reset();
  cs.upsertConversation(conv(1, 300, 5, 295));
  let loadNow;
  H.handlers.im_history = () =>
    new Promise((res) => (loadNow = () => res(page(full(292, 300), true, false))));
  H.handlers.im_sync = serverSync;
  const opening = ms.openConversation(1);
  emit({ type: 'im_changed', conversationId: 1, rev: 301 });
  await tick();
  expect('S12', callsOf('im_sync').length === 0, 'дельта запрошена до первой загрузки');
  loadNow();
  await opening;
  await tick();
  expect('S12', ids() === '292,293,294,295,296,297,298,299,300,301', `после загрузки: ${ids()}`);

  // S13
  reset();
  server.all = [...full(1, 200), own(201)];
  cs.upsertConversation(conv(1, 200, 5, 195));
  const serverHistory = (a) => {
    const n = server.all.length;
    if (a.aroundSeq) return page(server.all.slice(0, 30), false, true);
    if (a.afterSeq) {
      const t = server.all.slice(a.afterSeq, a.afterSeq + 50);
      return page(t, true, a.afterSeq + 50 < n);
    }
    return page(server.all.slice(-50), true, false);
  };
  let freePage;
  H.handlers.im_history = async (a) => {
    const out = serverHistory(a);
    if (a.afterSeq) await new Promise((res) => (freePage = res));
    return out;
  };
  H.handlers.im_sync = serverSync;
  await ms.openConversation(1);
  const paging = ms.loadNewer();
  ms.ingestLocal(own(201));
  await tick();
  expect('S13', st.items.at(-1)?.seq === 201 && !st.hasNewer, `своего сообщения нет: ${ids()}`);
  freePage?.();
  await paging;
  await tick();
  expect('S13', st.items[0].seq === 152, `страница к прежнему окну дала дыру: ${ids()}`);

  // S14
  reset();
  let freeList;
  H.handlers.im_list = () =>
    new Promise((res) => (freeList = () => res({ conversations: [conv(1, 1, 1, 0)] })));
  const listing = cs.loadConversations();
  cs.upsertConversation(conv(9, 0, 0, 0));
  freeList();
  await listing;
  expect(
    'S14',
    cs.chatConversations.list.some((c) => c.id === 9),
    'устаревший im_list затёр новую беседу',
  );
  H.calls = [];
  await new Promise((res) => setTimeout(res, 700));
  expect('S14', callsOf('im_list').length === 1, 'список после вставки не перечитан');
  // S15
  reset();
  cs.upsertConversation(conv(1, 300, 300, 0));
  H.handlers.im_history = (a) =>
    a.aroundSeq === 40
      ? page(seqs(31, 60), true, true)
      : a.aroundSeq === 41000
        ? page(seqs(31, 60), true, true)
        : page(seqs(251, 300), true, false);
  await ms.openConversation(1);
  H.calls = [];
  const inWin = await ms.jumpToMessage(1, 280);
  expect(
    'S15',
    inWin === true && callsOf('im_history').length === 0 && st.focusReq?.seq === 280,
    `в окне: ${inWin}, запросов ${callsOf('im_history').length}, focusReq ${JSON.stringify(st.focusReq)}`,
  );
  const focusN0 = st.focusReq?.n ?? 0;
  const outWin = await ms.jumpToMessage(1, 40);
  const h15 = callsOf('im_history').filter((c) => c.a.aroundSeq === 40);
  expect(
    'S15',
    outWin === true && h15.length === 1 && h15[0].a.conversationId === 1,
    `вне окна: ${outWin}, запросов ${h15.length}`,
  );
  expect(
    'S15',
    st.items[0]?.seq === 31 &&
      st.hasNewer === true &&
      st.focusReq?.seq === 40 &&
      st.focusReq.n > focusN0,
    `окно не заменено или нет просьбы: ${st.items[0]?.seq} ${JSON.stringify(st.focusReq)}`,
  );
  const before15 = st.items.length;
  const missing = await ms.jumpToMessage(1, 41000);
  expect(
    'S15',
    missing === false && st.items.length === before15 && st.focusReq?.seq === 40,
    `нет оригинала в ответе: ${missing}`,
  );
  expect('S15', (await ms.jumpToMessage(2, 5)) === false, 'чужая беседа');

  // S16: изменённый/удалённый оригинал переписывает цитаты кэшированных ответов и сбрасывает ReplyBar
  const rs = await import(pkgUrl('chat', 'stores/reply.svelte.ts'));
  const MARK = 'СЕКРЕТНЫЙ-МАРКЕР';
  const quote = { id: 1, seq: 1, available: true, authorFullName: 'Иванов И.И.', preview: MARK };
  const s16Window = () => [
    msg({ id: 1, seq: 1, rev: 1, bodyText: MARK, authorFullName: 'Иванов И.И.' }),
    msg({ id: 2, seq: 2, rev: 1, replyToId: 1, replyTo: quote }),
  ];
  reset();
  cs.upsertConversation(conv(1, 2, 2, 0));
  H.handlers.im_history = () => page(s16Window());
  await ms.openConversation(1);
  rs.setReply(1, { id: 1, seq: 1, kind: 'text', bodyText: MARK, authorFullName: 'Иванов И.И.' });
  H.handlers.im_sync = () =>
    syncRes(conv(1, 3, 2, 0), [
      msg({ id: 1, seq: 1, rev: 5, deleted: true, bodyText: '', authorFullName: null }),
    ]);
  emit({ type: 'im_changed', conversationId: 1, rev: 5 });
  await until(() => st.items[0]?.deleted === true);
  const reply16 = st.items.find((m) => m.id === 2);
  expect(
    'S16',
    reply16?.replyTo?.deleted === true && reply16.replyTo.preview === null,
    `дельта: цитата ответа не переписана: ${JSON.stringify(reply16?.replyTo)}`,
  );
  expect('S16', !JSON.stringify(st.items).includes(MARK), 'в ленте остался прежний текст цитаты');
  expect('S16', rs.currentReplyId(1) === null, 'ReplyBar удалённого не сброшен');
  // ingestLocal: правка оригинала мутацией
  reset();
  cs.upsertConversation(conv(1, 2, 2, 0));
  H.handlers.im_history = () => page(s16Window());
  await ms.openConversation(1);
  ms.ingestLocal(
    msg({
      id: 1,
      seq: 1,
      rev: 6,
      bodyText: 'Новый текст',
      editedAtUtc: 9,
      authorFullName: 'Иванов И.И.',
    }),
  );
  const reply16b = st.items.find((m) => m.id === 2);
  expect(
    'S16',
    reply16b?.replyTo?.preview === 'Новый текст' && reply16b.replyTo.deleted === false,
    `ingestLocal: цитата не обновлена: ${JSON.stringify(reply16b?.replyTo)}`,
  );

  // S17 (ревью 50, C-CR-01): результат im_react/im_edit/im_delete при окне без хвоста (открытие
  // на непрочитанном, переход из поиска/плашки/цитаты) обновляет сообщение на месте: окно не
  // заменяется последней страницей (иначе хвост на экране и курсор прочтения уезжает в конец).
  const rx = await import(pkgUrl('chat', 'stores/reactions.svelte.ts'));
  const ma = await import(pkgUrl('chat', 'stores/messageActions.svelte.ts'));
  const ed = await import(pkgUrl('chat', 'stores/edit.svelte.ts'));
  const open17 = async () => {
    reset();
    cs.upsertConversation(conv(1, 300, 5, 295));
    H.handlers.im_history = (a) =>
      a.aroundSeq ? page(seqs(1, 30, { isOwn: true }), false, true) : page(seqs(251, 300));
    await ms.openConversation(1);
    H.calls = [];
  };
  const noJump = (name) => {
    expect(
      'S17',
      callsOf('im_history').length === 0 && st.hasNewer === true && st.items[0]?.seq === 1,
      `${name}: окно заменено (запросов im_history ${callsOf('im_history').length}, первый seq ${st.items[0]?.seq}, hasNewer ${st.hasNewer})`,
    );
  };
  await open17();
  ms.ingestUpdate(msg({ id: 7, seq: 7, rev: 9, bodyText: 'Обновлено', isOwn: true }));
  await tick();
  noJump('ingestUpdate');
  expect(
    'S17',
    st.items.find((m) => m.id === 7)?.bodyText === 'Обновлено',
    'ingestUpdate не обновил сообщение в окне',
  );
  ms.ingestUpdate(msg({ id: 999, seq: 999, rev: 9, isOwn: true }));
  await tick();
  expect('S17', !st.items.some((m) => m.id === 999), 'ingestUpdate добавил сообщение вне окна');
  noJump('ingestUpdate вне окна');
  await open17();
  H.handlers.im_react = (a) =>
    msg({ id: a.messageId, seq: a.messageId, rev: 9, reactions: [{ emoji: a.emoji, count: 1 }] });
  H.handlers.im_emoji_recent_list = () => ({ items: [] });
  await rx.react(1, 8, '👍', true);
  await tick();
  noJump('реакция');
  expect(
    'S17',
    st.items.find((m) => m.id === 8)?.reactions?.length === 1,
    'реакция не влита в окно',
  );
  await open17();
  H.handlers.im_delete = (a) =>
    msg({ id: a.messageId, seq: a.messageId, rev: 9, deleted: true, isOwn: true });
  await ma.deleteMessage(1, 9);
  await tick();
  noJump('удаление');
  expect('S17', st.items.find((m) => m.id === 9)?.deleted === true, 'удаление не влито в окно');
  await open17();
  const m17 = st.items.find((m) => m.id === 10);
  expect(
    'S17',
    m17 !== undefined && ed.startEdit(m17),
    'правка своего сообщения окна не открылась',
  );
  ed.setEditBody('Правка');
  H.handlers.im_edit = (a) =>
    msg({ id: a.messageId, seq: a.messageId, rev: 9, isOwn: true, bodyText: 'Правка' });
  await ed.saveEdit();
  await tick();
  noJump('правка');
  expect('S17', st.items.find((m) => m.id === 10)?.bodyText === 'Правка', 'правка не влита');

  // S18 (ревью 50, C-WR-04): окно без хвоста (переход из поиска, непрочитанное) — дельта не
  // дописывает новые сообщения, но удаление/правка/реакции сообщений окна вливаются: удалённый
  // текст не остаётся на экране с рабочим меню (D-06).
  reset();
  cs.upsertConversation(conv(1, 300, 5, 295));
  H.handlers.im_history = () => page(seqs(1, 30, { bodyText: 'Тонер заказан' }), false, true);
  await ms.openConversation(1);
  H.handlers.im_sync = () =>
    syncRes(conv(1, 301, 5, 296), [
      msg({ id: 5, seq: 5, rev: 50, deleted: true, bodyText: '' }),
      msg({ id: 301, seq: 301, rev: 51, bodyText: 'Новое' }),
    ]);
  await ms.syncOpen();
  expect(
    'S18',
    st.items.find((m) => m.id === 5)?.deleted === true &&
      st.items.find((m) => m.id === 5)?.bodyText === '',
    `удаление в окне без хвоста не влито: ${JSON.stringify(st.items.find((m) => m.id === 5))}`,
  );
  expect(
    'S18',
    st.items.length === 30 && st.hasNewer === true && !st.items.some((m) => m.id === 301),
    `новое сообщение дописано в окно без хвоста: ${st.items.length}`,
  );

  // S19 (ревью 50, C-WR-05): удаление, пришедшее в ленту (дельта или ответ своего im_delete),
  // убирает сообщение из результатов поиска и закрывает «Информацию» о нём (D-06).
  const srch = await import(pkgUrl('chat', 'stores/messageSearch.svelte.ts'));
  const inf = await import(pkgUrl('chat', 'stores/messageInfo.svelte.ts'));
  const hit = (id) => ({
    messageId: id,
    conversationId: 1,
    seq: id,
    snippet: 'тонер',
    matchStart: 0,
    matchLen: 5,
  });
  reset();
  cs.upsertConversation(conv(1, 10, 10, 0));
  H.handlers.im_history = () => page(seqs(1, 10, { bodyText: 'Заказал тонер' }));
  await ms.openConversation(1);
  srch.chatMessageSearch.items = [hit(4), hit(5)];
  H.handlers.im_message_info = () => ({ readers: [], unread: [], reactions: [] });
  await inf.openInfo(st.items.find((m) => m.id === 5));
  H.handlers.im_sync = () =>
    syncRes(conv(1, 10, 10, 0), [msg({ id: 5, seq: 5, rev: 9, deleted: true, bodyText: '' })]);
  await ms.syncOpen();
  eq19(
    srch.chatMessageSearch.items.map((i) => i.messageId),
    [4],
    'поиск после удаления дельтой',
  );
  expect(
    'S19',
    inf.infoState.open === false,
    '«Информация» удалённого сообщения осталась открытой',
  );
  await inf.openInfo(st.items.find((m) => m.id === 4));
  ms.ingestUpdate(msg({ id: 4, seq: 4, rev: 10, deleted: true, bodyText: '' }));
  eq19(
    srch.chatMessageSearch.items.map((i) => i.messageId),
    [],
    'поиск после своего удаления',
  );
  expect('S19', inf.infoState.open === false, '«Информация» после своего удаления осталась');

  // S20 (Фаза 52, D-10/D-11): стёртое навсегда исчезает из ленты и из всех производных.
  const fxP = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-messages/dto-visibility.json'), 'utf8'),
  );
  const tomb = fxP.messages.find((m) => m.purged === true);
  expect('S20', tomb && tomb.deleted === true, 'в фикстуре нет надгробия purged');
  const ids20 = (a) => a.map((m) => m.id);
  const base20 = [1, 2, 3].map((i) => msg({ id: i, seq: i, rev: 1, bodyText: 'x' }));
  const t2 = msg({ id: 2, seq: 2, rev: 9, deleted: true, purged: true, bodyText: '' });
  const withStale = mg.mergeMessages(base20, [t2]);
  expect(
    'S20',
    JSON.stringify(ids20(withStale)) === '[1,3]',
    `строка осталась: ${ids20(withStale)}`,
  );
  const idem = mg.mergeMessages(withStale, [t2]);
  expect('S20', JSON.stringify(ids20(idem)) === '[1,3]', 'повтор надгробия не идемпотентен');
  const stale2 = msg({ id: 2, seq: 2, rev: 1, bodyText: 'x' });
  for (const inc of [
    [t2, stale2],
    [stale2, t2],
  ]) {
    const r = mg.mergeMessages(base20, inc);
    expect('S20', JSON.stringify(ids20(r)) === '[1,3]', `порядок пачки влияет: ${ids20(r)}`);
  }
  const newOnly = mg.mergeMessages([], [t2]);
  expect('S20', newOnly.length === 0, 'надгробие вставлено в пустое окно');
  const oldSrv = mg.mergeMessages(base20, [msg({ id: 2, seq: 2, rev: 2, bodyText: 'y' })]);
  expect('S20', oldSrv.length === 3 && oldSrv[1].bodyText === 'y', 'сервер без purged сломан');

  // Стор: ответ, правка, «Информация», хит поиска, цитата.
  reset();
  cs.upsertConversation(conv(1, 10, 10, 0));
  const rep = msg({
    id: 8,
    seq: 8,
    rev: 1,
    bodyText: 'ответ',
    replyToId: 5,
    replyTo: { id: 5, seq: 5, available: true, authorFullName: 'Иванов И.И.', preview: 'x' },
  });
  H.handlers.im_history = () => page([...seqs(1, 7, { bodyText: 'Заказал тонер' }), rep]);
  await ms.openConversation(1);
  srch.chatMessageSearch.items = [hit(5), hit(4)];
  await inf.openInfo(st.items.find((m) => m.id === 5));
  H.handlers.im_sync = () =>
    syncRes(conv(1, 10, 10, 0), [msg({ id: 5, seq: 5, rev: 9, purged: true })]);
  await ms.syncOpen();
  expect('S20', !st.items.some((m) => m.id === 5), 'стёртая строка осталась в ленте');
  eq19(
    srch.chatMessageSearch.items.map((i) => i.messageId),
    [4],
    'поиск после purged',
  );
  expect('S20', inf.infoState.open === false, '«Информация» стёртого осталась открытой');
  const quoteP = st.items.find((m) => m.id === 8)?.replyTo;
  expect(
    'S20',
    quoteP && quoteP.deleted === true && quoteP.available === false && quoteP.preview === null,
    `цитата на стёртое: ${JSON.stringify(quoteP)}`,
  );

  // M4: зеркало DTO в types.ts сверено с golden-фикстурой dto-visibility.json (Rust to_dto)
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-messages/dto-visibility.json'), 'utf8'),
  );
  let typesSrc = fs.readFileSync(path.join(PKGS, 'chat/src/types.ts'), 'utf8');
  for (const [from, to] of overrides[path.join(SRC, '../../packages/chat/src/types.ts')] ?? []) {
    if (typesSrc.split(from).length - 1 !== 1) bad.push(`[M4] якорь мутации не уникален: ${from}`);
    typesSrc = typesSrc.replace(from, to);
  }
  const fields = (iface) => {
    const m = new RegExp(`export interface ${iface}\\b[^{]*\\{([\\s\\S]*?)\n\\}`).exec(typesSrc);
    if (!m) return null;
    return new Set([...m[1].matchAll(/^\s{2}(\w+)\??:/gm)].map((x) => x[1]));
  };
  const parity = (iface, obj) => {
    const f = fields(iface);
    if (!f) return bad.push(`[M4] в types.ts нет интерфейса ${iface}`);
    for (const k of Object.keys(obj))
      if (!f.has(k)) bad.push(`[M4] ${iface}: нет поля ${k} из фикстуры`);
  };
  for (const m of fx.messages) parity('ImMessage', m);
  const withReplyTo = fx.messages.find((m) => m.replyTo);
  parity('ImReplyTo', withReplyTo.replyTo);
  parity('ImReaction', withReplyTo.reactions[0]);
  parity('ImForwardedFrom', fx.messages.find((m) => m.forwardedFrom).forwardedFrom);
  parity('ImConversation', fx.conversation);
  parity('ImLastMessage', fx.conversation.lastMessage);
  parity('ImPinnedMessage', fx.conversation.pinnedMessage);
  parity('ImMessageInfo', fx.messageInfoFrozen);
  reset();
  return bad;
}

const MS_REL = '../../packages/chat/src/stores/messages.svelte.ts';
const TYPES_REL = '../../packages/chat/src/types.ts';

const MUTANTS = [
  {
    name: 'mergeMessages не удаляет строку purged (D-10)',
    file: MERGE_REL,
    edits: [
      ['  for (const id of purged) byId.delete(id);\n', ''],
      ['    if (purged.has(m.id)) continue;\n', ''],
    ],
    expect: 'S20',
  },
  {
    name: 'пачка purged зависит от порядка (D-10)',
    file: MERGE_REL,
    from: '    if (purged.has(m.id)) continue;\n',
    to: '    if (m.purged === true) continue;\n',
    expect: 'S20',
  },
  {
    name: 'purged не снимает хит поиска и «Информацию» (D-11)',
    file: MS_REL,
    from: 'm.deleted === true || m.purged === true).map((m) => m.id);',
    to: 'm.deleted === true).map((m) => m.id);',
    expect: 'S20',
  },
  {
    name: 'удаление не убирает хит поиска и «Информацию» (C-WR-05)',
    file: MS_REL,
    from: '    forgetDeletedHits(gone);\n',
    to: '',
    expect: 'S19',
  },
  {
    name: '«Информация» удалённого остаётся открытой (C-WR-05)',
    file: MS_REL,
    from: '    closeInfoIfDeleted(gone);\n',
    to: '',
    expect: 'S19',
  },
  {
    name: 'изменения окна без хвоста не вливаются (C-WR-04)',
    file: MS_REL,
    from: '    if (touched.length > 0) chatMessages.items = mergeAccepted(touched);\n',
    to: '',
    expect: 'S18',
  },
  {
    name: 'ingestUpdate при окне без хвоста переходит в конец (C-CR-01)',
    file: MS_REL,
    from: '  if (!chatMessages.items.some((m) => m.id === message.id)) return;\n  chatMessages.items = mergeAccepted([message]);',
    to: '  if (chatMessages.hasNewer) {\n    void jumpToLatest();\n    return;\n  }\n  chatMessages.items = mergeAccepted([message]);',
    expect: 'S17',
  },
  {
    name: 'ingestUpdate добавляет сообщение вне окна (C-CR-01)',
    file: MS_REL,
    from: '  if (!chatMessages.items.some((m) => m.id === message.id)) return;\n',
    to: '',
    expect: 'S17',
  },
  {
    name: 'реакция вливается через ingestLocal (C-CR-01)',
    file: '../../packages/chat/src/stores/reactions.svelte.ts',
    edits: [
      [
        "import { ingestUpdate } from './messages.svelte';",
        "import { ingestLocal } from './messages.svelte';",
      ],
      ["'id' in res) ingestUpdate(res);", "'id' in res) ingestLocal(res);"],
    ],
    expect: 'S17',
  },
  {
    name: 'удаление вливается через ingestLocal (C-CR-01)',
    file: '../../packages/chat/src/stores/messageActions.svelte.ts',
    edits: [
      [
        "import { ingestUpdate } from './messages.svelte';",
        "import { ingestLocal } from './messages.svelte';",
      ],
      ["'id' in res) ingestUpdate(res);", "'id' in res) ingestLocal(res);"],
    ],
    expect: 'S17',
  },
  {
    name: 'правка вливается через ingestLocal (C-CR-01)',
    file: '../../packages/chat/src/stores/edit.svelte.ts',
    edits: [
      [
        "import { ingestUpdate } from './messages.svelte';",
        "import { ingestLocal } from './messages.svelte';",
      ],
      ["'id' in res) ingestUpdate(res);", "'id' in res) ingestLocal(res);"],
    ],
    expect: 'S17',
  },
  {
    name: 'из types.ts убрано editedAtUtc',
    file: TYPES_REL,
    from: '  editedAtUtc?: number | null;\n',
    to: '',
    expect: 'M4',
  },
  {
    name: 'из types.ts убрано ImReplyTo.deleted',
    file: TYPES_REL,
    from: '  /** Оригинал удалён (D-04): «Сообщение удалено», перехода нет. */\n  deleted?: boolean;\n',
    to: '',
    expect: 'M4',
  },
  {
    name: 'цитаты ответов не переписываются при слиянии',
    file: MS_REL,
    from: '    merged = requoteReplies(merged, m);',
    to: '',
    expect: 'S16',
  },
  {
    name: 'ReplyBar удалённого не сбрасывается',
    file: MS_REL,
    from: '      clearReply(m.conversationId);',
    to: '      void 0;',
    expect: 'S16',
  },
  {
    name: 'побеждает меньший rev',
    file: MERGE_REL,
    from: 'if (!prev || m.rev >= prev.rev) byId.set(m.id, m);',
    to: 'if (!prev || m.rev <= prev.rev) byId.set(m.id, m);',
    expect: 'M1',
  },
  {
    name: 'дубль по clientMsgId',
    file: MERGE_REL,
    from: 'if (e.clientMsgId === m.clientMsgId && id !== m.id) byId.delete(id);',
    to: '',
    expect: 'M2',
  },
  {
    name: 'обрезка при atBottom=false',
    file: MERGE_REL,
    from: 'if (!atBottom || items.length <= ceiling)',
    to: 'if (items.length <= ceiling)',
    expect: 'M3',
  },
  {
    name: 'пропуск aroundSeq',
    file: MS_REL,
    from: 'args.aroundSeq = summary.lastReadSeq + 1;',
    to: 'void 0;',
    expect: 'S1',
  },
  {
    name: 'окно вокруг при unreadCount=0',
    file: MS_REL,
    from: 'summary && summary.unreadCount > 0',
    to: 'summary && summary.lastReadSeq < summary.lastSeq',
    expect: 'S2',
  },
  {
    name: 'повтор loadOlder в полёте',
    file: MS_REL,
    from: 'if (id === null || busy || chatMessages.loading) return;',
    to: 'if (id === null || chatMessages.loading) return;',
    expect: 'S3',
  },
  {
    name: 'sync без conversationIds',
    file: MS_REL,
    from: '    conversationIds: [id],\n',
    to: '',
    expect: 'S4',
  },
  {
    name: 'дельта дописывается при hasNewer',
    file: MS_REL,
    from: '    if (touched.length > 0) chatMessages.items = mergeAccepted(touched);\n    dropDeletedReply(msgs);\n    return true;\n  }\n',
    to: '    chatMessages.items = mergeAccepted(msgs);\n    return true;\n  }\n',
    expect: 'S4',
  },
  {
    name: 'reload игнорируется',
    file: MS_REL,
    from: 'if (entry.reload === true) {',
    to: 'if (entry.reload === 12345) {',
    expect: 'S5',
  },
  {
    name: 'нет пометки hasOlder после обрезки',
    file: MS_REL,
    from: 'if (t.trimmedOlder) chatMessages.hasOlder = true;',
    to: '',
    expect: 'S6',
  },
  {
    name: 'забыта проверка токена при открытии',
    file: MS_REL,
    from: '    if (mine !== token) return false;\n    if (!page) {',
    to: '    if (!page) {',
    expect: 'S7',
  },
  {
    name: 'пропуск сброса при смене пользователя',
    file: MS_REL,
    from: 'registerUserScopedReset(() => {\n  const wasOpen = offs.length > 0;\n  clear();',
    to: 'registerUserScopedReset(() => {\n  const wasOpen = offs.length > 0;',
    expect: 'S7',
  },
  {
    name: 'ошибка сети затирает ленту',
    file: MS_REL,
    from: '    } catch {\n      ok = false;',
    to: '    } catch {\n      chatMessages.items = [];\n      ok = false;',
    expect: 'S8',
  },
  {
    name: 'нет слияния по clientMsgId в ingestLocal',
    file: MS_REL,
    from: 'applyTrim(mergeAccepted([message]));',
    to: 'applyTrim([...chatMessages.items, message]);',
    expect: 'S9',
  },
  {
    name: 'сбой дельты показан как сбой истории',
    file: MS_REL,
    from: '    chatMessages.syncError = !ok;',
    to: '    chatMessages.olderError = !ok;',
    expect: 'S8',
  },
  {
    name: 'ресинк наполняет неоткрытую беседу',
    file: MS_REL,
    from: '  if (id === null || chatMessages.error) return;\n  if (chatMessages.loading) {\n    syncAfterLoad',
    to: '  if (id === null) return;\n  if (chatMessages.loading) {\n    syncAfterLoad',
    expect: 'S8',
  },
  {
    name: 'курсор im_sync по ленте вместе со своими (CR-01)',
    file: MS_REL,
    from: 'rev: syncedRev }],',
    to: 'rev: maxRev(chatMessages.items) }],',
    expect: 'S10',
  },
  {
    name: 'сигнал за время запроса теряется (WR-01)',
    file: MS_REL,
    from: '  } while (syncDirty);',
    to: '  } while (false);',
    expect: 'S11',
  },
  {
    name: 'reload при hasNewer заменяет окно (WR-02)',
    file: MS_REL,
    from: '  if (chatMessages.hasNewer) {\n    const inWin',
    to: '  if (chatMessages.hasNewer && entry.reload !== true) {\n    const inWin',
    expect: 'S12',
  },
  {
    name: 'дельта во время первой загрузки (WR-02)',
    file: MS_REL,
    from: '  if (chatMessages.loading) {\n    syncAfterLoad = true;\n    return;\n  }\n  if (syncing)',
    to: '  if (syncing)',
    expect: 'S12',
  },
  {
    name: 'своё сообщение при hasNewer отбрасывается (WR-03)',
    file: MS_REL,
    from: '    void jumpToLatest();\n    return;',
    to: '    return;',
    expect: 'S13',
  },
  {
    name: 'страница вливается в заменённое окно',
    file: MS_REL,
    from: '    if (mine !== token || g !== gen) return;\n    if (!res) {',
    to: '    if (mine !== token) return;\n    if (!res) {',
    expect: 'S13',
  },
  {
    name: 'переход вне окна без догрузки (S15)',
    file: MS_REL,
    from: "    const res = parseHistory(\n      await getChatHost().call('im_history', { conversationId, aroundSeq: seq }),\n    );",
    to: '    const res = null;',
    expect: 'S15',
  },
  {
    name: 'просьба прокрутки не ставится при переходе (S15)',
    file: MS_REL,
    from: '    replaceWindow(res.messages, res.hasOlder, res.hasNewer);\n    requestFocus(seq);',
    to: '    replaceWindow(res.messages, res.hasOlder, res.hasNewer);',
    expect: 'S15',
  },
  {
    name: 'окно заменяется, даже если оригинала нет в ответе (S15)',
    file: MS_REL,
    from: '    if (!res.messages.some((m) => m.seq === seq)) return false;\n',
    to: '',
    expect: 'S15',
  },
  {
    name: 'im_list, начатый раньше, затирает новую беседу (WR-16)',
    file: '../../packages/chat/src/stores/conversations.svelte.ts',
    from: '    token += 1;\n    scheduleRefresh();',
    to: '    scheduleRefresh();',
    expect: 'S14',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
