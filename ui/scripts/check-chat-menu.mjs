#!/usr/bin/env node
// [check-chat-menu] Гейт меню беседы «⋯» (Phase 48, план 31, CHT-07, D-14).
//
// Поведение (стенд _rune-harness, настоящий packages/chat/src/policies/conversationMenu.ts,
// данные — fixtures/chat-menu/cases.json, ФИО вымышленные):
//   [M1] conversationMenuItems: состав пунктов для комнаты, закреплённой комнаты, диалога,
//        вышедшего, архивной комнаты; «Покинуть» только в живой комнате, danger + разделитель;
//   [S1] successorOnLeave: тот же порядок, что pick_successor на сервере (joinedAtUtc, userId);
//        не Автор и единственный участник — null;
//   [C1] leaveConfirmText: фраза «Роль Автора перейдёт участнику: ФИО» только при преемнике;
//   [T1] заголовок подтверждения «Покинуть комнату?»;
//   [U1] слово «Создател» не встречается в UI-текстах пакета чата.
// Ограничение: чистая политика; вид меню и фокус подтверждения проверяются в приложении.
//
// Usage: node scripts/check-chat-menu.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, PKGS, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-menu]';
const POL = path.join(PKGS, 'chat/src/policies/conversationMenu.ts');
const REL = '../../packages/chat/src/policies/conversationMenu.ts';

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const m = await import(pathToFileURL(POL).href);
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-menu/cases.json'), 'utf8'),
  );
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  for (const c of fx.items) {
    const got = m.conversationMenuItems(c.conv).map((i) => {
      const row = [i.id, i.label];
      if (i.danger) row.push('danger');
      if (i.separatorBefore) row.push('sep');
      return row;
    });
    eq('M1', c.name, got, c.want);
  }
  for (const c of fx.successor) eq('S1', c.name, m.successorOnLeave(c.members, c.me), c.want);
  for (const c of fx.confirm)
    eq(
      'C1',
      `текст ${c.successor ?? 'без преемника'}`,
      m.leaveConfirmText(c.room, c.successor),
      c.want,
    );
  eq('T1', 'заголовок', m.LEAVE_TITLE, fx.title);
  const src = fs.readFileSync(POL, 'utf8');
  if (/Создател/.test(src)) bad.push('[U1] «Создател» в conversationMenu.ts');
  return bad;
}

const MUTANTS = [
  {
    name: 'у диалога появился «Покинуть»',
    file: REL,
    from: "if (conv.kind !== 'room') return items;",
    to: 'if (false) return items;',
    expect: 'M1',
  },
  {
    name: 'у вышедшего нет «Убрать из списка»',
    file: REL,
    from: "if (conv.readOnlyReason === 'left') {",
    to: "if (conv.readOnlyReason === 'left-x') {",
    expect: 'M1',
  },
  {
    name: 'в архивной комнате «Покинуть»',
    file: REL,
    from: "if (conv.readOnlyReason !== 'archived') {",
    to: 'if (true) {',
    expect: 'M1',
  },
  {
    name: '«Покинуть» не danger',
    file: REL,
    from: "label: 'Покинуть комнату', danger: true,",
    to: "label: 'Покинуть комнату',",
    expect: 'M1',
  },
  {
    name: 'закреплённая показывает «Закрепить»',
    file: REL,
    from: 'conv.pinnedAtUtc != null',
    to: 'conv.pinnedAtUtc === 12345',
    expect: 'M1',
  },
  {
    name: 'фраза про Автора пропущена',
    file: REL,
    from: 'return successor ? `${base} Роль Автора перейдёт участнику: ${successor}` : base;',
    to: 'return base;',
    expect: 'C1',
  },
  {
    name: 'фраза про Автора всегда',
    file: REL,
    from: 'return successor ? `${base} Роль Автора перейдёт участнику: ${successor}` : base;',
    to: 'return `${base} Роль Автора перейдёт участнику: ${successor}`;',
    expect: 'C1',
  },
  {
    name: 'преемник — самый новый',
    file: REL,
    from: 'b.joinedAtUtc < a.joinedAtUtc ||',
    to: 'b.joinedAtUtc > a.joinedAtUtc ||',
    expect: 'S1',
  },
  {
    name: 'при равенстве времени берётся больший userId',
    file: REL,
    from: 'b.userId < a.userId',
    to: 'b.userId > a.userId',
    expect: 'S1',
  },
  {
    name: 'преемник назначается не-Автору',
    file: REL,
    from: "if (!me || me.role !== 'creator') return null;",
    to: 'if (!me) return null;',
    expect: 'S1',
  },
  {
    name: 'заголовок «Создатель»',
    file: REL,
    from: "export const LEAVE_TITLE = 'Покинуть комнату?';",
    to: "export const LEAVE_TITLE = 'Создатель покидает комнату?';",
    expect: 'T1',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
