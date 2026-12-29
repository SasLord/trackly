#!/usr/bin/env node
// [check-request-investigation] Гейт расследования заявок в Trackly (Фаза 56, план 33; RCH-06,
// D-22, D-23, D-24, T-56-33-01, T-56-33-02).
//
// Исполняет НАСТОЯЩИЕ InvestigationTab, оба списка, карточку открытия, ForeignFeed, ForeignFeedBody,
// StateBar, EventRow, RevisionsModal, стор режима и стор ленты. Заглушены сеть, тосты, поле ввода
// (InputProbe) и остальные компоненты (_component-harness); часы подменные (_fake-clock).
//
//   [R1] «Беседы / Заявки»: смонтированы оба списка, скрытый inert; запрос и строки при
//        переключении сохраняются, лишних запросов нет, адрес не меняется; после выключения режима
//        выбраны снова «Беседы»;
//   [R2] поздний ответ прежнего запроса отброшен; догрузка дописывает без повторов;
//   [R3] migrated: false - заголовок и текст как во вкладке «Чат» заявки, поиска и таблицы нет;
//   [R4] строка: слова типов как в RequestListRow, «и ещё N», метка «Заявка удалена», пустые
//        состояния, ошибка с «Повторить»;
//   [R5] карточка: слова заявки, одно открытие - один вызов, «Назад» возвращает фокус на заявку;
//   [R6] лента: шапка, метки, события между сообщениями, полоса с местом, «К списку заявок»;
//        событие старше загруженного окна скрыто, пока его не догрузили;
//   [R7] щелчок полосы: догружает (или ждёт уже идущую страницу), подсвечивает и фокусирует
//        событие; сбой - тост;
//   [R8] просмотр не вызывает im_mark_read, request_chat_events_read и ничего, кроме модерации;
//   [R9] режим выключился: ни списка, ни событий, ни сообщений на экране, поздний ответ не принят;
//   [R10] подтверждение удаления: о «Вложениях» - только у сообщения заявки с файлами;
//   [R11] обычная беседа: прежняя шапка, ни полосы, ни событий, «К списку бесед»;
//   [R12] «История правок»: «Файл удалён» у удалённого из «Вложений», «Убрано при правке» у правки;
//   [L1] в link-ui слова requestsList нет.
// Ограничение: вид, прокрутка и фокус на экране проверяются в приложении.
//
// Usage: node scripts/check-request-investigation.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { installComponents } from './_component-harness.mjs';
import { installFakeClock } from './_fake-clock.mjs';
import { REPO, walk } from './_roots.mjs';
import { gateMain, PKGS, pkgUrl, SRC, UI } from './_rune-harness.mjs';

const MOD = 'features/link/moderation/';
const TAB = MOD + 'InvestigationTab.svelte';
const LIST = MOD + 'RequestsModList.svelte';
const CARD = MOD + 'OpenConversationCard.svelte';
const FEED = MOD + 'ForeignFeed.svelte';
const PKG = '../../packages/chatmod/src/';
const BODY = PKG + 'ForeignFeedBody.svelte';
const VIEW = PKG + 'investigationView.ts';
const REVISIONS = PKG + 'RevisionsModal.svelte';
const abs = (rel) => path.join(SRC, rel);
const pkg = (name, rel) => path.join(PKGS, name, 'src', rel);
const PROBE = path.join(UI, 'scripts/fixtures/request-investigation/InputProbe.svelte');

const STUBS = {
  '@trackly/transport/client': `export const apiCall = (n, a) => globalThis.__h.call(n, a);`,
  '@trackly/transport/ws': `export const onWsResync = (f) => {
    globalThis.__h.resync.add(f);
    return () => globalThis.__h.resync.delete(f);
  };
  export const onWsEvent = () => () => {};`,
  '@trackly/kit/stores/toast.svelte': `export const pushToast = (k, t) => globalThis.__h.toasts.push([k, t]);`,
  '@trackly/kit/stores/theme.svelte': `export const themeStore = { resolved: 'light' };`,
  '@trackly/kit/components/Input.svelte': `export { default } from ${JSON.stringify(pathToFileURL(PROBE).href)};`,
  '@trackly/attachments/AttachmentTypeIcon.svelte': `export default () => {};
  export const iconKindForMime = () => 'file';`,
};

const SEARCH = 'mod-requests-search';
const T0 = 1_700_000_000;

