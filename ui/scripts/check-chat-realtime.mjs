#!/usr/bin/env node
// [check-chat-realtime] Поведенческий гейт сторов сводки бесед и реального времени (фаза 48, план 15;
// CHT-07/CHT-08, ADR 0003 §7). Исполняет НАСТОЯЩИЕ realtime.svelte.ts + conversations.svelte.ts +
// userScoped.svelte.ts через _rune-harness; заглушены только @trackly/transport/ws и host.call.
// Данные кадров — fixtures/chat-realtime/cases.json (вымышленные).
//
// Кейсы:
//   [R1] im_list -> список в порядке сервера, unreadTotal = число бесед с непрочитанным (D-23), loaded;
//   [R2] кадры из фикстуры: refresh / draft / prefs / none; im_changed с rev не больше известного
//        перечитывает (GWR-01); серия из 5 кадров — один запрос (дебаунс);
//   [R3] беседа, пропавшая из ответа, исчезает (без слияния); не-массив/без conversations не затирает;
//   [R4] устаревший ответ отбрасывается токеном; смена пользователя очищает стор;
//   [R5] ресинк тихо перечитывает список; после stop подписки сняты; повторный start не плодит;
//   [R6] открытая беседа исключается из суммы, unreadCount её не меняется;
//   [R7] scope=draft вызывает im_draft_list (стор черновиков) и не вызывает im_list; scope=read — наоборот.
//   [R8] бейдж вне экрана чата: кадр im_changed без ChatShell перечитывает im_list, число меняется;
//        после остановки бейджа подписки сняты (CR-02);
//   [R10] заглушение: unreadTotal по политике (muted без @ не считается, реакция считается),
//        оптимистичный muted, откат с тостом при ошибке im_mute; ошибка раннего запроса при
//        быстрых переключениях не перетирает значение последнего (U-WR-04);
//   [R11] injectFrame: кадр доходит до подписчиков без сокета; origin: 'request' не перечитывает
//        im_list, без origin перечитывает; parseImFrame origin из сети не переносит (Фаза 56, план 40);
//   [R9] непрерывная серия сигналов перечитывает список не позже REFRESH_MAX_WAIT_MS.
//
// Usage: node scripts/check-chat-realtime.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, srcUrl, until, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-realtime]';
const CONV = 'chat/stores/conversations.svelte.ts';
// gateMain применяет overrides к путям от ui/src; пакетные файлы — через относительный путь.
const CONV_REL = '../../packages/' + CONV.replace('chat/', 'chat/src/');

const STUBS = {
  '@trackly/transport/transport.svelte': 'export const isTauri = false;',
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
  // chatBadge запускает браузерный мост уведомлений (план 51-21): его границы — пустые заглушки.
  '@trackly/transport/client': `export async function apiCall() { return {}; }`,
  '$lib/platform/systemNotify': `export function appHasFocus() { return true; }
  export function armPermissionPrompt() { return () => {}; }
  export function isDesktopApp() { return false; }
  export async function showSystemNotification() { return false; }`,
};

const conv = (id, unread) => ({
  id,
  kind: 'dialog',
  title: null,
  lastSeq: 10,
  lastReadSeq: 10 - unread,
  readOnly: false,
  leftSeq: null,
  unreadCount: unread,
  memberNames: ['Иванов И.И.', 'Петров П.П.'],
});

