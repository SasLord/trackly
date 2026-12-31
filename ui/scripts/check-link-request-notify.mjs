#!/usr/bin/env node
// [check-link-request-notify] Источник уведомлений заявок в Link (Фаза 57, план 29; D-14, D-16,
// D-17, D-26, T-57-29-01, T-57-29-02).
//
// Исполняет НАСТОЯЩИЕ source, messages, reason, unreadStore пакета заявок и уведомитель с политикой
// пакета чата. Заглушены сокет и apiCall. Сервер - маленькая модель: общий счётчик `rev` беседы,
// журнал с общей нумерацией, курсоры прочтения, реакции. Имена вымышленные.
//
//   [NR1]  таблица кодов журнала; карточка каждого повода UI-SPEC §9.1 и его получатели §9.2;
//   [NR2]  свои действия молчат, но только при известном своём id;
//   [NR3]  одно действие - одна карточка (§9.3); новый статус заменяет прежний вместе с учётом;
//   [NR4]  до границы карточек нет; 50 старых событий и один новый сигнал - одна карточка;
//   [NR5]  заглушение гасит всё, кроме упоминания, ответа и новой заявки;
//   [NR6]  выключатели группы «Заявки» по одному;
//   [NR7]  открытая заявка по вкладкам, активная вкладка «Чат», окно не активно;
//   [NR8]  снятие: прочитано, удалено, просмотрено, заглушено, доступ пропал, заявки нет;
//   [NR9]  ad_register молчит и у Администратора, о новой не спрашивают и сервер;
//   [NR10] повтор сигнала, порядок ответов, сбой чтения, отметки назад не идут;
//   [NR11] смена пользователя и остановка;
//   [NR12] старый сервер: без maxAuditId, без ленты заявок, без id сделавшего;
//   [NR13] сырые события сокета без открытого чата; кадр открытого чата второй карточки не даёт;
//   [NR14] пришедшее при заглушении или выключенном поводе позже не всплывает.
// Ограничение: окно, тост и звук проверяются в приложении; вне гейта - права сервера.
//
// Чтение событий ждёт 200 мс, поэтому паузы настоящие. Мутант исполняет только свой случай: случаи
// независимы, а весь прогон на каждого занял бы минуты.
//
// Usage: node scripts/check-link-request-notify.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, PKGS, pkgUrl } from './_rune-harness.mjs';

const TAG = '[check-link-request-notify]';
const SRC_FILE = '../../packages/requests/src/notify/source.svelte.ts';
const RULES = '../../packages/requests/src/notify/messages.ts';
const REASON = '../../packages/requests/src/notify/reason.ts';
const NOTIFIER = '../../packages/chat/src/stores/notifier.svelte.ts';
const POLICY = '../../packages/chat/src/policies/notifyPolicy.ts';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
  '@trackly/transport/client': `export const apiCall = (n, a) => globalThis.__h.call(n, a);`,
};

const ME = 1;
const PETROV = 2;
const SIDOROVA = 3;
const NAMES = { 1: 'Иванов И.И.', 2: 'Петров П.П.', 3: 'Сидорова А.А.' };
const A = 23;
const B = 24;
const convId = (id) => 700 + id;
const LINE = 'Заявка №23 · Ремонт';

/** Каждый код журнала отнесён к поводу явно. */
const ACTIONS = {
  create: 'created',
  accept: 'status',
  complete: 'status',
  reject: 'status',
  cancel: 'status',
  repair_accept: 'status',
  repair_send: 'status',
  repair_receive: 'status',
  repair_complete: 'status',
  repair_cancel: 'status',
  repair_merged_into: 'status',
  delete: 'other',
  repair_move: 'other',
  repair_assign_device: 'other',
  repair_join: 'other',
  repair_merge: 'other',
  attachment_added: 'other',
  attachment_deleted: 'other',
  attachment_purged: 'other',
  attachment_restored: 'other',
};

const PREFS = {
  enabled: true,
  kind: 'own',
  mode: 'timed',
  sound: true,
  chat: { messages: true, mentions: true, reactions: true },
  requests: {
    messages: true,
    mentions: true,
    reactions: true,
    created: true,
    status: true,
    other: true,
  },
};

const pause = (ms) => new Promise((r) => setTimeout(r, ms));
/** Ответы модели приходят сразу: хватает нескольких оборотов очереди. */
const settle = () => pause(15);
/** Сверх задержки чтения событий (200 мс). */
const late = () => pause(240);
const deferred = () => {
  const d = {};
  d.promise = new Promise((res, rej) => Object.assign(d, { res, rej }));
  d.promise.catch(() => {});
  return d;
};
const gone = () => Object.assign(new Error('нет заявки'), { code: 'NOT_FOUND' });

