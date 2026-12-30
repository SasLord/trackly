#!/usr/bin/env node
// [check-unread-store-behavior] Поведенческий гейт счётчиков непрочитанного в чатах заявок
// (фаза 41.5, планы 11/25; фаза 56, план 28: D-09, D-11, RCH-05).
//
// Исполняет НАСТОЯЩИЕ unreadStore.svelte.ts + requestChatApi.ts + toast.svelte.ts +
// userScoped.svelte.ts через стенд _rune-harness.mjs; заглушены только WS и apiCall.
//
// Кейсы:
//   [U1] сводка с сервера: byRequest только с count > 0, requestsWithUnread = число таких заявок,
//        mutedIds из mutedRequestIds, loaded = true;
//   [U2] просмотр двух сообщений из пяти оставляет 3 (что открытие вкладки счётчик не меняет,
//        держит check-request-chat-tab [B1]);
//   [U3] request_chat_changed → перечитывание, в том числе по заявке со счётчиком;
//   [U4] request_chat_state (read с userId null, mute, events), request_status_changed,
//        attachments_changed, new_request, access_changed, request_removed → перечитывание;
//        scope draft и reaction, старые chat_* и постороннее событие — нет; после stop подписка снята;
//   [U5] toggleMute оптимистичен; при ошибке откат + тост «Не удалось изменить оповещения»;
//        повторный вызов во время полёта → false и без второго запроса;
//   [U6] resetUserScoped обнуляет стор, а запоздавший ответ прежнего пользователя (сводка, «колокольчик»)
//        его не перезаписывает;
//   [U8] ресинк WS перечитывает сводку ровно один раз, mutedIds целы, тостов нет, после stop обработчик снят;
//   [U7] битый ответ (HTML-строка spa_fallback, нечисловые поля) прежние числа не трогает;
//   [U9] migrated: false — счётчиков, заглушённых и колокольчика нет, даже если сервер их прислал;
//        после migrated: true они появляются;
//   [U10] строка с count 0 (только упоминание или реакция, фаза 57) - ни значка «0», ни заявки в счёте
//        раздела; соседняя строка с непрочитанным на месте.
//
// Usage: node scripts/check-unread-store-behavior.mjs [--selftest]

import { gateMain, installHarness, pkgUrl, srcUrl, until } from './_rune-harness.mjs';

const TAG = '[check-unread-store-behavior]';
const US = 'features/requests/chat/unreadStore.svelte.ts';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
  '@trackly/transport/client': `export const apiCall = async (n, a) => {
    if (n === 'request_chat_unread') return globalThis.__h.api.unread();
    if (n === 'request_chat_mute') return globalThis.__h.api.mute(a);
    throw new Error('неожиданная команда ' + n);
  };`,
};

