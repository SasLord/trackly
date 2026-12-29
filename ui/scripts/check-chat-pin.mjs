#!/usr/bin/env node
// [check-chat-pin] Гейт закрепа сообщения (Фаза 50, план 13; MOP-07, D-15, D-16, D-32).
// Исполняет НАСТОЯЩИЕ pinPolicy.ts и stores/pins.svelte.ts (+ conversations) через _rune-harness;
// заглушены только @trackly/transport/ws и host.call. Данные — fixtures/chat-pin/cases.json
// (вымышленные).
//
//   [P1] canPinIn / canUnpinFromBar: диалог — оба, комната — Автор или администратор,
//        обычный участник и read-only — нет (D-16, D-11); заявка — только canPin сводки;
//   [P2] pinnedBarVisible: плашка только при pinnedMessage != null (D-32);
//   [P3] isPinned: совпадение по id сообщения;
//   [P4] pinMessage/unpinMessage: im_message_pin с conversationId и messageId|null; ответ
//        записывается в сводку беседы, новая плашка заменяет прежнюю (D-15), null убирает;
//   [P6] проводка: MessageGroup и PinnedBar передают в политику canPin беседы (текстовый гейт);
//   [P5] ошибка сети: ровно один тост нужного текста, результат false, плашка прежняя.
// Ограничение: вид плашки, щелчок-переход и подсветка проверяются только в приложении (UNVERIFIED).
//
// Usage: node scripts/check-chat-pin.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, SRC, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-pin]';
const POL = '../../packages/chat/src/policies/pinPolicy.ts';
const STO = '../../packages/chat/src/stores/pins.svelte.ts';

const GROUP = '../../packages/chat/src/components/MessageGroup.svelte';
const BAR = '../../packages/chat/src/components/PinnedBar.svelte';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};

async function runCases(overrides) {
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-pin/cases.json'), 'utf8'),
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
  const pol = await import(pkgUrl('chat', 'policies/pinPolicy.ts'));
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };

  for (const c of fx.canPin) {
    eq('P1', c.name, pol.canPinIn(c.ctx), c.want);
    eq('P1', c.name + ' (крестик)', pol.canUnpinFromBar(c.ctx), c.want);
  }
  // P6: .svelte не исполняется, мутант подменяется через overrides.
  for (const [rel, fn, expr] of [
    [GROUP, 'canPinIn', 'conv.canPin'],
    [BAR, 'canUnpinFromBar', 'conversation.canPin'],
  ]) {
    const file = path.join(SRC, rel);
    let src = fs.readFileSync(file, 'utf8');
    for (const [from, to] of overrides[file] ?? []) {
      if (src.split(from).length !== 2) bad.push(`[CRASH] якорь P6 не уникален: ${from}`);
      src = src.replace(from, to);
    }
    const call = src.match(new RegExp(`${fn}\\(\\{([^}]*)\\}\\)`))?.[1] ?? '';
    expect('P6', call.includes(`canPin: ${expr},`), `${path.basename(rel)}: ${fn} без canPin`);
  }
  for (const c of fx.visible) eq('P2', c.name, pol.pinnedBarVisible(c.conv), c.want);
  for (const c of fx.isPinned) eq('P3', c.name, pol.isPinned(c.conv, c.id), c.want);

  // ---- store ----
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const cs = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const ps = await import(pkgUrl('chat', 'stores/pins.svelte.ts'));
  const toast = await import(pkgUrl('chat', 'toast.svelte.ts'));
  const callsOf = (n) => H.calls.filter((c) => c.n === n);
  const plate = (id, seq, preview) => ({ id, seq, authorFullName: 'Иванов И.И.', preview });
  const pinnedOf = (id) => cs.chatConversations.list.find((c) => c.id === id)?.pinnedMessage;
  const open = () => {
    scoped.resetUserScoped();
    H.calls = [];
    H.handlers = {};
    for (const id of [1, 2]) {
      cs.upsertConversation({
        id,
        kind: 'room',
        title: 'Комната ' + id,
        lastSeq: 5,
        lastReadSeq: 5,
        readOnly: false,
        leftSeq: null,
        unreadCount: 0,
        memberNames: ['Иванов И.И.', 'Петров П.П.'],
        pinnedMessage: id === 1 ? plate(3, 3, 'Старое') : null,
      });
    }
    toast.chatToasts.items = [];
  };

  // P4
  open();
  H.handlers.im_message_pin = (a) => plate(a.messageId, 9, 'Новое');
  const ok = await ps.pinMessage(1, 9);
  eq('P4', 'аргументы закрепа', callsOf('im_message_pin')[0]?.a, {
    conversationId: 1,
    messageId: 9,
  });
  expect('P4', ok === true, 'pinMessage не вернул true');
  eq('P4', 'плашка заменена (D-15)', pinnedOf(1)?.id, 9);
  expect('P4', pinnedOf(2) == null, 'закреп попал в соседнюю беседу');
  H.handlers.im_message_pin = () => null;
  const ok2 = await ps.unpinMessage(1);
  eq('P4', 'аргументы открепления', callsOf('im_message_pin')[1]?.a, {
    conversationId: 1,
    messageId: null,
  });
  expect('P4', ok2 === true, 'unpinMessage не вернул true');
  expect('P4', pinnedOf(1) == null, 'плашка не снята после открепления');
  expect('P4', toast.chatToasts.items.length === 0, 'тост при успехе');

  // P5
  open();
  H.handlers.im_message_pin = () => {
    throw new Error('boom');
  };
  const ok3 = await ps.pinMessage(1, 9);
  expect('P5', ok3 === false, 'ошибка не вернула false');
  expect('P5', toast.chatToasts.items.length === 1, `тостов: ${toast.chatToasts.items.length}`);
  eq(
    'P5',
    'текст тоста закрепа',
    toast.chatToasts.items[0]?.text,
    'Не удалось закрепить сообщение.',
  );
  eq('P5', 'плашка при ошибке', pinnedOf(1)?.id, 3);
  toast.chatToasts.items = [];
  const ok4 = await ps.unpinMessage(1);
  expect('P5', ok4 === false, 'ошибка открепления не вернула false');
  eq(
    'P5',
    'текст тоста открепления',
    toast.chatToasts.items[0]?.text,
    'Не удалось открепить сообщение.',
  );
  eq('P5', 'плашка при ошибке открепления', pinnedOf(1)?.id, 3);

  return bad;
}

