#!/usr/bin/env node
// [check-request-notify] Уведомления о чате заявки (Фаза 56, план 27; D-10, D-11, D-27,
// T-56-27-01..03).
//
// Исполняет НАСТОЯЩИЕ chatNotifications, requestNotifyText, toast, политику и проигрыватель
// пакета чата. Заглушены сокет, apiCall, вход, роутер, systemNotify и звук браузера. Сервер -
// маленькая модель беседы: общий счётчик `rev`, курсор прочтения, реакции.
//
//   [T1] шесть текстов UI-SPEC §9.2, вложения, обрезка, заголовок и тело уведомления ОС;
//   [T2] «N новых сообщения»: второе сообщение заменяет тост, склонение, новая серия после закрытия;
//   [N1] своё сообщение молчит; чужое - один info-тост со ссылкой на чат, запрос с курсором rev - 1;
//   [N2] заглушено: обычное и реакция молчат, упоминание, ответ и правка с упоминанием показаны;
//        соседняя заявка не заглушена;
//   [N3] чат открыт: окно активно - тихо, не активно - показ; открытие и возврат фокуса снимают тост;
//   [N4] вне фокуса - ещё и уведомление ОС, переход ведёт в чат заявки;
//   [N5] настройки: выключено, без звука, поводы группы «Заявки» по одному, скрывать через 6 секунд;
//        решение их ждёт; выбор, сделанный в Link, доходит сигналом (Фаза 57, D-21);
//   [N6] незакрытых тостов не больше трёх;
//   [N7] снятие тоста одной заявки не трогает другую, неизвестная заявка - не ошибка;
//   [N9] смена статуса, вложения и набор текста уведомлений не дают;
//   [R1] прочитано на другом ПК - снят; прочитана часть - счётчик меньше; чужое прочтение не снимает;
//   [R2] удалено - снят, а из серии уходит одно сообщение; удалена заявка или пропал доступ - снят;
//   [R3] правка меняет текст без нового тоста и звука; с новым упоминанием - новый тост;
//   [R4] ответ im_sync, пришедший после прочтения, тоста не создаёт;
//   [R5] снятая и просмотренная реакция уносит тост; прежние непрочитанные реакции молчат;
//   [M1] объединение не уведомляет заново ни в цели, ни в источнике;
//   [E1] сбой, чужая форма ответа - ни тоста, ни ошибки, очередь идёт дальше; порядок ответов;
//   [E2] смена пользователя: ответ прежнего не показан; остановка снимает подписки; ресинк тихий.
// Ограничение: вид тоста и уведомление ОС проверяются в приложении.
//
// Usage: node scripts/check-request-notify.mjs [--selftest]

import { gateMain, installHarness, pkgUrl, srcUrl } from './_rune-harness.mjs';

const TAG = '[check-request-notify]';
const DIR = 'features/requests/chat/';
const CN = DIR + 'chatNotifications.svelte.ts';
const TEXT = '../../packages/requests/src/chat/requestNotifyText.ts';
const RULES = '../../packages/requests/src/notify/messages.ts';
const PREFS_FROM = '../../packages/chat/src/policies/notifyPrefs.ts';
const POLICY = '../../packages/chat/src/policies/notifyPolicy.ts';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
  '@trackly/transport/client': `export const apiCall = (n, a) => globalThis.__h.call(n, a);`,
  '$lib/stores/auth.svelte': `export const authStore = globalThis.__h.auth;`,
  '$lib/platform/systemNotify': `
    export const appHasFocus = () => globalThis.__h.focus;
    export const armPermissionPrompt = () => () => {};
    export const showSystemNotification = async (title, body, target) => { globalThis.__h.sys.push({ title, body, target }); };`,
  'svelte-spa-router': `export const push = async (p) => void globalThis.__h.pushed.push(p);`,
};

const ME = 1;
const PETROV = 2;
const SIDOROVA = 3;
const NAMES = { 1: 'Иванов И.И.', 2: 'Петров П.П.', 3: 'Сидорова А.А.' };
const A = 23;
const B = 24;
const convId = (requestId) => 700 + requestId;
const PREFS = {
  notifEnabled: true,
  notifKind: 'own',
  notifMode: 'sticky',
  notifSound: true,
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
};
const deferred = () => {
  const d = {};
  d.promise = new Promise((res, rej) => Object.assign(d, { res, rej }));
  d.promise.catch(() => {});
  return d;
};