async function runCases(overrides) {
  const H = {
    ws: new Set(),
    resync: new Set(),
    calls: 0,
    summary: { migrated: true, items: [], mutedRequestIds: [] },
    api: {
      unread: async () => {
        H.calls += 1;
        return H.summary;
      },
      mute: async () => {},
    },
  };
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const toast = await import(pkgUrl('kit', 'stores/toast.svelte.ts'));
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const u = await import(srcUrl(US));
  const s = u.unreadStore;

  const bad = [];
  const expect = (code, cond, msg) => {
    if (!cond) bad.push(`[${code}] ${msg}`);
  };
  const emit = (ev) => {
    for (const h of [...H.ws]) h(ev);
  };
  const snap = () => JSON.stringify({ b: s.byRequest, n: s.requestsWithUnread });

  // U1
  expect('U9', s.migrated === false, 'до первого ответа колокольчик уже показан');
  H.summary = {
    migrated: true,
    items: [
      { requestId: 1, count: 3 },
      { requestId: 2, count: 0 },
      { requestId: 3, count: 1 },
    ],
    mutedRequestIds: [3],
  };
  await u.refreshUnread();
  expect('U1', u.unreadFor(1) === 3 && u.unreadFor(3) === 1, `счётчики: ${snap()}`);
  expect('U1', !(2 in s.byRequest) && u.unreadFor(2) === 0, `нулевой счётчик в карте: ${snap()}`);
  expect(
    'U1',
    s.requestsWithUnread === 2,
    `requestsWithUnread = ${s.requestsWithUnread}, ожидалось 2`,
  );
  expect('U1', u.isMuted(3) && !u.isMuted(1), `mutedIds: ${JSON.stringify(s.mutedIds)}`);
  expect('U1', s.loaded === true && s.migrated === true, 'loaded или migrated не выставлен');

  // U2
  H.summary = {
    migrated: true,
    items: [
      { requestId: 1, count: 5 },
      { requestId: 3, count: 1 },
    ],
    mutedRequestIds: [3],
  };
  await u.refreshUnread();
  expect('U2', u.unreadFor(1) === 5 && s.requestsWithUnread === 2, `до просмотра: ${snap()}`);

  // U3, U4: подписка
  const stop = u.startUnreadRealtime();
  await until(() => H.calls > 0);
  const waitCall = async (code, ev, want) => {
    const before = H.calls;
    emit(ev);
    // Дебаунс стора — 150 мс: 500 мс хватает и на «было», и на доказательство «не было».
    const got = await until(() => H.calls > before, 500);
    expect(
      code,
      got === want,
      `${ev.type} (заявка ${ev.requestId ?? ev.parentId ?? '-'}): перечитывание ${got ? 'было' : 'не было'}`,
    );
  };
  const read = (scope, userId = null) => ({
    type: 'request_chat_state',
    requestId: 1,
    conversationId: 701,
    scope,
    userId,
  });
  await waitCall('U3', { type: 'request_chat_changed', requestId: 8, rev: 2 }, true);
  await waitCall('U3', { type: 'request_chat_changed', requestId: 1, rev: 6 }, true);
  // Увидели два сообщения из пяти: сервер принял прочтение и прислал событие без userId.
  H.summary = { ...H.summary, items: [{ requestId: 1, count: 3 }] };
  emit(read('read'));
  expect('U2', u.unreadFor(1) === 5, `число изменилось до ответа сервера: ${u.unreadFor(1)}`);
  await waitCall('U4', read('read'), true);
  await until(() => u.unreadFor(1) === 3, 500);
  expect('U2', u.unreadFor(1) === 3, `после просмотра двух из пяти: ${u.unreadFor(1)}`);
  await waitCall('U4', read('mute', 1), true);
  await waitCall('U4', read('events', 1), true);
  await waitCall('U4', read('draft', 1), false);
  await waitCall('U4', read('reaction'), false);
  await waitCall('U4', { type: 'request_status_changed', requestId: 8 }, true);
  await waitCall('U4', { type: 'attachments_changed', parentKind: 'request', parentId: 8 }, true);
  await waitCall('U4', { type: 'new_request', requestId: 9 }, true);
  await waitCall('U4', { type: 'access_changed', userId: 1 }, true);
  await waitCall('U4', { type: 'request_removed', requestId: 8 }, true);
  await waitCall('U4', { type: 'printer_status', printerId: 1 }, false);
  // U8: ресинк тихий
  toast.clearToasts();
  const mutedBefore = JSON.stringify(s.mutedIds);
  const callsBefore = H.calls;
  expect('U8', H.resync.size === 1, `обработчиков ресинка: ${H.resync.size}, ожидался 1`);
  for (const h of [...H.resync]) h();
  await until(() => H.calls > callsBefore, 500);
  await new Promise((r) => setTimeout(r, 300));
  expect(
    'U8',
    H.calls === callsBefore + 1,
    `перечитываний сводки на ресинк: ${H.calls - callsBefore}`,
  );
  expect('U8', JSON.stringify(s.mutedIds) === mutedBefore, 'ресинк изменил mutedIds');
  expect('U8', toast.toastStore.items.length === 0, 'ресинк породил тост');
  stop();
  expect('U8', H.resync.size === 0, `после stop остались обработчики ресинка: ${H.resync.size}`);
  expect('U4', H.ws.size === 0, `после stop подписок WS: ${H.ws.size}`);

  // U5
  toast.clearToasts();
  let release;
  H.api.mute = () =>
    new Promise((_, rej) => {
      release = () => rej(new Error('сеть'));
    });
  const p1 = u.toggleMute(1, true);
  expect('U5', u.isMuted(1), 'оптимистичное включение не применено');
  const p2 = await u.toggleMute(1, false);
  expect('U5', p2 === false, 'повторный toggleMute во время полёта не вернул false');
  expect('U5', u.isMuted(1), 'повторный вызов во время полёта изменил состояние');
  release();
  const r1 = await p1;
  expect(
    'U5',
    r1 === false && !u.isMuted(1),
    `ошибка сервера: результат ${r1}, muted=${u.isMuted(1)} (ожидался откат)`,
  );
  expect(
    'U5',
    toast.toastStore.items.some(
      (t) => t.kind === 'error' && t.message === 'Не удалось изменить оповещения',
    ),
    'нет тоста об ошибке',
  );
  H.api.mute = async () => {};
  expect(
    'U5',
    (await u.toggleMute(1, true)) === true && u.isMuted(1),
    'успешный toggleMute не включил',
  );

  // U6
  let late;
  H.api.unread = () =>
    new Promise((res) => {
      late = () =>
        res({ migrated: true, items: [{ requestId: 42, count: 9 }], mutedRequestIds: [42] });
    });
  const pending = u.refreshUnread();
  scoped.resetUserScoped();
  expect(
    'U6',
    Object.keys(s.byRequest).length === 0 &&
      s.requestsWithUnread === 0 &&
      s.loaded === false &&
      s.migrated === false &&
      Object.keys(s.mutedIds).length === 0,
    `стор после смены пользователя: ${JSON.stringify(s)}`,
  );
  late();
  await pending;
  expect(
    'U6',
    u.unreadFor(42) === 0 && !u.isMuted(42),
    'запоздавший ответ прежнего пользователя перезаписал стор',
  );
  // Отказ в «колокольчике», пришедший уже новому пользователю (FE-IN-03 ревью фазы 56).
  toast.clearToasts();
  for (const [name, answer] of [
    ['отказ', () => Promise.reject(new Error('сеть'))],
    ['успех', () => Promise.resolve()],
  ]) {
    let go;
    const gate = new Promise((res) => (go = res));
    s.mutedIds = { 7: true };
    H.api.mute = () => gate.then(answer);
    const prev = u.toggleMute(7, false);
    scoped.resetUserScoped();
    // Новый пользователь нажал «колокольчик» той же заявки: его запрос ещё идёт.
    H.api.mute = () => new Promise(() => {});
    void u.toggleMute(7, false);
    go();
    expect('U6', (await prev) === false, `${name}: ответ прежнего пользователя засчитан`);
    expect('U6', !u.isMuted(7), `${name}: откат прежнего пользователя попал новому`);
    expect('U6', toast.toastStore.items.length === 0, `${name}: чужой тост об ошибке`);
    expect(
      'U6',
      (await Promise.race([u.toggleMute(7, true), 'ушёл'])) === false,
      `${name}: снят чужой запрет повтора`,
    );
    scoped.resetUserScoped();
  }
  H.api.mute = async () => {};

  // U7
  H.api.unread = async () => ({
    migrated: true,
    items: [{ requestId: 1, count: 2 }],
    mutedRequestIds: [],
  });
  await u.refreshUnread();
  const before = snap();
  for (const broken of [
    '<!doctype html><html>',
    { migrated: true, items: [{ requestId: '1', count: 5 }], mutedRequestIds: [] },
    { migrated: true, items: null, mutedRequestIds: [] },
    { items: [], mutedRequestIds: [] },
    null,
  ]) {
    H.api.unread = async () => broken;
    await u.refreshUnread();
    expect(
      'U7',
      snap() === before,
      `битый ответ ${JSON.stringify(broken)} изменил счётчики: ${snap()}`,
    );
  }

  // U9
  const leaked = { items: [{ requestId: 1, count: 2 }], mutedRequestIds: [1] };
  H.api.unread = async () => ({ migrated: false, ...leaked });
  await u.refreshUnread();
  expect(
    'U9',
    s.migrated === false && s.requestsWithUnread === 0 && u.unreadFor(1) === 0 && !u.isMuted(1),
    `до переноса: ${JSON.stringify(s)}`,
  );
  H.api.unread = async () => ({ migrated: true, ...leaked });
  await u.refreshUnread();
  expect(
    'U9',
    s.migrated === true && u.unreadFor(1) === 2 && u.isMuted(1),
    `после переноса: ${JSON.stringify(s)}`,
  );

  // U10
  const quiet = { count: 0, requestType: 'repair', involved: true, lastSeq: 0, lastAuditId: 0 };
  const items = [
    { ...quiet, requestId: 1, mentions: 1, reactions: 0 },
    { ...quiet, requestId: 2, mentions: 0, reactions: 2 },
  ];
  const answer = (list) => async () => ({
    migrated: true,
    items: list,
    mutedRequestIds: [],
    maxAuditId: 12,
  });
  H.api.unread = answer(items);
  await u.refreshUnread();
  expect(
    'U10',
    Object.keys(s.byRequest).length === 0 && s.requestsWithUnread === 0,
    `только упоминание и реакция: ${snap()}`,
  );
  H.api.unread = answer([
    ...items,
    { ...quiet, requestId: 3, count: 2, mentions: 1, reactions: 0 },
  ]);
  await u.refreshUnread();
  expect(
    'U10',
    snap() === JSON.stringify({ b: { 3: 2 }, n: 1 }),
    `рядом с непрочитанным: ${snap()}`,
  );
  return bad;
}

