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
//   [M6] «Копировать таблицу» (план 54-06): пункт только при hasTable, сразу после «Копировать
//        текст» в своей и чужой ленте; MessageGroup запоминает таблицу щелчка и даёт обработчик в
//        обоих наборах, MessageContextMenu не отключает его без связи (исходники компонентов);
//   [B1] copyRich (исполняется с подменными navigator и document): два формата через
//        clipboard.write и запасным путём через событие copy;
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
const CPY = '../../packages/chat/src/render/copyText.ts';
const TOAST = '../../packages/chat/src/toast.svelte.ts';
const CTX = '../../packages/chat/src/components/MessageContextMenu.svelte';
const CMENU = '../../packages/chat/src/components/ConversationMenu.svelte';
const NEWCHAT = '../../packages/chat/src/components/NewChatModal.svelte';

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

// Меню с таблицей и без: id пунктов по порядку.
function tableMenuCases(messageMenuItems, eq) {
  const own = {
    isOwn: false,
    kind: 'text',
    deleted: false,
    pending: false,
    readOnly: true,
    canPin: false,
    pinned: false,
    hasText: true,
  };
  const ids = (ctx) => messageMenuItems(ctx).map((i) => i.id);
  eq('M6', 'своя лента без таблицы', ids(own), ['forward', 'copy', 'info']);
  eq('M6', 'своя лента с таблицей', ids({ ...own, hasTable: true }), [
    'forward',
    'copy',
    'copyTable',
    'info',
  ]);
  const other = { ...own, foreign: true };
  eq('M6', 'чужая лента без таблицы', ids(other), ['copy', 'info', 'delete']);
  eq('M6', 'чужая лента с таблицей', ids({ ...other, hasTable: true }), [
    'copy',
    'copyTable',
    'info',
    'delete',
  ]);
  eq('M6', 'чужая лента, удалённое', ids({ ...other, deleted: true, hasTable: true }), [
    'copy',
    'copyTable',
  ]);
  eq(
    'M6',
    'подпись',
    messageMenuItems({ ...own, hasTable: true }).find((i) => i.id === 'copyTable')?.label,
    'Копировать таблицу',
  );
}

async function copyRichCases(copyRich, eq) {
  const set = (name, value) =>
    Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
  const data = { html: '<table></table>', text: 'a\tb' };

  let items = null;
  set('ClipboardItem', function ClipboardItem(x) {
    this.parts = x;
  });
  set('navigator', { clipboard: { write: async (x) => (items = x) } });
  eq('B1', 'clipboard.write: успех', await copyRich(data, null), true);
  const parts = items?.[0]?.parts ?? {};
  eq('B1', 'clipboard.write: форматы', Object.keys(parts).sort(), ['text/html', 'text/plain']);
  eq('B1', 'clipboard.write: html', await parts['text/html']?.text(), data.html);
  eq('B1', 'clipboard.write: текст', await parts['text/plain']?.text(), data.text);

  // Запасной путь: clipboard нет, данные подменяет обработчик события copy.
  set('navigator', {});
  const got = {};
  let onCopy = null;
  let attached = 0;
  set('document', {
    createElement: () => ({
      style: {},
      setAttribute() {},
      select() {},
      addEventListener: (type, fn) => type === 'copy' && (onCopy = fn),
    }),
    execCommand: () => {
      onCopy?.({
        preventDefault() {},
        clipboardData: { setData: (type, v) => (got[type] = v) },
      });
      return true;
    },
  });
  const parent = { appendChild: () => (attached += 1), removeChild: () => (attached -= 1) };
  const host = { closest: () => parent };
  eq('B1', 'запасной путь: успех', await copyRich(data, host), true);
  eq('B1', 'запасной путь: данные', got, { 'text/html': data.html, 'text/plain': data.text });
  eq('B1', 'запасной путь: поле убрано', attached, 0);
  eq('B1', 'без острова — отказ', await copyRich(data, null), false);
}

