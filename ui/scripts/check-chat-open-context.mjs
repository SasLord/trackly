#!/usr/bin/env node
// [check-chat-open-context] Гейт беседы, открытой вне списка (Фаза 56, план 21; RCH-01, T-56-21-01).
// Исполняет НАСТОЯЩИЕ stores/openContext.svelte.ts и conversations.svelte.ts через _rune-harness;
// заглушены только @trackly/transport/ws и host.call. Имена вымышленные.
//
//   [O1] upsertConversation заявки (открытой, чужой, без открытого контекста) не меняет список,
//        unreadTotal() и не перечитывает im_list;
//   [O2] сводка заявки обновляет контекст, только если открыта она;
//   [O3] заявка не ищется в списке: строка списка с тем же id не меняется;
//   [O4] findConversation: контекст, затем список, иначе undefined;
//   [O5] patchConversation: меняет беседу там, где она лежит, незнакомую не добавляет;
//   [O6] clearOpenContext и сброс пользователя очищают контекст;
//   [O7] диалоги и комнаты по-прежнему добавляются в список и обновляются в нём.
// Ограничение: сторы messages, readTracker, pins здесь не исполняются (их переводит план 56-40).
//
// Usage: node scripts/check-chat-open-context.mjs [--selftest]

import { gateMain, installHarness, pkgUrl } from './_rune-harness.mjs';

