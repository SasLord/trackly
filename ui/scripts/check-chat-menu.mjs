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
//   [M3] liveMessage: меню и облачко реакций по актуальному сообщению группы, удалённое — null;
//        MessageGroup держит id, а не снимок (ревью 50, C-WR-05; исходник компонента);
//   [M4] messageMenuItems с foreign (фаза 52, план 10, D-12, §5.5): чужая лента без «Ответить»,
//        «Переслать», «Закрепить», «Изменить»; «История правок» только у изменённого; удалённое —
//        «Копировать текст» и «История правок»; MessageContextMenu передаёт политике foreign и
//        признак правки (исходник компонента);
//   [M5] «Копировать текст» через render/copyText, без прямого navigator.clipboard (C-IN-02);
//   [U1] слово «Создател» не встречается в UI-текстах пакета чата;
//   [K1] tableClipboard (план 54-06, D-18): TSV и чистый HTML таблицы, объединённые ячейки
//        расставлены по «первой свободной позиции», переносы внутри ячейки — пробел;
//   [K2] апостроф перед формулой в тексте и в HTML (D-23);
//   [K3] экранирование разметки в text/html (T-54-13).
// Ограничение: чистая политика; вид меню и фокус подтверждения проверяются в приложении.
//
// Usage: node scripts/check-chat-menu.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, PKGS, SRC, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-menu]';
const POL = path.join(PKGS, 'chat/src/policies/conversationMenu.ts');
const REL = '../../packages/chat/src/policies/conversationMenu.ts';
const POL2 = path.join(PKGS, 'chat/src/policies/memberActions.ts');
const REL2 = '../../packages/chat/src/policies/memberActions.ts';
const POL3 = path.join(PKGS, 'chat/src/policies/messageMenu.ts');
const REL3 = '../../packages/chat/src/policies/messageMenu.ts';
const POL4 = path.join(PKGS, 'chat/src/policies/tableCopy.ts');
const REL4 = '../../packages/chat/src/policies/tableCopy.ts';
const GRP = '../../packages/chat/src/components/MessageGroup.svelte';
const CTX = '../../packages/chat/src/components/MessageContextMenu.svelte';

// Узлы проводного документа для проверок копирования таблицы.
const para = (t) => ({ type: 'paragraph', content: t === '' ? [] : [{ type: 'text', text: t }] });
const td = (t, attrs) => ({ type: 'tableCell', ...(attrs ? { attrs } : {}), content: [para(t)] });
const th = (t, attrs) => ({ ...td(t, attrs), type: 'tableHeader' });
const table = (...rows) => ({
  type: 'table',
  content: rows.map((cells) => ({ type: 'tableRow', content: cells })),
});

