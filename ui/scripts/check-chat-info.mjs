#!/usr/bin/env node
// [check-chat-info] Гейт «Информации о сообщении» (Фаза 50, план 17; MOP-05, D-24..D-26, D-31).
// Исполняет НАСТОЯЩИЕ infoPolicy.ts и stores/messageInfo.svelte.ts через _rune-harness;
// заглушены только @trackly/transport/ws и host.call. Данные — fixtures/chat-info/cases.json
// (вымышленные; времена в фикстуре — локальные компоненты [г,м,д,ч,мин], чтобы гейт не зависел
// от часового пояса).
//
//   [I1] readerLabel: время известно — «сегодня, 14:35»/«вчера, …»; timeUnknown, null или нет поля —
//        «время неизвестно», выдуманное время не показывается (D-31);
//   [I2] dialogReadLine: «Прочитано: …» / «Ещё не прочитано» (D-26);
//   [I3] tickFor: ✓/✓✓ только на своих неудалённых сообщениях диалога по peerLastReadSeq;
//   [I4] sectionTitle и reactionTabs: «Прочитали · 3», «Все · 5», «👍 · 3»;
//   [I6] unreadEmptyText: у вышедшего «Нет данных: вы больше не участник комнаты.», иначе «Все прочитали»;
//   [I5] store: im_message_info с conversationId/messageId; ошибка — флаг error, «Повторить»
//        вызывает снова; удалённое сообщение «Информацию» не открывает.
// Ограничение: вид модалки проверяется только в приложении (UNVERIFIED).
//
// Usage: node scripts/check-chat-info.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, PKGS, SRC, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-info]';
const POL = '../../packages/chat/src/policies/infoPolicy.ts';
const MODAL = '../../packages/chat/src/components/MessageInfoModal.svelte';
const STO = '../../packages/chat/src/stores/messageInfo.svelte.ts';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};

const sec = (a) => new Date(a[0], a[1] - 1, a[2], a[3], a[4]).getTime() / 1000;
const fixTimes = (o) => {
  const out = { ...o };
  for (const k of ['readAtUtc', 'peerReadAtUtc']) if (Array.isArray(out[k])) out[k] = sec(out[k]);
  return out;
};

