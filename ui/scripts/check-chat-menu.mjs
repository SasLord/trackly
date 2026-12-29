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
//   [Q1] таблица §6.1 чата заявки (фаза 56, план 24): открытая, закрытая, десктоп, расследование -
//        9 действий; настоящие MessageGroup и MessageContextMenu смонтированы в подставной DOM;
//   [Q2] сообщение без автора: «Пользователь удалён», пустая колонка аватарки, нет «Изменить» и
//        «Удалить» ни при какой роли; в цитате то же (D-28);
//   [Q3] «из заявки №N» один раз на группу (D-29);
//   [Q4] подтверждение удаления: строка о файлах только при живых файлах (§6.4);
//   [Q5] ReadOnlyBar: причина request_closed (§7.1);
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
import { installComponents } from './_component-harness.mjs';
import { gateMain, PKGS, pkgUrl, SRC, UI } from './_rune-harness.mjs';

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
const FEED_POL = '../../packages/chat/src/policies/feed.ts';
const FEED_CMP = '../../packages/chat/src/components/Feed.svelte';
const QUOTE = '../../packages/chat/src/components/ReplyQuote.svelte';
const DEL = '../../packages/chat/src/components/DeleteMessageModal.svelte';
const ROBAR = '../../packages/chat/src/components/ReadOnlyBar.svelte';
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

// §6.1: действие -> [открытая, закрытая, десктоп, расследование]. Своё изменённое сообщение,
// читатель вправе закреплять. «Копировать таблицу» проверяет [M6].
const REQUEST_MENU = {
  react: [true, false, true, false],
  reply: [true, false, true, false],
  forward: [true, true, false, false],
  copy: [true, true, true, true],
  pin: [true, false, true, false],
  info: [true, true, true, true],
  history: [false, false, false, true],
  edit: [true, false, true, false],
  delete: [true, false, true, true],
};
const REQUEST_COLUMNS = {
  открытая: {},
  закрытая: { writable: false },
  десктоп: { canForward: false },
  расследование: {
    writable: false,
    foreign: true,
    foreignHandlers: { info() {}, history() {}, delete() {} },
  },
};