async function runCases(overrides) {
  const cases = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-realtime/cases.json'), 'utf8'),
  );
  const H = { ws: new Set(), resync: new Set(), calls: [], list: [], reply: null };
  H.reply = async (name) => {
    H.calls.push(name);
    return { conversations: H.list };
  };
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  hostMod.setChatHost({ call: (n, a) => H.reply(n, a), userId: () => 1, now: () => 0 });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const c = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const s = c.chatConversations;

  const bad = [];
  const expect = (code, cond, msg) => {
    if (!cond) bad.push(`[${code}] ${msg}`);
  };
  const emit = (ev) => {
    for (const h of [...H.ws]) h(ev);
  };
  const lists = () => H.calls.filter((n) => n === 'im_list').length;
  const settle = () => new Promise((r) => setTimeout(r, c.REFRESH_DEBOUNCE_MS + 150));

  // R1
  H.list = [conv(2, 3), conv(1, 0), conv(3, 4)];
  const stop = c.startChatConversations();
  expect(
    'R5',
    H.ws.size === 1 && H.resync.size === 1,
    `подписок: ws ${H.ws.size}, resync ${H.resync.size}`,
  );
  const stop2 = c.startChatConversations();
  expect('R5', H.ws.size === 1 && H.resync.size === 1, 'повторный start плодит подписки');
  await until(() => s.loaded);
  expect('R1', s.loaded === true, 'loaded не выставлен');
  expect('R1', s.list.map((x) => x.id).join() === '2,1,3', `порядок: ${s.list.map((x) => x.id)}`);
  expect('R1', c.unreadTotal() === 2, `unreadTotal = ${c.unreadTotal()}, ожидалось 2`);
  stop2();
  expect('R5', H.ws.size === 1, 'вложенный stop снял подписку раньше времени');

  // R2: фикстура
  let draft = 0;
  let prefs = 0;
  const offD = c.onDraftSignal(() => draft++);
  const offP = c.onPrefsSignal(() => prefs++);
  for (const k of cases.frames) {
    const before = lists();
    const d0 = draft;
    const p0 = prefs;
    emit(k.frame);
    await settle();
    const got = lists() > before ? 'refresh' : draft > d0 ? 'draft' : prefs > p0 ? 'prefs' : 'none';
    expect('R2', got === k.expect, `${k.name}: ${got}, ожидалось ${k.expect}`);
    if (k.expect === 'refresh') {
      expect('R2', lists() === before + 1, `${k.name}: запросов ${lists() - before}`);
    }
    if (k.expect === 'prefs') expect('R2', lists() === before, `${k.name}: prefs перечитал список`);
  }
  offD();
  offP();
  // R7: сигнал draft перечитывает ТОЛЬКО черновики (im_draft_list), read — только список (im_list)
  const drafts = await import(pkgUrl('chat', 'stores/drafts.svelte.ts'));
  const stopD = drafts.startChatDrafts();
  const dlist = () => H.calls.filter((n) => n === 'im_draft_list').length;
  await settle();
  const l0 = lists();
  const dl0 = dlist();
  emit({ type: 'im_state_changed', conversationId: 2, scope: 'draft' });
  await until(() => dlist() > dl0, 500);
  await settle();
  expect('R7', dlist() === dl0 + 1, `draft: запросов im_draft_list ${dlist() - dl0}`);
  expect('R7', lists() === l0, `draft перечитал список бесед: ${lists() - l0}`);
  const dl1 = dlist();
  emit({ type: 'im_state_changed', conversationId: 2, scope: 'read' });
  await settle();
  expect('R7', lists() === l0 + 1, `read: запросов im_list ${lists() - l0}`);
  expect('R7', dlist() === dl1, 'read перечитал черновики');
  stopD();
  // R2: дебаунс
  const b0 = lists();
  for (let i = 0; i < 5; i++) emit({ type: 'im_changed', conversationId: 2, rev: 1 });
  await settle();
  expect('R2', lists() === b0 + 1, `серия из 5 кадров: запросов ${lists() - b0}`);

  // R11
  const rt = await import(pkgUrl('chat', 'stores/realtime.svelte.ts'));
  const seen = [];
  const offSeen = rt.subscribeFrames((f) => seen.push(f));
  const own = { type: 'im_changed', conversationId: 7, rev: 1, origin: 'request' };
  const i0 = lists();
  rt.injectFrame(own);
  await settle();
  expect('R11', seen.length === 1 && seen[0] === own, `подписчик получил: ${JSON.stringify(seen)}`);
  expect('R11', lists() === i0, 'кадр заявки перечитал im_list');
  rt.injectFrame({ type: 'im_changed', conversationId: 2, rev: 1 });
  await settle();
  expect('R11', lists() === i0 + 1, `кадр без origin: запросов ${lists() - i0}`);
  offSeen();
  for (const k of cases.frames) {
    const parsed = rt.parseImFrame({ ...k.frame, origin: 'request' });
    expect('R11', parsed === null || !('origin' in parsed), `${k.name}: origin принят из сети`);
  }

  // R3
  H.list = [conv(2, 3)];
  emit({ type: 'im_changed', conversationId: 2, rev: 1 });
  await settle();
  expect(
    'R3',
    s.list.map((x) => x.id).join() === '2',
    `скрытая беседа осталась: ${s.list.map((x) => x.id)}`,
  );
  const keep = JSON.stringify(s.list);
  for (const broken of [
    '<!doctype html>',
    { conversations: null },
    {},
    null,
    { conversations: [{ id: '1' }] },
  ]) {
    H.reply = async () => broken;
    await c.loadConversations();
    expect(
      'R3',
      JSON.stringify(s.list) === keep,
      `битый ответ ${JSON.stringify(broken)} затёр список`,
    );
  }
  H.reply = async (name) => {
    H.calls.push(name);
    return { conversations: H.list };
  };

  // R6
  H.list = [conv(2, 3), conv(3, 4)];
  await c.loadConversations();
  c.setOpenConversation(3);
  expect('R6', c.unreadTotal() === 1, `счёт при открытой беседе: ${c.unreadTotal()}`);
  expect(
    'R6',
    s.list.find((x) => x.id === 3).unreadCount === 4,
    'unreadCount открытой беседы изменён',
  );
  c.setOpenConversation(null);

  // R10: заглушение и счёт бесед (D-23, D-04, D-31)
  const mk = (id, unread, extra) => ({ ...conv(id, unread), ...extra });
  H.list = [
    mk(11, 4, { muted: true }),
    mk(12, 4, { muted: true, unreadMentionCount: 1 }),
    mk(13, 0, { unreadReactionCount: 2 }),
    mk(14, 0, { muted: true, unreadReactionCount: 2 }),
    mk(15, 9),
  ];
  await c.loadConversations();
  expect(
    'R10',
    c.unreadTotal() === 3,
    `счёт бесед с заглушёнными: ${c.unreadTotal()}, ожидалось 3`,
  );
  const toastMod = await import(pkgUrl('chat', 'toast.svelte.ts'));
  const mutes = [];
  H.reply = async (name, a) => {
    H.calls.push(name);
    if (name === 'im_mute') {
      mutes.push(a);
      await new Promise((r) => setTimeout(r, 30));
      throw new Error('boom');
    }
    return { conversations: H.list };
  };
  const pendingMute = c.setConversationMuted(15, true);
  expect('R10', s.list.find((x) => x.id === 15).muted === true, 'заглушение не оптимистично');
  await pendingMute;
  expect('R10', s.list.find((x) => x.id === 15).muted !== true, 'при ошибке muted не откатился');
  expect(
    'R10',
    mutes.length === 1 && mutes[0].conversationId === 15 && mutes[0].muted === true,
    `аргументы im_mute: ${JSON.stringify(mutes)}`,
  );
  expect(
    'R10',
    toastMod.chatToasts.items.some(
      (t) => t.text === 'Не удалось изменить уведомления беседы. Повторите попытку.',
    ),
    'нет тоста об ошибке заглушения',
  );
  H.reply = async (name) => {
    H.calls.push(name);
    return name === 'im_mute' ? {} : { conversations: H.list };
  };
  await c.setConversationMuted(15, true);
  expect('R10', s.list.find((x) => x.id === 15).muted === true, 'успешное заглушение потеряно');
  await settle();
  // Быстрые переключения: ошибка первого запроса не перетирает значение последнего (U-WR-04).
  H.list = H.list.map((x) => (x.id === 15 ? { ...x, muted: false } : x));
  await c.loadConversations();
  let muteN = 0;
  H.reply = async (name, a) => {
    H.calls.push(name);
    if (name === 'im_mute') {
      muteN += 1;
      if (muteN === 1) {
        await new Promise((r) => setTimeout(r, 40));
        throw new Error('boom');
      }
      await new Promise((r) => setTimeout(r, 5));
      H.list = H.list.map((x) => (x.id === 15 ? { ...x, muted: a.muted } : x));
      return {};
    }
    return { conversations: H.list };
  };
  const m1 = c.setConversationMuted(15, true);
  await c.setConversationMuted(15, false);
  await c.setConversationMuted(15, true);
  await m1;
  expect(
    'R10',
    s.list.find((x) => x.id === 15).muted === true,
    'ошибка раннего im_mute откатила значение позднего',
  );
  await settle();
  H.list = [conv(2, 3), conv(3, 4)];
  H.reply = async (name) => {
    H.calls.push(name);
    return { conversations: H.list };
  };

  // R5: ресинк
  const r0 = lists();
  for (const h of [...H.resync]) h();
  await until(() => lists() > r0, 500);
  expect('R5', lists() === r0 + 1, `ресинк: запросов ${lists() - r0}`);

  // R4
  let late;
  H.reply = () =>
    new Promise((res) => {
      late = () => res({ conversations: [conv(99, 9)] });
    });
  const pending = c.loadConversations();
  scoped.resetUserScoped();
  expect(
    'R4',
    s.list.length === 0 && s.loaded === false && s.openId === null,
    `стор после смены пользователя: ${JSON.stringify(s)}`,
  );
  late();
  await pending;
  expect('R4', s.list.length === 0, 'запоздавший ответ прежнего пользователя перезаписал стор');
  H.reply = async (name) => {
    H.calls.push(name);
    return { conversations: H.list };
  };
  const r1 = c.loadConversations();
  const r2 = c.loadConversations();
  await Promise.all([r1, r2]);
  expect('R4', s.list.length === 2, 'после сброса стор не загружается');

  stop();
  expect(
    'R5',
    H.ws.size === 0 && H.resync.size === 0,
    `после stop: ws ${H.ws.size}, resync ${H.resync.size}`,
  );

  // R8: экран чата закрыт, работает только бейдж
  scoped.resetUserScoped();
  const auth = await import(srcUrl('lib/stores/auth.svelte.ts'));
  auth.authStore.user = { id: 1, login: 'ivanov', fullName: 'Иванов И.И.', role: 'employee' };
  const badge = await import(srcUrl('features/chat/chatBadge.svelte.ts'));
  H.list = [conv(2, 1)];
  badge.startChatBadge();
  await until(() => badge.chatUnreadTotal() === 1);
  H.list = [conv(2, 5), conv(3, 1)];
  emit({ type: 'im_changed', conversationId: 2, rev: 9 });
  await settle();
  expect('R8', badge.chatUnreadTotal() === 2, `бейдж после сигнала: ${badge.chatUnreadTotal()}`);
  // R9
  const m0 = lists();
  const t9 = Date.now();
  while (Date.now() - t9 < c.REFRESH_MAX_WAIT_MS + 600) {
    emit({ type: 'im_changed', conversationId: 2, rev: 9 });
    await new Promise((res) => setTimeout(res, 100));
  }
  expect('R9', lists() > m0, 'серия сигналов отложила im_list без предела');
  badge.stopChatBadge();
  expect('R8', H.ws.size === 0 && H.resync.size === 0, 'остановка бейджа не сняла подписки');
  return bad;
}