async function runCases(overrides) {
  const idx = Number(process.env.RUNE_HARNESS_MUTANT ?? '-1');
  const only = idx >= 0 ? MUTANTS[idx].expect : null;
  const H = {
    ws: new Set(),
    resync: new Set(),
    calls: [],
    sys: [],
    sounds: [],
    on: {},
    call: async (n, a) => {
      H.calls.push({ n, a });
      return H.on[n] ? H.on[n](a) : serve(n, a);
    },
  };
  globalThis.__h = H;

  // ---------------------------------------------------------------- модель сервера
  const request = (id) => {
    if (!H.requests.has(id))
      H.requests.set(id, {
        type: 'repair',
        author: ME,
        involved: true,
        muted: false,
        denied: false,
        readOnly: false,
        printerName: 'Ноутбук',
        description: 'Не включается',
        last: 0,
        read: 0,
        messages: [],
        events: [],
        readAudit: 0,
      });
    return H.requests.get(id);
  };
  const rowOf = (id) => {
    const r = request(id);
    return {
      request: {
        id,
        requestType: r.type,
        status: 'open',
        requestedByUserId: r.author,
        requesterName: NAMES[r.author],
        printerName: r.printerName,
        description: r.description,
      },
      activityAtUtc: 1,
      last: null,
      unread: 0,
      mentions: 0,
      reactions: 0,
      muted: r.muted,
      involved: r.involved,
      draft: null,
    };
  };
  function serve(n, a) {
    switch (n) {
      case 'im_list':
        return { conversations: [] };
      case 'im_sync': {
        const { conversationId, rev } = a.cursors[0];
        const r = request(conversationId - 700);
        if (r.denied) return { conversations: [] };
        const conversation = {
          id: conversationId,
          kind: 'request',
          lastSeq: r.last,
          lastReadSeq: r.read,
          muted: r.muted,
          readOnly: r.readOnly,
        };
        const messages = r.messages.filter((m) => m.rev > rev).map((m) => ({ ...m }));
        return { conversations: [{ conversation, messages, reload: false }] };
      }
      case 'im_reactions_unread':
        return { items: H.reactions.filter((x) => x.conversationId === a.conversationId) };
      case 'request_chat_unread':
        return {
          migrated: true,
          items: [],
          mutedRequestIds: [],
          ...(H.old ? {} : { maxAuditId: H.audit }),
        };
      case 'request_chat_events': {
        const r = request(a.requestId);
        if (r.denied) throw gone();
        return { events: r.events.map((e) => ({ ...e })), readAuditId: r.readAudit };
      }
      case 'requests_feed': {
        if (H.old) throw gone();
        const items = a.requestIds.filter((id) => !request(id).denied).map(rowOf);
        return { role: H.role, migrated: true, items, nextCursor: null };
      }
      default:
        throw new Error('нет обработчика ' + n);
    }
  }

  installHarness({ stubs: STUBS, overrides });
  const { setChatHost } = await import(pkgUrl('chat', 'host.ts'));
  setChatHost({ call: H.call, userId: () => H.me, now: () => 0 });
  const { setRequestsHost } = await import(pkgUrl('requests', 'host.ts'));
  setRequestsHost({ userId: () => H.me, role: () => H.role, toast() {}, openRequest() {} });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const { chatConversations } = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const { injectFrame } = await import(pkgUrl('chat', 'stores/realtime.svelte.ts'));
  const nf = await import(pkgUrl('chat', 'stores/notifier.svelte.ts'));
  const { cardModel } = await import(pkgUrl('chat', 'policies/notifyCards.ts'));
  const { startUnreadRealtime } = await import(pkgUrl('requests', 'chat/unreadStore.svelte.ts'));
  const { eventReason } = await import(pkgUrl('requests', 'notify/reason.ts'));
  const source = await import(pkgUrl('requests', 'notify/source.svelte.ts'));

  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };

  // --------------------------------------------------------------------- действия
  const send = (ev) => {
    for (const h of [...H.ws]) h(ev);
  };
  const who = { requestedByUserId: ME, participantUserIds: [] };
  const changed = (id, rev, actorUserId) => ({
    type: 'request_chat_changed',
    requestId: id,
    conversationId: convId(id),
    rev,
    actorUserId,
    ...who,
  });
  const state = (id, scope, userId = ME) => ({
    type: 'request_chat_state',
    requestId: id,
    conversationId: convId(id),
    scope,
    userId,
    ...who,
  });
  const statusSignal = (id, actorUserId = PETROV) => ({
    type: 'request_status_changed',
    requestId: id,
    newStatus: 'in_progress',
    statusChanged: true,
    actorUserId,
    ...who,
  });
  const filesSignal = (id) => ({
    type: 'attachments_changed',
    parentKind: 'request',
    parentId: id,
    ...who,
  });
  const newSignal = (id, by = PETROV, requestType = 'repair') => ({
    type: 'new_request',
    requestId: id,
    requestType,
    requesterName: NAMES[by],
    requestedByUserId: by,
  });
  let nextId = 100;
  const add = (id, bodyText, extra = {}) => {
    const r = request(id);
    const seq = ++r.last;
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
    r.messages.push(m);
    return m;
  };
  const post = async (id, text, extra) => {
    const m = add(id, text, extra);
    send(changed(id, m.seq, m.authorUserId));
    await settle();
    return m;
  };
  const change = async (id, m, patch, actor = PETROV) => {
    m.rev = ++request(id).last;
    Object.assign(m, patch);
    if (patch.attention) m.attentionRev = m.rev;
    send(changed(id, m.rev, actor));
    await settle();
  };
  const react = async (id, m, emoji = '👍', by = PETROV) => {
    H.reactions.push({
      messageId: m.id,
      conversationId: convId(id),
      seq: m.seq,
      reactorUserId: by,
      reactorFullName: NAMES[by],
      emoji,
      messagePreview: m.bodyText,
    });
    m.rev = ++request(id).last;
    send(changed(id, m.rev, by));
    send(state(id, 'reaction'));
    await settle();
  };
  /** Запись журнала; номер общий на все заявки. */
  const audit = (id, action, by = PETROV, extra = {}) => {
    const auditId = ++H.audit;
    request(id).events.push({
      auditId,
      action,
      atUtc: auditId * 10,
      actorUserId: by,
      actorName: NAMES[by] ?? null,
      notes: null,
      relatedRequestId: null,
      placePath: null,
      showNotes: false,
      resolutionNotes: null,
      attachment: null,
      ...extra,
    });
    return auditId;
  };
  const file = (name) => ({ attachment: { id: 1, name, mime: 'image/jpeg', available: true } });
  /** Запись журнала вместе с сигналом. */
  const act = async (id, action, by, extra) => {
    const auditId = audit(id, action, by, extra);
    send(action.includes('attachment') ? filesSignal(id) : statusSignal(id, by));
    await late();
    return auditId;
  };
  const announce = async (id, by = PETROV) => {
    request(id).author = by;
    audit(id, 'create', by);
    send(newSignal(id, by));
    await settle();
  };
  const resync = async () => {
    for (const h of [...H.resync]) h();
    await settle();
  };

  const stack = () => nf.getNotifyStack();
  const kinds = () => stack().map((i) => i.kind);
  const clear = () => {
    for (const i of stack()) nf.dismissNotify(i.key);
    H.sounds = [];
    H.sys = [];
  };
  const card = (i) => {
    const c = cardModel(i);
    return [c.title, c.label, c.roomLine, c.text, i.request?.tab];
  };
  const asked = (n) => H.calls.filter((c) => c.n === n).length;
  const prefs = (patch) => ({ ...PREFS, requests: { ...PREFS.requests, ...patch } });

  let stops = [];
  const start = async () => {
    stops = [
      nf.startNotifier({
        getPrefs: () => H.prefs,
        windowFocused: () => H.focused,
        now: () => 0,
        sinks: {
          onStack() {},
          onSystem: (i) => H.sys.push(i),
          onSound: (k) => H.sounds.push(k),
          onBadge() {},
        },
      }),
      startUnreadRealtime(),
      source.startRequestNotify({ open: () => H.open }),
    ];
    chatConversations.list = [];
    chatConversations.loaded = true;
    await settle();
  };
  const stop = () => {
    for (const s of stops.reverse()) s();
    stops = [];
  };
  /** `before` готовит сервер до запуска программы. */
  const guard = async (code, f, before = () => {}) => {
    if (only !== null && only !== code) return;
    try {
      stop();
      Object.assign(H, { me: ME, role: 'manager', old: false, focused: true, open: null });
      Object.assign(H, { prefs: PREFS, on: {}, requests: new Map(), reactions: [], audit: 1000 });
      Object.assign(H, { sys: [], sounds: [] });
      scoped.resetUserScoped();
      before();
      await start();
      H.calls = [];
      await f();
    } catch (e) {
      bad.push(`[${code}] случай бросил ${e && e.stack ? e.stack : e}`);
    }
  };

  // ---------------------------------------------------------------------- случаи
  await guard('NR1', async () => {
    const text = fs.readFileSync(path.join(PKGS, 'requests/src/chat/eventPresentation.ts'), 'utf8');
    const codes = [...text.matchAll(/case '([a-z_]+)':/g)].map((m) => m[1]);
    eq('NR1', 'коды таблицы и eventPresentation', codes.sort(), Object.keys(ACTIONS).sort());
    for (const [code, want] of Object.entries(ACTIONS))
      eq('NR1', code, [eventReason(code), eventReason(`custom:${code}`)], [want, want]);
    eq('NR1', 'неизвестный код', eventReason('custom:новое'), 'other');

    const notes = { showNotes: true, resolutionNotes: 'Заменён блок питания' };
    for (const [name, run, want] of [
      ['сообщение', () => post(A, 'Привет'), ['Петров П.П.', '', LINE, 'Привет', 'chat']],
      [
        'упоминание',
        () => post(A, 'Вам', { attention: 'mention' }),
        ['Петров П.П.', 'Упоминание', LINE, 'Вам', 'chat'],
      ],
      [
        'ответ',
        () => post(A, 'Да', { attention: 'reply' }),
        ['Петров П.П.', 'Ответ на ваше сообщение', LINE, 'Да', 'chat'],
      ],
      [
        'упоминание при правке',
        async () => change(A, await post(A, 'Было'), { bodyText: 'Вам', attention: 'mention' }),
        ['Петров П.П.', 'Упоминание · сообщение изменено', LINE, 'Вам', 'chat'],
      ],
      [
        'реакция',
        () => react(A, add(A, 'Своё', { authorUserId: ME })),
        ['Петров П.П.', 'Реакция на ваше сообщение', LINE, '👍 на «Своё»', 'chat'],
      ],
      [
        'статус',
        () => act(A, 'custom:repair_send', PETROV, { placePath: 'Сервис' }),
        ['Петров П.П.', 'Устройство передано в сервис «Сервис»', LINE, '', 'chat'],
      ],
      [
        'итог',
        () => act(A, 'custom:repair_complete', PETROV, notes),
        ['Петров П.П.', 'Выполнена', LINE, 'Заменён блок питания', 'chat'],
      ],
      [
        'объединена',
        () => act(A, 'custom:repair_merged_into', PETROV, { relatedRequestId: 30 }),
        ['Петров П.П.', 'Объединена с заявкой №30', LINE, '', 'chat'],
      ],
      [
        'событие',
        () => act(A, 'custom:attachment_added', PETROV, file('foto.jpg')),
        ['Петров П.П.', '', LINE, 'Приложен файл «foto.jpg»', 'chat'],
      ],
      [
        'новая заявка',
        () => announce(A),
        ['Петров П.П.', 'Новая заявка', `${LINE} · Ноутбук`, 'Не включается', 'info'],
      ],
    ]) {
      clear();
      await run();
      eq('NR1', name, stack().map(card), [want]);
      eq(
        'NR1',
        `${name}: звук`,
        H.sounds.length,
        name === 'реакция' ? 0 : name.includes('правке') ? 2 : 1,
      );
    }
    clear();
    const m = await post(A, 'Место');
    const at = await act(A, 'custom:repair_move');
    eq(
      'NR1',
      'куда ведёт щелчок и чей аватар',
      stack().map((i) => [i.convId, i.authorUserId, i.request]),
      [
        [0, PETROV, { id: A, type: 'Ремонт', tab: 'chat', seq: m.seq, conversationId: convId(A) }],
        [0, PETROV, { id: A, type: 'Ремонт', tab: 'chat', auditId: at }],
      ],
    );

    clear();
    request(B).involved = false;
    await act(B, 'custom:accept');
    eq('NR1', 'статус не участнику', kinds(), []);
    await act(B, 'custom:repair_move');
    eq('NR1', 'прочее событие не участнику', kinds(), ['request_event']);
    clear();
    H.role = 'employee';
    await announce(30);
    eq('NR1', 'новая заявка Сотруднику', kinds(), []);
  });

  await guard('NR2', async () => {
    await post(A, 'Своё', { authorUserId: ME });
    await act(A, 'custom:accept', ME);
    await act(A, 'custom:attachment_added', ME, file('a.jpg'));
    await announce(B, ME);
    eq('NR2', 'свои действия', [kinds(), H.sounds], [[], []]);
    eq('NR2', 'о своей заявке не спрашиваем', asked('requests_feed'), 0);
    // Старый сервер подавшего не называет: свою заявку узнаём по ответу ленты.
    request(30).author = ME;
    const nameless = newSignal(30, ME);
    delete nameless.requestedByUserId;
    send(nameless);
    await settle();
    eq('NR2', 'своя без id в событии', kinds(), []);
    await act(A, 'custom:repair_move', PETROV);
    eq('NR2', 'чужое рядом со своим', kinds(), ['request_event']);
    clear();
    H.me = null;
    await act(A, 'custom:repair_move', null);
    eq(
      'NR2',
      'свой id неизвестен',
      stack()
        .map(card)
        .map((c) => c[0]),
      ['Участник'],
    );
  });

  await guard('NR3', async () => {
    // Возврат из сервиса с завершением: две записи одного времени.
    const at = { atUtc: 99_000 };
    audit(A, 'custom:repair_receive', PETROV, at);
    await act(A, 'custom:repair_complete', PETROV, at);
    eq(
      'NR3',
      'возврат с завершением',
      stack().map((i) => i.eventText),
      ['Выполнена'],
    );
    eq('NR3', 'и один звук', H.sounds.length, 1);
    clear();
    await act(A, 'custom:repair_receive', PETROV);
    eq(
      'NR3',
      'просто возврат',
      stack().map((i) => i.eventText),
      ['Устройство возвращено из сервиса'],
    );
    clear();
    // Файл сообщения: сервер шлёт и сообщение, и смену вложений, а в событиях его нет.
    await post(A, '', { attachments: [{ id: 5, name: 'foto.jpg', mime: 'image/jpeg' }] });
    send(filesSignal(A));
    await late();
    eq(
      'NR3',
      'сообщение с файлом',
      stack()
        .map(card)
        .map((c) => c[3]),
      ['Изображение'],
    );
    clear();
    await announce(B);
    send(statusSignal(B));
    await late();
    eq('NR3', 'новая заявка и «Создана»', kinds(), ['request_new']);
    clear();
    audit(A, 'custom:attachment_added', PETROV, file('1.jpg'));
    audit(A, 'custom:attachment_added', PETROV, file('2.jpg'));
    const third = await act(A, 'custom:attachment_added', PETROV, file('3.jpg'));
    eq(
      'NR3',
      'три события подряд',
      stack()
        .map(card)
        .map((c) => [c[1], c[3]]),
      [['3 новых события', 'Приложен файл «3.jpg»']],
    );
    request(A).readAudit = third - 1;
    send(state(A, 'events'));
    await settle();
    eq('NR3', 'прочитана часть', stack().length, 1);
    request(A).readAudit = third;
    send(state(A, 'events'));
    await settle();
    eq('NR3', 'прочитаны все', stack().length, 0);
    // Новый статус вытесняет прежний, хотя между ними чужая карточка; снимается он своим курсором.
    await act(A, 'custom:accept');
    await post(B, 'Другая');
    const done = await act(A, 'custom:complete');
    eq(
      'NR3',
      'замена статуса',
      stack().map((i) => i.eventText ?? i.text),
      ['Другая', 'Выполнена'],
    );
    request(A).readAudit = done - 1;
    send(state(A, 'events'));
    await settle();
    eq('NR3', 'прочитан только прежний статус', stack().length, 2);
    request(A).readAudit = done;
    send(state(A, 'events'));
    await settle();
    eq(
      'NR3',
      'прочитан новый статус',
      stack().map((i) => i.text),
      ['Другая'],
    );
  });

  await guard(
    'NR4',
    async () => {
      // Сводка непрочитанного ещё не пришла: старое от нового не отличить.
      await post(A, 'Рано');
      await announce(B);
      send(statusSignal(A));
      await late();
      eq('NR4', 'до границы', [kinds(), asked('request_chat_events')], [[], 0]);
      H.answer.res();
      await settle();
      eq('NR4', 'граница пришла', kinds(), []);
      const fresh = await act(A, 'custom:repair_move');
      eq(
        'NR4',
        'один новый сигнал',
        stack().map((i) => [i.request.auditId, i.count]),
        [[fresh, 1]],
      );
      await post(A, 'Новое');
      eq('NR4', 'сообщение после границы', stack().at(-1)?.text, 'Новое');
    },
    () => {
      for (let i = 0; i < 50; i++) audit(A, 'custom:repair_move');
      H.answer = deferred();
      H.on.request_chat_unread = async (a) => {
        await H.answer.promise;
        return serve('request_chat_unread', a);
      };
    },
  );

  await guard('NR5', async () => {
    request(A).muted = true;
    await post(A, 'Обычное');
    await react(A, add(A, 'Своё', { authorUserId: ME }));
    await act(A, 'custom:repair_move');
    await act(A, 'custom:complete');
    eq('NR5', 'заглушено', [kinds(), H.sounds], [[], []]);
    await post(A, 'Вам', { attention: 'mention' });
    await post(A, 'Да', { attention: 'reply' });
    eq(
      'NR5',
      'пробивают',
      [kinds(), H.sounds],
      [
        ['mention', 'reply'],
        ['call', 'call'],
      ],
    );
    clear();
    request(B).muted = true;
    await announce(B);
    eq('NR5', 'новая заявка', kinds(), ['request_new']);
  });

  await guard('NR6', async () => {
    const all = async () => {
      clear();
      await post(A, 'Обычное');
      await post(A, 'Вам', { attention: 'mention' });
      H.reactions = [];
      await react(A, add(A, 'Своё', { authorUserId: ME }));
      audit(A, 'custom:repair_move');
      await act(A, 'custom:accept');
      await announce(++nextId);
      return kinds().join(' ');
    };
    const full = [
      'message',
      'mention',
      'reaction',
      'request_event',
      'request_status',
      'request_new',
    ];
    const without = (kind) => full.filter((k) => k !== kind).join(' ');
    eq('NR6', 'всё включено', await all(), full.join(' '));
    for (const [key, kind] of [
      ['messages', 'message'],
      ['reactions', 'reaction'],
      ['other', 'request_event'],
      ['status', 'request_status'],
      ['created', 'request_new'],
    ]) {
      H.prefs = prefs({ [key]: false });
      eq('NR6', `без ${key}`, await all(), without(kind));
    }
    H.prefs = prefs({ mentions: false });
    // Упоминание стало обычным сообщением и сложилось с прежним.
    eq('NR6', 'без mentions', [await all(), stack()[0]?.count], [without('mention'), 2]);
    H.prefs = { ...PREFS, chat: { messages: false, mentions: false, reactions: false } };
    eq('NR6', 'группа «Чат» не при чём', await all(), full.join(' '));
    H.prefs = { ...PREFS, enabled: false };
    eq('NR6', 'выключено всё', await all(), '');
  });

  await guard('NR7', async () => {
    const both = async () => {
      clear();
      await post(A, 'Привет');
      await act(A, 'custom:repair_move');
      return kinds().join(' ');
    };
    const every = 'message request_event';
    H.open = { requestId: A, tab: 'chat' };
    eq('NR7', '«Чат» заявки', await both(), '');
    H.open = { requestId: A, tab: 'info' };
    eq('NR7', '«Информация»', await both(), 'message');
    H.open = null;
    eq('NR7', 'активна вкладка «Чат» Link', await both(), every);
    H.open = { requestId: B, tab: 'chat' };
    eq('NR7', 'открыта другая заявка', await both(), every);
    H.open = { requestId: A, tab: 'chat' };
    H.focused = false;
    eq('NR7', 'окно не активно', await both(), every);
    H.focused = true;
    clear();
    H.open = { requestId: B, tab: 'info' };
    await announce(B);
    eq('NR7', 'новая заявка видна всегда', kinds(), ['request_new']);
  });

  await guard('NR8', async () => {
    const one = await post(A, 'Раз');
    const two = await post(A, 'Два');
    eq(
      'NR8',
      'сложились',
      stack().map((i) => i.count),
      [2],
    );
    request(A).read = one.seq;
    send(state(A, 'read', null));
    await settle();
    eq('NR8', 'прочитана часть', stack().length, 1);
    request(A).read = two.seq;
    send(state(A, 'read', null));
    await settle();
    eq('NR8', 'прочитано в другом клиенте', stack().length, 0);

    const m = await post(A, 'Было');
    await change(A, m, { bodyText: 'Стало' });
    eq('NR8', 'правка', [stack().map((i) => i.text), H.sounds.length], [['Стало'], 3]);
    await change(A, m, { deleted: true, bodyText: '' });
    eq('NR8', 'удалено', stack().length, 0);

    // Упоминание правкой уже прочитанного: курсор дальше, снимает его просмотр.
    await change(A, two, { attention: 'mention', mentionUnseen: true });
    send(state(A, 'read'));
    await settle();
    eq('NR8', 'упоминание не просмотрено', kinds(), ['edit_mention']);
    two.mentionUnseen = false;
    send(state(A, 'read'));
    await settle();
    eq('NR8', 'упоминание просмотрено', kinds(), []);

    await react(A, add(A, 'Своё', { authorUserId: ME }));
    eq('NR8', 'реакция', kinds(), ['reaction']);
    H.reactions = [];
    send(state(A, 'reaction'));
    await settle();
    eq('NR8', 'реакция просмотрена', kinds(), []);

    await announce(B);
    request(B).readAudit = H.audit;
    send(state(B, 'events'));
    await settle();
    eq('NR8', 'новую заявку просмотрели', kinds(), []);

    // Заглушили: остаются только упоминание и ответ.
    await post(A, 'Обычное');
    await post(A, 'Вам', { attention: 'mention' });
    await act(A, 'custom:repair_move');
    request(A).muted = true;
    send(state(A, 'mute'));
    await settle();
    eq('NR8', 'заглушили', kinds(), ['mention']);
    request(A).muted = false;
    clear();

    // Обрыв связи: пропущенное прочтение снимает ресинк, новых карточек он не даёт.
    const last = await post(A, 'До обрыва');
    add(A, 'За обрыв');
    request(A).read = last.seq;
    await resync();
    eq('NR8', 'ресинк', kinds(), []);

    await post(A, 'Привет');
    await act(A, 'custom:repair_move');
    await announce(30);
    for (const id of [A, 30]) request(id).denied = true;
    send({ type: 'access_changed', userId: ME });
    await settle();
    eq('NR8', 'доступ пропал', kinds(), []);
    await post(A, 'Чужое');
    await act(A, 'custom:repair_move');
    eq('NR8', 'без доступа', kinds(), []);
    // Доступ вернулся: решённое за это время не всплывает.
    request(A).denied = false;
    const back = await act(A, 'custom:accept');
    await post(A, 'Снова');
    eq(
      'NR8',
      'доступ вернулся',
      stack().map((i) => [i.request.auditId ?? i.text, i.count]),
      [
        [back, 1],
        ['Снова', 1],
      ],
    );
    clear();

    await post(B, 'Привет');
    await act(B, 'custom:repair_move');
    audit(B, 'custom:repair_move');
    send(statusSignal(B));
    send({ type: 'request_removed', requestId: B, ...who });
    await late();
    eq('NR8', 'заявку удалили', kinds(), []);

    // Переписка ушла в другую заявку: сообщений здесь больше нет, событие об этом остаётся.
    await post(31, 'Уйдёт');
    await act(31, 'custom:repair_merged_into');
    const r = request(31);
    Object.assign(r, { messages: [], readOnly: true, last: r.last + 1 });
    send(changed(31, r.last, SIDOROVA));
    await settle();
    eq('NR8', 'переписка ушла', kinds(), ['request_status']);
    clear();

    // Прочитали, пока шёл ответ: карточки и звука нет.
    const slow = deferred();
    let first = true;
    H.on.im_sync = async (a) => {
      const res = serve('im_sync', a);
      if (first) {
        first = false;
        await slow.promise;
      }
      return res;
    };
    const quick = add(32, 'Прочитали сразу');
    send(changed(32, quick.seq, PETROV));
    await settle();
    request(32).read = quick.seq;
    send(state(32, 'read', null));
    slow.res();
    await settle();
    eq('NR8', 'прочитано раньше ответа', [kinds(), H.sounds], [[], []]);
  });

  await guard('NR9', async () => {
    H.role = 'admin';
    Object.assign(request(A), { type: 'ad_register', author: PETROV });
    audit(A, 'create');
    send(newSignal(A, PETROV, 'ad_register'));
    await settle();
    eq(
      'NR9',
      'новая: сервер не спрошен',
      [kinds(), H.calls.filter((c) => c.n !== 'request_chat_unread')],
      [[], []],
    );
    // Даже если сервер отдал бы и события, и строку.
    await act(A, 'custom:reject');
    await act(A, 'custom:attachment_added', PETROV, file('a.jpg'));
    eq('NR9', 'статус и событие', [kinds(), H.sys], [[], []]);
    send(newSignal(A, PETROV, 'repair'));
    await settle();
    eq('NR9', 'тип по ответу сервера', kinds(), []);
  });

  await guard('NR10', async () => {
    const m = await post(A, 'Раз');
    send(changed(A, m.seq, PETROV));
    await settle();
    await act(A, 'custom:repair_move');
    send(statusSignal(A));
    await late();
    await announce(B);
    send(newSignal(B));
    await settle();
    eq(
      'NR10',
      'повтор сигналов',
      stack().map((i) => [i.kind, i.count]),
      [
        ['message', 1],
        ['request_event', 1],
        ['request_new', 1],
      ],
    );
    // Повтор после закрытия карточки ничего не возвращает.
    clear();
    send(changed(A, m.seq, PETROV));
    send(statusSignal(A));
    send(newSignal(B));
    await late();
    eq('NR10', 'повтор после закрытия', kinds(), []);

    H.calls = [];
    for (let i = 0; i < 5; i++) send(statusSignal(A));
    await late();
    eq('NR10', 'пачка сигналов - одно чтение', asked('request_chat_events'), 1);

    // Первый ответ медленнее второго сигнала.
    const slow = deferred();
    let n = 0;
    H.on.request_chat_events = async (a) => {
      const res = serve('request_chat_events', a);
      if (++n === 1) await slow.promise;
      return res;
    };
    await act(A, 'custom:repair_move');
    await act(A, 'custom:repair_move');
    slow.res();
    await settle();
    eq(
      'NR10',
      'порядок ответов',
      stack().map((i) => i.count),
      [2],
    );
    clear();

    // Сбой чтения: пропущенное приходит со следующим сигналом.
    const fail = async () => {
      throw Object.assign(new Error('нет связи'), { code: 'NETWORK_ERROR' });
    };
    H.on = { request_chat_events: fail, im_sync: fail, requests_feed: fail };
    await post(A, 'Не дошло');
    await act(A, 'custom:repair_move');
    await announce(30);
    H.on = { requests_feed: fail };
    await act(A, 'custom:repair_move');
    eq('NR10', 'сбой', kinds(), []);
    H.on = {};
    await post(A, 'Дошло');
    await act(A, 'custom:repair_move');
    send(statusSignal(30));
    await late();
    eq(
      'NR10',
      'после сбоя',
      stack().map((i) => [i.kind, i.count]),
      [
        ['message', 2],
        ['request_event', 3],
        ['request_new', 1],
      ],
    );
    clear();

    // Вошло в сводку, пока шёл ответ; более низкая отметка ничего не возвращает.
    const wait = deferred();
    H.on.request_chat_events = H.on.im_sync = async (a) => {
      const res = serve(a.cursors ? 'im_sync' : 'request_chat_events', a);
      await wait.promise;
      return res;
    };
    const late1 = add(A, 'В сводке');
    send(changed(A, late1.seq, PETROV));
    await act(A, 'custom:repair_move');
    source.raiseHandled({ maxAuditId: H.audit, seqByRequest: { [A]: late1.seq } });
    source.raiseHandled({ maxAuditId: 1, seqByRequest: { [A]: 1 } });
    wait.res();
    await settle();
    H.on = {};
    send(changed(A, late1.seq, PETROV));
    send(statusSignal(A));
    await late();
    eq('NR10', 'вошло в сводку', kinds(), []);
    const old = audit(31, 'custom:repair_move');
    source.raiseHandled({ maxAuditId: old, seqByRequest: {} });
    await act(31, 'custom:repair_move');
    eq(
      'NR10',
      'отметка общая для всех заявок',
      stack().map((i) => i.count),
      [1],
    );
  });

  await guard('NR11', async () => {
    const slow = deferred();
    H.on.im_sync = async (a) => {
      const res = serve('im_sync', a);
      await slow.promise;
      return res;
    };
    await announce(B);
    await post(A, 'Прежнему');
    audit(A, 'custom:repair_move');
    send(statusSignal(A));
    scoped.resetUserScoped();
    H.me = SIDOROVA;
    H.on = {};
    // Новая граница: сводку нового пользователя запрашивает приложение.
    send({ type: 'access_changed', userId: SIDOROVA });
    await late();
    slow.res();
    await settle();
    eq('NR11', 'другой пользователь', [kinds(), H.sys], [[], []]);
    eq('NR11', 'чтение прежнего отменено', asked('request_chat_events'), 0);
    await act(A, 'custom:repair_move');
    eq(
      'NR11',
      'новому - только новое',
      stack().map((i) => i.count),
      [1],
    );
    // Link стор непрочитанного и источник сбрасывает сам, без resetUserScoped.
    source.resetRequestNotify();
    eq('NR11', 'сброс уносит карточки', kinds(), []);
    await settle();
    await act(A, 'custom:repair_move');
    eq('NR11', 'после сброса источник жив', kinds(), ['request_event']);
    const before = H.ws.size;
    stop();
    eq('NR11', 'подписки сняты', [before > 0, H.ws.size, H.resync.size], [true, 0, 0]);
  });

  await guard(
    'NR12',
    async () => {
      const m = add(A, 'Привет');
      send(changed(A, m.seq, PETROV));
      const status = statusSignal(A);
      delete status.actorUserId;
      audit(A, 'custom:repair_move');
      send(status);
      const fresh = newSignal(B);
      delete fresh.requestedByUserId;
      send(fresh);
      await late();
      eq('NR12', 'сообщение без типа, событий нет', stack().map(card), [
        ['Петров П.П.', '', 'Заявка №23', 'Привет', 'chat'],
      ]);
      eq('NR12', 'событий не спрашиваем', asked('request_chat_events'), 0);
      await post(A, 'Вам', { attention: 'mention' });
      eq('NR12', 'источник жив', kinds(), ['message', 'mention']);
      // Сервер обновили: поля в событии всё ещё может не быть.
      clear();
      H.old = false;
      await resync();
      await settle();
      const noActor = statusSignal(A);
      delete noActor.actorUserId;
      audit(A, 'custom:accept');
      send(noActor);
      await late();
      const nameless = newSignal(30);
      delete nameless.requestedByUserId;
      request(30).author = PETROV;
      send(nameless);
      await settle();
      eq('NR12', 'события без id сделавшего', kinds(), ['request_status', 'request_new']);
    },
    () => {
      H.old = true;
    },
  );

  await guard('NR13', async () => {
    const own = add(A, 'Своё', { authorUserId: ME });
    await post(A, 'Привет');
    await post(A, 'Вам', { attention: 'mention' });
    await post(A, 'Да', { attention: 'reply' });
    await react(A, own);
    eq('NR13', 'чат заявки не открыт', kinds(), ['message', 'mention', 'reply', 'reaction']);
    eq('NR13', 'чат не открывали', asked('request_chat_open'), 0);
    clear();
    // Чат той же заявки открыт: requestThreadStore раздаёт сторам чата такой же кадр.
    H.focused = false;
    const other = add(A, 'Другое', { authorUserId: ME });
    const frame = { type: 'im_state_changed', conversationId: convId(A), scope: 'reaction' };
    const off = [...H.ws].length;
    H.ws.add(function open(ev) {
      if (ev.type === 'request_chat_state' && ev.scope === 'reaction')
        injectFrame({ ...frame, origin: 'request' });
    });
    await react(A, other, '🔥');
    eq('NR13', 'кадр открытого чата', kinds(), ['reaction']);
    H.ws.delete([...H.ws][off]);
  });

  await guard('NR14', async () => {
    const quiet = async (name, on, off) => {
      await on();
      await post(A, 'Молча');
      await act(A, 'custom:repair_move');
      eq('NR14', `${name}: молчит`, kinds(), []);
      await off();
      eq('NR14', `${name}: само не всплывает`, kinds(), []);
      await post(A, 'Новое');
      await act(A, 'custom:repair_move');
      eq(
        'NR14',
        `${name}: только новое`,
        stack().map((i) => [i.kind, i.count]),
        [
          ['message', 1],
          ['request_event', 1],
        ],
      );
      clear();
    };
    const mute = async (muted) => {
      request(A).muted = muted;
      send(state(A, 'mute'));
      await settle();
    };
    await quiet(
      'заглушение',
      () => mute(true),
      () => mute(false),
    );
    await quiet(
      'выключенный повод',
      () => (H.prefs = prefs({ messages: false, other: false })),
      () => (H.prefs = PREFS),
    );
    H.open = { requestId: A, tab: 'chat' };
    await quiet(
      'открытая заявка',
      () => {},
      () => (H.open = null),
    );
    // Пока заявка была заглушена, прочитать не удалось.
    await mute(true);
    const fail = async () => {
      throw Object.assign(new Error('нет связи'), { code: 'NETWORK_ERROR' });
    };
    H.on = { im_sync: fail, request_chat_events: fail };
    await post(A, 'Молча');
    await act(A, 'custom:repair_move');
    H.on = {};
    await mute(false);
    await post(A, 'Новое');
    await act(A, 'custom:repair_move');
    eq(
      'NR14',
      'сбой при заглушении',
      stack().map((i) => [i.kind, i.count]),
      [
        ['message', 1],
        ['request_event', 1],
      ],
    );
    clear();
    // Заглушение сняли раньше, чем дошла очередь до чтения.
    await mute(true);
    audit(A, 'custom:repair_move');
    send(statusSignal(A));
    await mute(false);
    await late();
    eq('NR14', 'сняли до чтения', kinds(), []);
  });

  stop();
  return bad;
}