// Тост с действием живёт дольше и замирает, пока на нём курсор или фокус (UI-SPEC §5.4).
async function toastCases(eq) {
  const t = await import(pathToFileURL(path.join(PKGS, 'chat/src/toast.svelte.ts')).href);
  const real = { set: globalThis.setTimeout, clear: globalThis.clearTimeout };
  const armed = new Map();
  let n = 0;
  globalThis.setTimeout = (fn, ms) => {
    armed.set(++n, { fn, ms });
    return n;
  };
  globalThis.clearTimeout = (id) => armed.delete(id);
  const delays = () => [...armed.values()].map((x) => x.ms);
  try {
    t.showChatToast('info', 'без действия');
    eq('E4', 'без действия — 5 с', delays(), [5000]);
    t.holdChatToast(t.chatToasts.items[0].id, 'hover');
    t.showChatToast('info', 'без действия');
    eq('E4', 'повтор того же текста удержанный тост не заводит', delays(), []);
    t.dismissChatToast(t.chatToasts.items[0].id);
    t.showChatToast('info', 'с действием', { label: 'Вернуться', run() {} }, 'полный текст');
    const item = t.chatToasts.items[0];
    eq('E4', 'с действием — 8 с', delays(), [8000]);
    eq('E4', 'полный текст сохранён', item.fullText, 'полный текст');
    t.holdChatToast(item.id, 'hover');
    t.holdChatToast(item.id, 'focus');
    eq('E4', 'под курсором таймер стоит', delays(), []);
    t.releaseChatToast(item.id, 'hover');
    eq('E4', 'фокус ещё держит', delays(), []);
    t.releaseChatToast(item.id, 'focus');
    eq('E4', 'после ухода — полный срок', delays(), [8000]);
    [...armed.values()][0].fn();
    eq('E4', 'по таймеру закрыт', t.chatToasts.items.length, 0);
    armed.clear();
    t.releaseChatToast(item.id, 'hover');
    eq('E4', 'закрытый тост таймер не заводит', delays(), []);
  } finally {
    globalThis.setTimeout = real.set;
    globalThis.clearTimeout = real.clear;
  }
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
    const got = m
      .conversationMenuItems(c.conv, c.isAdmin === true, c.eligible !== false)
      .map((i) => {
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
  eq('E1', 'заголовок выхода', m.EVERYONE_LEAVE_TITLE, fx.everyoneExit.title);
  for (const c of fx.everyoneExit.cases)
    eq('E1', c.name, m.everyoneLeaveConfirmText(m.everyoneSuccessor(c.members)), c.want);
  eq('E2', 'заголовок открытия', m.OPEN_TO_ALL_TITLE, fx.openToAll.title);
  eq('E2', 'текст открытия', m.openToAllConfirmText(fx.openToAll.room), fx.openToAll.want);
  for (const c of fx.leftToast) eq('E3', c.name, m.leftToast(c.room), c.want);
  await toastCases(eq);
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
  tableMenuCases(mm.messageMenuItems, eq);
  const cp = await import(pathToFileURL(path.join(PKGS, 'chat/src/render/copyText.ts')).href);
  await copyRichCases(cp.copyRich, eq);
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
  if (
    !grp.includes("(e.target as HTMLElement).closest('table')") ||
    !grp.includes("el.querySelectorAll('table')).indexOf(hit)") ||
    !grp.includes('hasTable={menuTable !== null}') ||
    grp.split('copyTable: (m: ImMessage) => void copyTable(m),').length !== 3
  )
    bad.push('[M6] MessageGroup не запоминает таблицу щелчка или не даёт обработчик copyTable');
  if (!/i\.id !== 'copy' && i\.id !== 'copyTable'/.test(ctxSrc))
    bad.push('[M6] MessageContextMenu отключает «Копировать таблицу» в чужой ленте без связи');
  // M7 (WR-02): системной записи «все» недоступны — меню получает признак из обзора, окно
  // «Новая беседа» прячет строку «Все сотрудники».
  const patched = (rel, abs) => {
    let src = fs.readFileSync(path.join(PKGS, abs), 'utf8');
    for (const [from, to] of overrides[path.join(SRC, rel)] ?? []) {
      const n = src.split(from).length - 1;
      if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в ${abs}: ${from}`);
      src = src.replace(from, () => to);
    }
    return src;
  };
  const cmenu = patched(CMENU, 'chat/src/components/ConversationMenu.svelte');
  if (!/getChatHost\(\)\.isAdmin\?\.\(\) === true,\s*chatEveryone\.eligible !== false,/.test(cmenu))
    bad.push('[M7] ConversationMenu не передаёт политике признак «входит во всех»');
  const newchat = patched(NEWCHAT, 'chat/src/components/NewChatModal.svelte');
  if (!/const showAllRow = \$derived\(\s*chatEveryone\.eligible !== false &&/.test(newchat))
    bad.push('[M7] NewChatModal показывает «Все сотрудники» системной записи');
  return bad;
}

const MUTANTS = [
  {
    name: '«Открыть для всех» системной записи (WR-02)',
    file: REL,
    from: 'if (everyoneEligible && (conv.myRole',
    to: 'if ((conv.myRole',
    expect: 'M1',
  },
  {
    name: 'ConversationMenu не передаёт признак «входит во всех» (WR-02)',
    file: CMENU,
    from: '          chatEveryone.eligible !== false,\n',
    to: '',
    expect: 'M7',
  },
  {
    name: 'строка «Все сотрудники» у системной записи (WR-02)',
    file: NEWCHAT,
    from: '    chatEveryone.eligible !== false && (everyoneOn',
    to: '    (everyoneOn',
    expect: 'M7',
  },
  {
    name: 'пункт таблицы без клика по таблице',
    file: REL3,
    from: 'if (ctx.hasTable) items.push',
    to: 'if (true) items.push',
    expect: 'M6',
  },
  {
    name: 'в чужой ленте нет пункта таблицы',
    file: REL3,
    from: "  if (ctx.hasTable) out.push({ id: 'copyTable', label: 'Копировать таблицу' });\n",
    to: '',
    expect: 'M6',
  },
  {
    name: 'чужая лента не даёт обработчик copyTable',
    file: GRP,
    from: 'copyTable: (m: ImMessage) => void copyTable(m),\n    ...(foreignHandlers.info',
    to: '...(foreignHandlers.info',
    expect: 'M6',
  },
  {
    name: 'без связи «Копировать таблицу» неактивна',
    file: CTX,
    from: " && i.id !== 'copyTable'",
    to: '',
    expect: 'M6',
  },
  {
    name: 'запасной путь без HTML',
    file: CPY,
    from: "e.clipboardData.setData('text/html', data.html);",
    to: '',
    expect: 'B1',
  },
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
    from: 'if (!isRoomLike(conv.kind)) return items;',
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
    from: 'actions: iAmAuthor && !isMe && !m.left ?',
    to: 'actions: iAmAuthor && !m.left ?',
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

MUTANTS.push(
  {
    name: 'вышедшему предлагают роль Автора (G1)',
    file: REL2,
    from: '!isMe && !m.left ?',
    to: '!isMe ?',
    expect: 'A1',
  },
  {
    name: 'у комнаты «для всех» появилось исключение (D-06)',
    file: REL2,
    from: "? (['makeAuthor'] as MemberAction[])",
    to: "? (['remove', 'makeAuthor'] as MemberAction[])",
    expect: 'A1',
  },
  {
    name: 'в комнату «для всех» можно добавлять (D-06)',
    file: REL2,
    from: 'canAdd: iAmAuthor && !everyone',
    to: 'canAdd: iAmAuthor',
    expect: 'A1',
  },
  {
    name: 'у вышедшего из комнаты «для всех» есть «Убрать из списка»',
    file: REL,
    from: 'if (!isEveryone(conv.kind)) items.push',
    to: 'items.push',
    expect: 'M1',
  },
  {
    name: '«Открыть для всех» без права',
    file: REL,
    from: "(conv.myRole === 'creator' || isAdmin)) {",
    to: '(true)) {',
    expect: 'M1',
  },
  {
    name: 'Администратор не видит «Открыть для всех» (D-04)',
    file: REL,
    from: "(conv.myRole === 'creator' || isAdmin)) {",
    to: "(conv.myRole === 'creator')) {",
    expect: 'M1',
  },
  {
    name: 'преемник берётся не из ответа сервера (D-18)',
    file: REL,
    from: 'members.find((m) => m.isSuccessor === true)',
    to: 'members[1]',
    expect: 'E1',
  },
  {
    name: 'название режется по кодовым единицам',
    file: REL,
    from: 'const chars = Array.from(roomTitle);',
    to: "const chars = roomTitle.split('');",
    expect: 'E3',
  },
  {
    name: 'тост с действием живёт 5 с',
    file: TOAST,
    from: 'item.action ? CHAT_ACTION_TOAST_MS : CHAT_TOAST_MS',
    to: 'CHAT_TOAST_MS',
    expect: 'E4',
  },
  {
    name: 'наведение не останавливает таймер',
    file: TOAST,
    from: 'if (holds.get(id)?.size) return;',
    to: '',
    expect: 'E4',
  },
);

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