const MUTANTS = [
  {
    name: 'кадр заявки перечитывает список',
    file: CONV_REL,
    from: "  if (frame.origin === 'request') return;\n",
    to: '',
    expect: 'R11',
  },
  {
    name: 'origin принимается из сети',
    file: '../../packages/chat/src/stores/realtime.svelte.ts',
    from: '      scope: r.scope,\n',
    to: "      scope: r.scope,\n      origin: r.origin === 'request' ? 'request' : undefined,\n",
    expect: 'R11',
  },
  {
    name: 'сигнал отбрасывается по rev',
    file: CONV_REL,
    from: "  if (frame.type === 'im_changed') {\n    scheduleRefresh();",
    to: "  if (frame.type === 'im_changed') {\n    if (frame.rev <= 3) return;\n    scheduleRefresh();",
    expect: 'R2',
  },
  {
    name: 'нет дебаунса',
    file: CONV_REL,
    from: '  else clearTimeout(timer);\n',
    to: '',
    expect: 'R2',
  },
  {
    name: 'не-массив затирает список',
    file: CONV_REL,
    from: '    if (!Array.isArray(conv) || !conv.every(isConversation)) return;',
    to: '    if (!Array.isArray(conv)) { chatConversations.list = []; return; }',
    expect: 'R3',
  },
  {
    name: 'пропуск сброса при смене пользователя',
    file: CONV_REL,
    from: '  chatConversations.list = [];\n  chatConversations.loaded = false;',
    to: '  chatConversations.loaded = false;',
    expect: 'R4',
  },
  {
    name: 'слияние со старым списком (скрытая беседа остаётся)',
    file: CONV_REL,
    from: '    chatConversations.list = conv;',
    to: '    chatConversations.list = [...conv, ...chatConversations.list.filter((o) => !conv.some((n) => n.id === o.id))];',
    expect: 'R3',
  },
  {
    name: 'снят токен устаревших ответов',
    file: CONV_REL,
    from: '    if (mine !== token) return;\n    const conv',
    to: '    const conv',
    expect: 'R4',
  },
  {
    name: 'ресинк не подписан',
    file: CONV_REL,
    from: 'subscribeResync(() => void loadConversations())',
    to: '() => {}',
    expect: 'R5',
  },
  {
    name: 'сигнал draft не доходит до подписчиков',
    file: CONV_REL,
    from: "    case 'draft':\n      for (const h of [...draftHandlers]) h();",
    to: "    case 'draft':\n      void draftHandlers;",
    expect: 'R7',
  },
  {
    name: 'prefs перечитывает список',
    file: CONV_REL,
    from: "    case 'prefs':\n",
    to: "    case 'prefs':\n      scheduleRefresh();\n",
    expect: 'R2',
  },
  {
    name: 'бейдж не подписан на сигналы (CR-02)',
    file: 'features/chat/chatBadge.svelte.ts',
    edits: [
      ['startChatConversations, unreadTotal', 'loadConversations, unreadTotal'],
      ['  stopList = startChatConversations();', '  void loadConversations();'],
    ],
    expect: 'R8',
  },
  {
    name: 'нет отката при ошибке заглушения',
    file: CONV_REL,
    from: '      next[j] = { ...next[j], muted: prev };',
    to: '      next[j] = { ...next[j], muted };',
    expect: 'R10',
  },
  {
    name: 'счёт бесед — снова сумма сообщений',
    file: CONV_REL,
    from: '  return unreadConvCount(',
    to: '  return chatConversations.list.reduce((a, x) => a + x.unreadCount, 0) + 0 * unreadConvCount(',
    expect: 'R1',
  },
  {
    name: 'сигнал mute не перечитывает список',
    file: CONV_REL,
    from: "    case 'mute':\n",
    to: '',
    expect: 'R2',
  },
  {
    name: 'ожидание без предела',
    file: CONV_REL,
    from: 'Math.min(REFRESH_DEBOUNCE_MS, left)',
    to: 'REFRESH_DEBOUNCE_MS',
    expect: 'R9',
  },
  {
    name: 'откат по устаревшему запросу im_mute (U-WR-04)',
    file: CONV_REL,
    from: '    if (latest() && j >= 0 && chatConversations.list[j].muted === muted) {',
    to: '    if (j >= 0) {',
    expect: 'R10',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