async function requestCases(ui, eq) {
  const { setChatHost } = await import(pkgUrl('chat', 'host.ts'));
  const { buildFeed } = await import(pkgUrl('chat', 'policies/feed.ts'));
  // Фокус после закрытия меню возвращается на сообщение: подставной DOM этого метода не знает.
  globalThis.document.contains = (n) => n.isConnected;
  let admin = false;
  setChatHost({ call: async () => null, userId: () => 1, now: () => 0, isAdmin: () => admin });
  const doc = (text) => ({
    v: 1,
    doc: { type: 'doc', content: [{ type: 'paragraph', content: [{ type: 'text', text }] }] },
  });
  const message = (id, over = {}) => ({
    id,
    conversationId: 5,
    seq: id,
    rev: 0,
    kind: 'text',
    authorUserId: 1,
    authorFullName: 'Иванов И.И.',
    clientMsgId: null,
    isOwn: true,
    bodyJson: JSON.stringify(doc('текст')),
    bodyText: 'текст',
    createdAtUtc: 1_780_000_000 + id,
    editedAtUtc: 1_780_000_100,
    attachments: [],
    reactions: [],
    ...over,
  });
  const conv = { id: 5, kind: 'request', canPin: true, pinnedMessage: null, peerLastReadSeq: 0 };
  const all = (n = globalThis.document.body) => [n, ...n.childNodes.flatMap(all)];
  const byClass = (c) => all().filter((n) => n.classList?.contains(c));
  const open = (messages, props = {}) => {
    const groups = buildFeed(messages, { meId: 1, nowSec: 0, kind: 'request' }).filter(
      (i) => i.type === 'group',
    );
    return Promise.all(
      groups.map((group) => ui.open(path.join(SRC, GRP), { group, conv, ...props })),
    );
  };
  // Правый щелчок по сообщению: пункты меню и облачко реакций настоящих компонентов.
  const menu = async () => {
    const el = all().find((n) => n.getAttribute?.('role') === 'article');
    // Svelte ловит contextmenu на корне: событие поднимается по цепочке, как в браузере.
    const chain = [];
    for (let x = el; x; x = x.parentNode) chain.push(x);
    chain.push(globalThis.document);
    const event = {
      type: 'contextmenu',
      target: el,
      clientX: 0,
      clientY: 0,
      cancelBubble: false,
      composedPath: () => chain,
      preventDefault() {},
    };
    for (const node of chain) {
      Object.defineProperty(event, 'currentTarget', { configurable: true, value: node });
      node.fire(event, false);
    }
    await ui.settle();
    const items = ui.seen('LkMenu').flatMap((p) => p.items);
    return {
      ids: [...(ui.seen('ReactionPopover').length > 0 ? ['react'] : []), ...items.map((i) => i.id)],
      select: async (id) => {
        // Меню нет (мутант) - падает проверка подтверждения, а не весь прогон.
        ui.seen('LkMenu')[0]?.onselect(id);
        await ui.settle();
      },
    };
  };

  eq('Q1', 'действий в таблице', Object.keys(REQUEST_MENU).length, 9);
  for (const [i, [name, props]] of Object.entries(REQUEST_COLUMNS).entries()) {
    await open([message(1)], props);
    const want = Object.keys(REQUEST_MENU).filter((id) => REQUEST_MENU[id][i]);
    eq('Q1', name, (await menu()).ids, want);
    await ui.closeAll();
  }

  // Q2. Признак «своё» намеренно выставлен: запрет держит отсутствие автора, а не isOwn.
  const nobody = { authorUserId: null, authorFullName: null };
  for (const role of ['сотрудник', 'администратор']) {
    admin = role === 'администратор';
    await open([message(1, nobody)]);
    const { ids } = await menu();
    eq('Q2', role, ids, ['react', 'reply', 'forward', 'copy', 'pin', 'info']);
    eq('Q2', 'имя', byClass('author')[0]?.textContent, 'Пользователь удалён');
    eq('Q2', 'имя вторичным цветом', byClass('nobody').length, 1);
    eq('Q2', 'аватарки нет', [byClass('av').length, ui.seen('AvatarButton').length], [1, 0]);
    await ui.closeAll();
  }
  admin = false;
  await open([message(1)]);
  eq('Q2', 'у автора аватарка есть', ui.seen('AvatarButton').length, 1);
  await ui.closeAll();
  const quoted = { id: 9, seq: 9, available: true, authorFullName: null, preview: 'начало' };
  await open([message(1, { replyTo: quoted })]);
  eq('Q2', 'цитата', byClass('who')[0]?.textContent, 'Пользователь удалён');
  await ui.closeAll();

  // Q3
  await open([
    message(1, { movedFromRequestId: 24 }),
    message(2, { movedFromRequestId: 24 }),
    message(3, { movedFromRequestId: 25 }),
    message(4),
  ]);
  const labels = byClass('moved').map((n) => n.textContent.trim());
  eq('Q3', 'подписи', labels, ['из заявки №24', 'из заявки №25']);
  await ui.closeAll();

  // Q4
  const note = 'Файлы останутся во «Вложениях» заявки.';
  const file = { id: 7, name: 'а.pdf', mime: 'application/pdf', size: 1, hasThumb: false };
  for (const [name, attachments, deleteFilesNote, want] of [
    ['с файлом', [file], note, true],
    ['без файлов', [], note, false],
    ['файл уже удалён', [{ ...file, deleted: true }], note, false],
    ['раздел «Чат»', [file], undefined, false],
  ]) {
    const [view] = await open([message(1, { attachments })], { deleteFilesNote });
    await (await menu()).select('delete');
    eq('Q4', `${name}: подтверждение`, view.labels().includes('Удалить'), true);
    eq('Q4', name, view.text().includes(note), want);
    await ui.closeAll();
  }

  // Q5
  const bar = await ui.open(path.join(SRC, ROBAR), { reason: 'request_closed' });
  eq('Q5', 'текст', bar.text(), 'Заявка закрыта — переписка доступна только для чтения');
  eq('Q5', 'иконка', ui.one('Icon').name, 'lock');
  await ui.closeAll();
  setChatHost(null);
}

