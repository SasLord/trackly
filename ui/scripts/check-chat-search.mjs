#!/usr/bin/env node
// [check-chat-search] Гейт поиска сайдбара и названия комнаты (Phase 48, план 13, CHT-07).
//
// Поведение (стенд _rune-harness, настоящие packages/chat/src/policies/{search,roomTitle}.ts,
// данные — fixtures/chat-search/cases.json, ФИО вымышленные):
//   [S1] searchConversations: по названию, имени собеседника, участникам комнаты; без учёта
//        регистра и «ё/е»; пустой запрос — все беседы;
//   [S2] peopleForSearch: без людей с уже открытым диалогом и без себя;
//   [S3] findExistingDialog: диалог по id собеседника; комната не считается;
//   [T1] hasVisibleTitle / roomTitleError: пустое, пробелы, невидимки, подмена, лимит 80;
//   [D1-D6] стор peopleSearch (настоящий peopleSearch.svelte.ts, host.call подменён):
//        дебаунс 250 мс (серия — один запрос с limit 20), ответ не-массивом игнорируется,
//        токен гонок (старый ответ не затирает новый), пустой запрос и смена пользователя
//        отменяют ответ в пути;
//   [MS1] messageSearchEnabled: секция «Сообщения» от 2 знаков; [MS2] splitSnippet по кодовым точкам;
//   [MS3-MS6] стор messageSearch (im_search): дебаунс 250 мс, токен гонок, форма ответа,
//        «Показать ещё» передаёт beforeId последнего и дописывает страницу, limit не передаётся;
//   [MS8] «Показать ещё» во время дебаунса или ответа нового запроса не смешивает выдачи, смена
//        запроса снимает hasMore (ревью 50, C-WR-06);
//   [MS7] MessageSearchResults: без {@html}, есть jumpToMessage и «Показать ещё»; общее «Ничего не
//        найдено» стоит в SidebarPanel (поведение - check-request-search);
//   [C1/C2] компоненты сайдбара: нет {@html}, нативного select и var(--tr-*; есть кнопка
//        «Написать» с title и aria-label; сканер сам проверен на плохих образцах;
//   [N1] newChatState (настоящий policies/newChat.ts): режим, подпись «Начать/Открыть диалог»,
//        «Создать комнату» неактивна без видимого названия и дольше 80 знаков, себя не выбрать;
//   [EV1] режим «everyone» (Phase 55.1, D-12, D-13): подпись, те же правила названия, что у комнаты;
//   [EV2] matchesEveryone: таблица UI-SPEC §2.2 (fixtures: everyoneMatch);
//   [EV3] toggleEveryone: отметка запоминает выбор людей, снятие возвращает его (D-16);
//   [EV4-EV8] стор everyone (настоящий everyone.svelte.ts): обзор и его форма, поздний ответ не
//        затирает новый, возврат (im_room_return, комната в списке бесед), 404 убирает строку,
//        иная ошибка оставляет, смена пользователя чистит стор и отменяет ответы в пути;
//   [N2] компоненты диалога: im_open_dialog и im_room_create, подсказка про название;
//   [T2] наборы кодов INVISIBLE_RANGES / SPOOFING_RANGES совпадают с Rust-исходником
//        (is_invisible_title_char в im.rs, is_spoofing_char в im_doc.rs) — разбор текста.
// Ограничение: чистые функции; поле ввода и кнопка «Создать комнату» проверяются в приложении.
//
// Usage: node scripts/check-chat-search.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { stripComments } from './_strip.mjs';
import { gateMain, installHarness, pkgUrl, PKGS, SRC, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-search]';
const POL = path.join(PKGS, 'chat/src/policies');
const REL_S = '../../packages/chat/src/policies/search.ts';
const REL_T = '../../packages/chat/src/policies/roomTitle.ts';
const REL_N = '../../packages/chat/src/policies/newChat.ts';
const RS_INVIS = path.join(UI, '../crates/trackly-core/src/domain/im.rs');
const RS_SPOOF = path.join(UI, '../crates/trackly-core/src/domain/im_doc.rs');

/** Диапазоны кодов из `matches!(c as u32, ...)` функции `fn <name>` Rust-файла. */
function rustRanges(file, fn) {
  const src = fs.readFileSync(file, 'utf8');
  const at = src.indexOf(`fn ${fn}(`);
  if (at < 0) throw new Error(`нет fn ${fn} в ${file}`);
  const body = src.slice(at, src.indexOf('\n}\n', at));
  const out = [];
  for (const m of body.matchAll(/0x([0-9A-Fa-f]+)(?:\s*\.\.=\s*0x([0-9A-Fa-f]+))?/g)) {
    const a = parseInt(m[1], 16);
    out.push([a, m[2] ? parseInt(m[2], 16) : a]);
  }
  return out;
}

/** Множество кодовых точек из списка диапазонов. */
function expand(rs) {
  const s = new Set();
  for (const [a, b] of rs) for (let c = a; c <= b; c++) s.add(c);
  return s;
}

function sameSet(a, b) {
  return a.size === b.size && [...a].every((x) => b.has(x));
}

