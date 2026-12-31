#!/usr/bin/env node
// [check-avatar-notice] Уведомление о действии Администратора с фото (Фаза 55.3, план 16; AVA-03,
// D-14, D-20, D-21, DSN-08). Исполняет настоящие avatar/notice.ts, stores/avatars.svelte.ts,
// notifier.svelte.ts, мост Link notifyBridge.svelte.ts и avatarNotice.ts браузера; ws, сервер,
// команды Rust, фокус и настройки подставные.
//
//   [N1] первый снимок, ресинк и своё событие - по одному запросу, чужое - ни одного; сигнал во
//        время запроса даёт ещё один; отказ глотается; ответ после остановки не показывается;
//   [N2] «изменил», затем «удалил» - одна карточка с последним текстом;
//   [N3] карточка не гаснет в режиме «6 секунд»;
//   [N4] вид «системные» без фокуса: системное уведомление и карточка в окне Link до закрытия;
//   [N5] уведомления выключены: запрос есть, показа нет, после включения старое не всплывает;
//   [N6] не входит в сводку, число бесед и серию сообщений; прочтение её не снимает;
//   [N7] щелчок в тосте, окне уведомлений и системном уведомлении ведёт в «Профиль»;
//   [N8] тексты дословно, без имени;
//   [N9] браузер: два текста подряд - один залипающий тост, без фокуса ещё и системное уведомление;
//   [N10] десктоп Trackly и id 0 запроса не делают;
//   [N11] запуск из корня App.svelte, а в ui/src/features/chat карточки avatar нет;
//   [N12] окно уведомлений получает версии фото показанных авторов и новую версию при смене;
//   [N13] скрытая вкладка без разрешения или при выключенных уведомлениях запись не берёт, берёт один
//        раз, став видимой; с разрешением берёт сразу и показывает системное уведомление;
//   [N15] значок приложения и ярлыков меняется только по настройкам с сервера: умолчания до ответа
//         (сервер остановлен) и после выхода прежний выбор не переписывают (55.4 D-13);
//   [N14] Link без фокуса запись берёт и сразу показывает: окном уведомлений или системным.
// Ограничение: логика без DOM. Вид карточки и настоящие окна проверяются в приложении.
//
// Usage: node scripts/check-avatar-notice.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, pkgUrl, SRC, srcUrl, UI } from './_rune-harness.mjs';

const TAG = '[check-avatar-notice]';
const P = '../../packages/chat/src/';
const NOTICE = `${P}avatar/notice.ts`;
const NF = `${P}stores/notifier.svelte.ts`;
const CARDS = `${P}policies/notifyCards.ts`;
const LIFE = `${P}policies/notifyLife.ts`;
const BRIDGE = '../../link-ui/src/lib/notifyBridge.svelte.ts';
const BROWSER = 'features/profile/avatarNotice.ts';
const APP = 'App.svelte';
const LINK_SRC = path.resolve(UI, '..', 'link-ui', 'src');

const CHANGED = 'Администратор изменил ваше фото';
const DELETED = 'Администратор удалил ваше фото';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
  '@trackly/transport/client': `export const apiCall = async (n) => { globalThis.__h.api.push(n); return globalThis.__h.prefs; };`,
  '@tauri-apps/api/event': `export const listen = async (e, f) => { globalThis.__h.native[e] = (payload) => f({ payload }); return () => {}; };`,
  '@trackly/kit/stores/theme.svelte': `export const themeStore = { resolved: 'light' };`,
  '@trackly/chat/soundPlayer': `export const setNativeFallback = () => {};
  export const playNotifySound = async (k) => { globalThis.__h.sounds.push(k); };`,
  './linkApi': `const h = globalThis.__h;
  export const notifyState = async (p, n) => { h.popup.push({ ...p, n }); };
  export const playSoundNative = async () => {};
  export const setLook = async (d, i) => { h.looks.push(d + i); };
  export const setUnread = async (n) => { h.unread.push(n); };
  export const systemNotify = async (title, body, key) => { h.sys.push({ title, body, key }); };`,
  './linkPrefs': `const h = globalThis.__h;
  export const linkPrefs = { loaded: () => h.loaded, subscribe(f) { h.prefSubs.add(f); f(h.prefs); return () => h.prefSubs.delete(f); } };`,
  './linkUser.svelte': `export const linkUserName = () => 'Иванов И.И.';`,
  '$lib/platform/systemNotify': `const h = globalThis.__h;
  export const isDesktopApp = () => h.desktop;
  export const appHasFocus = () => h.focused;
  export const canNotifyInBrowser = () => h.granted;
  export const showSystemNotification = async (title, body) => { h.sys.push({ title, body }); return true; };`,
};

