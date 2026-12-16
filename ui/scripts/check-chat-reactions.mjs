#!/usr/bin/env node
// [check-chat-reactions] Гейт реакций на сообщения (Фаза 50, план 11; MOP-03, D-11..D-14).
// Исполняет НАСТОЯЩИЕ reactionPolicy.ts и stores/reactions.svelte.ts (+ messages, emojiRecent)
// через _rune-harness; заглушены только @trackly/transport/ws и host.call. Данные —
// fixtures/chat-reactions/cases.json (вымышленные).
//
//   [R1] popoverEmojis: ровно шесть, частые первыми, добор стартовым набором без повторов;
//   [R2] chipAction: чужой чип присоединяет, свой снимает;
//   [R3] canReact: нет в read-only (D-11), у удалённого, неотправленного и системного;
//   [R4] isMine: подсветка своих реакций в облачке;
//   [R5] react(): im_react с conversationId, messageId, emoji, present; ответ влит в ленту;
//        молчаливое снятие старейшей (сервер вернул три чипа) не даёт тоста (D-14);
//   [R6] react(present=true) не зовёт im_emoji_use (D-12), список частых поднимается локально;
//        снятие список не трогает;
//   [R7] ошибка сети: ровно один тост, результат false.
// Ограничение: вид облачка, «☺+» и фокус проверяются только в приложении (UNVERIFIED до UAT).
//
// Usage: node scripts/check-chat-reactions.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, SRC, UI } from './_rune-harness.mjs';
import { stripComments } from './_strip.mjs';

const TAG = '[check-chat-reactions]';
const POL = '../../packages/chat/src/policies/reactionPolicy.ts';
const STO = '../../packages/chat/src/stores/reactions.svelte.ts';
const GRP = '../../packages/chat/src/components/MessageGroup.svelte';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};

const msg = (o) => ({
  conversationId: 1,
  kind: 'text',
  authorUserId: 2,
  clientMsgId: null,
  isOwn: false,
  bodyJson: '{}',
  bodyText: 'Привет',
  createdAtUtc: 0,
  rev: 1,
  ...o,
});