async function runCases(overrides) {
  installHarness({ stubs: WS_STUBS, overrides });
  const search = await import(pathToFileURL(path.join(POL, 'search.ts')).href);
  const title = await import(pathToFileURL(path.join(POL, 'roomTitle.ts')).href);
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-search/cases.json'), 'utf8'),
  );
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  for (const c of fx.search)
    eq(
      'S1',
      `поиск «${c.q}»`,
      search.searchConversations(c.q, fx.convs).map((x) => x.id),
      c.want,
    );
  eq(
    'S2',
    'люди без диалога и без себя',
    search.peopleForSearch(fx.peopleQuery, fx.people, fx.convs, fx.me).map((p) => p.userId),
    fx.peopleWant,
  );
  for (const c of fx.existingDialog)
    eq('S3', `диалог с ${c.peer}`, search.findExistingDialog(c.peer, fx.convs)?.id ?? null, c.want);
  for (const c of fx.titles) {
    eq('T1', `visible ${JSON.stringify(c.t)}`, title.hasVisibleTitle(c.t), c.visible);
    eq('T1', `error ${JSON.stringify(c.t)}`, title.roomTitleError(c.t), c.error);
  }
  eq('T1', 'ровно 80', title.roomTitleError('я'.repeat(80)), null);
  eq('T1', '81 знак', title.roomTitleError('я'.repeat(81)), 'Название не длиннее 80 знаков');
  eq('T1', '80 emoji (кодовые точки)', title.roomTitleError('😀'.repeat(80)), null);
  eq(
    'T2',
    'невидимые коды',
    sameSet(
      expand(title.INVISIBLE_RANGES),
      expand(rustRanges(RS_INVIS, 'is_invisible_title_char')),
    ),
    true,
  );
  eq(
    'T2',
    'коды подмены',
    sameSet(expand(title.SPOOFING_RANGES), expand(rustRanges(RS_SPOOF, 'is_spoofing_char'))),
    true,
  );
  const nc = await import(pathToFileURL(path.join(POL, 'newChat.ts')).href);
  newChatCases(bad, nc.newChatState, fx.convs);
  everyoneCases(bad, nc, fx);
  for (const c of fx.messageEnabled)
    eq('MS1', `порог «${c.q}»`, search.messageSearchEnabled(c.q), c.want);
  for (const c of fx.splits)
    eq('MS2', `сниппет ${JSON.stringify(c.s)}`, search.splitSnippet(c.s, c.start, c.len), c.want);
  await peopleCases(bad);
  await messageCases(bad, overrides);
  await everyoneStoreCases(bad);
  componentCases(bad);
  return bad;
}

const COMP = path.join(PKGS, 'chat/src/components');

/** Кейсы newChatState; convs — из фикстуры (диалог с пользователем 2 есть (беседа 10), с 5 нет, у комнаты 13 peerUserId 3 — не диалог). */
function newChatCases(bad, state, convs) {
  const eq = (name, got, want) => {
    const g = JSON.stringify(got);
    const w = JSON.stringify(want);
    if (g !== w) bad.push(`[N1] ${name}: ${g} != ${w}`);
  };
  const st = (selected, title = '', meId = 1) =>
    state({ selected, title, conversations: convs, meId });
  eq('никого', st([]).mode + st([]).disabled, 'nonetrue');
  const fresh = st([5]);
  eq(
    'новый диалог',
    [fresh.mode, fresh.label, fresh.disabled, fresh.existingId],
    ['dialog', 'Начать диалог', false, undefined],
  );
  const have = st([2]);
  eq(
    'диалог уже есть',
    [have.mode, have.label, have.disabled, have.existingId],
    ['dialog', 'Открыть диалог', false, 10],
  );
  const roomNo3 = st([3]);
  eq('комната не считается диалогом', roomNo3.label, 'Начать диалог');
  eq('себя выбрать нельзя', st([1]).mode, 'none');
  eq('себя и один — диалог', st([1, 5]).mode, 'dialog');
  const empty = st([2, 5], '');
  eq(
    'комната без названия',
    [empty.mode, empty.label, empty.disabled, empty.hint],
    ['room', 'Создать комнату', true, 'Без названия комнату не создать'],
  );
  eq('пробелы', st([2, 5], '   ').disabled, true);
  eq('невидимки', st([2, 5], '\u3164\u200d').disabled, true);
  eq('видимое название', st([2, 5], 'Склад').disabled, false);
  eq('ровно 80', st([2, 5], 'я'.repeat(80)).disabled, false);
  const long = st([2, 5], 'я'.repeat(81));
  eq('81 знак', [long.disabled, long.hint], [true, 'Название не длиннее 80 знаков']);
}

/** Режим «для всех»: политика окна. */
function everyoneCases(bad, nc, fx) {
  const eq = (code, name, got, want) => {
    const g = JSON.stringify(got);
    const w = JSON.stringify(want);
    if (g !== w) bad.push(`[${code}] ${name}: ${g} != ${w}`);
  };
  const st = (selected, title) =>
    nc.newChatState({ selected, title, conversations: fx.convs, meId: 1, everyone: true });
  for (const selected of [[], [2], [2, 5]]) {
    const ok = st(selected, 'Новости');
    eq(
      'EV1',
      `режим при выборе ${JSON.stringify(selected)}`,
      [ok.mode, ok.label, ok.disabled, ok.hint, ok.existingId],
      ['everyone', 'Создать комнату для всех', false, undefined, undefined],
    );
  }
  const empty = st([], '');
  eq(
    'EV1',
    'без названия',
    [empty.disabled, empty.hint],
    [true, 'Без названия комнату не создать'],
  );
  eq('EV1', 'невидимки', st([], '\u3164\u200d').disabled, true);
  const long = st([], 'я'.repeat(81));
  eq('EV1', '81 знак', [long.disabled, long.hint], [true, 'Название не длиннее 80 знаков']);
  for (const c of fx.everyoneMatch)
    eq('EV2', `совпадение «${c.q}»`, nc.matchesEveryone?.(c.q), c.want);
  for (const selected of [[], [2], [2, 5]]) {
    const on = nc.toggleEveryone?.({ on: false, selected, remembered: [] });
    eq('EV3', 'отметка', on, { on: true, selected: [], remembered: selected });
    const off = on && nc.toggleEveryone(on);
    eq('EV3', 'снятие', off, { on: false, selected, remembered: [] });
  }
}