function tableCases(tableClipboard, eq) {
  const simple = tableClipboard(table([th('a'), th('b')], [td('c'), td('d')]));
  eq('K1', '2x2: текст', simple.text, 'a\tb\nc\td');
  eq(
    'K1',
    '2x2: HTML',
    simple.html,
    '<table><tbody><tr><th>a</th><th>b</th></tr><tr><td>c</td><td>d</td></tr></tbody></table>',
  );
  const multi = {
    type: 'tableCell',
    content: [
      {
        type: 'paragraph',
        content: [
          { type: 'text', text: 'один' },
          { type: 'hardBreak' },
          { type: 'text', text: 'два\tтри' },
        ],
      },
      para('четыре'),
    ],
  };
  eq(
    'K1',
    'переносы внутри ячейки — пробел',
    tableClipboard(table([multi, td('x')])).text,
    'один два три четыре\tx',
  );
  const merged = tableClipboard(
    table(
      [th('A', { colspan: 2, rowspan: 1 }), th('B', { rowspan: 3 })],
      [td('c', { rowspan: 2 }), td('d')],
      [td('e')],
    ),
  );
  eq('K1', 'объединённые ячейки: текст', merged.text, 'A\t\tB\nc\td\t\n\te\t');
  eq(
    'K1',
    'объединённые ячейки: HTML',
    merged.html,
    '<table><tbody><tr><th colspan="2">A</th><th rowspan="3">B</th></tr>' +
      '<tr><td rowspan="2">c</td><td>d</td></tr><tr><td>e</td></tr></tbody></table>',
  );
  const covered = tableClipboard(table([td('a', { rowspan: 2 }), td('b', { rowspan: 2 })], []));
  eq('K1', 'строка без ячеек после объединения', covered.text, 'a\tb\n\t');

  // [значение ячейки, ожидаемое содержимое буфера]
  const formulas = [
    ['=HYPERLINK("http://x";"y")', '\'=HYPERLINK("http://x";"y")'],
    ['+7', "'+7"],
    ['-1', "'-1"],
    ['@x', "'@x"],
    ['\tx', "' x"],
    ['\rx', "' x"],
    ['  =1', "'  =1"],
    ['"=1+1"', '\'"=1+1"'],
    ['a=1', 'a=1'],
    ['"Ромашка"', '"Ромашка"'],
  ];
  for (const [value, want] of formulas) {
    const got = tableClipboard(table([td(value)]));
    const name = JSON.stringify(value);
    eq('K2', `текст ${name}`, got.text, want);
    const cell = /<td>([\s\S]*)<\/td>/.exec(got.html)?.[1] ?? '';
    eq('K2', `HTML ${name}`, cell.replaceAll('&quot;', '"').replaceAll('&#39;', "'"), want);
  }
  const evil = tableClipboard(table([td(`<img src=x onerror="a('1')">&`)]));
  eq(
    'K3',
    'разметка из значения экранирована',
    evil.html,
    '<table><tbody><tr><td>&lt;img src=x onerror=&quot;a(&#39;1&#39;)&quot;&gt;&amp;</td></tr></tbody></table>',
  );
  const attrs = tableClipboard(table([td('a', { colspan: '2" onclick="x', rowspan: 1 })]));
  eq('K3', 'нечисловой span не попадает в HTML', attrs.html.includes('onclick'), false);
}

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
  const tc = await import(pathToFileURL(POL4).href);
  tableCases(tc.tableClipboard, eq);
  for (const c of fx.items) {
    const got = m.conversationMenuItems(c.conv).map((i) => {
      const row = [i.id, i.label];
      if (i.icon) row.push(`icon:${i.icon}`);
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

  // M3 (ревью 50, C-WR-05): меню и облачко реакций берут актуальное сообщение группы по id, а не
  // снимок на момент открытия; удалённое или пропавшее — null (меню закрывается).
  const live = [
    { id: 1, deleted: false, bodyText: 'Новый текст' },
    { id: 2, deleted: true, bodyText: '' },
  ];
  eq('M3', 'живое сообщение', mm.liveMessage(live, 1)?.bodyText ?? null, 'Новый текст');
  eq('M3', 'удалённое', mm.liveMessage(live, 2), null);
  eq('M3', 'нет в группе', mm.liveMessage(live, 3), null);
  // Рантайм MessageGroup харнесс не исполняет — исходник: меню и облачко держат id.
  const grpAbs = path.join(PKGS, 'chat/src/components/MessageGroup.svelte');
  let grp = fs.readFileSync(grpAbs, 'utf8');
  for (const [from, to] of overrides[path.join(SRC, GRP)] ?? []) {
    const n = grp.split(from).length - 1;
    if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в MessageGroup: ${from}`);
    grp = grp.replace(from, () => to);
  }
  if (
    !grp.includes(
      'const liveMenuMsg = $derived(menu ? liveMessage(group.messages, menu.id) : null);',
    ) ||
    !grp.includes(
      'const popMsg = $derived(reactPop ? liveMessage(group.messages, reactPop.id) : null);',
    ) ||
    /menu\.m\b|reactPop\.m\b/.test(grp)
  )
    bad.push('[M3] MessageGroup строит меню или облачко реакций по снимку сообщения');
  // M5 (C-IN-02): «Копировать текст» идёт через render/copyText (запасной execCommand для http в
  // LAN), а не напрямую через navigator.clipboard.
  if (/navigator\.clipboard/.test(grp) || !grp.includes("from '../render/copyText'"))
    bad.push('[M5] MessageGroup копирует напрямую через navigator.clipboard, без render/copyText');
  // M4: исходник MessageContextMenu отдаёт политике foreign и признак правки.
  let ctxSrc = fs.readFileSync(
    path.join(PKGS, 'chat/src/components/MessageContextMenu.svelte'),
    'utf8',
  );
  for (const [from, to] of overrides[path.join(SRC, CTX)] ?? []) {
    const n = ctxSrc.split(from).length - 1;
    if (n !== 1)
      throw new Error(`якорь мутации встречается ${n} раз в MessageContextMenu: ${from}`);
    ctxSrc = ctxSrc.replace(from, () => to);
  }
  if (!/foreign,\s*edited: message\.editedAtUtc != null,/.test(ctxSrc))
    bad.push('[M4] MessageContextMenu не передаёт политике foreign и признак правки');
  return bad;
}

const MUTANTS = [
  {
    name: 'формулы не экранируются (D-23)',
    file: REL4,
    from: "const safe = FORMULA.test(raw) ? `'${raw}` : raw;",
    to: 'const safe = raw;',
    expect: 'K2',
  },
  {
    name: 'HTML буфера без экранирования (T-54-13)',
    file: REL4,
    from: 'const body = escapeHtml(value);',
    to: 'const body = value;',
    expect: 'K3',
  },
  {
    name: 'объединённые ячейки не занимают позиции',
    file: REL4,
    from: 'while (taken[r]?.has(col)) col += 1;',
    to: '',
    expect: 'K1',
  },
  {
    name: 'копирование напрямую через navigator.clipboard (C-IN-02)',
    file: GRP,
    from: 'const ok = await copyToClipboard(',
    to: 'const ok = await navigator.clipboard.writeText(',
    expect: 'M5',
  },
  {
    name: 'чужая лента: добавлен «Ответить»',
    file: REL3,
    from: "out.push({ id: 'info', label: 'Информация', separatorBefore: out.length > 0 });",
    to: "out.push({ id: 'reply', label: 'Ответить' });\n  out.push({ id: 'info', label: 'Информация', separatorBefore: out.length > 0 });",
    expect: 'M2',
  },
  {
    name: 'чужая лента: убран «Удалить» у обычного',
    file: REL3,
    from: "  out.push({ id: 'delete', danger: true, label: 'Удалить', separatorBefore: true });",
    to: '',
    expect: 'M2',
  },
  {
    name: 'чужая лента: «История правок» у неизменённого',
    file: REL3,
    from: "  if (ctx.edited === true) out.push({ id: 'history', label: 'История правок' });\n  out.push({ id: 'delete'",
    to: "  out.push({ id: 'history', label: 'История правок' });\n  out.push({ id: 'delete'",
    expect: 'M2',
  },
  {
    name: 'ветка foreign включена для всех (обычная лента изменилась)',
    file: REL3,
    from: 'if (ctx.foreign === true) return foreignMenuItems(ctx);',
    to: 'if (true) return foreignMenuItems(ctx);',
    expect: 'M2',
  },
  {
    name: 'MessageContextMenu не передаёт foreign политике',
    file: CTX,
    from: 'foreign,\n      edited: message.editedAtUtc != null,',
    to: 'edited: message.editedAtUtc != null,',
    expect: 'M4',
  },
  {
    name: 'меню удалённого сообщения остаётся (C-WR-05)',
    file: REL3,
    from: '  return m && m.deleted !== true ? m : null;',
    to: '  return m ?? null;',
    expect: 'M3',
  },
  {
    name: 'меню по снимку сообщения (C-WR-05)',
    file: GRP,
    from: 'const liveMenuMsg = $derived(menu ? liveMessage(group.messages, menu.id) : null);',
    to: 'const liveMenuMsg = $derived(menu ? menu.m : null);',
    expect: 'M3',
  },
  {
    name: 'облачко по снимку сообщения (C-WR-05)',
    file: GRP,
    from: 'const popMsg = $derived(reactPop ? liveMessage(group.messages, reactPop.id) : null);',
    to: 'const popMsg = $derived(reactPop ? reactPop.m : null);',
    expect: 'M3',
  },
  {
    name: '«Изменить» у пересланной копии (C-CR-03)',
    file: REL3,
    from: '      isEditable({',
    to: '      true || isEditable({',
    expect: 'M2',
  },
  {
    name: 'пункт уведомлений переставлен перед закреплением (D-01)',
    file: REL,
    from: "  const items: MenuItem[] = [pin];\n  if (conv.readOnlyReason !== 'left') {",
    to: "  const items: MenuItem[] = [];\n  if (conv.readOnlyReason !== 'left') {",
    expect: 'M1',
  },
  {
    name: 'у вышедшего появился пункт уведомлений',
    file: REL,
    from: "if (conv.readOnlyReason !== 'left') {\n    items.push(\n      conv.muted",
    to: 'if (true) {\n    items.push(\n      conv.muted',
    expect: 'M1',
  },
  {
    name: 'заглушённая показывает «Отключить»',
    file: REL,
    from: 'conv.muted === true',
    to: 'conv.muted === 12345',
    expect: 'M1',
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