const row = (requestId, extra = {}) => ({
  conversationId: requestId + 1000,
  requestId,
  requestType: 'repair',
  requestDeleted: false,
  participantNames: ['Иванов И.И.', 'Петров П.П.'],
  participantTotal: 2,
  lastMessageAtUtc: T0,
  ...extra,
});
const page = (rows, total = rows.length, migrated = true) => ({
  value: { migrated, rows, total },
});
const conversation = (extra = {}) => ({
  id: 7,
  title: 'Склад',
  kind: 'room',
  foreign: true,
  archived: false,
  participants: ['Иванов И.И.'],
  restCount: 0,
  lastMessageAtUtc: T0,
  ...extra,
});
const message = (id, atUtc, extra = {}) => ({
  id,
  conversationId: 1023,
  seq: id,
  rev: 1,
  kind: 'text',
  authorUserId: 2,
  authorFullName: 'Иванов И.И.',
  bodyJson: '{}',
  bodyText: `текст-${id}`,
  createdAtUtc: atUtc,
  attachments: [],
  ...extra,
});
const event = (auditId, action, atUtc, extra = {}) => ({
  auditId,
  action,
  atUtc,
  actorUserId: 3,
  actorName: 'Петров П.П.',
  notes: null,
  relatedRequestId: null,
  placePath: null,
  showNotes: false,
  resolutionNotes: null,
  attachment: null,
  ...extra,
});
const opened = (extra = {}, request = {}) => ({
  conversation: conversation({ id: 1023, kind: 'request', title: 'Заявка №23' }),
  participants: [
    { userId: 2, name: 'Иванов И.И.', role: 'member', active: false },
    { userId: 3, name: 'Петров П.П.', role: 'member', active: true },
  ],
  messages: [message(51, T0 + 100), message(52, T0 + 300, { deleted: true })],
  hasMore: false,
  request: {
    id: 23,
    requestType: 'repair',
    status: 'in_repair',
    resolutionNotes: null,
    deleted: false,
    authorName: 'Иванов И.И.',
    placePath: 'Офис / Склад',
    servicePlacePath: 'Город / Сервис-центр',
    mergedIntoRequestId: null,
    ...request,
  },
  events: [event(1, 'create', T0), event(2, 'custom:repair_send', T0 + 200)],
  ...extra,
});

/** Ответ на открытие обычной беседы: полей заявки в нём нет вовсе. */
const withoutRequest = (response) => {
  const plain = { ...response };
  delete plain.request;
  delete plain.events;
  return plain;
};