const MUTANTS = [
  {
    name: 'откат прежнего пользователя',
    file: US,
    from: '    if (mine !== userEpoch) return false;\n',
    to: '',
    expect: 'U6',
  },
  {
    name: 'запрет повтора снят ответом прежнего пользователя',
    file: US,
    from: 'if (mine === userEpoch) muteInFlight',
    to: 'muteInFlight',
    expect: 'U6',
  },
  {
    name: 'прочтение сразу обнуляет счётчик заявки',
    file: US,
    from: "        if (ev.scope === 'read' ||",
    to: "        if (ev.scope === 'read') unreadStore.byRequest = { ...unreadStore.byRequest, [ev.requestId]: 0 };\n        if (ev.scope === 'read' ||",
    expect: 'U2',
  },
  {
    name: 'число заявки не уменьшается',
    file: US,
    from: 'if (i.count > 0) map[i.requestId] = i.count;',
    to: 'if (i.count > 0) map[i.requestId] = Math.max(i.count, unreadStore.byRequest[i.requestId] ?? 0);',
    expect: 'U2',
  },
  {
    name: 'сообщение в заявке со счётчиком не перечитывает сводку',
    file: US,
    from: "      case 'request_chat_changed':\n",
    to: "      case 'request_chat_changed':\n        if ('requestId' in ev && unreadFor(ev.requestId) > 0) return;\n",
    expect: 'U3',
  },
  {
    name: 'прочтение ждёт свой userId',
    file: US,
    from: "ev.scope === 'read' ||",
    to: "(ev.scope === 'read' && ev.userId !== null) ||",
    expect: 'U4',
  },
  {
    name: 'mute не перечитывает сводку',
    file: US,
    from: " || ev.scope === 'mute'",
    to: '',
    expect: 'U4',
  },
  {
    name: 'просмотр событий не перечитывает сводку',
    file: US,
    from: " || ev.scope === 'events'",
    to: '',
    expect: 'U4',
  },
  {
    name: 'черновик перечитывает сводку',
    file: US,
    from: "ev.scope === 'read' ||",
    to: "ev.scope === 'read' || ev.scope === 'draft' ||",
    expect: 'U4',
  },
  {
    name: 'счётчики показаны до переноса',
    file: US,
    from: '    if (res.migrated) {',
    to: '    if (res) {',
    expect: 'U9',
  },
  {
    name: 'признак переноса не обновляется',
    file: US,
    from: '    unreadStore.migrated = res.migrated;\n',
    to: '    unreadStore.migrated ||= res.migrated;\n',
    expect: 'U9',
  },
  {
    name: 'снята защита от запоздавшего ответа (token)',
    file: US,
    from: '    if (mine !== token) return;\n',
    to: '',
    expect: 'U6',
  },
  {
    name: 'откат toggleMute к новому значению вместо прежнего',
    file: US,
    from: '    unreadStore.mutedIds = withMuted(requestId, prev);',
    to: '    unreadStore.mutedIds = withMuted(requestId, muted);',
    expect: 'U5',
  },
  {
    name: 'нулевые счётчики попадают в карту',
    file: US,
    from: '      if (i.count > 0) map[i.requestId] = i.count;',
    to: '      if (i.count >= 0) map[i.requestId] = i.count;',
    expect: 'U1',
  },
  {
    name: 'упоминание без непрочитанного попадает в карту',
    file: US,
    from: '      if (i.count > 0) map[i.requestId] = i.count;',
    to: '      if (i.count > 0 || i.mentions > 0) map[i.requestId] = i.count;',
    expect: 'U10',
  },
  {
    name: 'реакция без непрочитанного считается в разделе',
    file: US,
    from: '      if (i.count > 0) map[i.requestId] = i.count;',
    to: '      if (i.count > 0 || i.reactions > 0) map[i.requestId] = Math.max(i.count, i.reactions);',
    expect: 'U10',
  },
  {
    name: 'ресинк не зарегистрирован',
    file: US,
    from: 'const offResync = onWsResync(() => {\n    void refreshUnread();\n  });',
    to: 'const offResync = () => {};',
    expect: 'U8',
  },
  {
    name: 'сброс пользователя не чистит mutedIds',
    file: US,
    from: '  unreadStore.mutedIds = {};\n  muteInFlight.clear();',
    to: '  muteInFlight.clear();',
    expect: 'U6',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