async function runCases(overrides) {
  const ui = await installComponents({
    real: [GRP, CTX, QUOTE, DEL, ROBAR].map((rel) => path.join(SRC, rel)),
    overrides,
  });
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
  // Раньше copyRichCases: он подменяет document.
  await requestCases(ui, eq);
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
  // Q1: лента передаёт группе признак пересылки и строку о файлах.
  const feedSrc = patched(FEED_CMP, 'chat/src/components/Feed.svelte');
  if (!/<MessageGroup\b(?:(?!\/>)[\s\S])*?\{canForward\}\s*\{deleteFilesNote\}\s*\/>/.test(feedSrc))
    bad.push('[Q1] Feed не передаёт группе canForward и deleteFilesNote');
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
    from: 'if (!ctx.readOnly && ctx.isOwn && ctx.authorless',
    to: 'if (ctx.isOwn && ctx.authorless',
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
    from: '  if (ctx.canForward !== false) items.push',
    to: "  items.push({ id: 'info', label: 'Информация', separatorBefore: true });\n  if (ctx.canForward !== false) items.push",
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
    name: '«Переслать» при canForward=false (D-15)',
    file: REL3,
    from: 'if (ctx.canForward !== false) items.push',
    to: 'items.push',
    expect: 'Q1',
  },
  {
    name: 'MessageGroup не передаёт canForward в меню',
    file: GRP,
    from: '    {canForward}\n',
    to: '',
    expect: 'Q1',
  },
  {
    name: 'Feed не передаёт canForward группе',
    file: FEED_CMP,
    from: '            {canForward}\n',
    to: '',
    expect: 'Q1',
  },
  {
    name: 'MessageContextMenu не передаёт canForward политике',
    file: CTX,
    from: '      canForward,\n      authorless',
    to: '      authorless',
    expect: 'Q1',
  },
  {
    name: 'в закрытой заявке можно ответить (D-17)',
    file: REL3,
    from: 'if (!ctx.readOnly && canReply(',
    to: 'if (canReply(',
    expect: 'Q1',
  },
  {
    name: 'правка и удаление сообщения без автора (D-28)',
    file: REL3,
    from: ' && ctx.authorless !== true) {',
    to: ') {',
    expect: 'Q2',
  },
  {
    name: 'MessageContextMenu не сообщает, что автора нет',
    file: CTX,
    from: 'authorless: message.authorUserId === null,',
    to: '',
    expect: 'Q2',
  },
  {
    name: 'аватарка у сообщения без автора',
    file: GRP,
    from: '!group.continued && group.authorUserId !== null}',
    to: '!group.continued}',
    expect: 'Q2',
  },
  {
    name: 'цитата без автора с пустым именем',
    file: QUOTE,
    from: 'reply.authorFullName ?? DELETED_AUTHOR_TEXT',
    to: "reply.authorFullName ?? ''",
    expect: 'Q2',
  },
  {
    name: 'метка «из заявки» у каждого сообщения группы',
    file: GRP,
    from: '{#if i === 0 && !group.continued && group.movedFromRequestId !== null}',
    to: '{#if group.movedFromRequestId !== null}',
    expect: 'Q3',
  },
  {
    name: 'смена номера заявки группу не разрывает',
    file: FEED_POL,
    from: '      cur.movedFromRequestId === (m.movedFromRequestId ?? null) &&\n',
    to: '',
    expect: 'Q3',
  },
  {
    name: 'строка о файлах без файлов',
    file: GRP,
    from: '.some((a) => a.deleted !== true)',
    to: '.some((a) => a.deleted !== true) || true',
    expect: 'Q4',
  },
  {
    name: 'подтверждение удаления молчит о файлах',
    file: DEL,
    from: '{#if filesNote}',
    to: '{#if false}',
    expect: 'Q4',
  },
  {
    name: 'полоса не знает причину request_closed',
    file: ROBAR,
    from: "reason === 'request_closed'",
    to: "reason === 'request-closed'",
    expect: 'Q5',
  },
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