async function runCases(overrides) {
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-info/cases.json'), 'utf8'),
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
  const pol = await import(pkgUrl('chat', 'policies/infoPolicy.ts'));
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };
  const now = sec(fx.now);

  for (const c of fx.readerLabel) eq('I1', c.name, pol.readerLabel(fixTimes(c.r), now), c.want);
  for (const c of fx.dialog) eq('I2', c.name, pol.dialogReadLine(fixTimes(c.i), now), c.want);
  for (const c of fx.tick) eq('I3', c.name, pol.tickFor(c.m, c.conv), c.want);
  for (const c of fx.titles) eq('I4', c.base, pol.sectionTitle(c.base, c.count), c.want);
  eq(
    'I4',
    'вкладки',
    pol.reactionTabs(fx.reactions).map((t) => t.label),
    fx.tabs,
  );
  eq('I4', 'без реакций', pol.reactionTabs([]), []);
  eq('I4', 'все люди', pol.tabPeople(fx.reactions, null).length, 5);
  eq('I4', 'люди 👍', pol.tabPeople(fx.reactions, '👍').length, 3);
  expect('I4', pol.moreNote(5) === 'Показаны первые 5', 'пометка потолка');

  // I6: у вышедшего пустой «Ещё не прочитали» — текст «Нет данных…», а не «Все прочитали».
  eq('I6', 'активный', pol.unreadEmptyText({ frozen: false }), 'Все прочитали');
  eq('I6', 'нет поля', pol.unreadEmptyText({}), 'Все прочитали');
  eq('I6', 'нет данных', pol.unreadEmptyText(null), 'Все прочитали');
  eq(
    'I6',
    'вышедший',
    pol.unreadEmptyText({ frozen: true }),
    'Нет данных: вы больше не участник комнаты.',
  );
  let modalSrc = fs.readFileSync(
    path.join(PKGS, 'chat/src/components/MessageInfoModal.svelte'),
    'utf8',
  );
  for (const [from, to] of overrides[path.join(SRC, MODAL)] ?? []) {
    const n = modalSrc.split(from).length - 1;
    if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в MessageInfoModal: ${from}`);
    modalSrc = modalSrc.replace(from, () => to);
  }
  expect('I6', modalSrc.includes('unreadEmptyText(info)'), 'модалка не берёт текст у политики');
  expect('I6', !modalSrc.includes('>Все прочитали<'), 'в модалке зашит текст «Все прочитали»');

  // ---- store ----
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const st = await import(pkgUrl('chat', 'stores/messageInfo.svelte.ts'));
  const callsOf = (n) => H.calls.filter((c) => c.n === n);
  const msg = { id: 42, conversationId: 7, kind: 'text', deleted: false };
  const fresh = () => {
    scoped.resetUserScoped();
    H.calls = [];
    H.handlers = {};
  };

  fresh();
  H.handlers.im_message_info = () => fx.store.info;
  await st.openInfo(msg);
  eq('I5', 'аргументы', callsOf('im_message_info')[0]?.a, { conversationId: 7, messageId: 42 });
  expect('I5', st.infoState.open === true && st.infoState.error === false, 'модалка не открыта');
  eq('I5', 'ответ сохранён', st.infoState.info?.unread?.length, 1);

  fresh();
  H.handlers.im_message_info = () => {
    throw new Error('boom');
  };
  await st.openInfo(msg);
  expect('I5', st.infoState.error === true, 'ошибка не отмечена');
  expect('I5', st.infoState.loading === false, 'loading не снят');
  H.handlers.im_message_info = () => fx.store.info;
  await st.retryInfo();
  expect('I5', st.infoState.error === false && st.infoState.info !== null, 'повтор не сработал');
  eq('I5', 'повтор вызвал сервер', callsOf('im_message_info').length, 2);

  fresh();
  H.handlers.im_message_info = () => fx.store.info;
  await st.openInfo({ ...msg, deleted: true });
  expect('I5', st.infoState.open === false, 'у удалённого сообщения окно открылось');
  eq('I5', 'удалённое не ходит на сервер', callsOf('im_message_info').length, 0);

  return bad;
}

const MUTANTS = [
  {
    name: 'у вышедшего «Все прочитали» (ветка frozen снята)',
    file: POL,
    from: 'return info?.frozen === true ? FROZEN_INFO_TEXT : ALL_READ_TEXT;',
    to: 'return ALL_READ_TEXT;',
    expect: 'I6',
  },
  {
    name: 'модалка не использует текст политики',
    file: MODAL,
    from: '{unreadEmptyText(info)}',
    to: 'Все прочитали',
    expect: 'I6',
  },
  {
    name: 'при timeUnknown подставляется время',
    file: POL,
    from: 'if (r.timeUnknown === true || r.readAtUtc == null) return TIME_UNKNOWN_TEXT;',
    to: 'if (r.readAtUtc == null) return TIME_UNKNOWN_TEXT;',
    expect: 'I1',
  },
  {
    name: 'без времени выдаётся приблизительное «сегодня»',
    file: POL,
    from: 'if (r.timeUnknown === true || r.readAtUtc == null) return TIME_UNKNOWN_TEXT;',
    to: "if (r.timeUnknown === true) return TIME_UNKNOWN_TEXT;\n  if (r.readAtUtc == null) return 'сегодня';",
    expect: 'I1',
  },
  {
    name: 'галочки на удалённых сообщениях',
    file: POL,
    from: 'if (m.deleted === true) return null;\n',
    to: '',
    expect: 'I3',
  },
  {
    name: 'диалог: неизвестное время теряется',
    file: POL,
    from: 'if (info.peerReadTimeUnknown === true) return `Прочитано: ${TIME_UNKNOWN_TEXT}`;',
    to: '',
    expect: 'I2',
  },
  {
    name: 'диалог: непрочитанное выглядит прочитанным',
    file: POL,
    from: 'if (info.peerReadAtUtc == null) return DIALOG_UNREAD_TEXT;',
    to: '',
    expect: 'I2',
  },
  {
    name: 'вкладка «Все» считает не всех',
    file: POL,
    from: 'const total = withUsers.reduce((n, r) => n + r.users.length, 0);',
    to: 'const total = withUsers.length;',
    expect: 'I4',
  },
  {
    name: 'удалённое сообщение открывает «Информацию»',
    file: STO,
    from: "if (m.deleted === true || m.kind === 'deleted') return Promise.resolve();",
    to: '',
    expect: 'I5',
  },
  {
    name: 'ошибка не отмечается',
    file: STO,
    from: '    infoState.error = true;\n',
    to: '',
    expect: 'I5',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