const mutant = (name, expect, from, to, file = SRC_FILE) => ({ name, expect, from, to, file });
const MUTANTS = [
  mutant('возврат из сервиса - прочее событие', 'NR1', 'status !== null ?', 'result ?', REASON),
  mutant('текст итога потерян', 'NR1', "status ? (line.comment ?? '') : text", 'text'),
  mutant(
    'статус видит не участник',
    'NR1',
    "if (reason === 'status' && !row.involved) continue;",
    '',
  ),
  mutant('новую заявку видит Сотрудник', 'NR1', "page.role === 'employee' || ", ''),
  mutant('новая заявка ведёт в «Чат»', 'NR1', "tab: 'info', subject", "tab: 'chat', subject"),
  {
    name: 'карточка несёт convId беседы',
    expect: 'NR1',
    file: NOTIFIER,
    from: '      convId: 0,\n      text: clip',
    to: '      text: clip',
    also: [[SRC_FILE, [['convId: 0,', 'convId: t.conversationId ?? 0,']]]],
  },
  mutant('своё событие уведомляет', 'NR2', ' || line.own ||', ' ||'),
  mutant('своё сообщение уведомляет', 'NR2', 'if (m.isOwn || ', 'if (', RULES),
  mutant(
    'своя новая заявка уведомляет',
    'NR2',
    'if (me !== null && request.requestedByUserId === me) return;',
    '',
  ),
  mutant(
    'о своей заявке спрашивают сервер',
    'NR2',
    'if (me !== null && (ev.requestedByUserId ?? null) === me) return;',
    '',
  ),
  mutant(
    'возврат и «Выполнена» отдельно',
    'NR3',
    " || (reason === 'status' && line.level === 'plain')",
    '',
  ),
  mutant('«Создана» уведомляет', 'NR3', "reason === 'created' || ", ''),
  mutant(
    'замена статуса стирает учёт новой карточки',
    'NR3',
    'const wasFold = last.key !== item.key;',
    'const wasFold = folded.length <= notifyState.items.length;',
    NOTIFIER,
  ),
  mutant(
    'сложенное снимает прочтение первого',
    'NR3',
    '    prev.auditId = add.auditId ?? prev.auditId;\n',
    '',
    NOTIFIER,
  ),
  mutant('граница не ждётся', 'NR4', 'if (floor === null) return;\n  const t', 'const t'),
  mutant(
    'граница не применяется',
    'NR4',
    'Math.max(t.handledAudit, floor ?? EVERYTHING_KNOWN)',
    't.handledAudit',
  ),
  mutant('сообщение до границы уведомляет', 'NR4', 'event === null || !ready', 'event === null'),
  mutant(
    'заглушение сообщений не учтено',
    'NR5',
    '          muted: delta.conversation.muted === true,\n          message: { id: m.id',
    '          muted: false,\n          message: { id: m.id',
  ),
  mutant(
    'заглушение событий не учтено',
    'NR5',
    'attention: null,\n        muted: row.muted,',
    'attention: null,\n        muted: false,',
  ),
  mutant(
    'упоминание не пробивает',
    'NR5',
    'if (i.convMuted && !important && !isNew)',
    'if (i.convMuted && !isNew)',
    POLICY,
  ),
  mutant(
    'новую заявку гасит заглушение',
    'NR5',
    'if (i.convMuted && !important && !isNew)',
    'if (i.convMuted && !important)',
    POLICY,
  ),
  mutant(
    'выключатель сообщений мёртв',
    'NR6',
    'return important || reasonsOf(i).messages',
    'return true',
    POLICY,
  ),
  mutant(
    'выключатель реакций мёртв',
    'NR6',
    'if (!reasonsOf(i).reactions) return NONE;',
    '',
    POLICY,
  ),
  mutant(
    'выключатель событий мёртв',
    'NR6',
    'return i.prefs.requests.other',
    'return true',
    POLICY,
  ),
  mutant(
    'выключатель статуса мёртв',
    'NR6',
    'return i.prefs.requests.status',
    'return true',
    POLICY,
  ),
  mutant(
    'выключатель новых мёртв',
    'NR6',
    'return i.prefs.requests.created',
    'return true',
    POLICY,
  ),
  mutant(
    'выключенное упоминание подписано',
    'NR6',
    "d.demoted ? 'message' : item.kind",
    'item.kind',
    NOTIFIER,
  ),
  mutant('заявка берёт группу «Чат»', 'NR6', "scope: 'request'", "scope: 'chat'", NOTIFIER),
  mutant('открытая заявка уведомляет', 'NR7', 'open?.requestId === t.id && (', 'false && ('),
  mutant(
    'любая открытая заявка глушит',
    'NR7',
    'open?.requestId === t.id && (',
    'open !== null && (',
  ),
  mutant(
    'на «Информации» молчат и сообщения',
    'NR7',
    " && (input.message === undefined || open.tab === 'chat')",
    '',
  ),
  mutant(
    'фокус окна не учтён',
    'NR7',
    'input.open && deps.windowFocused()',
    'input.open',
    NOTIFIER,
  ),
  mutant('прочтение не снимает', 'NR8', '  removeNotifyForRequest(t.id, { seq: t.readTo });\n', ''),
  mutant(
    'удаление не снимает',
    'NR8',
    '      removeMessageCard(m.id);\n      t.shown.delete(m.id);\n      continue;\n    }\n    const was',
    '      continue;\n    }\n    const was',
  ),
  mutant(
    'правка не видна',
    'NR8',
    'if (m.rev > was.rev) updateCardText',
    'if (false) updateCardText',
  ),
  mutant(
    'просмотренное упоминание висит',
    'NR8',
    'was.mentionUnseen && m.mentionUnseen !== true',
    'false',
  ),
  mutant('снято без роста курсора', 'NR8', ' && upTo > m.readBase', '', NOTIFIER),
  mutant(
    'просмотренная реакция висит',
    'NR8',
    "  dismissCards(t, (i) => i.kind === 'reaction' && !present.has(i.key));\n",
    '',
  ),
  mutant('просмотренная новая заявка висит', 'NR8', 'dismissNotify(newKey(t.id));', '{}'),
  mutant(
    'заглушили, а карточки висят',
    'NR8',
    'if (conversation.muted === true) dismissCards',
    'if (false) dismissCards',
  ),
  mutant('ресинк не сверяет', 'NR8', 'onWsResync(reconcileAll)', 'onWsResync(() => {})'),
  mutant(
    'потеря доступа держит карточки',
    'NR8',
    "case 'access_changed':\n      reconcileAll();",
    "case 'access_changed':",
  ),
  mutant(
    'удалённая заявка держит карточки',
    'NR8',
    "case 'request_removed': {",
    "case 'ws_lost': {\n      if (!('requestId' in ev)) break;",
  ),
  mutant(
    'ушедшая переписка держит карточку',
    'NR8',
    'messages.length === 0 && conversation.readOnly',
    'false',
  ),
  mutant('ответ старше прочтения', 'NR8', 'before === t.reads || !live(t)', 'true'),
  mutant(
    'возврат доступа показывает давнее событие',
    'NR8',
    '  t.handledAudit = Math.max(t.handledAudit, unreadStore.maxAuditId);\n',
    '',
  ),
  mutant(
    'возврат доступа показывает давнее',
    'NR8',
    '  t.handledSeq = Math.max(t.handledSeq, ...t.signals.map((s) => s.rev));\n  t.signals = [];\n',
    '',
  ),
  mutant('ad_register: сервер спрошен', 'NR9', "if (ev.requestType === 'ad_register') return;", ''),
  mutant(
    'ad_register: событие показано',
    'NR9',
    "row.request.requestType === 'ad_register' || !isNew(e)",
    '!isNew(e)',
  ),
  mutant(
    'ad_register: новая показана',
    'NR9',
    " || row.request.requestType === 'ad_register') return;",
    ') return;',
  ),
  mutant('повтор не отсекается', 'NR10', 'ev.rev <= t.handledSeq || ', ''),
  mutant(
    'повтор события не отсекается',
    'NR10',
    '  t.handledAudit = Math.max(t.handledAudit, ...res.events.map((e) => e.auditId ?? 0));\n  t.eventsBehind = false;\n}\n\nfunction scheduleEvents',
    '  t.eventsBehind = false;\n}\n\nfunction scheduleEvents',
  ),
  mutant('повтор новой заявки не отсекается', 'NR10', "if (t.announce === 'done') return;", ''),
  mutant('чтение на каждый сигнал', 'NR10', 't.timer ??= setTimeout', 't.timer = setTimeout'),
  mutant(
    'сбой теряет сигнал',
    'NR10',
    '  const batch = t.signals.slice();\n',
    '  const batch = t.signals.splice(0);\n',
  ),
  mutant(
    'сводка не поднимает границу',
    'NR10',
    'floor = Math.max(floor ?? 0, upTo.maxAuditId);',
    'void 0;',
  ),
  mutant(
    'граница идёт назад',
    'NR10',
    'floor = Math.max(floor ?? 0, upTo.maxAuditId);',
    'floor = upTo.maxAuditId;',
  ),
  mutant(
    'сводка не снимает ждущие сигналы',
    'NR10',
    'if (!t.signals.includes(signal)) continue;',
    '',
  ),
  mutant('ответ прежнего пользователя', 'NR11', 'tracks.get(t.id) === t;', 'true;'),
  {
    ...mutant(
      'таймер переживает смену пользователя',
      'NR11',
      '    stopTimer(t);\n    removeNotifyForRequest(t.id);\n  }\n  tracks.clear',
      '    removeNotifyForRequest(t.id);\n  }\n  tracks.clear',
    ),
    equivalent: true,
    reason: 'сработавший таймер прежней заявки отсекает live',
  },
  mutant('граница прежнего пользователя', 'NR11', '  generation += 1;\n', ''),
  mutant(
    'сброс оставляет карточки',
    'NR11',
    '    stopTimer(t);\n    removeNotifyForRequest(t.id);\n  }\n  tracks.clear',
    '    stopTimer(t);\n  }\n  tracks.clear',
  ),
  mutant(
    'старый сервер: граница ноль',
    'NR12',
    'floor === null && unreadStore.maxAuditId > 0',
    'floor === null',
  ),
  mutant('без типа карточки нет', 'NR12', 'await readRow(t).catch(() => null)', 'await readRow(t)'),
  mutant('не подписан на request_chat_changed', 'NR13', '      onChanged(ev);\n', ''),
  mutant('не подписан на reaction', 'NR13', '    enqueue(t, readReactions);\n', ''),
  mutant(
    "пропуск origin === 'request' убран",
    'NR13',
    "if (frame.origin === 'request') return;",
    '',
    NOTIFIER,
  ),
  mutant(
    'отметка поднимается только при показе',
    'NR14',
    '  t.handledAudit = Math.max(t.handledAudit, ...res.events.map((e) => e.auditId ?? 0));\n  t.eventsBehind = false;\n}\n\nfunction scheduleEvents',
    '  if (cardsOf(t).length > 0)\n    t.handledAudit = Math.max(t.handledAudit, ...res.events.map((e) => e.auditId ?? 0));\n  t.eventsBehind = false;\n}\n\nfunction scheduleEvents',
  ),
  mutant(
    'снятие заглушения оживляет давнее',
    'NR14',
    "if (ev.scope === 'mute') skipUnread(t);",
    "if (ev.scope === 'mute') void 0;",
  ),
  mutant(
    'заглушение снято до чтения',
    'NR14',
    '  if (t.timer !== null) {\n    stopTimer(t);\n    t.eventsBehind = true;\n  }\n',
    '',
  ),
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
