#!/usr/bin/env node
// [check-chat-browser-notify] Поведенческий гейт браузерных уведомлений чата Trackly
// (фаза 51, план 21; ALR-01, ALR-02, ALR-09, ALR-10; D-14, D-15, D-16, D-26, D-27).
// Исполняет НАСТОЯЩИЕ chatNotify.svelte.ts + notifyBrowser.ts + notifier.svelte.ts +
// conversations.svelte.ts + soundPlayer.ts через _rune-harness. Заглушены: WS, host.call
// (im_sync), apiCall (link_prefs_get), systemNotify (фокус и показ), Notification, Audio,
// document, window. Имена вымышленные.
//
// Кейсы:
//   [B1]  tabTitle: 0 → «Trackly», 3 → «(3) Trackly», 150 → «(99+) Trackly»;
//   [B2]  browserNotifyAllowed: HTTP, без разрешения, вкладка в фокусе, нет API — нет; всё сразу — да;
//   [B3]  фокус = hasFocus(), не hidden: hidden=false при hasFocus()=false → уведомление браузера;
//   [B4]  сообщение при фокусе → тост и звук, Notification не вызывается;
//   [B5]  без фокуса → showSystemNotification с заголовком/телом из systemText, тост не копится;
//   [B6]  по HTTP ни одного обращения к Notification, заголовок вкладки обновляется;
//   [B7]  заглушённая беседа без упоминания — тишина; упоминание — уведомление;
//   [B8]  notifEnabled=false — ни тоста, ни уведомления, ни звука; заголовок показывает число;
//   [B9]  stopBrowserNotify возвращает исходный заголовок;
//   [B10] отказ воспроизведения звука не бросает наружу;
//   [B11] десктоп Trackly: системный канал не зависит от web-разрешения Notification (U-WR-08);
//   [B12] вкладка в фокусе на другом экране — уведомление браузера вместо невидимой стопки; уход с
//         экрана чата снимает стопку; при notifEnabled=false стопка не копится (B8) (U-WR-07).
//   [B14] смена пользователя без пересоздания оболочки (Фаза 57): просьба открыть беседу и щелчок по
//         уведомлению прежнего ничего не открывают, настройки читаются заново.
//
// Usage: node scripts/check-chat-browser-notify.mjs [--selftest]

import { gateMain, installHarness, pkgUrl, srcUrl } from './_rune-harness.mjs';

const TAG = '[check-chat-browser-notify]';
const BN = 'features/chat/chatNotify.svelte.ts';
const PREFS_FROM = '../../packages/chat/src/policies/notifyPrefs.ts';
const NB = '../../packages/chat/src/policies/notifyBrowser.ts';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
  '@trackly/transport/client': `export async function apiCall(name) {
    if (name === 'link_prefs_get') return globalThis.__h.prefsRaw;
    throw new Error('нет обработчика ' + name);
  }`,
  '$lib/platform/systemNotify': `
    export function appHasFocus() { return globalThis.__h.focus; }
    export function armPermissionPrompt() { return () => {}; }
    export function isDesktopApp() { return globalThis.__h.desktop; }
    export async function showSystemNotification(title, body, target) {
      const H = globalThis.__h;
      H.sys.push({ title, body, target });
      new globalThis.Notification(title, { body });
      return true;
    }`,
};

const conv = (id, o = {}) => ({
  id,
  kind: 'room',
  title: `Группа ${id}`,
  lastSeq: 5,
  lastRev: 5,
  lastReadSeq: 5,
  readOnly: false,
  leftSeq: null,
  unreadCount: 0,
  unreadMentionCount: 0,
  unreadReactionCount: 0,
  muted: false,
  memberNames: ['Иванов И.И.', 'Петров П.П.'],
  ...o,
});
const msg = (id, o = {}) => ({
  id,
  conversationId: 1,
  seq: id,
  rev: id,
  kind: 'text',
  authorUserId: 2,
  clientMsgId: null,
  isOwn: false,
  bodyJson: '{}',
  bodyText: `Текст ${id}`,
  createdAtUtc: 0,
  authorFullName: 'Петров П.П.',
  attention: null,
  ...o,
});

const settle = () => new Promise((r) => setTimeout(r, 25));

