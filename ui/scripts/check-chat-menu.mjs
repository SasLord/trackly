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
//   [A1] memberActions: права Автора на состав (добавить, исключить, передать роль), метки
//        «Автор»/«Вы», вышедший и архив без управления; [A2] тексты подтверждений исключения
//        и передачи роли;
//   [M2] messageMenuItems (план 50-07, MOP-04): порядок пунктов §7.9, read-only (D-11),
//        закрепление по canPin (D-16), пусто у удалённого/неотправленного/системного; у своей
//        пересланной копии нет «Изменить» (D-33, ревью 50 C-CR-03);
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
const POL2 = path.join(PKGS, 'chat/src/policies/memberActions.ts');
const REL2 = '../../packages/chat/src/policies/memberActions.ts';
const POL3 = path.join(PKGS, 'chat/src/policies/messageMenu.ts');
const REL3 = '../../packages/chat/src/policies/messageMenu.ts';

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const m = await import(pathToFileURL(POL).href);
  const ma = await import(pathToFileURL(POL2).href);
  const mm = await import(pathToFileURL(POL3).href);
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
  for (const c of fx.memberActions)
    eq('A1', c.name, ma.memberActions(c.conv, c.members, c.me), c.want);
  for (const c of fx.message) {
    const got = mm.messageMenuItems(c.ctx).map((i) => {
      const row = [i.id, i.label];
      if (i.danger) row.push('danger');
      if (i.separatorBefore) row.push('sep');
      return row;
    });
    eq('M2', `меню сообщения: ${c.name}`, got, c.want);
  }
  eq('A2', 'исключение', ma.removeConfirm(fx.removeConfirm.name), fx.removeConfirm.want);
  eq('A2', 'передача роли', ma.transferConfirm(fx.transferConfirm.name), fx.transferConfirm.want);
  for (const [f, file] of [
    ['conversationMenu.ts', POL],
    ['memberActions.ts', POL2],
  ]) {
    if (/Создател/.test(fs.readFileSync(file, 'utf8'))) bad.push(`[U1] «Создател» в ${f}`);
  }
  return bad;
}

const MUTANTS = [
  {
    name: '«Изменить» у пересланной копии (C-CR-03)',
    file: REL3,
    from: '      isEditable({',
    to: '      true || isEditable({',
    expect: 'M2',
  },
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
  {
    name: 'обычному участнику доступно управление',
    file: REL2,
    from: "!!me && me.role === 'creator'",
    to: '!!me',
    expect: 'A1',
  },
  {
    name: 'пропущена метка «Вы»',
    file: REL2,
    from: 'const isMe = m.userId === meId;',
    to: 'const isMe = false;',
    expect: 'A1',
  },
  {
    name: 'Автор может исключить себя',
    file: REL2,
    from: 'actions: iAmAuthor && !isMe ?',
    to: 'actions: iAmAuthor ?',
    expect: 'A1',
  },
  {
    name: 'у вышедшего и в архиве управление открыто',
    file: REL2,
    from: 'const frozen = !!conv.readOnly || !!conv.archived || !!conv.readOnlyReason;',
    to: 'const frozen = false;',
    expect: 'A1',
  },
  {
    name: 'бейдж «Автор» пропал',
    file: REL2,
    from: "isAuthor: m.role === 'creator',",
    to: 'isAuthor: false,',
    expect: 'A1',
  },
  {
    name: 'заголовок передачи роли «Создатель»',
    file: REL2,
    from: "title: 'Сделать Автором?',",
    to: "title: 'Сделать Создателем?',",
    expect: 'A2',
  },
  {
    name: 'текст исключения без предупреждения',
    file: REL2,
    from: ' Он перестанет получать сообщения комнаты. Вернуть его сможет Автор.',
    to: '',
    expect: 'A2',
  },
  {
    name: 'в read-only доступны правка и ответ',
    file: REL3,
    from: 'if (!ctx.readOnly && ctx.isOwn) {',
    to: 'if (ctx.isOwn) {',
    expect: 'M2',
  },
  {
    name: 'удаление не danger',
    file: REL3,
    from: "label: 'Удалить', danger: true,",
    to: "label: 'Удалить',",
    expect: 'M2',
  },
  {
    name: 'порядок: «Информация» перед «Копировать текст»',
    file: REL3,
    from: "items.push({ id: 'forward', label: 'Переслать' });",
    to: "items.push({ id: 'info', label: 'Информация', separatorBefore: true });\n  items.push({ id: 'forward', label: 'Переслать' });",
    expect: 'M2',
  },
  {
    name: 'закрепить без права canPin',
    file: REL3,
    from: 'if (!ctx.readOnly && ctx.canPin) {',
    to: 'if (!ctx.readOnly) {',
    expect: 'M2',
  },
  {
    name: 'меню у удалённого сообщения',
    file: REL3,
    from: 'if (ctx.deleted || ctx.pending ||',
    to: 'if (false ||',
    expect: 'M2',
  },
  {
    name: 'копирование без текста',
    file: REL3,
    from: 'if (ctx.hasText) items.push',
    to: 'if (true) items.push',
    expect: 'M2',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