const settle = () => new Promise((r) => setTimeout(r, 5));
const ver = (c) => c.repeat(32);

function readSrc(rel, overrides) {
  let src = fs.readFileSync(path.join(SRC, rel), 'utf8');
  for (const [from, to] of overrides[path.join(SRC, rel)] ?? []) {
    if (src.split(from).length !== 2) throw new Error(`якорь мутации не один в ${rel}: ${from}`);
    src = src.replace(from, to);
  }
  return src;
}

async function runCases(overrides) {
  const basePrefs = {
    notifEnabled: true,
    notifKind: 'own',
    notifMode: 'timed',
    notifSound: true,
    notifSoundSet: 'a',
    notifReactions: true,
    notifChatMessages: true,
    notifChatMentions: true,
    notifChatReactions: true,
    notifReqMessages: true,
    notifReqMentions: true,
    notifReqReactions: true,
    notifReqNew: true,
    notifReqStatus: true,
    notifReqOther: true,
    direction: 'A',
    icon: 3,
  };
  const H = {
    ws: new Set(),
    resync: new Set(),
    native: {},
    api: [],
    sounds: [],
    popup: [],
    sys: [],
    unread: [],
    prefSubs: new Set(),
    looks: [],
    loaded: false,
    prefs: basePrefs,
    desktop: false,
    focused: true,
    granted: false,
  };
  globalThis.__h = H;
  const win = new globalThis.EventTarget();
  globalThis.window = win;
  globalThis.document = Object.assign(new globalThis.EventTarget(), {
    visibilityState: 'visible',
    hasFocus: () => true,
  });
  installHarness({ stubs: STUBS, overrides, roots: [LINK_SRC] });

  const bad = [];
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };

  const { setChatHost } = await import(pkgUrl('chat', 'host.ts'));
  const { setAvatarHost } = await import(pkgUrl('chat', 'avatar/host.ts'));
  const avatars = await import(pkgUrl('chat', 'stores/avatars.svelte.ts'));
  const cs = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const nf = await import(pkgUrl('chat', 'stores/notifier.svelte.ts'));
  const cards = await import(pkgUrl('chat', 'policies/notifyCards.ts'));
  const { lifeMs } = await import(pkgUrl('chat', 'policies/notifyLife.ts'));
  const { startAvatarNotice } = await import(pkgUrl('chat', 'avatar/notice.ts'));
  const { startNotifyBridge, toastView } = await import(
    pathToFileURL(path.join(LINK_SRC, 'lib/notifyBridge.svelte.ts')).href
  );
  const { toastStore } = await import(pkgUrl('kit', 'stores/toast.svelte.ts'));
  const { startBrowserAvatarNotice } = await import(srcUrl(BROWSER));

  let takes = 0;
  let takeImpl = async () => ({ kind: null });
  let snapshot = [];
  let list = [];
  let sync = [];
  setChatHost({
    call: async (n) => {
      if (n === 'avatar_snapshot') return { items: snapshot, canChange: true };
      if (n === 'avatar_notice_take') {
        takes += 1;
        return takeImpl();
      }
      if (n === 'im_list') return { conversations: list };
      if (n === 'im_sync') return { conversations: sync };
      if (n === 'im_reactions_unread') return { items: [] };
      throw new Error(`нет обработчика ${n}`);
    },
    userId: () => 1,
    now: () => 0,
  });
  setAvatarHost({ url: () => '', send: async () => ({}) });
  const emit = (ev) => {
    for (const h of [...H.ws]) h(ev);
  };
  let rev = 0;
  const photo = (userId, version) => emit({ type: 'avatar_changed', userId, rev: ++rev, version });
  const resync = () => {
    for (const h of [...H.resync]) h();
  };
  const conv = (id, o = {}) => ({
    id,
    kind: 'dialog',
    peerFullName: 'Петров П.П.',
    lastSeq: 5,
    lastRev: 5,
    lastReadSeq: 5,
    unreadCount: 0,
    memberNames: [],
    ...o,
  });
  const msg = (seq, author) => ({
    id: 100 * author + seq,
    conversationId: 30,
    seq,
    rev: seq,
    kind: 'text',
    authorUserId: author,
    isOwn: false,
    bodyJson: '{}',
    bodyText: 'Текст',
    createdAtUtc: 0,
    authorFullName: 'Петров П.П.',
    attention: null,
  });

  // ---- notice.ts ----
  const shown = [];
  let stopNotice = startAvatarNotice((a) => shown.push(a));
  let stopStore = avatars.startAvatars();
  await settle();
  expect('N1', takes === 1, `после старта запросов ${takes}`);
  resync();
  await settle();
  expect('N1', takes === 2, `после ресинка запросов ${takes}`);
  photo(2, ver('b'));
  await settle();
  expect('N1', takes === 2, 'чужое фото дало запрос');
  photo(1, ver('a'));
  await settle();
  expect('N1', takes === 3, `своё событие: запросов ${takes}`);
  photo(1, ver('c'));
  photo(1, ver('d'));
  await settle();
  expect('N1', takes === 4, `два сигнала сразу: запросов ${takes}`);
  let release;
  takeImpl = () => new Promise((r) => (release = r));
  photo(1, null);
  await settle();
  photo(1, ver('a'));
  photo(1, null);
  await settle();
  takeImpl = async () => ({ kind: 'deleted' });
  expect('N1', takes === 5, `запросы перекрылись: ${takes}`);
  release({ kind: 'changed' });
  await settle();
  expect('N1', takes === 6, `сигнал во время запроса: запросов ${takes}`);
  expect('N1', shown.join() === 'changed,deleted', `показано: ${shown}`);
  takeImpl = async () => {
    throw new Error('сеть');
  };
  photo(1, ver('a'));
  await settle();
  takeImpl = async () => ({ kind: 'changed' });
  photo(1, ver('b'));
  await settle();
  expect('N1', takes === 8 && shown.length === 3, 'после отказа запросы прекратились');
  takeImpl = () => new Promise((r) => (release = r));
  photo(1, ver('c'));
  await settle();
  stopNotice();
  release({ kind: 'changed' });
  await settle();
  expect('N1', shown.length === 3, 'ответ прежнего пользователя показан после остановки');
  stopStore();

  // ---- Link: уведомитель и мост ----
  let answers = [];
  takeImpl = async () => ({ kind: answers.shift() ?? null });
  const opened = [];
  const stopBridge = startNotifyBridge(
    (id) => opened.push(id),
    () => opened.push('profile'),
    { openRequest() {}, openList() {}, opened: () => null },
  );
  stopNotice = startAvatarNotice(nf.raiseAvatarNotice);
  stopStore = avatars.startAvatars();
  list = [conv(30)];
  cs.chatConversations.list = list;
  cs.chatConversations.loaded = true;
  await settle();
  const stack = () => nf.getNotifyStack();
  const say = async (...kinds) => {
    for (const k of kinds) {
      answers.push(k);
      photo(1, k === 'deleted' ? null : ver('e'));
      await settle();
    }
  };
  const focus = async (on) => {
    H.native['link-window-focus'](on);
    await settle();
  };
  const setPrefs = async (o) => {
    H.prefs = { ...basePrefs, ...o };
    for (const f of [...H.prefSubs]) f(H.prefs);
    await settle();
  };
  const text = (it) => (it ? cards.cardModel(it).text : 'нет карточки');

  await focus(true);
  await setPrefs({ icon: 1 });
  expect('N15', H.looks.length === 0, `до ответа сервера значок сменён: ${H.looks}`);
  H.loaded = true;
  await setPrefs({ direction: 'V', icon: 2 });
  H.loaded = false;
  await setPrefs({});
  expect('N15', H.looks.join() === 'V2', `значок после ответа и выхода: ${H.looks}`);
  H.loaded = true;
  await setPrefs({});
  await say('changed');
  expect('N8', text(stack()[0]) === CHANGED, `текст: ${text(stack()[0])}`);
  await say('deleted');
  expect('N2', stack().length === 1, `карточек: ${stack().length}`);
  expect('N2', text(stack()[0]) === DELETED, `текст: ${text(stack()[0])}`);
  expect('N2', toastView.visible.length === 1, 'в окне Link в фокусе тоста нет');
  const card = stack()[0];
  const m = cards.cardModel(card ?? { kind: 'message', convId: 0, authorName: '', text: '' });
  expect('N8', m.title === 'Ваше фото', `заголовок: ${m.title}`);
  expect('N8', !m.canRead && !m.bar && !m.label && !m.roomLine, 'лишнее в карточке');
  expect('N8', card?.authorUserId === 1, `аватарка не своя: ${card?.authorUserId}`);
  expect('N3', lifeMs({ kind: 'avatar' }, 'timed') === null, 'карточка гаснет через 6 секунд');
  expect('N2', H.sounds.join() === 'normal,normal', `звуки: ${H.sounds}`);

  // N6: сводка после ресинка, счётчик, серия, прочтение.
  nf.removeNotifyForConversation(0);
  expect('N6', stack().length === 1, 'снята вместе с беседой 0');
  list = [conv(30, { lastSeq: 7, lastRev: 7 })];
  sync = [{ conversation: list[0], messages: [msg(6, 2), msg(7, 2)] }];
  H.unread.length = 0;
  resync();
  await settle();
  const sum = stack().find((i) => i.kind === 'summary');
  expect('N6', sum?.summary?.messages === 2, `сводка: ${JSON.stringify(sum?.summary)}`);
  expect('N6', stack().filter((i) => i.kind === 'avatar').length === 1, 'после ресинка её нет');
  expect(
    'N6',
    H.unread.every((n) => n === 0),
    `счётчик бесед: ${H.unread}`,
  );
  if (sum) nf.dismissNotify(sum.key);

  // N7: щелчок в окне уведомлений.
  opened.length = 0;
  H.native['link-notify-action']({ kind: 'open', key: 'avatar' });
  expect('N7', opened.join() === 'profile', `щелчок в карточке: ${opened}`);
  expect('N7', stack().length === 0, 'карточка после щелчка осталась');

  // N14: вид «свои», окно без фокуса (в том числе свёрнуто в трей).
  await focus(false);
  H.popup.length = 0;
  await say('changed');
  const popped = H.popup
    .at(-1)
    ?.items?.map((i) => i.kind)
    .join();
  expect('N14', popped === 'avatar', `окно уведомлений без фокуса: ${popped}`);
  nf.dismissNotify(nf.AVATAR_NOTICE_KEY);
  await focus(true);

  // N4, N7: вид «системные», окно без фокуса.
  await setPrefs({ notifKind: 'system' });
  await focus(false);
  H.sys.length = 0;
  H.popup.length = 0;
  await say('deleted');
  expect('N4', H.sys.length === 1, `системных уведомлений: ${H.sys.length}`);
  expect('N8', H.sys[0]?.title === 'Ваше фото', `системный заголовок: ${H.sys[0]?.title}`);
  expect('N8', H.sys[0]?.body === DELETED, `системный текст: ${H.sys[0]?.body}`);
  expect(
    'N4',
    H.popup.every((p) => p.n === 0),
    'открылось и окно уведомлений',
  );
  const kept = () => toastView.visible.map((i) => i.kind).join();
  expect('N4', kept() === 'avatar', `в окне Link без фокуса: ${kept()}`);
  await focus(true);
  expect('N4', kept() === 'avatar', `после фокуса: ${kept()}`);
  opened.length = 0;
  H.native['link-system-notify-click']('avatar');
  expect('N7', opened.join() === 'profile', `щелчок в системном: ${opened}`);
  expect('N7', stack().length === 0, 'карточка после системного щелчка осталась');

  // N5
  await setPrefs({ notifEnabled: false });
  H.sounds.length = 0;
  H.sys.length = 0;
  const before = takes;
  await say('changed');
  expect('N5', takes === before + 1, 'при выключенных уведомлениях запись не забрана');
  await setPrefs({});
  const silent = stack().length + toastView.visible.length + H.sys.length + H.sounds.length;
  expect('N5', silent === 0, 'показано при выключенных уведомлениях или после включения');
  // Все поводы выключены: у «Вашего фото» своего выключателя нет (Фаза 57, §10.2).
  const reasons = Object.keys(basePrefs).filter((k) => /^notif(Chat|Req)/.test(k));
  await setPrefs(Object.fromEntries(reasons.map((k) => [k, false])));
  await say('changed');
  expect('N5', reasons.length === 9 && stack().length === 1, 'поводы погасили «Ваше фото»');
  await setPrefs({ notifEnabled: false });
  await setPrefs({});
  expect('N5', stack().length === 0, 'старая карточка всплыла после включения');

  // N12: окно уведомлений Link.
  await focus(false);
  photo(2, ver('b'));
  photo(3, ver('f'));
  H.popup.length = 0;
  list = [conv(30, { lastSeq: 8, lastRev: 8 })];
  cs.chatConversations.list = list;
  sync = [{ conversation: list[0], messages: [msg(8, 2)] }];
  emit({ type: 'im_changed', conversationId: 30, rev: 8 });
  await settle();
  const sent = () => JSON.stringify(H.popup.at(-1)?.avatars);
  expect('N12', sent() === JSON.stringify({ 2: ver('b') }), `версии: ${sent()}`);
  const n = H.popup.length;
  photo(3, ver('a'));
  await settle();
  expect('N12', H.popup.length === n, 'фото непоказанного автора дало повтор');
  photo(2, ver('c'));
  await settle();
  expect('N12', H.popup.length === n + 1, `после смены фото посылок ${H.popup.length - n}`);
  expect('N12', sent() === JSON.stringify({ 2: ver('c') }), `новая версия: ${sent()}`);
  stopNotice();
  stopStore();
  stopBridge();

  // ---- браузер Trackly ----
  const texts = () => toastStore.items.map((t) => t.message).join();
  H.prefs = basePrefs;
  H.sys.length = 0;
  answers = [];
  const browser = (id) => {
    stopNotice = startBrowserAvatarNotice(id);
    stopStore = avatars.startAvatars();
    return settle();
  };
  const stopBoth = () => {
    stopNotice();
    stopStore();
  };
  await browser(1);
  await say('changed', 'deleted');
  expect('N9', texts() === DELETED, `тосты: ${texts()}`);
  expect('N9', toastStore.items[0]?.sticky === true, 'тост гаснет сам');
  expect('N9', H.sys.length === 0, 'системное уведомление при окне в фокусе');
  H.focused = false;
  await say('changed');
  expect('N9', texts() === CHANGED, `тосты без фокуса: ${texts()}`);
  expect('N9', H.sys[0]?.body === CHANGED, 'без фокуса нет системного уведомления');
  stopBoth();
  expect('N9', toastStore.items.length === 0, 'тост прежнего пользователя остался');

  // N13: скрытая вкладка.
  const visible = async (on) => {
    globalThis.document.visibilityState = on ? 'visible' : 'hidden';
    globalThis.document.dispatchEvent(new globalThis.Event('visibilitychange'));
    await settle();
  };
  for (const [text, granted, notifEnabled] of [
    ['без разрешения', false, true],
    ['уведомления выключены', true, false],
  ]) {
    H.prefs = { ...basePrefs, notifEnabled };
    H.granted = granted;
    await browser(1);
    await visible(false);
    const n0 = takes;
    await say('changed');
    expect('N13', takes === n0 && texts() === '', `${text}: скрытая вкладка забрала запись`);
    await visible(true);
    expect('N13', takes === n0 + 1, `${text}: стала видимой, запросов ${takes - n0}`);
    expect('N13', texts() === (notifEnabled ? CHANGED : ''), `${text}: тосты «${texts()}»`);
    await visible(false);
    await visible(true);
    expect('N13', takes === n0 + 1, `${text}: повторный запрос без сигнала`);
    stopBoth();
    answers = [];
  }
  H.prefs = basePrefs;
  await browser(1);
  await visible(false);
  H.sys.length = 0;
  await say('deleted');
  expect('N13', H.sys[0]?.body === DELETED, 'с разрешением скрытая вкладка не показала системное');
  expect('N13', texts() === DELETED, `с разрешением: тосты «${texts()}»`);
  H.granted = false;
  await say('changed');
  stopBoth();
  const n1 = takes;
  await visible(true);
  expect('N13', takes === n1, 'запрос после остановки');
  answers = [];

  H.prefs = { ...basePrefs, notifEnabled: false };
  await browser(1);
  let was = takes;
  await say('changed');
  expect('N5', takes === was + 1 && texts() === '', `браузер, выключено: ${texts()}`);
  stopBoth();
  H.prefs = basePrefs;
  for (const [id, desktop] of [
    [1, true],
    [0, false],
    [null, false],
  ]) {
    H.desktop = desktop;
    was = takes;
    await browser(id);
    await say('changed');
    answers = [];
    expect('N10', takes === was, `id ${id}, десктоп ${desktop}: запрос ушёл`);
    stopBoth();
  }

  // N11
  const app = readSrc(APP, overrides);
  const start = app.indexOf('untrack(() => startBrowserAvatarNotice(id))');
  expect(
    'N11',
    start !== -1 && start < app.indexOf('untrack(() => startAvatars())'),
    'App.svelte: подписки нет или она позже startAvatars',
  );
  expect(
    'N11',
    /const noticeUserId = \$derived\(authStore\.user\?\.id \?\? null\);/.test(app),
    'App.svelte: подписка не перезапускается при смене пользователя',
  );
  for (const rel of ['features/chat/ChatScreen.svelte', 'features/chat/chatNotify.svelte.ts', APP])
    expect(
      'N11',
      !readSrc(rel, overrides).includes('raiseAvatarNotice'),
      `${rel}: карточка в чате`,
    );
  return bad;
}