async function runCases(overrides) {
  const H = {
    ws: new Set(),
    resync: new Set(),
    focus: true,
    desktop: false,
    sys: [],
    notifications: [],
    audio: [],
    audioFail: false,
    prefsRaw: {},
    clock: 1_000_000,
    syncImpl: async () => ({ conversations: [] }),
  };
  globalThis.__h = H;
  // Окружение браузера (в Node его нет).
  globalThis.document = {
    title: 'Trackly',
    hidden: false,
    hasFocus: () => H.focus,
  };
  globalThis.window = {
    addEventListener() {},
    removeEventListener() {},
    location: { hash: '' },
  };
  globalThis.isSecureContext = true;
  globalThis.Notification = class {
    static permission = 'granted';
    constructor(title) {
      H.notifications.push(title);
    }
  };
  globalThis.Audio = class {
    constructor(url) {
      H.audio.push(url);
    }
    play() {
      return H.audioFail ? Promise.reject(new Error('NotAllowedError')) : Promise.resolve();
    }
  };
  // Свои часы: звук не чаще раза в 3 с, кейсы идут быстрее.
  Date.now = () => H.clock;

  installHarness({ stubs: STUBS, overrides });
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  hostMod.setChatHost({
    call: async (n, a) => {
      if (n === 'im_sync') return H.syncImpl(a);
      if (n === 'im_list') return { conversations: [] };
      if (n === 'im_reactions_unread') return { items: [] };
      throw new Error('нет обработчика ' + n);
    },
    userId: () => 1,
    now: () => 0,
  });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const cs = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const sound = await import(pkgUrl('chat', 'soundPlayer.ts'));
  const nb = await import(pkgUrl('chat', 'policies/notifyBrowser.ts'));
  const cards = await import(pkgUrl('chat', 'policies/notifyCards.ts'));
  const bridge = await import(srcUrl(BN));
  const nf = await import(pkgUrl('chat', 'stores/notifier.svelte.ts'));
  let offScreen = null;
  sound.setSoundUrls({ bright: { normal: 'n.wav', call: 'c.wav' } });

  const bad = [];
  const expect = (code, cond, m) => {
    if (!cond) bad.push(`[${code}] ${m}`);
  };
  const emit = (ev) => {
    for (const h of [...H.ws]) h(ev);
  };
  const changed = (id, rev = 99) => emit({ type: 'im_changed', conversationId: id, rev });
  const syncReply = (c, messages) => ({
    conversations: [{ conversation: c, messages, reload: false }],
  });
  const quiet = () => {
    H.sys.length = 0;
    H.notifications.length = 0;
    H.audio.length = 0;
  };

  // Чистая часть.
  expect('B1', nb.tabTitle('Trackly', 0) === 'Trackly', `0: ${nb.tabTitle('Trackly', 0)}`);
  expect('B1', nb.tabTitle('Trackly', 3) === '(3) Trackly', `3: ${nb.tabTitle('Trackly', 3)}`);
  expect(
    'B1',
    nb.tabTitle('Trackly', 150) === '(99+) Trackly',
    `150: ${nb.tabTitle('Trackly', 150)}`,
  );
  const ok = { supported: true, secure: true, permission: 'granted', focused: false };
  expect('B2', nb.browserNotifyAllowed(ok) === true, 'все условия — должно быть да');
  expect('B2', !nb.browserNotifyAllowed({ ...ok, secure: false }), 'по HTTP разрешено');
  expect('B2', !nb.browserNotifyAllowed({ ...ok, permission: 'default' }), 'без разрешения');
  expect('B2', !nb.browserNotifyAllowed({ ...ok, permission: 'denied' }), 'при отказе');
  expect('B2', !nb.browserNotifyAllowed({ ...ok, focused: true }), 'вкладка в фокусе');
  expect('B2', !nb.browserNotifyAllowed({ ...ok, supported: false }), 'нет Notification API');

  // Один прогон: перезапуск моста с нужными настройками и окружением.
  const fresh = async (list, { prefs = {}, secure = true, focus = true, screen = true } = {}) => {
    offScreen?.();
    offScreen = null;
    bridge.stopBrowserNotify();
    scoped.resetUserScoped();
    H.clock += 10_000;
    H.focus = focus;
    H.audioFail = false;
    H.prefsRaw = prefs;
    globalThis.isSecureContext = secure;
    globalThis.document.title = 'Trackly';
    globalThis.document.hidden = false;
    H.syncImpl = async () => ({ conversations: [] });
    cs.chatConversations.openId = null;
    cs.chatConversations.list = list;
    cs.chatConversations.loaded = true;
    bridge.startBrowserNotify();
    // Экран чата смонтирован: он регистрирует открытие беседы (ChatScreen.svelte).
    if (screen) offScreen = bridge.registerOpenHandler(() => {});
    await settle();
    quiet();
  };
  const newMessage = async (c = conv(1), m = msg(6)) => {
    H.syncImpl = async () => syncReply({ ...c, lastSeq: 6, lastRev: 6 }, [m]);
    changed(c.id);
    await settle();
  };
  const toasts = () => bridge.browserToast.visible.length;

  // B3: переключили приложение, вкладка видима (hidden=false), но фокуса нет.
  await fresh([conv(1), conv(2)], { focus: false });
  globalThis.document.hidden = false;
  await newMessage();
  expect(
    'B3',
    H.sys.length === 1,
    `уведомлений браузера при hidden=false и hasFocus()=false: ${H.sys.length}`,
  );
  expect('B3', toasts() === 0, `тостов без фокуса: ${toasts()}`);

  // B4: в фокусе — тост и звук, без Notification.
  await fresh([conv(1), conv(2)], { focus: true });
  await newMessage();
  expect('B4', toasts() === 1, `тостов в фокусе: ${toasts()}`);
  expect('B4', H.audio.length === 1 && H.audio[0] === 'n.wav', `звук: ${H.audio}`);
  expect('B4', H.notifications.length === 0 && H.sys.length === 0, 'в фокусе вызван Notification');

  // B5: без фокуса — уведомление с текстом из systemText, тост не копится.
  await fresh([conv(1), conv(2)], { focus: false });
  await newMessage();
  const sysItem = H.sys[0];
  const expectText = cards.systemText({
    key: 'k',
    kind: 'message',
    convId: 1,
    convTitle: 'Группа 1',
    convKind: 'room',
    authorName: 'Петров П.П.',
    text: 'Текст 6',
    count: 1,
  });
  expect('B5', H.sys.length === 1, `уведомлений: ${H.sys.length}`);
  expect('B5', sysItem?.title === expectText.title, `заголовок: ${sysItem?.title}`);
  expect('B5', /Текст 6/.test(sysItem?.body ?? ''), `тело: ${sysItem?.body}`);
  expect('B5', toasts() === 0, `тост накопился без фокуса: ${toasts()}`);
  expect('B5', sysItem?.target?.href === '#/chat', `ссылка: ${sysItem?.target?.href}`);
  // Щелчок открывает беседу: через зарегистрированный экран чата.
  const opened = [];
  const off = bridge.registerOpenHandler((id) => opened.push(id));
  sysItem?.target?.activate();
  expect('B5', opened[0] === 1, `щелчок открыл беседу: ${opened}`);
  off();

  // B6: по HTTP ни одного Notification, заголовок обновляется.
  await fresh([conv(1, { unreadCount: 1 }), conv(2)], { focus: false, secure: false });
  expect(
    'B6',
    globalThis.document.title === '(1) Trackly',
    `заголовок: ${globalThis.document.title}`,
  );
  await newMessage(conv(1, { unreadCount: 2 }));
  expect('B6', H.notifications.length === 0 && H.sys.length === 0, 'по HTTP вызван Notification');
  await fresh(
    [conv(1, { unreadCount: 1 }), conv(2, { unreadCount: 4 }), conv(3, { unreadCount: 1 })],
    {
      focus: false,
    },
  );
  expect(
    'B6',
    globalThis.document.title === '(3) Trackly',
    `3 беседы: ${globalThis.document.title}`,
  );

  // B7: заглушённая беседа.
  await fresh([conv(1, { muted: true }), conv(2)], { focus: false });
  await newMessage(conv(1, { muted: true }));
  expect(
    'B7',
    H.sys.length === 0 && toasts() === 0 && H.audio.length === 0,
    'заглушённая дала сигнал',
  );
  await fresh([conv(1, { muted: true }), conv(2)], { focus: false });
  await newMessage(conv(1, { muted: true }), msg(6, { attention: 'mention', attentionRev: 6 }));
  expect('B7', H.sys.length === 1, `упоминание в заглушённой: ${H.sys.length}`);

  // B8: уведомления выключены — тишина, но число в заголовке.
  await fresh([conv(1, { unreadCount: 1 }), conv(2)], {
    focus: true,
    prefs: { notifEnabled: false },
  });
  await newMessage(conv(1, { unreadCount: 2 }));
  expect('B8', toasts() === 0, `тост при notifEnabled=false: ${toasts()}`);
  expect(
    'B8',
    nf.getNotifyStack().length === 0,
    `стопка копится при notifEnabled=false: ${nf.getNotifyStack().length}`,
  );
  expect('B8', H.audio.length === 0, `звук при notifEnabled=false: ${H.audio}`);
  expect(
    'B8',
    globalThis.document.title === '(1) Trackly',
    `заголовок: ${globalThis.document.title}`,
  );
  await fresh([conv(1), conv(2)], { focus: false, prefs: { notifEnabled: false } });
  await newMessage();
  expect(
    'B8',
    H.sys.length === 0 && H.notifications.length === 0,
    'уведомление при notifEnabled=false',
  );

  // B13: раздел «Чат» слушает свою группу поводов, а не группу «Заявки» (Фаза 57, D-18, D-21).
  await fresh([conv(1), conv(2)], { prefs: { notifChatMessages: false } });
  await newMessage();
  expect('B13', toasts() === 0, `сообщения чата выключены: ${toasts()}`);
  await fresh([conv(1), conv(2)], { prefs: { notifReqMessages: false } });
  await newMessage();
  expect('B13', toasts() === 1, `сообщения заявок выключены: ${toasts()}`);

  // B10: звук отклонён браузером — без исключения и без тоста ошибки.
  await fresh([conv(1), conv(2)], { focus: true });
  H.audioFail = true;
  let threw = false;
  try {
    await newMessage();
  } catch {
    threw = true;
  }
  expect('B10', !threw, 'отказ воспроизведения звука выбросил исключение');
  expect('B10', toasts() === 1, `тост не показан при отказе звука: ${toasts()}`);

  // B12: вкладка в фокусе, но открыт другой экран (нет NotifyToastHost) — уведомление браузера,
  // а не невидимая стопка; уход с экрана чата снимает стопку (U-WR-07).
  await fresh([conv(1), conv(2)], { focus: true, screen: false });
  await newMessage();
  expect(
    'B12',
    nf.getNotifyStack().length === 0,
    `стопка без экрана чата: ${nf.getNotifyStack().length}`,
  );
  expect('B12', H.sys.length === 1, `уведомление вне экрана чата: ${H.sys.length}`);
  await fresh([conv(1), conv(2)], { focus: true });
  await newMessage();
  expect('B12', toasts() === 1, `тост на экране чата: ${toasts()}`);
  offScreen?.();
  offScreen = null;
  expect(
    'B12',
    nf.getNotifyStack().length === 0 && toasts() === 0,
    `уход с экрана чата не снял стопку: ${nf.getNotifyStack().length}`,
  );

  // B11: десктоп Trackly (Tauri): Notification.permission в WebView2 = default, в WKWebView API нет —
  // системный канал всё равно идёт в showSystemNotification (разрешение плагина) (U-WR-08).
  await fresh([conv(1), conv(2)], { focus: false, secure: false });
  H.desktop = true;
  const perm = globalThis.Notification.permission;
  globalThis.Notification.permission = 'default';
  await newMessage();
  expect('B11', H.sys.length === 1, `десктоп без web-разрешения: уведомлений ${H.sys.length}`);
  globalThis.Notification.permission = perm;
  H.desktop = false;

  // B14: мост не перезапускается, сменился только пользователь.
  await fresh([conv(1), conv(2)], { focus: false, screen: false });
  await newMessage();
  expect('B14', H.sys.length === 1, `стенд: уведомлений ${H.sys.length}`);
  const speaks = () =>
    nf.decideRequest({ event: 'message', attention: null, muted: false, open: false })?.show;
  expect('B14', speaks() === true, 'стенд: уведомления первого выключены');
  bridge.requestOpenConversation(1);
  H.prefsRaw = { notifEnabled: false };
  scoped.resetUserScoped();
  await settle();
  const openedNext = [];
  const offNext = bridge.registerOpenHandler((id) => openedNext.push(id));
  expect('B14', openedNext.length === 0, `открыта беседа прежнего: ${openedNext}`);
  expect('B14', speaks() === false, 'настройки прежнего остались следующему');
  H.sys[0]?.target.activate();
  expect('B14', openedNext.length === 0, `щелчок по уведомлению прежнего: ${openedNext}`);
  offNext();

  // B9: остановка возвращает заголовок.
  await fresh([conv(1, { unreadCount: 1 }), conv(2)], { focus: true });
  expect(
    'B9',
    globalThis.document.title === '(1) Trackly',
    `до остановки: ${globalThis.document.title}`,
  );
  bridge.stopBrowserNotify();
  expect(
    'B9',
    globalThis.document.title === 'Trackly',
    `после остановки: ${globalThis.document.title}`,
  );
  expect('B9', toasts() === 0, 'тосты остались после остановки');

  return bad;
}