const MUTANTS = [
  {
    name: 'заявка: canPin сводки не читается',
    file: POL,
    from: 'if (isRequest(ctx.kind)) return ctx.canPin === true;',
    to: '',
    expect: 'P1',
  },
  {
    name: 'заявка: закрепляет любой',
    file: POL,
    from: 'if (isRequest(ctx.kind)) return ctx.canPin === true;',
    to: 'if (isRequest(ctx.kind)) return true;',
    expect: 'P1',
  },
  {
    name: 'canPin сводки действует и в комнате',
    file: POL,
    from: 'if (isRequest(ctx.kind)) return ctx.canPin === true;',
    to: 'if (isRequest(ctx.kind) || ctx.canPin === true) return ctx.canPin === true;',
    expect: 'P1',
  },
  {
    name: 'меню не передаёт canPin',
    file: GROUP,
    from: '          canPin: conv.canPin,\n',
    to: '',
    expect: 'P6',
  },
  {
    name: 'плашка не передаёт canPin',
    file: BAR,
    from: '          canPin: conversation.canPin,\n',
    to: '',
    expect: 'P6',
  },
  {
    name: 'в комнате закрепляет любой участник',
    file: POL,
    from: "return ctx.myRole === 'creator' || ctx.isAdmin;",
    to: 'return true;',
    expect: 'P1',
  },
  {
    name: 'read-only игнорируется',
    file: POL,
    from: 'if (ctx.readOnly) return false;',
    to: '',
    expect: 'P1',
  },
  {
    name: 'администратор не считается',
    file: POL,
    from: "return ctx.myRole === 'creator' || ctx.isAdmin;",
    to: "return ctx.myRole === 'creator';",
    expect: 'P1',
  },
  {
    name: 'крестик у всех',
    file: POL,
    from: 'return canPinIn(ctx);',
    to: 'return true;',
    expect: 'P1',
  },
  {
    name: 'плашка видна при null',
    file: POL,
    from: 'return conv.pinnedMessage != null;',
    to: 'return true;',
    expect: 'P2',
  },
  {
    name: 'isPinned всегда истина',
    file: POL,
    from: 'return conv.pinnedMessage?.id === messageId;',
    to: 'return conv.pinnedMessage != null;',
    expect: 'P3',
  },
  {
    name: 'ответ не пишется в сводку',
    file: STO,
    from: 'setPinned(conversationId, parsePinned(res));',
    to: '',
    expect: 'P4',
  },
  {
    name: 'открепление не шлёт null',
    file: STO,
    from: 'return callPin(conversationId, null);',
    to: 'return callPin(conversationId, 0);',
    expect: 'P4',
  },
  {
    name: 'ошибка без тоста',
    file: STO,
    from: "showChatToast('error', messageId === null ? UNPIN_ERROR_TEXT : PIN_ERROR_TEXT);",
    to: '',
    expect: 'P5',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