/** Поиск по селекторам вида `[a="v"] button`: в стенде его нет, а переходы и фокус на нём стоят. */
function installSelectors() {
  const E = globalThis.Element.prototype;
  const matches = (el, part) => {
    const m = /^(\w+)?(?:\[([\w-]+)(?:="([^"]*)")?\])?$/.exec(part);
    if (!m) throw new Error(`селектор не поддержан: ${part}`);
    if (m[1] && el.localName !== m[1]) return false;
    if (!m[2]) return true;
    return m[3] === undefined ? el.hasAttribute(m[2]) : el.getAttribute(m[2]) === m[3];
  };
  const below = (n) =>
    n.childNodes.flatMap((c) => [...(c instanceof globalThis.Element ? [c] : []), ...below(c)]);
  E.querySelectorAll = function (sel) {
    return sel
      .split(' ')
      .reduce(
        (from, part) => [...new Set(from.flatMap(below))].filter((el) => matches(el, part)),
        [this],
      );
  };
  E.querySelector = function (sel) {
    return this.querySelectorAll(sel)[0] ?? null;
  };
  E.getBoundingClientRect = () => ({ top: 0, bottom: 0 });
  Object.assign(E, { scrollHeight: 1000, clientHeight: 500, offsetHeight: 20, scrollTop: 0 });
}

async function runCases(overrides) {
  const H = { calls: [], toasts: [], inputs: {}, answers: {}, resync: new Set() };
  globalThis.__h = H;
  // Его спрашивает svelte, когда вешает обработчик прокрутки.
  globalThis.HTMLMediaElement = class {};
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  const ui = await installComponents({
    real: [
      abs(TAB),
      abs(LIST),
      abs(MOD + 'ConversationsList.svelte'),
      abs(CARD),
      abs(FEED),
      abs(BODY),
      abs(REVISIONS),
      pkg('chat', 'components/StateBar.svelte'),
      pkg('chat', 'components/EventRow.svelte'),
      pkg('kit', 'components/Tabs.svelte'),
      PROBE,
    ],
    stubs: STUBS,
    overrides,
  });
  installSelectors();
  const mode = await import(pkgUrl('chatmod', 'modeStore.svelte.ts'));
  const T = await import(pkgUrl('chatmod', 'texts.ts'));
  const F = await import(pkgUrl('chatmod', 'foreignFeedView.ts'));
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

  const defaults = {
    chatmod_conversations_list: { value: { rows: [conversation()], total: 1 } },
    chatmod_requests_list: page([row(23), row(24)]),
    chatmod_conversation_open: { value: opened() },
    link_prefs_get: { value: {} },
  };
  H.call = async (name, args) => {
    H.calls.push({ name, args });
    if (name === 'chatmod_mode_set') H.active = args.enabled;
    if (name.startsWith('chatmod_mode_')) return { active: H.active };
    const next = H.answers[name]?.shift() ?? defaults[name] ?? { value: null };
    if (next.hold) await next.hold;
    if (next.error) throw next.error;
    return next.value;
  };
  const held = () => {
    let release;
    const hold = new Promise((r) => (release = r));
    return { hold, release };
  };
  const sent = (name = 'chatmod_requests_list') =>
    H.calls.filter((c) => c.name === name).map((c) => c.args);
  /** Режим выключился на сервере: так сообщает хук транспорта при 409. */
  const modeOff = () => {
    H.active = false;
    mode.noteServerOff();
  };
  const settle = async () => {
    await clock.flush();
    await ui.settle();
    await clock.flush();
    await ui.settle();
  };

  /** Вкладка с включённым режимом; `answers` - ответы сервера по очереди. */
  const start = async (answers = {}, list = 'Заявки') => {
    await ui.closeAll();
    Object.assign(H, { answers: {}, inputs: {} });
    await mode.setEnabled(true);
    Object.assign(H, { calls: [], toasts: [], answers });
    globalThis.window.location.hash = '#/link?tab=moderation&mod=investigation';
    const v = await ui.open(abs(TAB));
    await settle();
    const press = (code, label, n) =>
      v
        .click(label, n)
        .then(settle)
        .catch((e) => ok(code, false, e.message));
    if (list !== 'Беседы') await press('R1', list);
    return {
      ...v,
      press,
      has: (t) => v.text().includes(t),
      type: async (id, q, ms = 300) => {
        H.inputs[id].type(q);
        await ui.settle();
        await clock.advance(ms);
        await settle();
      },
    };
  };
  /** Открытая лента заявки. */
  const openFeed = async (response, answers = {}) => {
    const v = await start({ chatmod_conversation_open: [{ value: response }], ...answers });
    await v.press('R5', v.labels().find((l) => l.startsWith('Заявка №23')) ?? 'Заявка №23');
    await v.press('R5', T.OPEN_REQUEST_BUTTON);
    return v;
  };
  const root = () => globalThis.document.body;
  const pane = (conv) => {
    for (let n = root().querySelector(`[data-conv="${conv}"]`); n; n = n.parentNode)
      if (n.className?.includes('list-pane')) return n;
    return null;
  };
  const inert = (n) => n?.inert === true || n?.hasAttribute('inert') === true;
  const bar = (v) => v.labels().find((l) => l.startsWith('Состояние заявки')) ?? 'полоса состояния';

  // R1
  {
    const v = await start({}, 'Беседы');
    const hash = globalThis.window.location.hash;
    ok('R1', v.has('Склад') && v.has('Заявка №23'), `оба списка в разметке: ${v.text()}`);
    ok('R1', !inert(pane(7)) && inert(pane(1023)), 'по умолчанию не «Беседы»');
    await v.type('mod-conversations-search', 'склад');
    await v.press('R1', 'Заявки');
    ok('R1', inert(pane(7)) && !inert(pane(1023)), 'скрытый список не inert');
    await v.type(SEARCH, 'иван');
    const asked = [sent().length, sent('chatmod_conversations_list').length];
    await v.press('R1', 'Беседы');
    await v.press('R1', 'Заявки');
    eq(
      'R1',
      'тексты поиска',
      ['mod-conversations-search', SEARCH].map((id) => H.inputs[id].value()),
      ['склад', 'иван'],
    );
    eq(
      'R1',
      'запросы при переключении',
      [sent().length, sent('chatmod_conversations_list').length],
      asked,
    );
    eq('R1', 'адрес', globalThis.window.location.hash, hash);
    modeOff();
    await settle();
    await mode.setEnabled(true);
    await settle();
    ok('R1', !inert(pane(7)) && inert(pane(1023)), 'после выключения режима не «Беседы»');
  }

  // R2
  {
    const old = held();
    const v = await start({
      chatmod_requests_list: [
        page([row(1)]),
        { hold: old.hold, ...page([row(2)]) },
        page([row(3)]),
      ],
    });
    await v.type(SEARCH, '2', 50);
    await v.type(SEARCH, '23');
    await v.type(SEARCH, ' 24 ');
    old.release();
    await settle();
    eq(
      'R2',
      'запросы',
      sent().map((a) => a.query ?? null),
      [null, '23', '24'],
    );
    ok('R2', v.has('Заявка №3') && !v.has('Заявка №2'), `поздний ответ: ${v.text()}`);
  }
  {
    const late = held();
    const v = await start({
      chatmod_requests_list: [
        page([row(1), row(2)], 4),
        page([row(2), row(3)], 4),
        { hold: late.hold, ...page([row(4)], 4) },
        page([row(9)]),
      ],
    });
    const more = async () => {
      ui.seen('Table').at(-1).onNearEnd();
      await settle();
    };
    await more();
    const shown = () =>
      v
        .labels()
        .filter((l) => l.startsWith('Заявка №'))
        .map((l) => /\d+/.exec(l)[0]);
    eq('R2', 'после догрузки', shown(), ['1', '2', '3']);
    await more();
    eq(
      'R2',
      'смещения',
      sent().map((a) => a.offset),
      [0, 2, 3],
    );
    await v.type(SEARCH, '9');
    late.release();
    await settle();
    eq('R2', 'догрузка прежнего запроса', shown(), ['9']);
  }

  // R3
  {
    const v = await start({ chatmod_requests_list: [page([], 0, false)] });
    const notice = fs
      .readFileSync(abs('features/requests/chat/RequestChatNotice.svelte'), 'utf8')
      .replace(/\s+/g, ' ');
    for (const t of [T.NOT_MIGRATED_TITLE, T.NOT_MIGRATED_TEXT, T.NOT_MIGRATED_ADMIN]) {
      ok('R3', v.has(t), `нет текста «${t}»`);
      ok('R3', notice.includes(t), `слова расходятся с вкладкой «Чат»: «${t}»`);
    }
    ok('R3', ui.seen('Table').length === 1, 'таблица заявок показана');
    ok('R3', root().querySelectorAll('[data-query]').length === 1, 'поиск заявок показан');
  }

  // R4
  {
    const src = fs.readFileSync(abs('features/requests/RequestListRow.svelte'), 'utf8');
    const block = /const typeLabel = \$derived\(([\s\S]*?)\);/.exec(src)?.[1] ?? '';
    const words = [...block.matchAll(/=== '(\w+)'\s*\?\s*'([^']+)'/g)]
      .map((m) => [m[1], m[2]])
      .filter(([type]) => type !== 'ad_register');
    words.push(['free_form', /:\s*'([^']+)',?\s*$/.exec(block)?.[1]]);
    eq('R4', 'типов в RequestListRow', words.length, 3);
    const v = await start({
      chatmod_requests_list: [
        page([
          ...words.map(([requestType], i) => row(60 + i, { requestType })),
          row(70, { requestType: 'constructor' }),
          row(71, {
            requestDeleted: true,
            participantNames: ['Иванов И.И.', 'Петров П.П.', 'Сидорова А.В.'],
            participantTotal: 5,
            lastMessageAtUtc: null,
          }),
        ]),
      ],
    });
    words.forEach(([type, word], i) =>
      ok('R4', v.labels().includes(`Заявка №${60 + i} · ${word}`), `слово для ${type}`),
    );
    ok('R4', v.labels().includes('Заявка №70'), 'незнакомый тип: только номер');
    ok('R4', v.has('Иванов И.И., Петров П.П., Сидорова А.В. и ещё 2'), `участники: ${v.text()}`);
    eq(
      'R4',
      'метка удалённой',
      ui
        .seen('Badge')
        .filter((b) => b.variant === 'destructive')
        .map((b) => b.size),
      ['sm'],
    );
    ok('R4', v.has(T.REQUEST_DELETED_BADGE), 'нет «Заявка удалена»');
  }
  {
    const v = await start({
      chatmod_requests_list: [page([]), page([]), { error: new Error('сбой') }, page([row(5)])],
    });
    const table = () => ui.seen('Table').find((t) => t.emptyTitle !== T.CONV_EMPTY);
    eq('R4', 'пусто', [table()?.empty, table()?.emptyTitle], [true, T.REQ_EMPTY]);
    await v.type(SEARCH, '9');
    eq(
      'R4',
      'не найдено',
      [table()?.emptyTitle, table()?.emptyBody],
      [T.NOTHING_FOUND, T.REQ_NOTHING_FOUND_BODY],
    );
    await v.type(SEARCH, '99');
    ok('R4', v.has(T.REQ_LOAD_FAILED), `сбой: ${v.text()}`);
    await v.press('R4', F.TEXT_RETRY);
    ok('R4', v.has('Заявка №5') && !v.has(T.REQ_LOAD_FAILED), `повтор: ${v.text()}`);
  }

  // R5
  {
    const wait = held();
    const v = await start({
      chatmod_requests_list: [page([row(23), row(24, { requestDeleted: true })])],
      chatmod_conversation_open: [
        { error: new Error('сбой') },
        { hold: wait.hold, value: opened() },
      ],
    });
    await v.press('R5', 'Заявка №24 · Ремонт');
    ok('R5', v.has(T.OPEN_TITLE_REQUEST_DELETED), `удалённая: ${v.text()}`);
    await v.press('R5', T.BACK_BUTTON);
    eq(
      'R5',
      'фокус после «Назад»',
      globalThis.document.activeElement?.parentNode?.getAttribute?.('data-conv'),
      '1024',
    );
    await v.press('R5', 'Заявка №23 · Ремонт');
    ok(
      'R5',
      v.has(T.OPEN_TITLE_REQUEST) &&
        v.has('Участники: Иванов И.И., Петров П.П. Просмотр запишется') &&
        !v.has(T.OPEN_TITLE_OWN) &&
        !v.has(T.OPEN_TITLE),
      `карточка: ${v.text()}`,
    );
    eq('R5', 'открыто без нажатия', sent('chatmod_conversation_open'), []);
    await v.press('R5', T.OPEN_REQUEST_BUTTON);
    eq('R5', 'сбой открытия', H.toasts, [['error', T.TOAST_OPEN_REQUEST_FAILED]]);
    await v.press('R5', T.OPEN_REQUEST_BUTTON);
    await v.press('R5', T.OPEN_REQUEST_BUTTON);
    wait.release();
    await settle();
    eq('R5', 'вызовы открытия', sent('chatmod_conversation_open'), [
      { conversationId: 1023 },
      { conversationId: 1023 },
    ]);
    await v.press('R5', T.BACK_TO_REQUESTS);
    ok('R5', !inert(pane(1023)) && ui.seen('MessageGroup').length === 0, 'возврат не к заявкам');
  }

  // R6
  {
    const v = await openFeed(opened());
    ok(
      'R6',
      ui.seen('ConversationHeader').length === 0 &&
        v.has('Заявка №23 · Ремонт') &&
        v.has('Автор: Иванов И.И.') &&
        v.has(T.TAB_INVESTIGATION),
      `шапка: ${v.text()}`,
    );
    ok('R6', v.labels().includes(T.BACK_TO_REQUESTS), 'нет «К списку заявок»');
    ok('R6', bar(v).includes('В ремонте · «Сервис-центр»'), `полоса: ${bar(v)}`);
    ok('R6', v.has('Создана') && v.has('Устройство передано в сервис'), `события: ${v.text()}`);
    eq(
      'R6',
      'событие разрывает группу',
      ui.seen('MessageGroup').map((g) => g.group.messages.map((m) => m.id)),
      [[51], [52]],
    );
    ok(
      'R6',
      ui.seen('MessageGroup').every((g) => g.foreign === true && g.writable === false),
      'лента не только для чтения',
    );
  }
  {
    const v = await openFeed(
      opened({}, { status: 'in_progress', servicePlacePath: null, deleted: true }),
    );
    const inFeed = root().querySelector('[data-foreign-feed]')?.textContent ?? '';
    ok('R6', inFeed.includes(T.REQUEST_DELETED_BADGE), 'в шапке нет «Заявка удалена»');
    ok('R6', bar(v) === 'полоса состояния', 'полоса ведёт к событию, которого нет');
    ok('R6', inFeed.includes('В работе') && inFeed.includes('«Склад»'), `место: ${inFeed}`);
    const w = await openFeed(
      opened({}, { status: 'in_progress', servicePlacePath: null, placePath: null }),
    );
    ok('R6', !w.has('устройство не указано'), 'полоса утверждает то, чего сервер не говорил');
    const x = await openFeed(opened({ messages: [] }, { mergedIntoRequestId: 30 }));
    ok('R6', x.has('Создана') && x.has(T.requestMergedLine(30)), `без сообщений: ${x.text()}`);
  }

  // R6, R7: событие за краем окна
  const history = (messages, hasMore) => ({ value: { messages, hasMore } });
  {
    const far = opened({ hasMore: true, events: [event(2, 'custom:repair_send', T0 - 900)] });
    const v = await openFeed(far, {
      chatmod_history: [
        history([message(40, T0 - 500)], true),
        history([message(30, T0 - 1000)], true),
      ],
    });
    ok('R6', !v.has('Устройство передано в сервис'), 'событие за краем окна уже показано');
    await v.press('R7', bar(v));
    eq(
      'R7',
      'страницы до события',
      sent('chatmod_history').map((a) => a.beforeSeq),
      [51, 40],
    );
    const line = root().querySelector('[data-audit-id="2"]');
    ok('R7', line !== null && globalThis.document.activeElement === line, 'фокус не на событии');
    ok('R7', line?.className.includes('highlighted') === true, 'событие не подсвечено');
    await clock.advance(2100);
    await settle();
    ok('R7', line?.className.includes('highlighted') === false, 'подсветка не снята');
    eq(
      'R7',
      'тосты',
      H.toasts.filter(([k]) => k === 'error'),
      [],
    );

    // Щелчок, пока страницу уже грузит прокрутка: переход её ждёт, а не сдаётся.
    const slow = held();
    const y = await openFeed(far, {
      chatmod_history: [{ hold: slow.hold, ...history([message(30, T0 - 1000)], false) }],
    });
    const feed = root().querySelector('[role="log"]');
    feed.scrollTop = 0;
    feed.fire({ type: 'scroll', target: feed, currentTarget: feed }, false);
    await y.press('R7', bar(y));
    eq('R7', 'страница одна', sent('chatmod_history').length, 1);
    slow.release();
    await settle();
    ok(
      'R7',
      globalThis.document.activeElement?.getAttribute('data-audit-id') === '2' &&
        !H.toasts.some(([k]) => k === 'error'),
      `переход во время догрузки: ${JSON.stringify(H.toasts)}`,
    );

    const w = await openFeed(far, { chatmod_history: [{ error: new Error('обрыв') }] });
    await w.press('R7', bar(w));
    eq(
      'R7',
      'сбой перехода',
      H.toasts.filter(([k]) => k === 'error'),
      [['error', F.TOAST_EVENT_JUMP_FAILED]],
    );
    ok('R7', w.has('В ремонте') && ui.seen('MessageGroup').length === 1, 'лента не на месте');
  }

  // R8
  {
    const v = await openFeed(opened());
    await v.press('R8', bar(v));
    await v.press('R8', T.REFRESH_BUTTON);
    await clock.advance(5000);
    await settle();
    eq(
      'R8',
      'посторонние вызовы',
      H.calls.map((c) => c.name).filter((n) => !/^(chatmod_|link_prefs_get$)/.test(n)),
      [],
    );
  }

  // R9
  {
    const v = await openFeed(opened());
    ok('R9', ui.seen('MessageGroup').length === 2, 'лента не открыта');
    modeOff();
    await settle();
    for (const t of ['Иванов', 'Заявка №', 'сервис', 'В ремонте'])
      ok('R9', !v.has(t), `после выключения видно «${t}»: ${v.text()}`);
    eq('R9', 'сообщения', ui.seen('MessageGroup').length, 0);

    // Одно тело ленты и один список: стирают сами, даже если их ещё не убрали с экрана.
    await ui.closeAll();
    await mode.setEnabled(true);
    H.answers = {};
    const body = await ui.open(abs(BODY), {
      opened: opened(),
      onToast() {},
      requestHeader: { title: 'Заявка №23', author: 'Иванов И.И.', deleted: false },
      events: [],
    });
    ok('R9', body.text().includes('Иванов'), 'тело ленты пустое');
    mode.clearLoaded();
    await settle();
    ok('R9', !body.text().includes('Иванов'), `тело ленты после очистки: ${body.text()}`);
    await body.close();

    const late = held();
    H.answers = {
      chatmod_requests_list: [page([row(23)]), { hold: late.hold, ...page([row(24)]) }],
    };
    const list = await ui.open(abs(LIST), { onSelect() {} });
    await settle();
    ok('R9', list.text().includes('Заявка №23'), 'список пуст');
    for (const f of H.resync) f();
    mode.clearLoaded();
    late.release();
    await settle();
    ok('R9', !list.text().includes('Заявка №'), `список после очистки: ${list.text()}`);
  }

  // R10
  {
    const file = { id: 5, name: 'foto.jpg', mime: 'image/jpeg', size: 10 };
    const ask = async (attachments, response) => {
      const m = message(51, T0 + 100, { attachments });
      await openFeed({ ...response, messages: [m] });
      ui.seen('MessageGroup')[0].foreignHandlers.delete(
        ui.seen('MessageGroup')[0].group.messages[0],
      );
      await settle();
      return ui.one('LkConfirm').text;
    };
    eq('R10', 'с файлом', await ask([file], opened()), `${F.DELETE_TEXT} ${T.REQUEST_DELETE_NOTE}`);
    eq('R10', 'без файла', await ask([], opened()), F.DELETE_TEXT);
    const plain = withoutRequest(opened());
    eq('R10', 'обычная беседа', await ask([file], plain), F.DELETE_TEXT);
  }

  // R11
  {
    const plain = withoutRequest(opened({ conversation: conversation() }));
    const v = await start({ chatmod_conversation_open: [{ value: plain }] }, 'Беседы');
    await v.press('R11', 'Склад');
    ok('R11', v.has(T.OPEN_TITLE) && v.has('Беседа: Склад'), `карточка: ${v.text()}`);
    await v.press('R11', T.OPEN_BUTTON);
    ok('R11', ui.seen('ConversationHeader').length === 1, 'нет прежней шапки');
    ok(
      'R11',
      root().querySelector('[data-state-bar]') === null &&
        root().querySelector('[data-audit-id]') === null,
      'у беседы полоса или события',
    );
    eq('R11', 'групп', ui.seen('MessageGroup').length, 1);
    ok('R11', v.labels().includes(T.BACK_TO_LIST), 'нет «К списку бесед»');
    await v.press('R11', T.BACK_TO_LIST);
    ok('R11', !inert(pane(7)), 'возврат не к беседам');
  }

  // R12
  {
    await ui.closeAll();
    const att = (id, extra) => ({ id, name: `f${id}`, mime: 'image/png', size: 1, ...extra });
    const v = await ui.open(abs(REVISIONS), {
      open: true,
      message: null,
      loading: false,
      error: false,
      onClose() {},
      onRetry() {},
      revisions: [
        {
          atUtc: T0,
          original: true,
          bodyJson: '',
          bodyText: '',
          attachments: [att(1, { fileDeleted: true }), att(2, { removedByEdit: true }), att(3, {})],
        },
      ],
    });
    const count = (t) => v.text().split(t).length - 1;
    eq('R12', 'подписи', [count('Файл удалён'), count(F.REV_REMOVED)], [1, 1]);
  }

  // L1
  const link = walk({ exts: ['.ts', '.svelte'], roots: [path.join(REPO, 'link-ui/src')] });
  ok('L1', link.length > 0, 'в link-ui/src нет файлов');
  for (const f of link)
    ok('L1', !/requestsList/.test(fs.readFileSync(f, 'utf8')), `requestsList в ${f}`);

  await ui.closeAll();
  return bad;
}

await gateMain({
  tag: '[check-request-investigation]',
  scriptUrl: import.meta.url,
  runCases,
  mutants: [
    {
      name: 'скрытый список размонтируется: запрос теряется',
      file: TAB,
      from: '<RequestsModList bind:this={requestsRef} onSelect={selectForeign} />',
      to: "{#if list === 'requests'}<RequestsModList bind:this={requestsRef} onSelect={selectForeign} />{/if}",
      expect: 'R1',
    },
    {
      name: 'скрытый список доступен с клавиатуры',
      file: TAB,
      from: "inert={list !== 'requests'}",
      to: 'inert={false}',
      expect: 'R1',
    },
    {
      name: 'выбор переживает выключение режима',
      file: TAB,
      from: "      list = 'conversations';\n",
      to: '',
      expect: 'R1',
    },
    {
      name: 'поздний ответ поиска принимается',
      file: LIST,
      from: '      if (my !== loadSeq) return;\n      migrated',
      to: '      migrated',
      expect: 'R2',
    },
    {
      name: 'поздняя догрузка принимается',
      file: LIST,
      from: '      if (my !== loadSeq) return;\n      rows = mergeRequestPage',
      to: '      rows = mergeRequestPage',
      expect: 'R2',
    },
    {
      name: 'страница заменяет прежнюю',
      file: VIEW,
      from: 'return [...have, ...page.filter((r) => !ids.has(r.conversationId))];',
      to: 'return ids.size ? [...page] : [...have];',
      expect: 'R2',
    },
    {
      name: 'о непроведённом переносе не сказано',
      file: LIST,
      from: 'migrated = res.migrated;',
      to: 'migrated = true;',
      expect: 'R3',
    },
    {
      name: 'слова о переносе разошлись',
      file: PKG + 'texts.ts',
      from: 'Прежняя переписка сохранена',
      to: 'Старая переписка сохранена',
      expect: 'R3',
    },
    {
      name: 'слово типа расходится со списком заявок',
      file: VIEW,
      from: "repair: 'Ремонт'",
      to: "repair: 'Починка'",
      expect: 'R4',
    },
    {
      name: 'незнакомый тип берётся из прототипа',
      file: VIEW,
      from: 'Object.hasOwn(REQUEST_TYPES, type)',
      to: 'type in REQUEST_TYPES',
      expect: 'R4',
    },
    {
      name: '«и ещё N» считает показанных',
      file: VIEW,
      from: 'row.participantTotal - row.participantNames.length',
      to: 'row.participantTotal',
      expect: 'R4',
    },
    {
      name: 'удалённая заявка без метки',
      file: LIST,
      from: '{#if row.requestDeleted}',
      to: '{#if false}',
      expect: 'R4',
    },
    {
      name: 'ошибка списка не показана',
      file: LIST,
      from: 'if (rows.length === 0) firstError = true;',
      to: '',
      expect: 'R4',
    },
    {
      name: 'открывается по номеру заявки, а не беседы',
      file: CARD,
      from: 'row.conversationId : row.id',
      to: 'row.requestId : row.id',
      expect: 'R5',
    },
    {
      name: 'удалённая заявка в карточке как обычная',
      file: CARD,
      from: '{#if request?.requestDeleted}',
      to: '{#if false}',
      expect: 'R5',
    },
    {
      name: 'фокус после «Назад» не возвращается',
      file: TAB,
      from: 'requestsRef?.focusRow(row.conversationId)',
      to: 'requestsRef?.focusRow(row.requestId)',
      expect: 'R5',
    },
    {
      name: 'события не слиты с лентой',
      file: BODY,
      from: '      events,\n      // Хвост',
      to: '      [],\n      // Хвост',
      expect: 'R6',
    },
    {
      name: 'событие за краем окна показано',
      file: BODY,
      from: 'hasOlder: st.hasOlder, hasNewer: false',
      to: 'hasOlder: false, hasNewer: false',
      expect: 'R6',
    },
    {
      name: 'место сервиса потеряно',
      file: FEED,
      from: 'servicePlacePath: request.servicePlacePath',
      to: 'servicePlacePath: null',
      expect: 'R6',
    },
    {
      name: 'полоса говорит «устройство не указано»',
      file: FEED,
      from: 'printerDeviceId: 0',
      to: 'printerDeviceId: null',
      expect: 'R6',
    },
    {
      name: 'в шапке удалённой заявки нет метки',
      file: BODY,
      from: '{#if requestHeader.deleted}',
      to: '{#if false}',
      expect: 'R6',
    },
    {
      name: 'переход не догружает историю',
      file: BODY,
      from: '!disabled && (await loadOlderInPlace())',
      to: '!disabled && false',
      expect: 'R7',
    },
    {
      name: 'переход не ждёт идущую страницу',
      file: BODY,
      from: 'older ??= (async',
      to: 'older = (async',
      expect: 'R7',
    },
    {
      name: 'событие не подсвечено',
      file: BODY,
      from: '        hlEvent = key;\n',
      to: '',
      expect: 'R7',
    },
    {
      name: 'о неудачном переходе не сказано',
      file: BODY,
      from: "if (st.conversation !== null) onToast('error', TOAST_EVENT_JUMP_FAILED);",
      to: '',
      expect: 'R7',
    },
    {
      name: 'просмотр отмечает события прочитанными',
      file: FEED,
      from: '    void loadPrefs();\n  });',
      to: "    void loadPrefs();\n    if (request) void apiCall('request_chat_events_read', { requestId: request.id, upToAuditId: 2 });\n  });",
      expect: 'R8',
    },
    {
      name: 'просмотр отмечает сообщения прочитанными',
      file: FEED,
      from: '    void loadPrefs();\n  });',
      to: "    void loadPrefs();\n    void apiCall('im_mark_read', { conversationId: opened.conversation.id, seq: 1 });\n  });",
      expect: 'R8',
    },
    {
      name: 'список не стирается при выключении режима',
      file: LIST,
      from: '    loadSeq++;\n    rows = [];\n    total = 0;\n  });',
      to: '  });',
      expect: 'R9',
    },
    {
      name: 'ответ в пути после очистки принимается',
      file: LIST,
      from: '    loadSeq++;\n    rows = [];',
      to: '    rows = [];',
      expect: 'R9',
    },
    {
      name: 'лента не стирается при выключении режима',
      file: PKG + 'foreignFeedStore.svelte.ts',
      from: 'const offClear = registerClear(clear);',
      to: 'const offClear = (): void => {};',
      expect: 'R9',
    },
    {
      name: 'о «Вложениях» не сказано',
      file: FEED,
      from: 'deleteNote: REQUEST_DELETE_NOTE,',
      to: '',
      expect: 'R10',
    },
    {
      name: 'о файлах сказано и без файлов',
      file: BODY,
      from: 'deleteNote && (confirming?.attachments ?? []).length > 0',
      to: 'deleteNote',
      expect: 'R10',
    },
    {
      name: 'из обычной беседы «К списку заявок»',
      file: FEED,
      from: '{#if request}{BACK_TO_REQUESTS}',
      to: '{#if opened}{BACK_TO_REQUESTS}',
      expect: 'R11',
    },
    {
      name: 'удалённый файл без подписи',
      file: REVISIONS,
      from: '{:else if a.fileDeleted}',
      to: '{:else if false}',
      expect: 'R12',
    },
  ],
});