const MUTANTS = [
  {
    name: 'просьба открыть беседу достаётся следующему',
    file: BN,
    from: '  userEpoch += 1;\n  pendingOpen = null;',
    to: '  userEpoch += 1;',
    expect: 'B14',
  },
  {
    name: 'щелчок по уведомлению прежнего пользователя',
    file: BN,
    from: ' && epoch === userEpoch',
    to: '',
    expect: 'B14',
  },
  {
    name: 'настройки прежнего пользователя',
    file: BN,
    from: '      prefs = DEFAULT_PREFS;\n      if (getChatHost().userId() !== null) void loadPrefs();\n',
    to: '',
    expect: 'B14',
  },
  {
    name: 'фокус читается по document.hidden',
    file: BN,
    from: 'windowFocused: () => chatScreenFocused(),',
    to: 'windowFocused: () => !document.hidden,',
    expect: 'B3',
  },
  {
    name: 'допуск без проверки безопасного контекста',
    file: NB,
    from: '  if (!env.secure) return false;\n',
    to: '',
    expect: 'B6',
  },
  {
    name: 'допуск без проверки разрешения',
    file: NB,
    from: "  if (env.permission !== 'granted') return false;\n",
    to: '',
    expect: 'B2',
  },
  {
    name: 'допуск при вкладке в фокусе',
    file: NB,
    from: '  return env.focused === false;',
    to: '  return true;',
    expect: 'B2',
  },
  {
    name: 'заголовок без потолка 99+',
    file: NB,
    from: 'convs > TAB_COUNT_CAP ?',
    to: 'false ?',
    expect: 'B1',
  },
  {
    name: 'мост не проверяет допуск браузера',
    file: BN,
    from: '          !isDesktopApp() &&\n          !browserNotifyAllowed({ ...browserEnv(), focused: chatScreenFocused() })\n',
    to: '          false\n',
    expect: 'B6',
  },
  {
    name: 'проверка notifEnabled звука переставлена после вызова',
    equivalent: true,
    reason: 'второй слой: уведомитель с enabled=false звука не заказывает (U-WR-07)',
    file: BN,
    edits: [
      ['        // [B-ENABLED-SOUND]\n        if (!prefs.notifEnabled) return;\n', ''],
      [
        'void playNotifySound(kind, { enabled: prefs.notifSound, set: prefs.notifSoundSet }).catch(\n          () => {},\n        );',
        'void playNotifySound(kind, { enabled: prefs.notifSound, set: prefs.notifSoundSet }).catch(\n          () => {},\n        );\n        if (!prefs.notifEnabled) return;',
      ],
    ],
    expect: 'B8',
  },
  {
    name: 'проверка notifEnabled снята у системного уведомления',
    equivalent: true,
    reason: 'второй слой: уведомитель с enabled=false системное не заказывает (U-WR-07)',
    file: BN,
    from: '        // [B-ENABLED-SYSTEM]\n        if (!prefs.notifEnabled) return;\n',
    to: '',
    expect: 'B8',
  },
  {
    name: 'тост показывается при выключенных уведомлениях',
    equivalent: true,
    reason: 'второй слой: уведомитель с enabled=false стопку не копит (U-WR-07)',
    file: BN,
    from: 'if (!v || !prefs.notifEnabled || v.visible.length === 0) {',
    to: 'if (!v || v.visible.length === 0) {',
    expect: 'B8',
  },
  {
    name: 'заголовок вкладки не возвращается при остановке',
    file: BN,
    from: "    if (typeof document !== 'undefined') document.title = baseTitle;\n  };",
    to: '  };',
    expect: 'B9',
  },
  {
    name: 'уведомитель копит стопку при выключенных уведомлениях (U-WR-07)',
    file: PREFS_FROM,
    from: 'enabled: p.notifEnabled',
    to: 'enabled: true',
    expect: 'B8',
  },
  {
    name: 'чат берёт группу «Заявки»',
    file: '../../packages/chat/src/stores/notifier.svelte.ts',
    from: "scope: 'chat'",
    to: "scope: 'request'",
    expect: 'B13',
  },
  {
    name: 'тост без экрана чата (U-WR-07)',
    file: BN,
    from: '  return appHasFocus() && openHandler !== null;',
    to: '  return appHasFocus();',
    expect: 'B12',
  },
  {
    name: 'уход с экрана чата не снимает стопку',
    file: BN,
    from: '    for (const it of getNotifyStack()) dismissNotify(it.key);\n',
    to: '',
    expect: 'B12',
  },
  {
    name: 'десктоп ждёт web-разрешения Notification (U-WR-08)',
    file: BN,
    from: '          !isDesktopApp() &&\n',
    to: '',
    expect: 'B11',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