async function runCases(overrides) {
  const H = {
    ws: new Set(),
    resync: new Set(),
    auth: { user: null },
    focus: true,
    sys: [],
    pushed: [],
    played: [],
    calls: [],
    on: {},
    convs: new Map(),
    reactions: [],
    prefs: PREFS,
    call: async (n, a) => {
      H.calls.push({ n, a });
      if (H.on[n]) return H.on[n](a);
      if (n === 'im_sync') return syncOf(a);
      if (n === 'im_reactions_unread')
        return { items: H.reactions.filter((r) => r.conversationId === a.conversationId) };
      if (n === 'link_prefs_get') return H.prefs;
      if (n === 'request_chat_unread')
        return { migrated: true, items: [{ requestId: A, count: 4 }], mutedRequestIds: [] };
      return {};
    },
  };
  globalThis.__h = H;
  globalThis.Audio = class {
    constructor(url) {
      this.url = url;
    }
    async play() {
      H.played.push(this.url);
    }
  };
  function syncOf(a) {
    const { conversationId, rev } = a.cursors[0];
    const c = H.convs.get(conversationId);
    if (!c || c.denied) return { conversations: [] };
    const messages = c.messages.filter((m) => m.rev > rev).map((m) => ({ ...m }));
    const conversation = {
      id: conversationId,
      kind: 'request',
      lastSeq: c.last,
      lastReadSeq: c.read,
      muted: c.muted,
      readOnly: c.readOnly,
    };
    return { conversations: [{ conversation, messages, reload: false }] };
  }

  installHarness({ stubs: STUBS, overrides });
  const toast = await import(pkgUrl('kit', 'stores/toast.svelte.ts'));
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const { chatRead } = await import(pkgUrl('chat', 'stores/readTracker.svelte.ts'));
  const { startChatConversations } = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const sound = await import(pkgUrl('chat', 'soundPlayer.ts'));
  sound.setSoundUrls({ bright: { normal: 'normal', call: 'call' } });
  const { flushSync } = await import('svelte');
  const cn = await import(srcUrl(CN));
  (await import(srcUrl('features/requests/requestsHost.ts'))).installRequestsHost();

  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const settle = async () => {
    for (let i = 0; i < 4; i++) await new Promise((r) => setTimeout(r, 0));
    flushSync();
  };
  const toasts = () => toast.toastStore.items;
  const texts = () => toasts().map((t) => t.message);
  const send = (ev) => {
    for (const h of [...H.ws]) h(ev);
  };
  const emit = async (ev) => {
    send(ev);
    await settle();
  };
  const resync = async () => {
    for (const h of [...H.resync]) h();
    await settle();
  };
  const who = { requestedByUserId: ME, participantUserIds: [] };
  const conv = (id) => {
    const key = convId(id);
    if (!H.convs.has(key))
      H.convs.set(key, { last: 0, read: 0, muted: false, readOnly: false, messages: [] });
    return H.convs.get(key);
  };
  const changed = (id, rev, actorUserId) => ({
    type: 'request_chat_changed',
    requestId: id,
    conversationId: convId(id),
    rev,
    actorUserId,
    ...who,
  });
  const state = (id, scope, userId = null) => ({
    type: 'request_chat_state',
    requestId: id,
    conversationId: convId(id),
    scope,
    userId,
    ...who,
  });
  let nextId = 100;
  /** Сообщение на сервере; возвращает его и событие. */
  const add = (id, bodyText, extra = {}) => {
    const c = conv(id);
    const seq = ++c.last;
    const authorUserId = extra.authorUserId ?? PETROV;
    const m = {
      id: ++nextId,
      conversationId: convId(id),
      seq,
      rev: seq,
      kind: 'text',
      authorUserId,
      authorFullName: NAMES[authorUserId],
      isOwn: authorUserId === ME,
      bodyJson: '{}',
      bodyText,
      attachments: [],
      attention: null,
      attentionRev: extra.attention ? seq : null,
      ...extra,
    };
    c.messages.push(m);
    return { m, ev: changed(id, seq, authorUserId) };
  };
  const post = async (id, bodyText, extra) => {
    const { m, ev } = add(id, bodyText, extra);
    await emit(ev);
    return m;
  };
  const change = async (id, m, patch, actor = PETROV) => {
    m.rev = ++conv(id).last;
    Object.assign(m, patch);
    if (patch.attention) m.attentionRev = m.rev;
    await emit(changed(id, m.rev, actor));
  };
  const read = async (id, seq, userId = null) => {
    conv(id).read = seq;
    await emit(state(id, 'read', userId));
  };
  const react = async (id, m, emoji, by = PETROV) => {
    H.reactions.push({
      messageId: m.id,
      conversationId: convId(id),
      seq: m.seq,
      reactorUserId: by,
      reactorFullName: NAMES[by],
      emoji,
      messagePreview: m.bodyText,
    });
    m.rev = ++conv(id).last;
    send(changed(id, m.rev, by));
    await emit(state(id, 'reaction', ME));
  };

  let stop = () => {};
  const start = async () => {
    stop = cn.startChatRealtime();
    await settle();
  };
  // Звук не чаще раза в 3 секунды: каждый кейс начинается позже прежнего.
  const realNow = Date.now;
  let shift = 0;
  Date.now = () => realNow() + shift;
  const guard = async (code, f) => {
    try {
      stop();
      scoped.resetUserScoped();
      toast.clearToasts();
      shift += 60_000;
      Object.assign(H, { focus: true, on: {}, reactions: [], prefs: PREFS });
      Object.assign(H, { sys: [], pushed: [], played: [] });
      H.convs.clear();
      Object.assign(chatRead, { conversationId: null, foreground: false });
      H.auth.user = { id: ME, role: 'manager' };
      await start();
      H.calls = [];
      await f();
    } catch (e) {
      bad.push(`[${code}] кейс бросил ${e && e.stack ? e.stack : e}`);
    }
  };

  await guard('T1', async () => {
    const own = () => add(A, 'Своё', { authorUserId: ME }).m;
    const long = 'д'.repeat(200);
    const cut = `${'д'.repeat(160)}…`;
    const file = (name, mime) => ({ attachments: [{ id: 1, name, mime }] });
    for (const [name, act, want] of [
      ['сообщение', () => post(A, 'Привет'), 'Петров П.П.: Привет'],
      [
        'упоминание',
        () => post(A, 'Гляньте', { attention: 'mention' }),
        'Упоминание · Петров П.П.: Гляньте',
      ],
      ['все', () => post(A, 'Всем', { attention: 'all' }), 'Упоминание · Петров П.П.: Всем'],
      [
        'ответ',
        () => post(A, 'Да', { attention: 'reply' }),
        'Ответ на ваше сообщение · Петров П.П.: Да',
      ],
      [
        'упоминание при правке',
        async () => {
          const m = await post(A, 'Было');
          await change(A, m, { bodyText: 'Стало', attention: 'mention' });
        },
        'Упоминание · сообщение изменено · Петров П.П.: Стало',
      ],
      [
        'реакция',
        () => react(A, own(), '👍'),
        'Реакция на ваше сообщение · Петров П.П.: 👍 на «Своё»',
      ],
      ['длинное', () => post(A, long), `Петров П.П.: ${cut}`],
      [
        'реакция на длинное',
        () => react(A, add(A, long, { authorUserId: ME }).m, '👍'),
        `Реакция на ваше сообщение · Петров П.П.: 👍 на «${cut}»`,
      ],
      ['картинка', () => post(A, '', file('a.png', 'image/png')), 'Петров П.П.: Изображение'],
      [
        'файл',
        () => post(A, '', file('смета.pdf', 'application/pdf')),
        'Петров П.П.: Файл: смета.pdf',
      ],
      ['без имени', () => post(A, 'Кто', { authorFullName: null }), 'Участник: Кто'],
      ['разметка', () => post(A, '<b>x</b>'), 'Петров П.П.: <b>x</b>'],
    ]) {
      cn.dismissChatToast(A);
      H.focus = false;
      H.sys = [];
      await act();
      eq('T1', name, texts(), [`Заявка №23 · ${want}`]);
      const os = H.sys.at(-1);
      eq('T1', `${name}: ОС`, [os?.title, os?.body], ['Заявка №23', want]);
    }
  });

  await guard('T2', async () => {
    const first = await post(A, 'Раз');
    eq('T2', 'одно', texts(), ['Заявка №23 · Петров П.П.: Раз']);
    await post(A, 'Два', { authorUserId: SIDOROVA });
    eq('T2', 'два', texts(), ['Заявка №23 · 2 новых сообщения · Сидорова А.А.: Два']);
    for (let i = 3; i <= 5; i++) await post(A, `№${i}`);
    eq('T2', 'пять', texts(), ['Заявка №23 · 5 новых сообщений · Петров П.П.: №5']);
    await post(B, 'Другая');
    eq('T2', 'по одному на заявку', texts().length, 2);
    await post(A, 'Вам', { attention: 'reply' });
    eq('T2', 'ответ заменяет серию', texts(), [
      'Заявка №24 · Петров П.П.: Другая',
      'Заявка №23 · Ответ на ваше сообщение · Петров П.П.: Вам',
    ]);
    await post(A, 'Обычное');
    toast.clearToasts();
    await post(A, 'Снова');
    eq('T2', 'после закрытия серия новая', texts(), ['Заявка №23 · Петров П.П.: Снова']);
    eq('T2', 'сообщение на месте', first.seq, 1);
  });

  await guard('N1', async () => {
    await post(A, 'Своё', { authorUserId: ME });
    eq('N1', 'своё', [texts(), H.sys, H.played], [[], [], []]);
    await post(A, 'Чужое');
    const [t] = toasts();
    eq('N1', 'чужое', [toasts().length, t?.kind, t?.link?.label], [1, 'info', 'Открыть чат']);
    if (!/^#\/requests\?id=23&tab=chat&n=/.test(t?.link?.href ?? ''))
      bad.push(`[N1] ссылка: ${t?.link?.href}`);
    eq('N1', 'в фокусе уведомления ОС нет', H.sys, []);
    eq('N1', 'запрос', H.calls.filter((c) => c.n === 'im_sync').at(-1).a, {
      cursors: [{ conversationId: convId(A), rev: 1 }],
      conversationIds: [convId(A)],
    });
    H.auth.user = null;
    H.calls = [];
    await post(A, 'Без входа');
    eq('N1', 'без входа', H.calls, []);
  });

  await guard('N2', async () => {
    conv(A).muted = true;
    const m = await post(A, 'Обычное');
    eq('N2', 'обычное', [texts(), H.played], [[], []]);
    await post(B, 'Соседняя');
    eq('N2', 'соседняя заявка', texts(), ['Заявка №24 · Петров П.П.: Соседняя']);
    cn.dismissChatToast(B);
    await react(A, add(A, 'Своё', { authorUserId: ME }).m, '👍');
    eq('N2', 'реакция', texts(), []);
    await change(A, m, { attention: 'mention' });
    eq('N2', 'правка с упоминанием', texts().length, 1);
    for (const attention of ['mention', 'reply', 'all']) {
      cn.dismissChatToast(A);
      await post(A, 'Вам', { attention });
      eq('N2', attention, texts().length, 1);
    }
  });

  await guard('N3', async () => {
    Object.assign(chatRead, { conversationId: convId(A), foreground: true });
    await post(A, 'На экране');
    await post(A, 'Вам', { attention: 'mention' });
    eq('N3', 'открыт и активен', [texts(), H.played], [[], []]);
    await post(B, 'Другая заявка');
    eq('N3', 'другая заявка', texts(), ['Заявка №24 · Петров П.П.: Другая заявка']);
    chatRead.foreground = false;
    H.focus = false;
    await post(A, 'В фоне');
    eq('N3', 'окно не активно', [texts().length, H.sys.length], [2, 1]);
    chatRead.foreground = true;
    await settle();
    eq('N3', 'возврат фокуса', texts(), ['Заявка №24 · Петров П.П.: Другая заявка']);
    chatRead.conversationId = convId(B);
    await settle();
    eq('N3', 'открыта другая заявка', texts(), []);
  });

  await guard('N4', async () => {
    H.focus = false;
    await post(A, 'Привет');
    eq('N4', 'оба канала', [texts().length, H.sys.length], [1, 1]);
    const target = H.sys[0]?.target;
    eq('N4', 'подпись', target?.label, 'Открыть заявку №23');
    target?.activate();
    for (const href of [target?.href, H.pushed[0]])
      if (!/^#\/requests\?id=23&tab=chat&n=/.test(href ?? '')) bad.push(`[N4] переход: ${href}`);
  });

  await guard('N5', async () => {
    const set = async (patch) => {
      H.prefs = { ...PREFS, ...patch };
      await resync();
      toast.clearToasts();
      H.played = [];
      shift += 60_000;
    };
    await set({});
    await post(A, 'Раз');
    eq('N5', 'звук', H.played, ['normal']);
    eq('N5', 'висит до закрытия', toasts()[0]?.sticky, true);
    shift += 60_000;
    await post(A, 'Вам', { attention: 'mention' });
    eq('N5', 'звук упоминания', H.played, ['normal', 'call']);
    await set({ notifSound: false });
    await post(A, 'Два');
    eq('N5', 'без звука', [texts().length, H.played], [1, []]);
    await set({ notifMode: 'timed' });
    await post(A, 'Три');
    eq('N5', 'скрывается', toasts()[0]?.sticky, false);
    await post(A, 'Вам', { attention: 'mention' });
    eq('N5', 'упоминание висит', toasts()[0]?.sticky, true);
    await set({ notifReqReactions: false });
    await react(A, add(A, 'Своё', { authorUserId: ME }).m, '👍');
    eq('N5', 'без реакций', texts(), []);
    // Поводы гаснут по одному; группа «Чат» заявок не касается (D-18, D-21).
    await set({ notifReqMentions: false });
    await post(A, 'Вам', { attention: 'mention' });
    eq(
      'N5',
      'упоминание как обычное сообщение',
      [texts(), H.played],
      [['Заявка №23 · Петров П.П.: Вам'], ['normal']],
    );
    conv(A).muted = true;
    toast.clearToasts();
    await post(A, 'Вам', { attention: 'reply' });
    eq('N5', 'и подчиняется заглушению', texts(), []);
    conv(A).muted = false;
    await set({ notifReqMessages: false });
    await post(A, 'Пять');
    eq('N5', 'без сообщений', texts(), []);
    await post(A, 'Вам', { attention: 'reply' });
    eq('N5', 'ответ без сообщений', texts().length, 1);
    await set({ notifChatMessages: false, notifChatMentions: false, notifChatReactions: false });
    await post(A, 'Шесть');
    eq('N5', 'группа «Чат» не при чём', texts().length, 1);
    await set({ notifReqNew: false, notifReqStatus: false, notifReqOther: false });
    await post(A, 'Семь');
    eq('N5', 'поводы событий не при чём', texts().length, 1);
    await set({ notifEnabled: false });
    H.focus = false;
    H.sys = [];
    await post(A, 'Четыре');
    await post(A, 'Вам', { attention: 'mention' });
    eq('N5', 'выключено', [texts(), H.sys, H.played], [[], [], []]);
    // Выбор сделан в Link: приходит сигнал, связь не рвалась.
    await set({});
    const stopList = startChatConversations();
    H.prefs = { ...PREFS, notifReqMessages: false };
    await emit({ type: 'im_state_changed', conversationId: null, scope: 'prefs' });
    await post(A, 'Восемь');
    stopList();
    eq('N5', 'сигнал о настройках', texts(), []);
    // Событие пришло раньше настроек.
    await set({});
    const late = deferred();
    H.on.link_prefs_get = () => late.promise;
    await set({});
    await post(A, 'Рано');
    eq('N5', 'ждёт настройки', texts(), []);
    late.res({ ...PREFS, notifEnabled: false });
    await settle();
    eq('N5', 'настройки пришли', texts(), []);
  });

  await guard('N6', async () => {
    for (let id = 31; id <= 35; id++) await post(id, 'Привет');
    eq(
      'N6',
      'последние три',
      texts(),
      [33, 34, 35].map((id) => `Заявка №${id} · Петров П.П.: Привет`),
    );
  });

  await guard('N7', async () => {
    await post(A, 'Раз');
    await post(B, 'Другая');
    cn.dismissChatToast(999);
    eq('N7', 'неизвестная заявка', texts().length, 2);
    cn.dismissChatToast(A);
    eq('N7', 'только своя', texts(), ['Заявка №24 · Петров П.П.: Другая']);
    await post(A, 'Два');
    eq('N7', 'новое после снятия', texts().at(-1), 'Заявка №23 · Петров П.П.: Два');
  });

  await guard('N9', async () => {
    H.focus = false;
    const other = { requestId: A, conversationId: convId(A), ...who };
    await emit({ type: 'request_status_changed', newStatus: 'completed', ...other });
    await emit({ type: 'attachments_changed', parentKind: 'request', parentId: A, ...who });
    await emit({ type: 'request_chat_typing', userId: PETROV, state: 'typing', ...other });
    for (const scope of ['draft', 'mute', 'events', 'read']) await emit(state(A, scope));
    eq('N9', 'не сообщения', [texts(), H.sys, H.played], [[], [], []]);
  });

  await guard('R1', async () => {
    await post(A, 'Раз');
    await post(A, 'Два');
    await post(B, 'Другая');
    await emit(state(A, 'read'));
    eq('R1', 'прочитал другой', texts().length, 2);
    await read(A, 1);
    eq('R1', 'прочитана часть', texts(), [
      'Заявка №23 · Петров П.П.: Два',
      'Заявка №24 · Петров П.П.: Другая',
    ]);
    await read(A, 2);
    eq('R1', 'прочитано', texts(), ['Заявка №24 · Петров П.П.: Другая']);
    // Упоминание правкой прочитанного сообщения: курсор уже дальше.
    const m = conv(A).messages[0];
    await change(A, m, { attention: 'mention', mentionUnseen: true });
    await emit(state(A, 'read', SIDOROVA));
    eq('R1', 'упоминание не просмотрено', texts().length, 2);
    m.mentionUnseen = false;
    await emit(state(A, 'read', ME));
    eq('R1', 'упоминание просмотрено', texts(), ['Заявка №24 · Петров П.П.: Другая']);
    // Без тоста чужое прочтение ничего не спрашивает.
    H.calls = [];
    await emit(state(A, 'read'));
    eq('R1', 'лишний запрос', H.calls, []);
    // Связь пропадала: прочитанное за это время снимает ресинк.
    conv(B).read = 1;
    await resync();
    eq('R1', 'после обрыва', texts(), []);
  });

  await guard('R2', async () => {
    const a = await post(A, 'Раз');
    const b = await post(A, 'Два');
    await change(A, b, { deleted: true, bodyText: '' });
    eq('R2', 'из серии', texts(), ['Заявка №23 · Петров П.П.: Раз']);
    await change(A, a, { deleted: true, purged: true, bodyText: '' }, ME);
    eq('R2', 'последнее', texts(), []);
    await post(A, 'Ещё');
    await emit({ type: 'request_removed', requestId: A, ...who });
    eq('R2', 'заявка удалена', texts(), []);
    await post(A, 'Ещё');
    conv(A).denied = true;
    await emit({ type: 'access_changed', userId: ME });
    eq('R2', 'доступ пропал', texts(), []);
    await post(A, 'Чужое');
    eq('R2', 'без доступа', [texts(), H.sys], [[], []]);
  });

  await guard('R3', async () => {
    const m = await post(A, 'Было');
    const [before] = toasts();
    H.played = [];
    shift += 60_000;
    await change(A, m, { bodyText: 'Стало' });
    eq('R3', 'текст', texts(), ['Заявка №23 · Петров П.П.: Стало']);
    eq('R3', 'тост тот же, звука нет', [toasts()[0]?.id === before.id, H.played], [true, []]);
    await change(A, m, { bodyText: 'Вам', attention: 'mention' });
    eq('R3', 'упоминание', texts(), [
      'Заявка №23 · Упоминание · сообщение изменено · Петров П.П.: Вам',
    ]);
    eq('R3', 'новый тост и звук', [toasts()[0]?.id === before.id, H.played], [false, ['call']]);
    // Следующая правка того же сообщения: упоминание уже не новое.
    toast.clearToasts();
    await change(A, m, { bodyText: 'Ещё' });
    eq('R3', 'упоминание прежнее', texts(), []);
  });

  await guard('R4', async () => {
    const slow = deferred();
    let first = true;
    H.on.im_sync = async (a) => {
      const res = syncOf(a);
      if (first) {
        first = false;
        await slow.promise;
      }
      return res;
    };
    await post(A, 'Привет');
    await read(A, 1);
    slow.res();
    await settle();
    eq('R4', 'прочитано раньше ответа', [texts(), H.played], [[], []]);
    // Проверка прочтения ещё идёт: решение её ждёт.
    const check = deferred();
    const answer = deferred();
    let n = 0;
    H.on.im_sync = async (a) => {
      const res = syncOf(a);
      await (++n === 1 ? answer : check).promise;
      return res;
    };
    send(add(A, 'Второе').ev);
    await settle();
    conv(A).read = 2;
    send(state(A, 'read'));
    answer.res();
    await settle();
    eq('R4', 'до ответа о прочтении', texts(), []);
    check.res();
    await settle();
    eq('R4', 'после ответа', [texts(), H.played], [[], []]);
  });

  await guard('R5', async () => {
    const m = add(A, 'Своё', { authorUserId: ME }).m;
    // Непрочитанные реакции прошлых дней.
    H.reactions.push(
      ...[PETROV, SIDOROVA].map((by) => ({
        messageId: 1,
        conversationId: convId(A),
        seq: 1,
        reactorUserId: by,
        reactorFullName: NAMES[by],
        emoji: '🔥',
        messagePreview: 'Старое',
      })),
    );
    await emit(state(A, 'reaction', ME));
    eq('R5', 'прежние', texts(), []);
    await react(A, m, '👍');
    eq('R5', 'новая', texts(), [
      'Заявка №23 · Реакция на ваше сообщение · Петров П.П.: 👍 на «Своё»',
    ]);
    await emit(state(A, 'reaction', ME));
    eq('R5', 'повтор сигнала', texts().length, 1);
    H.reactions = [];
    await emit(state(A, 'reaction', ME));
    eq('R5', 'просмотрена', texts(), []);
    await react(A, m, '👍');
    eq('R5', 'поставлена снова', texts().length, 1);
    // Тот же человек снял другую реакцию: его давняя, ещё не просмотренная, не новость (FE-IN-01).
    toast.clearToasts();
    const other = add(B, 'Другое', { authorUserId: ME }).m;
    const early = add(B, 'Давнее', { authorUserId: ME }).m;
    // Последняя - та, которую снимут; рядом с ней, на том же сообщении, давняя другого человека.
    H.reactions = [
      [early, PETROV],
      [other, SIDOROVA],
      [other, PETROV],
    ].map(([x, by]) => ({
      messageId: x.id,
      conversationId: convId(B),
      seq: x.seq,
      reactorUserId: by,
      reactorFullName: NAMES[by],
      emoji: '🔥',
      messagePreview: x.bodyText,
    }));
    const drop = H.reactions.pop();
    other.rev = ++conv(B).last;
    send(changed(B, other.rev, drop.reactorUserId));
    await emit(state(B, 'reaction', ME));
    eq('R5', 'снята другая', texts(), []);
    await react(B, other, '👍');
    eq('R5', 'новая рядом с давней', texts(), [
      'Заявка №24 · Реакция на ваше сообщение · Петров П.П.: 👍 на «Другое»',
    ]);
  });

  await guard('M1', async () => {
    const old = await post(A, 'Ответ', { attention: 'reply' });
    const moved = await post(B, 'Источник');
    toast.clearToasts();
    H.played = [];
    const renumber = (list, base) =>
      list.forEach((m, i) => {
        m.seq = m.rev = base + i + 1;
        if (m.attention) m.attentionRev = m.seq;
      });
    const c = conv(A);
    // Последним стоит сообщение цели, о котором уже уведомляли; объединял его автор.
    renumber([moved, old], 10);
    c.messages = [moved, old];
    Object.assign(moved, { conversationId: convId(A), movedFromRequestId: B });
    c.last = 12;
    await emit(changed(A, 12, PETROV));
    eq('M1', 'уже показанное', [texts(), H.played], [[], []]);
    // Последним стоит перенесённое.
    const later = add(A, 'Перенесено', { movedFromRequestId: B });
    await emit(later.ev);
    eq('M1', 'перенесённое', texts(), []);
    // Последнее написал не тот, кто объединял; оно пришло до запуска программы.
    const early = add(A, 'До запуска', { attention: 'reply' });
    await emit(changed(A, early.m.seq, SIDOROVA));
    eq('M1', 'автор не тот', texts(), []);
    await post(A, 'Новое');
    eq('M1', 'новое после объединения', texts(), ['Заявка №23 · Петров П.П.: Новое']);
    // В источнике сообщений не осталось.
    await post(B, 'Уйдёт');
    eq('M1', 'источник до', texts().length, 2);
    const s = conv(B);
    s.messages = [];
    s.readOnly = true;
    s.last += 1;
    await emit(changed(B, s.last, SIDOROVA));
    eq('M1', 'источник после', texts(), ['Заявка №23 · Петров П.П.: Новое']);
  });

  await guard('E1', async () => {
    for (const [name, f] of [
      [
        'сбой',
        async () => {
          throw { code: 'NETWORK_ERROR' };
        },
      ],
      ['HTML', async () => '<!doctype html>'],
      ['пусто', async () => null],
      ['без сообщений', async () => ({ conversations: [{ conversation: { id: convId(A) } }] })],
    ]) {
      H.on.im_sync = f;
      await post(A, 'Потеряно');
      eq('E1', name, [texts(), H.sys], [[], []]);
    }
    H.on = {};
    await post(A, 'Дошло');
    eq('E1', 'очередь жива', texts(), ['Заявка №23 · Петров П.П.: Дошло']);
    toast.clearToasts();
    // Первый ответ медленнее второго: на экране всё равно последнее.
    const slow = deferred();
    let n = 0;
    H.on.im_sync = async (a) => {
      const res = syncOf(a);
      if (++n === 1) await slow.promise;
      return res;
    };
    const one = add(A, 'Первое');
    send(one.ev);
    await settle();
    await post(A, 'Второе');
    slow.res();
    await settle();
    eq('E1', 'порядок', texts(), ['Заявка №23 · 2 новых сообщения · Петров П.П.: Второе']);
  });

  await guard('E2', async () => {
    const slow = deferred();
    H.on.im_sync = async (a) => {
      const res = syncOf(a);
      await slow.promise;
      return res;
    };
    await post(A, 'Прежнему');
    scoped.resetUserScoped();
    H.auth.user = { id: SIDOROVA, role: 'manager' };
    slow.res();
    await settle();
    eq('E2', 'другой пользователь', [texts(), H.sys], [[], []]);
    H.on = {};
    // Тост прежнего пользователя ещё на экране: серия нового с ним не складывается.
    await post(A, 'Раз');
    scoped.resetUserScoped();
    H.auth.user = { id: ME, role: 'manager' };
    await post(A, 'Два');
    eq('E2', 'серия прежнего', texts().at(-1), 'Заявка №23 · Петров П.П.: Два');
    toast.clearToasts();
    add(A, 'Пока не было связи');
    await resync();
    eq('E2', 'ресинк', [texts(), H.sys], [[], []]);
    stop();
    eq('E2', 'подписки', [H.ws.size, H.resync.size], [0, 0]);
  });

  stop();
  Date.now = realNow;
  return bad;
}

const mutant = (name, expect, from, to, file = CN) => ({ name, expect, from, to, file });
const MUTANTS = [
  mutant(
    'снимается тост любой заявки',
    'N7',
    '  removeToast(shown.toastId);\n',
    '  for (const s of toastByRequest.values()) removeToast(s.toastId);\n',
  ),
  mutant(
    'смена статуса уведомляет',
    'N9',
    "    case 'request_removed':\n",
    "    case 'request_status_changed':\n      pushToast('info', 'x');\n      break;\n    case 'request_removed':\n",
  ),
  mutant('смена пользователя не чистит тосты', 'E2', '  toastByRequest.clear();\n', ''),
  mutant(
    'ресинк показывает тост',
    'E2',
    'const offResync = onWsResync(() => {\n    void refreshUnread();',
    "const offResync = onWsResync(() => {\n    getRequestsHost().toast('info', 'x');\n    void refreshUnread();",
    '../../packages/requests/src/chat/unreadStore.svelte.ts',
  ),
  mutant(
    'подпись повода потеряна',
    'T1',
    'card.label ? `${card.label} · ${said}` : said',
    'said',
    TEXT,
  ),
  mutant(
    'реакция обрезается вместе с кавычкой',
    'T1',
    "item.kind === 'reaction' ?",
    'false ?',
    TEXT,
  ),
  mutant(
    'ответ подписан как упоминание',
    'T1',
    "attention === 'reply') return 'reply'",
    "attention === 'reply') return 'mention'",
    RULES,
  ),
  mutant('счётчик серии не растёт', 'T2', '[...prev.entries, entry]', '[entry]'),
  mutant(
    'закрытый тост продолжает серию',
    'T2',
    "=== 'message' && isLive(prev);",
    "=== 'message';",
  ),
  mutant(
    'прежний тост остаётся',
    'T2',
    '  dismissChatToast(requestId);\n  toastByRequest.set(',
    '  toastByRequest.set(',
  ),
  mutant('своё сообщение уведомляет', 'N1', 'if (m.isOwn || ', 'if (', RULES),
  mutant('курсор rev вместо rev - 1', 'N1', 'Math.max(0, rev - 1)', 'rev'),
  mutant('заглушение не учтено', 'N2', 'conversation.muted === true', 'false'),
  mutant(
    'упоминание не пробивает заглушение',
    'N2',
    'if (i.convMuted && !important && !isNew)',
    'if (i.convMuted && !isNew)',
    POLICY,
  ),
  mutant(
    'повод внимания потерян',
    'N2',
    '    attention,\n    isOwn: false,',
    '    attention: null,\n    isOwn: false,',
  ),
  mutant('активность окна не учтена', 'N3', ' && chatRead.foreground;', ';'),
  mutant(
    'открытый чат уведомляет',
    'N3',
    'convOpenAndFocused: chatVisible(conversation.id)',
    'convOpenAndFocused: false',
  ),
  mutant(
    'открытие чата не снимает тост',
    'N3',
    'untrack(() => dismissChatToast(requestId))',
    'untrack(() => {})',
  ),
  mutant('уведомление ОС и в фокусе', 'N1', "d.channel !== 'toast'", 'true'),
  mutant('вид «своё окно» без уведомления ОС', 'N4', "d.channel !== 'toast'", 'false'),
  mutant(
    'настройка «выключено» не учтена',
    'N5',
    'enabled: p.notifEnabled',
    'enabled: true',
    PREFS_FROM,
  ),
  mutant('настройка звука не учтена', 'N5', "if (d.sound !== 'none')", 'if (false)'),
  mutant(
    'настройка реакций не учтена',
    'N5',
    'reactions: p.notifReqReactions',
    'reactions: true',
    PREFS_FROM,
  ),
  mutant(
    'настройка сообщений не учтена',
    'N5',
    'messages: p.notifReqMessages',
    'messages: true',
    PREFS_FROM,
  ),
  mutant(
    'настройка упоминаний не учтена',
    'N5',
    'mentions: p.notifReqMentions',
    'mentions: true',
    PREFS_FROM,
  ),
  mutant(
    'сигнал о настройках не слышен',
    'N5',
    'onPrefsSignal(refreshRequestPrefs)',
    'onPrefsSignal(() => {})',
  ),
  mutant('заявка берёт группу «Чат»', 'N5', "scope: 'request'", "scope: 'chat'"),
  mutant(
    'выключенное упоминание подписано',
    'N5',
    "d.demoted ? { ...found, item: { ...found.item, kind: 'message' } } : found",
    'found',
  ),
  mutant('тост всегда исчезает сам', 'N5', '{ sticky: d.sticky, link }', '{ link }'),
  mutant('решение не ждёт настроек', 'N5', '  await requestPrefsReady();\n', ''),
  mutant('тосты копятся без предела', 'N6', '  trimSticky();\n', ''),
  mutant(
    'прочтение не снимает',
    'R1',
    'if (now.seq <= read && read > shown.readBase) continue;',
    '',
  ),
  mutant('снято и без роста курсора', 'R1', ' && read > shown.readBase', ''),
  mutant(
    'просмотренное упоминание висит',
    'R1',
    'if (e.mentionUnseen && !now.mentionUnseen) continue;',
    '',
  ),
  mutant(
    'ресинк не сверяет тосты',
    'R1',
    '    refreshRequestPrefs();\n    recheckAll();',
    '    refreshRequestPrefs();',
  ),
  mutant(
    'удаление не снимает',
    'R2',
    'if (m?.deleted === true || m?.purged === true) continue;',
    '',
  ),
  mutant(
    'удалённая заявка держит тост',
    'R2',
    "case 'request_removed':\n      dismissChatToast(ev.requestId);",
    "case 'request_removed':",
  ),
  mutant('потеря доступа держит тост', 'R2', 'else dismissChatToast(requestId);', ''),
  mutant('правка не меняет текст', 'R3', 'm && m.rev >= e.rev', 'false'),
  mutant('любая правка упомянувшего уведомляет', 'R3', 'm.attentionRev === rev', 'true', RULES),
  mutant('правка с упоминанием молчит', 'R3', "? 'edit_mention' : null", '? null : null', RULES),
  mutant('прочитанное до ответа уведомляет', 'R4', ' || m.seq <= known.readTo', '', RULES),
  mutant('решение не ждёт прочтения', 'R4', '  await checks.get(conversationId);\n', ''),
  mutant('старые реакции уведомляют', 'R5', 'r.reactorUserId === actorUserId && ', '', RULES),
  mutant('снятие одной реакции показывает давнюю', 'R5', 'touched.has(r.messageId) && ', '', RULES),
  mutant(
    'снятая реакция держит тост',
    'R5',
    '!present.has(last.key)) dismissChatToast(requestId);',
    'false) dismissChatToast(requestId);',
  ),
  mutant('объединение: показанное снова', 'M1', 'known.decided || ', '', RULES),
  mutant(
    'объединение: перенесённое уведомляет',
    'M1',
    'm.movedFromRequestId != null || ',
    '',
    RULES,
  ),
  mutant('объединение: автор не сверен', 'M1', 'm.authorUserId !== actorUserId', 'false', RULES),
  mutant(
    'источник держит тост',
    'M1',
    '(delta.messages.length === 0 && delta.conversation.readOnly)',
    'false',
  ),
  mutant(
    'сбой останавливает очередь',
    'E1',
    '.then(() => (stale() ? undefined : task(stale)))\n    .catch(() => {})',
    '.then(() => (stale() ? undefined : task(stale)))\n    .catch(() => new Promise(() => {}))',
  ),
  mutant(
    'ответы без очереди',
    'E1',
    '(queues.get(conversationId) ?? Promise.resolve())',
    'Promise.resolve()',
  ),
  mutant(
    'ответ прежнего пользователя показан',
    'E2',
    'mine !== epoch;\n  const run',
    'false;\n  const run',
  ),
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