async function everyoneStoreCases(bad) {
  const H = { calls: [], resp: [], ws: new Set(), resync: new Set(), unauthorized: 0 };
  globalThis.__h = H;
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  hostMod.setChatHost({
    userId: () => 1,
    now: () => 0,
    onUnauthorized: () => (H.unauthorized += 1),
    call: async (name, args) => {
      // Отложенное перечитывание списка бесед в этих случаях не участвует.
      if (name === 'im_list') return null;
      H.calls.push({ name, args });
      const next = H.resp.length ? H.resp.shift() : { value: null };
      if (next.hold) await next.hold;
      if (next.error) throw next.error;
      return next.value;
    },
  });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const convs = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const toast = await import(pkgUrl('chat', 'toast.svelte.ts'));
  const ev = await import(pkgUrl('chat', 'stores/everyone.svelte.ts'));
  const S = ev.chatEveryone;
  const wait = (t) => new Promise((r) => setTimeout(r, t));
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };
  const hold = () => {
    let release;
    const gate = new Promise((r) => (release = r));
    return { gate, release };
  };
  const room = (id, at = id) => ({
    conversationId: id,
    title: `Комната ${id}`,
    lastActivityAtUtc: at,
  });
  const overview = (memberCount, ...left) => ({ value: { memberCount, left } });
  const dto = (id) => ({ id, unreadCount: 0, kind: 'everyone', memberNames: [] });
  const ids = () => S.left.map((r) => r.conversationId).join();
  const toasts = () => toast.chatToasts.items.map((t) => t.text).join('|');
  const reset = () => {
    H.calls = [];
    H.resp = [];
    scoped.resetUserScoped();
  };

  // EV4: обзор, порядок по активности, форма ответа.
  reset();
  H.resp.push(overview(42, room(7, 100), room(8, 200)));
  await ev.loadEveryoneOverview();
  expect(
    'EV4',
    H.calls[0]?.name === 'im_everyone_overview' && JSON.stringify(H.calls[0]?.args) === '{}',
    `вызов: ${JSON.stringify(H.calls[0])}`,
  );
  expect('EV4', S.memberCount === 42 && ids() === '8,7', `обзор: ${S.memberCount} ${ids()}`);
  H.resp.push(overview(42));
  await ev.loadEveryoneOverview('склад');
  expect('EV4', H.calls[1]?.args?.query === 'склад', 'запрос не передан');
  reset();
  H.resp.push({ value: { memberCount: '42', left: [] } });
  await ev.loadEveryoneOverview();
  H.resp.push({ value: { memberCount: 3, left: [{ conversationId: 'x' }] } });
  await ev.loadEveryoneOverview();
  expect('EV4', S.memberCount === null && S.left.length === 0, 'чужая форма принята');

  // EV8 (WR-02): признак «входит во всех» из обзора; без признака — неизвестно (null),
  // смена пользователя его сбрасывает.
  reset();
  H.resp.push({ value: { memberCount: 3, left: [], eligible: false } });
  await ev.loadEveryoneOverview();
  expect('EV8', S.eligible === false, `системная запись: ${S.eligible}`);
  H.resp.push({ value: { memberCount: 3, left: [], eligible: true } });
  await ev.loadEveryoneOverview();
  expect('EV8', S.eligible === true, `годный: ${S.eligible}`);
  H.resp.push(overview(3));
  await ev.loadEveryoneOverview();
  expect('EV8', S.eligible === null, `без признака: ${S.eligible}`);
  H.resp.push({ value: { memberCount: 3, left: [], eligible: false } });
  await ev.loadEveryoneOverview();
  scoped.resetUserScoped();
  expect('EV8', S.eligible === null, 'признак пережил смену пользователя');

  // EV5: поздний ответ не затирает новый.
  reset();
  const h5 = hold();
  H.resp.push({ hold: h5.gate, ...overview(1, room(1)) });
  H.resp.push(overview(2, room(2)));
  const first = ev.loadEveryoneOverview();
  const second = ev.loadEveryoneOverview();
  await second;
  h5.release();
  await first;
  expect('EV5', S.memberCount === 2 && ids() === '2', `гонка: ${S.memberCount} ${ids()}`);

  // EV6: возврат — успех, повтор во время запроса, 404, иная ошибка.
  reset();
  H.resp.push(overview(42, room(7), room(8), room(9)));
  await ev.loadEveryoneOverview();
  const h6 = hold();
  H.resp.push({ hold: h6.gate, value: dto(7) });
  const back = ev.returnToRoom(7);
  expect('EV6', S.returning === 7, 'нет отметки «в процессе»');
  expect('EV6', (await ev.returnToRoom(7)) === null, 'повторный щелчок не отброшен');
  h6.release();
  const got = await back;
  const sent = H.calls.filter((c) => c.name === 'im_room_return');
  expect(
    'EV6',
    sent.length === 1 && JSON.stringify(sent[0].args) === JSON.stringify({ conversationId: 7 }),
    `вызовы: ${JSON.stringify(sent)}`,
  );
  expect('EV6', got?.id === 7 && ids() === '9,8' && S.returning === null, `после: ${ids()}`);
  expect(
    'EV6',
    convs.chatConversations.list.some((c) => c.id === 7),
    'комната не попала в список бесед',
  );
  H.resp.push({ error: { code: 'NOT_FOUND', message: 'нет' } });
  expect('EV6', (await ev.returnToRoom(8)) === null, '404 вернул беседу');
  expect('EV6', ids() === '9' && toasts() === 'Беседа не найдена', `404: ${ids()} ${toasts()}`);
  H.resp.push({ error: { code: 'INTERNAL', message: 'сбой' } });
  await ev.returnToRoom(9);
  expect(
    'EV6',
    ids() === '9' && toasts().endsWith('Не удалось вернуться в комнату') && S.returning === null,
    `ошибка: ${ids()} ${toasts()}`,
  );

  // EV7: смена пользователя чистит стор и отменяет ответы в пути.
  reset();
  H.resp.push(overview(42, room(7)));
  await ev.loadEveryoneOverview();
  scoped.resetUserScoped();
  expect('EV7', S.memberCount === null && S.left.length === 0, 'обзор пережил смену пользователя');
  const h7 = hold();
  H.resp.push({ hold: h7.gate, ...overview(5, room(5)) });
  H.resp.push({ hold: h7.gate, value: dto(5) });
  const late = ev.loadEveryoneOverview();
  const lateBack = ev.returnToRoom(5);
  scoped.resetUserScoped();
  h7.release();
  await late;
  expect('EV7', (await lateBack) === null, 'чужой возврат открыл бы беседу');
  await wait(10);
  expect(
    'EV7',
    S.memberCount === null &&
      S.left.length === 0 &&
      S.returning === null &&
      convs.chatConversations.list.length === 0,
    'ответ прежнего пользователя принят',
  );
}