async function runCases(overrides) {
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-reactions/cases.json'), 'utf8'),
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
  const pol = await import(pkgUrl('chat', 'policies/reactionPolicy.ts'));
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };

  for (const c of fx.popover) eq('R1', c.name, pol.popoverEmojis(c.recent), c.want);
  for (const c of fx.chip) eq('R2', c.name, pol.chipAction(c.chip), c.want);
  for (const c of fx.canReact) eq('R3', c.name, pol.canReact(c.ctx), c.want);
  for (const c of fx.mine) eq('R4', c.name, pol.isMine(c.reactions ?? undefined, c.emoji), c.want);

  // ---- store ----
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const cs = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const ms = await import(pkgUrl('chat', 'stores/messages.svelte.ts'));
  const rs = await import(pkgUrl('chat', 'stores/reactions.svelte.ts'));
  const er = await import(pkgUrl('chat', 'stores/emojiRecent.svelte.ts'));
  const toast = await import(pkgUrl('chat', 'toast.svelte.ts'));
  const callsOf = (n) => H.calls.filter((c) => c.n === n);
  const open = async () => {
    scoped.resetUserScoped();
    H.calls = [];
    H.handlers = {};
    cs.upsertConversation({
      id: 1,
      kind: 'dialog',
      title: null,
      lastSeq: 5,
      lastReadSeq: 5,
      readOnly: false,
      leftSeq: null,
      unreadCount: 0,
      memberNames: ['Иванов И.И.', 'Петров П.П.'],
    });
    H.handlers.im_history = () => ({
      messages: [msg({ id: 5, seq: 5 })],
      hasOlder: false,
      hasNewer: false,
    });
    H.handlers.im_emoji_recent_list = () => ({ items: ['🔥', '👍'] });
    await ms.openConversation(1);
    er.chatEmojiRecent.items = ['🎉'];
    toast.chatToasts.items = [];
    H.calls = [];
  };
  const reactionsOf = () => ms.chatMessages.items.find((m) => m.id === 5)?.reactions;

  // R5
  await open();
  H.handlers.im_react = () =>
    msg({
      id: 5,
      seq: 5,
      rev: 2,
      reactions: [
        { emoji: '👍', count: 1, mine: true },
        { emoji: '😂', count: 1, mine: true },
        { emoji: '🙏', count: 2, mine: true },
      ],
    });
  // Сервер списка «частых» недоступен: остаётся локальный подъём эмодзи наверх.
  H.handlers.im_emoji_recent_list = () => {
    throw new Error('offline');
  };
  const ok = await rs.react(1, 5, '🙏', true);
  const rc = callsOf('im_react');
  expect('R5', ok === true && rc.length === 1, `react: ${ok}, вызовов ${rc.length}`);
  eq('R5', 'аргументы im_react', rc[0]?.a, {
    conversationId: 1,
    messageId: 5,
    emoji: '🙏',
    present: true,
  });
  eq(
    'R5',
    'чипы в ленте (порядок сервера)',
    (reactionsOf() ?? []).map((r) => r.emoji),
    ['👍', '😂', '🙏'],
  );
  expect('R5', toast.chatToasts.items.length === 0, 'тост при молчаливом снятии старейшей');

  // R6
  expect('R6', callsOf('im_emoji_use').length === 0, 'клиент зовёт im_emoji_use для реакции');
  expect('R6', er.chatEmojiRecent.items[0] === '🙏', `частые: ${er.chatEmojiRecent.items}`);
  H.handlers.im_react = () => msg({ id: 5, seq: 5, rev: 3, reactions: [] });
  const before = [...er.chatEmojiRecent.items];
  const ok3 = await rs.react(1, 5, '🙏', false);
  expect('R6', ok3 === true, 'снятие не удалось');
  expect('R6', callsOf('im_react').at(-1)?.a.present === false, 'снятие ушло не с present=false');
  eq('R6', 'снятие не меняет частые', er.chatEmojiRecent.items, before);
  expect('R6', callsOf('im_emoji_use').length === 0, 'снятие зовёт im_emoji_use');

  // R7
  await open();
  H.handlers.im_react = () => {
    throw new Error('boom');
  };
  const ok2 = await rs.react(1, 5, '👍', true);
  expect('R7', ok2 === false, 'ошибка не вернула false');
  expect('R7', toast.chatToasts.items.length === 1, `тостов: ${toast.chatToasts.items.length}`);
  expect('R7', er.chatEmojiRecent.items[0] === '🎉', 'частые изменились при ошибке');

  // R8 (UAT 50, Windows): панель «☺+ / Ответить» держится наведением и фокусом с клавиатуры.
  // :focus-within оставлял её висеть: облачко и меню возвращают фокус на кнопку или сообщение,
  // и в WebView2 он остаётся там после щелчка мышью. Рантайм CSS харнесс не исполняет.
  const abs = path.join(SRC, GRP);
  let grp = fs.readFileSync(abs, 'utf8');
  for (const [from, to] of overrides[abs] ?? []) {
    const n = grp.split(from).length - 1;
    if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в ${GRP}: ${from}`);
    grp = grp.replace(from, () => to);
  }
  grp = stripComments(grp);
  for (const b of ['react-btn', 'reply-btn']) {
    expect('R8', !grp.includes(`:focus-within .${b}`), `панель .${b} держится :focus-within`);
    expect(
      'R8',
      grp.includes(`.msg:has(:focus-visible) .${b}`),
      `панель .${b} не видна при фокусе с клавиатуры`,
    );
  }

  return bad;
}

const MUTANTS = [
  {
    name: 'облачко без добора стартовым набором',
    file: POL,
    from: 'for (const c of [...recent, ...STARTER_EMOJI]) {',
    to: 'for (const c of [...recent]) {',
    expect: 'R1',
  },
  {
    name: 'облачко показывает семь',
    file: POL,
    from: 'export const POPOVER_SIZE = 6;',
    to: 'export const POPOVER_SIZE = 7;',
    expect: 'R1',
  },
  {
    name: 'повторы не схлопываются',
    file: POL,
    from: 'if (seen.has(k)) continue;',
    to: '',
    expect: 'R1',
  },
  {
    name: 'чип инвертирован',
    file: POL,
    from: 'return { present: !chip.mine };',
    to: 'return { present: chip.mine };',
    expect: 'R2',
  },
  {
    name: 'реакции разрешены в read-only',
    file: POL,
    from: 'return !ctx.readOnly && !ctx.deleted',
    to: 'return !ctx.deleted',
    expect: 'R3',
  },
  {
    name: 'реакции разрешены у удалённого',
    file: POL,
    from: '&& !ctx.deleted && !ctx.pending',
    to: '&& !ctx.pending',
    expect: 'R3',
  },
  {
    name: 'реакции у системного',
    file: POL,
    from: "&& ctx.kind === 'text';",
    to: ';',
    expect: 'R3',
  },
  {
    name: 'подсветка чужих реакций',
    file: POL,
    from: 'some((r) => r.mine && key(r.emoji) === k)',
    to: 'some((r) => key(r.emoji) === k)',
    expect: 'R4',
  },
  {
    name: 'store не отправляет present',
    file: STO,
    from: '      present,\n    })) as ImMessage;',
    to: '      present: true,\n    })) as ImMessage;',
    expect: 'R6',
  },
  {
    name: 'store не вливает ответ в ленту',
    file: STO,
    from: "if (res && typeof res === 'object' && 'id' in res) ingestUpdate(res);",
    to: '',
    expect: 'R5',
  },
  {
    name: 'store дублирует учёт через im_emoji_use',
    file: STO,
    from: '      void loadEmojiRecent();',
    to: "      void getChatHost().call('im_emoji_use', { emoji }).catch(() => {});",
    expect: 'R6',
  },
  {
    name: 'частые не поднимаются локально',
    file: STO,
    from: 'chatEmojiRecent.items = bumpRecent(chatEmojiRecent.items, emoji);',
    to: '',
    expect: 'R6',
  },
  {
    name: 'ошибка без тоста',
    file: STO,
    from: "showChatToast('error', REACT_ERROR_TEXT);",
    to: '',
    expect: 'R7',
  },
  {
    name: 'панель реакций держится :focus-within (UAT 50)',
    file: GRP,
    from: '.msg:has(:focus-visible) .react-btn',
    to: '.msg:focus-within .react-btn',
    expect: 'R8',
  },
  {
    name: 'панель ответа держится :focus-within (UAT 50)',
    file: GRP,
    from: '.msg:has(:focus-visible) .reply-btn',
    to: '.msg:focus-within .reply-btn',
    expect: 'R8',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