const MUTANTS = [
  {
    name: 'запрос по любому сигналу без очереди',
    file: NOTICE,
    from: '    if (busy) {\n      again = true;\n      return;\n    }\n',
    to: '',
    expect: 'N1',
  },
  {
    name: 'сигнал во время запроса потерян',
    file: NOTICE,
    from: '      again = true;\n',
    to: '',
    expect: 'N1',
  },
  {
    name: 'ответ показан после остановки',
    file: NOTICE,
    from: 'if (!stopped && (',
    to: 'if ((',
    expect: 'N1',
  },
  {
    name: 'новая карточка не заменяет прежнюю',
    file: NF,
    from: '  notifyState.items = notifyState.items.filter((i) => i.key !== AVATAR_NOTICE_KEY);\n',
    to: '',
    expect: 'N2',
  },
  {
    name: 'карточка гаснет через 6 секунд',
    file: LIFE,
    from: ", 'added', 'avatar']",
    to: ", 'added']",
    expect: 'N3',
  },
  {
    name: 'вид «системные»: карточки в стопке нет',
    file: NF,
    from: "if (system) route(item, 'system');\n  route(item, 'toast');",
    to: "route(item, system ? 'system' : 'toast');",
    expect: 'N4',
  },
  {
    name: 'вид «системные»: нет системного уведомления',
    file: NF,
    from: "  if (system) route(item, 'system');\n",
    to: '',
    expect: 'N4',
  },
  {
    name: 'умолчания переписывают значок ярлыков',
    file: BRIDGE,
    from: '    if (!linkPrefs.loaded()) return;\n',
    to: '',
    expect: 'N15',
  },
  {
    name: 'без фокуса карточка из окна Link пропала',
    file: BRIDGE,
    from: "v.visible.filter((i) => i.kind === 'avatar')",
    to: '[]',
    expect: 'N4',
  },
  {
    name: 'показ при выключенных уведомлениях',
    file: NF,
    from: '  if (!prefs.enabled) return;\n  const system',
    to: '  const system',
    expect: 'N5',
  },
  {
    name: 'старая карточка всплывает после включения',
    file: BRIDGE,
    from: '    if (!p.notifEnabled) dismissNotify(AVATAR_NOTICE_KEY);\n',
    to: '',
    expect: 'N5',
  },
  {
    name: 'карточка привязана к беседе 0',
    file: NF,
    from: "  route(item, 'toast');\n",
    to: "  meta.set(item.key, { convId: 0, seq: 0, readBase: 0, ids: new Set(), reaction: false });\n  route(item, 'toast');\n",
    expect: 'N6',
  },
  {
    name: 'щелчок открывает беседу 0',
    file: BRIDGE,
    from: "  if (kind === 'avatar') return 'profile';\n",
    to: '',
    expect: 'N7',
  },
  {
    name: 'системный щелчок карточку не снимает',
    file: BRIDGE,
    from: "    if (target === 'profile') dismissNotify(p);\n",
    to: '',
    expect: 'N7',
  },
  {
    name: 'в системном заголовке имя',
    file: CARDS,
    from: "else if (it.kind === 'avatar') title = c.title;",
    to: '',
    expect: 'N8',
  },
  {
    name: 'тексты перепутаны',
    file: CARDS,
    from: "AVATAR_NOTICE_TEXT[it.avatarAction ?? 'changed']",
    to: 'AVATAR_NOTICE_TEXT.changed',
    expect: 'N2',
  },
  {
    name: 'браузер: прежний тост остался',
    file: BROWSER,
    from: '    dropToast();\n    toastId = pushToast',
    to: '    toastId = pushToast',
    expect: 'N9',
  },
  {
    name: 'браузер: тост гаснет сам',
    file: BROWSER,
    from: ', { sticky: true }',
    to: '',
    expect: 'N9',
  },
  {
    name: 'браузер: настройка не учитывается',
    file: BROWSER,
    from: '    if (!enabled) return;\n',
    to: '',
    expect: 'N5',
  },
  {
    name: 'скрытая вкладка забирает всегда',
    file: BROWSER,
    from: 'startAvatarNotice(showAvatarNotice, gate)',
    to: 'startAvatarNotice(showAvatarNotice)',
    expect: 'N13',
  },
  {
    name: 'скрытая вкладка не смотрит на настройку',
    file: BROWSER,
    from: '(enabled && canNotifyInBrowser())',
    to: 'canNotifyInBrowser()',
    expect: 'N13',
  },
  {
    name: 'скрытая вкладка не берёт и с разрешением',
    file: BROWSER,
    from: ' || (enabled && canNotifyInBrowser())',
    to: '',
    expect: 'N13',
  },
  {
    name: 'пропущенный сигнал забыт',
    file: NOTICE,
    from: 'void (missed && take())',
    to: 'undefined',
    expect: 'N13',
  },
  {
    name: 'запрос при каждом показе вкладки',
    file: NOTICE,
    from: 'void (missed && take())',
    to: 'void take()',
    expect: 'N13',
  },
  {
    name: 'Link без фокуса не показывает окно уведомлений',
    file: BRIDGE,
    from: '      clearToast();\n      showPopup(v);',
    to: '      clearToast();',
    expect: 'N14',
  },
  {
    name: 'десктоп забирает уведомление',
    file: BROWSER,
    from: 'isDesktopApp() || !userId',
    to: '!userId',
    expect: 'N10',
  },
  {
    name: 'запуск без привязки к пользователю',
    file: APP,
    from: 'untrack(() => startBrowserAvatarNotice(id))',
    to: 'undefined',
    expect: 'N11',
  },
  {
    name: 'окно уведомлений получает все версии подряд',
    file: BRIDGE,
    from: '    if (id == null) continue;\n',
    to: '    if (id == null) continue;\n    out[3] = avatarVersionOf(3) ?? "";\n',
    expect: 'N12',
  },
  {
    name: 'новая версия до окна уведомлений не доходит',
    file: BRIDGE,
    from: 'if (now !== sentPhotos) showPopup(v);',
    to: 'void now;',
    expect: 'N12',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