/** Нарушения правил разметки компонента чата; чистая функция над текстом. */
export function scanComponent(src) {
  const out = [];
  const code = stripComments(src);
  if (/\{@html/.test(code)) out.push('{@html}');
  if (/<select[\s>]/.test(code)) out.push('нативный select');
  if (/var\(--tr-/.test(code)) out.push('var(--tr-*');
  return out;
}

function componentCases(bad) {
  const files = fs.existsSync(COMP)
    ? fs.readdirSync(COMP).filter((f) => f.endsWith('.svelte'))
    : [];
  if (files.length < 3) bad.push(`[C1] компонентов сайдбара меньше трёх: ${files.length}`);
  for (const f of files) {
    const v = scanComponent(fs.readFileSync(path.join(COMP, f), 'utf8'));
    if (v.length) bad.push(`[C1] ${f}: ${v.join(', ')}`);
  }
  const probes = [
    ['{@html x}', '{@html}'],
    ['<select><option/></select>', 'нативный select'],
    ['a{color:var(--tr-text)}', 'var(--tr-*'],
  ];
  for (const [text, want] of probes)
    if (!scanComponent(text).includes(want)) bad.push(`[C2] сканер не видит «${want}»`);
  const modal = fs.existsSync(path.join(COMP, 'NewChatModal.svelte'))
    ? fs.readFileSync(path.join(COMP, 'NewChatModal.svelte'), 'utf8')
    : '';
  for (const need of [
    "'im_open_dialog'",
    "'im_room_create'",
    'memberUserIds',
    'busy',
    'everyone: true',
    'loadEveryoneOverview',
    'returnToRoom',
  ])
    if (!modal.includes(need)) bad.push(`[N2] в NewChatModal нет «${need}»`);
  const side = fs.existsSync(path.join(COMP, 'SidebarPanel.svelte'))
    ? fs.readFileSync(path.join(COMP, 'SidebarPanel.svelte'), 'utf8')
    : '';
  for (const need of ['<ComposeButton title="Написать"', 'Бесед пока нет'])
    if (!side.includes(need)) bad.push(`[C1] в SidebarPanel нет «${need}»`);
  // Кнопка общая с «Заявками» (57 DSN-04): подсказку и имя из `title` ставит она сама.
  const compose = fs.existsSync(path.join(COMP, 'ComposeButton.svelte'))
    ? fs.readFileSync(path.join(COMP, 'ComposeButton.svelte'), 'utf8')
    : '';
  if (!/<button[^>]*\{title\}[^>]*aria-label=\{title\}/.test(compose))
    bad.push('[C1] в ComposeButton нет title или aria-label');
}

const WS_STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};
const SIDE = '../../packages/chat/src/components/SidebarPanel.svelte';
const MSF = '../../packages/chat/src/stores/messageSearch.svelte.ts';

async function messageCases(bad, overrides) {
  const H = { calls: [], resp: [], ws: new Set(), resync: new Set() };
  globalThis.__h = H;
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  hostMod.setChatHost({
    userId: () => 1,
    now: () => 0,
    call: async (name, args) => {
      H.calls.push({ name, args });
      const next = H.resp.length ? H.resp.shift() : { value: { items: [], hasMore: false } };
      if (next.hold) await next.hold;
      return next.value;
    },
  });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const ms = await import(pkgUrl('chat', 'stores/messageSearch.svelte.ts'));
  const S = ms.chatMessageSearch;
  const wait = (t) => new Promise((r) => setTimeout(r, t));
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };
  const item = (id, snippet = 'текст') => ({
    messageId: id,
    conversationId: 7,
    seq: id,
    createdAtUtc: 1000,
    snippet,
    matchStart: 0,
    matchLen: 1,
  });
  const reset = () => {
    H.calls = [];
    H.resp = [];
    scoped.resetUserScoped();
  };

  // MS3: серия ввода — один запрос после паузы, без limit.
  reset();
  H.resp.push({ value: { items: [item(5)], hasMore: true } });
  for (const q of ['сч', 'счё', 'счёт']) ms.searchMessages(q);
  await wait(100);
  expect('MS3', H.calls.length === 0, `запрос раньше паузы: ${H.calls.length}`);
  await wait(300);
  expect('MS3', H.calls.length === 1, `запросов после серии: ${H.calls.length}`);
  expect(
    'MS3',
    H.calls[0]?.name === 'im_search' &&
      JSON.stringify(H.calls[0]?.args) === JSON.stringify({ query: 'счёт' }),
    `вызов: ${JSON.stringify(H.calls[0])}`,
  );
  expect('MS3', S.items.length === 1 && S.hasMore === true && S.answered === true, 'не принят');

  // MS4: токен гонок.
  reset();
  let release;
  const gate = new Promise((r) => (release = r));
  H.resp.push({ hold: gate, value: { items: [item(1, 'старый')], hasMore: false } });
  H.resp.push({ value: { items: [item(2, 'новый')], hasMore: false } });
  ms.searchMessages('ab');
  await wait(300);
  ms.searchMessages('abc');
  await wait(300);
  release();
  await wait(50);
  expect(
    'MS4',
    S.items.length === 1 && S.items[0].snippet === 'новый',
    `гонка: ${JSON.stringify(S.items)}`,
  );

  // MS5: форма ответа.
  reset();
  H.resp.push({ value: { items: [{ messageId: 'x' }], hasMore: false } });
  ms.searchMessages('ab');
  await wait(350);
  expect('MS5', S.error === true && S.items.length === 0, 'чужая форма принята');
  reset();
  H.resp.push({ value: { items: [], hasMore: 'нет' } });
  ms.searchMessages('ab');
  await wait(350);
  expect('MS5', S.error === true, 'hasMore не boolean принят');

  // MS6: «Показать ещё» — beforeId последнего, страница дописывается.
  reset();
  H.resp.push({ value: { items: [item(30), item(20)], hasMore: true } });
  H.resp.push({ value: { items: [item(10)], hasMore: false } });
  ms.searchMessages('ab');
  await wait(350);
  ms.loadMoreMessages();
  await wait(50);
  expect(
    'MS6',
    JSON.stringify(H.calls[1]?.args) === JSON.stringify({ query: 'ab', beforeId: 20 }),
    `аргументы: ${JSON.stringify(H.calls[1]?.args)}`,
  );
  expect(
    'MS6',
    S.items.map((i) => i.messageId).join() === '30,20,10' && S.hasMore === false,
    `страница: ${JSON.stringify(S.items.map((i) => i.messageId))}`,
  );

  // MS8 (ревью 50, C-WR-06): «Показать ещё», пока новый запрос ждёт дебаунса или ответа, не
  // шлёт страницу нового запроса с курсором старой выдачи; смена запроса снимает hasMore.
  reset();
  let free8;
  const hold8 = new Promise((r) => (free8 = r));
  H.resp.push({ value: { items: [item(30), item(20)], hasMore: true } });
  H.resp.push({ hold: hold8, value: { items: [item(9), item(8)], hasMore: true } });
  H.resp.push({ value: { items: [item(8), item(7)], hasMore: false } });
  ms.searchMessages('ab');
  await wait(350);
  ms.searchMessages('abc');
  expect('MS8', S.hasMore === false, 'hasMore прежней выдачи остался при новом запросе');
  ms.loadMoreMessages();
  await wait(50);
  expect(
    'MS8',
    !H.calls.some((c) => c.args?.beforeId !== undefined),
    `«ещё» во время дебаунса: ${JSON.stringify(H.calls.map((c) => c.args))}`,
  );
  await wait(300);
  ms.loadMoreMessages();
  free8();
  await wait(50);
  expect(
    'MS8',
    !H.calls.some((c) => c.args?.beforeId !== undefined),
    `«ещё» до ответа нового запроса: ${JSON.stringify(H.calls.map((c) => c.args))}`,
  );
  expect(
    'MS8',
    S.items.map((i) => i.messageId).join() === '9,8',
    `выдача смешана: ${S.items.map((i) => i.messageId).join()}`,
  );

  // MS6: смена пользователя сбрасывает результаты.
  reset();
  H.resp.push({ value: { items: [item(1)], hasMore: false } });
  ms.searchMessages('ab');
  await wait(350);
  scoped.resetUserScoped();
  expect('MS6', S.items.length === 0 && S.query === '', 'результаты пережили смену пользователя');

  // MS9 (S-IN-04, клиент): страница с пустым items и hasMore=true (упор сервера в потолок скана) -
  // partial: курсора у неё нет, «ещё» повторило бы запрос (quick 261230-r56). Экран - Q12 в
  // check-request-search.
  reset();
  H.resp.push({ value: { items: [], hasMore: true } });
  ms.searchMessages('ъщ');
  await wait(350);
  expect('MS9', S.answered && S.partial && !S.hasMore, 'пустая страница не помечена partial');
  // То же на «Показать ещё»: повторный вызов запроса не шлёт.
  reset();
  H.resp.push({ value: { items: [item(30)], hasMore: true } });
  H.resp.push({ value: { items: [], hasMore: true } });
  ms.searchMessages('ъщ');
  await wait(350);
  expect('MS9', S.hasMore === true && !S.partial, 'после непустой страницы «ещё» недоступно');
  ms.loadMoreMessages();
  await wait(50);
  ms.loadMoreMessages();
  await wait(50);
  expect(
    'MS9',
    H.calls.filter((c) => c.args?.beforeId === 30).length === 1 && S.partial && !S.hasMore,
    `тот же запрос по кругу: ${JSON.stringify(H.calls.map((c) => c.args))}`,
  );
  // Удалили все находки: курсора нет, но и «Ничего не найдено» было бы неправдой.
  reset();
  H.resp.push({ value: { items: [item(30)], hasMore: true } });
  ms.searchMessages('ъщ');
  await wait(350);
  ms.forgetDeletedHits([30]);
  expect('MS9', S.partial && !S.hasMore, 'после удаления находок тупик не назван');

  // MS10 («висящий результат»): после перехода к результату просьба фокуса и подсветка не
  // переживают открытие другой беседы (не воспроизведено на момент плана 52-24; защита).
  reset();
  const msgs = await import(pkgUrl('chat', 'stores/messages.svelte.ts'));
  const page = (n) => ({
    messages: [
      {
        id: n,
        seq: n,
        rev: n,
        conversationId: 7,
        kind: 'text',
        authorUserId: 2,
        clientMsgId: null,
        isOwn: false,
        bodyJson: '{}',
        bodyText: 'x',
        createdAtUtc: 0,
        deleted: false,
      },
    ],
    hasOlder: false,
    hasNewer: false,
  });
  H.resp.length = 0;
  H.resp.push({ value: page(1) });
  await msgs.openConversation(7);
  const jumped = await msgs.jumpToMessage(7, 1);
  expect(
    'MS10',
    jumped === true && msgs.chatMessages.focusReq !== null,
    'просьба фокуса не поставлена',
  );
  H.resp.push({ value: page(2) });
  await msgs.openConversation(8);
  expect(
    'MS10',
    msgs.chatMessages.focusReq === null,
    'подсветка прежнего результата пережила открытие другой беседы',
  );
  msgs.closeConversation();

  const src = fs.readFileSync(path.join(PKGS, 'chat/src/stores/messageSearch.svelte.ts'), 'utf8');
  expect(
    'MS3',
    !/limit/.test(stripComments(src)),
    'стор передаёт limit (размер страницы — сервер)',
  );
  const res = fs.existsSync(path.join(COMP, 'MessageSearchResults.svelte'))
    ? fs.readFileSync(path.join(COMP, 'MessageSearchResults.svelte'), 'utf8')
    : '';
  // MS9: «Ничего не найдено» не при partial (пустая страница упёрлась в потолок скана). Текст общий
  // для всех секций и стоит в SidebarPanel (план 56-32).
  let side = fs.readFileSync(path.join(COMP, 'SidebarPanel.svelte'), 'utf8');
  for (const [from, to] of overrides[path.join(SRC, SIDE)] ?? []) {
    const n = side.split(from).length - 1;
    if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в SidebarPanel`);
    side = side.replace(from, () => to);
  }
  if (!/!chatMessageSearch\.partial &&\s*chatMessageSearch\.items\.length === 0/.test(side))
    bad.push('[MS9] «Ничего не найдено» показывается при partial');
  for (const need of ['jumpToMessage', 'Показать ещё'])
    if (!res.includes(need)) bad.push(`[MS7] в MessageSearchResults нет «${need}»`);
  if (!side.includes('Ничего не найдено')) bad.push('[MS7] в SidebarPanel нет «Ничего не найдено»');
  if (res.includes('<b>Ничего не найдено'))
    bad.push('[MS7] «Ничего не найдено» показывает и секция «Сообщения»');
  if (/\{@html/.test(stripComments(res))) bad.push('[MS7] в MessageSearchResults {@html}');
}

async function peopleCases(bad) {
  const H = { calls: [], resp: [] };
  globalThis.__h = H;
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  hostMod.setChatHost({
    userId: () => 1,
    now: () => 0,
    call: async (name, args) => {
      H.calls.push({ name, args });
      const next = H.resp.length ? H.resp.shift() : { value: [] };
      if (next.hold) await next.hold;
      return next.value;
    },
  });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const ps = await import(pkgUrl('chat', 'stores/peopleSearch.svelte.ts'));
  const S = ps.chatPeople;
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };
  const person = (id, name) => ({ userId: id, fullName: name });
  const reset = () => {
    H.calls = [];
    H.resp = [];
    scoped.resetUserScoped();
  };

  // D1: серия ввода — один запрос после паузы, limit 20.
  reset();
  H.resp.push({ value: [person(2, 'Петров П.П.')] });
  for (const q of ['и', 'ив', 'ива']) ps.searchPeople(q);
  await wait(100);
  expect('D1', H.calls.length === 0, `запрос раньше паузы: ${H.calls.length}`);
  expect('D1', S.loading === true, 'loading не поднят до ответа');
  await wait(300);
  expect('D1', H.calls.length === 1, `запросов после серии: ${H.calls.length}`);
  expect(
    'D1',
    JSON.stringify(H.calls[0]?.args) === JSON.stringify({ query: 'ива', limit: 20 }),
    `аргументы: ${JSON.stringify(H.calls[0]?.args)}`,
  );
  expect('D1', S.results.length === 1 && S.loading === false, 'результат не принят');

  // D2: ответ не-массивом игнорируется.
  reset();
  H.resp.push({ value: { people: [] } });
  ps.searchPeople('иван');
  await wait(350);
  expect('D2', S.results.length === 0 && S.error === true, 'не-массив принят');
  reset();
  H.resp.push({ value: [{ userId: 'x', fullName: 3 }] });
  ps.searchPeople('иван');
  await wait(350);
  expect('D2', S.results.length === 0 && S.error === true, 'массив с чужой формой принят');

  // D3: токен гонок — медленный старый ответ не затирает новый.
  reset();
  let release;
  const gate = new Promise((r) => (release = r));
  H.resp.push({ hold: gate, value: [person(2, 'Старый')] });
  H.resp.push({ value: [person(3, 'Новый')] });
  ps.searchPeople('а');
  await wait(300);
  ps.searchPeople('ab');
  await wait(300);
  release();
  await wait(50);
  expect(
    'D3',
    S.results.length === 1 && S.results[0].fullName === 'Новый',
    `гонка: ${JSON.stringify(S.results)}`,
  );

  // D4: пустой запрос сбрасывает и отменяет ответ в пути.
  reset();
  let rel4;
  const gate4 = new Promise((r) => (rel4 = r));
  H.resp.push({ hold: gate4, value: [person(2, 'Поздний')] });
  ps.searchPeople('а');
  await wait(300);
  ps.searchPeople('  ');
  rel4();
  await wait(50);
  expect(
    'D4',
    S.results.length === 0 && S.query === '' && S.loading === false,
    `ответ после очистки принят: ${JSON.stringify(S.results)}`,
  );

  // D5: смена пользователя отменяет ответ в пути и чистит стор.
  reset();
  let rel5;
  const gate5 = new Promise((r) => (rel5 = r));
  H.resp.push({ hold: gate5, value: [person(2, 'Чужой')] });
  ps.searchPeople('а');
  await wait(300);
  scoped.resetUserScoped();
  rel5();
  await wait(50);
  expect('D5', S.results.length === 0, `после смены пользователя: ${JSON.stringify(S.results)}`);

  // D6: смена пользователя после ответа тоже чистит результаты.
  reset();
  H.resp.push({ value: [person(2, 'Петров П.П.')] });
  ps.searchPeople('пет');
  await wait(350);
  expect('D6', S.results.length === 1, 'нет результата до сброса');
  scoped.resetUserScoped();
  expect('D6', S.results.length === 0 && S.query === '', 'результаты пережили смену пользователя');
}

const PSF = '../../packages/chat/src/stores/peopleSearch.svelte.ts';
const EVF = '../../packages/chat/src/stores/everyone.svelte.ts';

const MUTANTS = [
  {
    name: 'пустая страница с partial показывает «Ничего не найдено» (S-IN-04)',
    file: SIDE,
    from: '          !chatMessageSearch.partial &&\n',
    to: '',
    expect: 'MS9',
  },
  {
    name: 'находки удалены, а «ещё» без курсора осталось',
    file: MSF,
    from: '    chatMessageSearch.hasMore = false;\n    chatMessageSearch.partial = true;\n',
    to: '',
    expect: 'MS9',
  },
  {
    name: 'подсветка результата переживает открытие другой беседы',
    file: '../../packages/chat/src/stores/messages.svelte.ts',
    from: '  chatMessages.focusReq = null;\n}',
    to: '}',
    expect: 'MS10',
  },
  {
    name: '«Показать ещё» во время нового запроса без своей охраны (C-WR-06)',
    file: MSF,
    from: '  if (chatMessageSearch.loading || timer !== null) return;\n',
    to: '',
    equivalent: true,
    reason: 'закрыто сбросом hasMore при смене запроса; охрана — второй слой',
  },
  {
    name: 'hasMore прежней выдачи при новом запросе (C-WR-06)',
    file: MSF,
    from: '  chatMessageSearch.hasMore = false;\n  chatMessageSearch.partial = false;\n  chatMessageSearch.loading = true;',
    to: '  chatMessageSearch.partial = false;\n  chatMessageSearch.loading = true;',
    expect: 'MS8',
  },
  {
    name: 'порог поиска по сообщениям 1 знак',
    file: REL_S,
    from: 'export const MESSAGE_SEARCH_MIN = 2;',
    to: 'export const MESSAGE_SEARCH_MIN = 1;',
    expect: 'MS1',
  },
  {
    name: 'сниппет режется по единицам UTF-16',
    file: REL_S,
    from: 'const chars = Array.from(snippet);',
    to: 'const chars = snippet.split("");',
    expect: 'MS2',
  },
  {
    name: 'дебаунс поиска по сообщениям снят',
    file: MSF,
    from: 'export const MESSAGE_SEARCH_DEBOUNCE_MS = 250;',
    to: 'export const MESSAGE_SEARCH_DEBOUNCE_MS = 0;',
    expect: 'MS3',
  },
  {
    name: 'устаревший ответ поиска принимается',
    file: MSF,
    from: '    if (mine !== token) return;\n    if (!res) {',
    to: '    if (!res) {',
    expect: 'MS4',
  },
  {
    name: 'форма ответа поиска не проверяется',
    file: MSF,
    from: "if (!r || !Array.isArray(r.items) || typeof r.hasMore !== 'boolean') return null;",
    to: 'if (!r) return null;',
    expect: 'MS5',
  },
  {
    name: 'beforeId не передаётся',
    file: MSF,
    from: 'if (more) args.beforeId = beforeId;',
    to: '',
    expect: 'MS6',
  },
  {
    name: 'страница заменяет, а не дописывает',
    file: MSF,
    from: 'more ? [...chatMessageSearch.items, ...res.items] : res.items',
    to: 'res.items',
    expect: 'MS6',
  },
  {
    name: 'сброс поиска при смене пользователя не зарегистрирован',
    file: MSF,
    from: 'registerUserScopedReset(clearAll);',
    to: '',
    expect: 'MS6',
  },
  {
    name: 'собеседник с диалогом остаётся в «Люди»',
    file: REL_S,
    from: 'findExistingDialog(p.userId, convs) === null &&',
    to: 'true &&',
    expect: 'S2',
  },
  {
    name: 'себя не исключаем',
    file: REL_S,
    from: 'p.userId !== meId &&',
    to: 'true &&',
    expect: 'S2',
  },
  {
    name: 'ё не нормализуется',
    file: REL_S,
    from: "return raw.trim().toLowerCase().replaceAll('ё', 'е');",
    to: 'return raw.trim().toLowerCase();',
    expect: 'S1',
  },
  {
    name: 'участники комнаты не ищутся',
    file: REL_S,
    from: 'c.memberNames.some((n) => hay(n).includes(q)),',
    to: 'false,',
    expect: 'S1',
  },
  {
    name: 'комната считается диалогом',
    file: REL_S,
    from: "c.kind === 'dialog' && c.peerUserId === peerId",
    to: 'c.peerUserId === peerId',
    expect: 'S3',
  },
  {
    name: 'дебаунс снят',
    file: PSF,
    from: 'export const PEOPLE_DEBOUNCE_MS = 250;',
    to: 'export const PEOPLE_DEBOUNCE_MS = 0;',
    expect: 'D1',
  },
  {
    name: 'предыдущий таймер не отменяется',
    file: PSF,
    from: '  const mine = token;\n  clearTimer();',
    to: '  const mine = token;',
    expect: 'D1',
  },
  {
    name: 'лимит выдачи снят',
    file: PSF,
    from: 'export const PEOPLE_LIMIT = 20;',
    to: 'export const PEOPLE_LIMIT = 1000;',
    expect: 'D1',
  },
  {
    name: 'форма ответа не проверяется',
    file: PSF,
    from: '!Array.isArray(res) || !res.every(isPerson)',
    to: 'false',
    expect: 'D2',
  },
  {
    name: 'устаревший ответ принимается',
    file: PSF,
    from: '    if (mine !== token) return;\n    if (!Array.isArray',
    to: '    if (!Array.isArray',
    expect: 'D3',
  },
  {
    name: 'очистка не отменяет ответ в пути',
    file: PSF,
    from: 'function clearAll(): void {\n  token += 1;',
    to: 'function clearAll(): void {',
    expect: 'D4',
  },
  {
    name: 'сброс при смене пользователя не зарегистрирован',
    file: PSF,
    from: 'registerUserScopedReset(clearAll);',
    to: '',
    expect: 'D6',
  },
  {
    name: 'филлер Hangul считается видимым',
    file: REL_T,
    from: '  [0x3164, 0x3164],\n  [0x115f, 0x115f],',
    to: '  [0x115f, 0x115f],',
    expect: 'T1',
  },
  {
    name: 'набор невидимых расходится с сервером',
    file: REL_T,
    from: '  [0x206a, 0x206f],',
    to: '  [0x206a, 0x206e],',
    expect: 'T2',
  },
  {
    name: 'набор подмены расходится с сервером',
    file: REL_T,
    from: '  [0xfeff, 0xfeff],',
    to: '',
    expect: 'T2',
  },
  {
    name: 'лимит считает единицы UTF-16',
    file: REL_T,
    from: 'if ([...t].length > ROOM_TITLE_MAX)',
    to: 'if (t.length > ROOM_TITLE_MAX)',
    expect: 'T1',
  },
  {
    name: 'при существующем диалоге остаётся «Начать»',
    file: REL_N,
    from: "label: 'Открыть диалог',",
    to: "label: 'Начать диалог',",
    expect: 'N1',
  },
  {
    name: 'комната не проверяет название',
    file: REL_N,
    from: 'label, disabled: err !== null };',
    to: "label, disabled: title.trim() === '' };",
    expect: 'N1',
  },
  {
    name: 'подсказка про название снята',
    file: REL_N,
    from: 'if (err !== null) state.hint =',
    to: 'if (false) state.hint =',
    expect: 'N1',
  },
  {
    name: 'себя можно выбрать',
    file: REL_N,
    from: '.filter((id) => id !== input.meId);',
    to: ';',
    expect: 'N1',
  },
  {
    name: 'лимит названия 100',
    file: REL_T,
    from: 'export const ROOM_TITLE_MAX = 80;',
    to: 'export const ROOM_TITLE_MAX = 100;',
    expect: 'N1',
  },
  {
    name: 'снятие отметки не возвращает выбор людей',
    file: REL_N,
    from: 'selected: s.remembered,',
    to: 'selected: [],',
    expect: 'EV3',
  },
  {
    name: '«все сотрудники» совпадает с любым запросом',
    file: REL_N,
    from: '.every((w) => EVERYONE_KEYS.some((k) => k.startsWith(w)))',
    to: '.every(() => true)',
    expect: 'EV2',
  },
  {
    name: 'режим everyone не проверяет название',
    file: REL_N,
    from: "return titled('everyone', 'Создать комнату для всех', input.title);",
    to: "return { mode: 'everyone', label: 'Создать комнату для всех', disabled: false };",
    expect: 'EV1',
  },
  {
    name: 'поздний обзор затирает новый',
    file: EVF,
    from: '    if (mine !== token) return;\n    if (!isOverview',
    to: '    if (!isOverview',
    expect: 'EV5',
  },
  {
    name: '404 оставляет строку возврата',
    file: EVF,
    from: '      drop(conversationId);\n      showChatToast',
    to: '      showChatToast',
    expect: 'EV6',
  },
  {
    name: 'признак «входит во всех» не читается из обзора (WR-02)',
    file: EVF,
    from: "    chatEveryone.eligible = typeof eligible === 'boolean' ? eligible : null;",
    to: '',
    expect: 'EV8',
  },
  {
    name: 'признак «входит во всех» переживает смену пользователя (WR-02)',
    file: EVF,
    from: '  chatEveryone.eligible = null;\n}',
    to: '}',
    expect: 'EV8',
  },
  {
    name: 'обзор переживает смену пользователя',
    file: EVF,
    from: 'registerUserScopedReset(clearAll);',
    to: '',
    expect: 'EV7',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