const TAG = '[check-chat-open-context]';
const CTX = '../../packages/chat/src/stores/openContext.svelte.ts';
const CONV = '../../packages/chat/src/stores/conversations.svelte.ts';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent() { return () => {}; }
  export function onWsResync() { return () => {}; }`,
};

/** Больше REFRESH_DEBOUNCE_MS: отложенный im_list успел бы уйти. */
const SETTLE_MS = 700;

const conv = (id, kind, extra = {}) => ({
  id,
  kind,
  title: `Беседа ${id}`,
  lastSeq: 5,
  lastReadSeq: 2,
  readOnly: false,
  leftSeq: null,
  unreadCount: 3,
  memberNames: ['Иванов И.И.', 'Петров П.П.'],
  ...extra,
});

async function runCases(overrides) {
  const calls = [];
  installHarness({ stubs: STUBS, overrides });
  const host = await import(pkgUrl('chat', 'host.ts'));
  const list0 = () => [conv(1, 'dialog'), conv(2, 'room', { unreadCount: 0 })];
  host.setChatHost({
    call: async (n) => {
      calls.push(n);
      return { conversations: list0() };
    },
    userId: () => 1,
    now: () => 0,
  });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const cs = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const oc = await import(pkgUrl('chat', 'stores/openContext.svelte.ts'));

  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const ids = () => cs.chatConversations.list.map((c) => c.id);
  const ctx = () => oc.openContext.conversation;
  const start = () => {
    scoped.resetUserScoped();
    cs.chatConversations.list = list0();
  };

  // O1, O2: контекста нет, затем открыта заявка 50.
  start();
  cs.upsertConversation(conv(50, 'request'));
  eq('O1', 'контекста нет: список', ids(), [1, 2]);
  eq('O2', 'контекста нет: сам не открывается', ctx(), null);
  oc.setOpenContext(conv(50, 'request'));
  eq('O1', 'открытие: список', ids(), [1, 2]);
  cs.upsertConversation(conv(50, 'request', { lastSeq: 6, unreadCount: 4 }));
  eq('O1', 'открытая заявка: список', ids(), [1, 2]);
  eq('O1', 'открытая заявка: счётчик', cs.unreadTotal(), 1);
  eq('O2', 'открытая заявка: контекст обновлён', [ctx()?.id, ctx()?.lastSeq], [50, 6]);
  cs.upsertConversation(conv(51, 'request', { lastSeq: 9 }));
  eq('O1', 'чужая заявка: список', ids(), [1, 2]);
  eq('O1', 'чужая заявка: счётчик', cs.unreadTotal(), 1);
  eq('O2', 'чужая заявка: контекст прежний', [ctx()?.id, ctx()?.lastSeq], [50, 6]);
  await new Promise((r) => setTimeout(r, SETTLE_MS));
  eq('O1', 'im_list не перечитан', calls, []);

  // O3: в списке оказалась строка с тем же id.
  start();
  cs.chatConversations.list = [...list0(), conv(50, 'request', { title: 'Строка списка' })];
  cs.upsertConversation(conv(50, 'request', { title: 'Сводка' }));
  eq('O3', 'строка списка', cs.chatConversations.list[2]?.title, 'Строка списка');
  oc.setOpenContext(conv(50, 'request', { title: 'Открыта' }));
  cs.upsertConversation(conv(50, 'request', { title: 'Сводка' }));
  eq('O3', 'строка списка при открытой', cs.chatConversations.list[2]?.title, 'Строка списка');
  eq('O3', 'контекст', ctx()?.title, 'Сводка');

  // O4: тот же id в контексте и в списке.
  eq('O4', 'сначала контекст', oc.findConversation(50)?.title, 'Сводка');
  eq('O4', 'затем список', oc.findConversation(2)?.title, 'Беседа 2');
  eq('O4', 'незнакомая', oc.findConversation(77) === undefined, true);

  // O5
  oc.patchConversation(50, { muted: true });
  eq('O5', 'контекст', [ctx()?.id, ctx()?.muted, ctx()?.title], [50, true, 'Сводка']);
  eq('O5', 'строка списка с тем же id', cs.chatConversations.list[2]?.muted ?? null, null);
  oc.patchConversation(1, { muted: true });
  eq(
    'O5',
    'список',
    cs.chatConversations.list.map((c) => c.muted ?? null),
    [true, null, null],
  );
  eq('O5', 'прочие поля строки', cs.chatConversations.list[0]?.title, 'Беседа 1');
  oc.patchConversation(77, { muted: true });
  eq('O5', 'незнакомая не добавлена', ids(), [1, 2, 50]);

  // O6
  oc.clearOpenContext();
  eq('O6', 'очистка', ctx(), null);
  cs.upsertConversation(conv(50, 'request'));
  eq('O6', 'сводка после закрытия не открывает заявку', ctx(), null);
  oc.setOpenContext(conv(50, 'request'));
  scoped.resetUserScoped();
  eq('O6', 'сброс пользователя', ctx(), null);

  // O7
  start();
  oc.setOpenContext(conv(50, 'request'));
  cs.upsertConversation(conv(2, 'room', { title: 'Новое имя' }));
  eq('O7', 'комната обновлена на месте', cs.chatConversations.list[1]?.title, 'Новое имя');
  cs.upsertConversation(conv(3, 'dialog'));
  cs.upsertConversation(conv(4, 'everyone'));
  eq('O7', 'новые беседы добавлены', ids(), [4, 3, 1, 2]);
  eq('O7', 'контекст не тронут', ctx()?.id, 50);
  scoped.resetUserScoped(); // снимает отложенный im_list
  return bad;
}

const BRANCH =
  '  if (isRequest(dto.kind)) {\n' +
  '    if (openContext.conversation?.id === dto.id) setOpenContext(dto);\n' +
  '    return;\n' +
  '  }\n';
const SEARCH =
  '  const i = chatConversations.list.findIndex((c) => c.id === dto.id);\n  if (i < 0) {\n';
const CTX_FIRST =
  '  if (openContext.conversation?.id === id) return openContext.conversation;\n' +
  '  return chatConversations.list.find((c) => c.id === id);\n';

const MUTANTS = [
  {
    name: 'ветки isRequest нет: заявка попадает в список',
    file: CONV,
    from: BRANCH,
    to: '',
    expect: 'O1',
  },
  {
    name: 'upsertConversation сначала ищет заявку в списке',
    file: CONV,
    edits: [
      [BRANCH, ''],
      [SEARCH, SEARCH.replace('  if (i < 0) {\n', `  if (i < 0) {\n${BRANCH}`)],
    ],
    expect: 'O3',
  },
  {
    name: 'сводка любой заявки занимает контекст',
    file: CONV,
    from: 'if (openContext.conversation?.id === dto.id) setOpenContext(dto);',
    to: 'setOpenContext(dto);',
    expect: 'O2',
  },
  {
    name: 'сводка открытой заявки теряется',
    file: CONV,
    from: '    if (openContext.conversation?.id === dto.id) setOpenContext(dto);\n',
    to: '',
    expect: 'O2',
  },
  {
    name: 'findConversation сначала ищет в списке',
    file: CTX,
    from: CTX_FIRST,
    to:
      '  const c = chatConversations.list.find((c) => c.id === id);\n' +
      '  if (c) return c;\n' +
      '  if (openContext.conversation?.id === id) return openContext.conversation;\n',
    expect: 'O4',
  },
  {
    name: 'patchConversation не знает контекста',
    file: CTX,
    from: '    openContext.conversation = { ...openContext.conversation, ...patch };\n    return;\n',
    to: '',
    expect: 'O5',
  },
  {
    name: 'контекст переживает смену пользователя',
    file: CTX,
    from: 'registerUserScopedReset(clearOpenContext);',
    to: '',
    expect: 'O6',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
