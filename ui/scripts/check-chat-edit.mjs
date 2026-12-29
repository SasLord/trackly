#!/usr/bin/env node
// [check-chat-edit] Гейт правки сообщения (Фаза 50, план 09; MOP-01, D-01..D-04; угроза T-50-28
// брошенные файлы правки). Исполняет НАСТОЯЩИЕ editPolicy.ts, composerKeys.ts, edit.svelte.ts,
// draftFiles.svelte.ts, messages.svelte.ts через _rune-harness; заглушены только
// @trackly/transport/ws, @trackly/attachments/api и host.call. Данные — fixtures/chat-edit/cases.json
// (вымышленные).
//
//   [E1] lastEditable: последнее своё текстовое; чужие, удалённые, системные, неотправленные
//        пропускаются; править нечего — null;
//   [E2] editActionForKey и composerKeyAction: ↑ в пустом поле без правки открывает правку (не в
//        непустом, не при подсказках, не при IME), Esc в правке отменяет, вне правки — прежнее;
//   [E3] canSave/saveBlockReason: пусто — «empty» (подсказка §9.8), только файлы — можно;
//   [E4] store: startEdit берёт тело и вложения сообщения, чужое/удалённое не принимает; чипы
//        правки отдельно от черновика беседы;
//   [E5] saveEdit: im_edit с conversationId, messageId и документом; результат влит в ленту
//        (цитаты ответов обновляет requoteReplies), режим сброшен; ошибка: режим остаётся;
//   [E6] cancelEdit удаляет на сервере только файлы, загруженные для правки (T-50-28); вложение
//        самого сообщения не трогается; загруженные для правки не попадают в чипы черновика;
//   [E14] hasUnknownNode (RTE-16): неизвестный блочный и строчный узел, в том числе вложенный, —
//        true; все типы схемы документа (KINDS из docSchema.ts) — false; unknownText сохраняет
//        внутренний текст;
//   [E15] сообщение с неизвестным узлом не правится: isEditable, lastEditable и меню сообщения;
//        без такого узла правится;
//   [E7] приход deleted=true для редактируемого сообщения сбрасывает правку без вызова im_edit.
//   [E10] отмена правки во время сохранения не удаляет файлы, ушедшие с im_edit; успех оставляет
//        их у сообщения, отказ после отмены удаляет брошенные (ревью 50, C-CR-02);
//   [E11] MessageContextMenu передаёт политике меню признак пересланной копии (D-33, C-CR-03;
//        проверка исходника: рантайм компонента харнесс не исполняет);
//   [E12] длина и признак «Слишком длинное» в правке — по телу правки (C-WR-02; исходник Composer);
//   [E13] смена режима правка/черновик сбрасывает историю отмены (C-WR-03): withoutHistory на
//        настоящем prosemirror-history + исходник Editor/Composer;
//   [E17] убран исходный файл сообщения (Фаза 56, DSN-11): признак есть до отмены правки; файл,
//        добавленный при правке, и уже удалённый файл его не дают; подсказку Composer берёт из пропа;
//   [E18] отказ на упоминание потерявшего доступ получает свой текст, прочие отказы - прежний;
//        текст, по которому отказ узнаётся, сверен с im_service.rs;
//   [E19] уходя, Composer не читает проп: беседы у владельца может уже не быть (доступ сняли);
//   [E20] тело правки - без невидимых блоков файлов, иначе дописанное уходит отдельным абзацем;
//   [E16] пределы размера читаются заново в каждой правке, но один раз за правку (ревью 55.4, IN-05).
// Ограничение: настоящая сеть, редактор и фокус — только в приложении (UNVERIFIED до UAT).
//
// Usage: node scripts/check-chat-edit.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, pkgUrl, PKGS, SRC, until, UI } from './_rune-harness.mjs';
import { stripComments } from './_strip.mjs';

const TAG = '[check-chat-edit]';
const POL = '../../packages/chat/src/policies/editPolicy.ts';
const KEY = '../../packages/chat/src/policies/composerKeys.ts';
const EDS = '../../packages/chat/src/stores/edit.svelte.ts';
const DFS = '../../packages/chat/src/stores/draftFiles.svelte.ts';
const MSG = '../../packages/chat/src/stores/messages.svelte.ts';
const COMP = '../../packages/chat/src/components/Composer.svelte';
const MODAL = '../../packages/link-design/src/LkModal.svelte';
const CTXMENU = '../../packages/chat/src/components/MessageContextMenu.svelte';
const EDITOR = '../../packages/chat/src/editor/Editor.svelte';
const HRESET = '../../packages/chat/src/editor/historyReset.ts';
const UNK = '../../packages/chat/src/policies/unknownNodes.ts';
const IM_SERVICE = '../crates/trackly-app/src/services/im_service.rs';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
  '@trackly/attachments/api': `const H = () => globalThis.__h;
  export const attachments = {
    getLimit: async () => ({ maxBytes: 1000000 }),
    remove: async (id) => { H().removed.push(id); },
    list: async () => {
      H().lists += 1;
      return { items: H().serverList, maxSizeBytes: H().maxBytes, maxVideoBytes: H().maxBytes };
    },
  };
  export function uploadAttachment(kind, conv, file) {
    return new Promise((resolve) => H().uploads.push({ kind, conv, file, resolve }));
  }`,
};

const wire = (text) =>
  JSON.stringify({
    doc: {
      content: [{ content: [{ text, type: 'text' }], type: 'paragraph' }],
      type: 'doc',
    },
    v: 1,
  });

const msg = (o) => ({
  conversationId: 1,
  kind: 'text',
  authorUserId: 2,
  clientMsgId: null,
  isOwn: false,
  bodyJson: '{}',
  bodyText: '',
  createdAtUtc: 0,
  rev: 1,
  ...o,
});

async function runCases(overrides) {
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-edit/cases.json'), 'utf8'),
  );
  const H = {
    ws: new Set(),
    resync: new Set(),
    calls: [],
    handlers: {},
    removed: [],
    uploads: [],
    serverList: [],
    lists: 0,
    maxBytes: 1000000,
  };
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
  const pol = await import(pkgUrl('chat', 'policies/editPolicy.ts'));
  const keys = await import(pkgUrl('chat', 'policies/composerKeys.ts'));
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };

  for (const c of fx.lastEditable)
    eq('E1', c.name, pol.lastEditable(c.messages)?.id ?? null, c.want);
  for (const c of fx.keys)
    eq(
      'E2',
      `editActionForKey: ${c.name}`,
      pol.editActionForKey(c.key, { editing: c.editing, fieldEmpty: c.fieldEmpty }),
      c.want,
    );
  for (const c of fx.composerKeys) {
    const ctx = {
      toolbarOpen: false,
      inList: false,
      inCodeBlock: false,
      suggestOpen: false,
      ...c.ctx,
    };
    eq('E2', `composerKeyAction: ${c.name}`, keys.composerKeyAction(c.e, ctx), c.want);
  }
  for (const c of fx.save) {
    eq(
      'E3',
      `canSave: ${c.name}`,
      pol.canSave(c.body, c.chips, c.plainLen, c.liveInvalid === true),
      c.want,
    );
    eq(
      'E3',
      `saveBlockReason: ${c.name}`,
      pol.saveBlockReason(c.body, c.chips, c.plainLen, c.liveInvalid === true),
      c.reason,
    );
  }

  // E14, E15: неизвестные узлы (RTE-16).
  const unk = await import(pkgUrl('chat', 'policies/unknownNodes.ts'));
  const menu = await import(pkgUrl('chat', 'policies/messageMenu.ts'));
  const t = (text) => ({ type: 'text', text });
  const p = (...content) => ({ type: 'paragraph', content });
  const docOf = (...content) => ({ type: 'doc', content });
  const panel = { type: 'panel', content: [p(t('Картридж')), p(t('Кабинет '), t('101'))] };
  const spoiler = { type: 'spoiler', content: [t('2 '), t('шт.')] };
  const cell = (...content) => ({ type: 'tableCell', content });
  const table = (...cells) =>
    docOf({ type: 'table', content: [{ type: 'tableRow', content: cells }] });
  const listed = docOf({
    type: 'bulletList',
    content: [{ type: 'listItem', content: [p(spoiler)] }],
  });
  const unknownDocs = [
    ['блочный', docOf(panel)],
    ['строчный', docOf(p(spoiler))],
    ['в ячейке', table(cell(panel))],
    ['строчный в списке', listed],
    ['вместо ячейки', table({ type: 'caption' })],
  ];
  for (const [name, d] of unknownDocs) eq('E14', name, unk.hasUnknownNode(d), true);
  const schemaSrc = fs.readFileSync(path.join(PKGS, 'chat/src/doc/docSchema.ts'), 'utf8');
  const kindsSrc = /const KINDS[^=]*=\s*\[([^\]]*)\]/.exec(schemaSrc)?.[1] ?? '';
  const kinds = [...kindsSrc.matchAll(/'(\w+)'/g)].map((m) => m[1]);
  expect('E14', kinds.length >= 18, `KINDS схемы не прочитаны: ${kinds.length}`);
  for (const k of kinds) eq('E14', `известный ${k}`, unk.hasUnknownNode({ type: k }), false);
  eq('E14', 'таблица целиком', unk.hasUnknownNode(table(cell(p(t('CE285A'))))), false);
  eq('E14', 'текст блочного', unk.unknownText(panel, true), 'Картридж\nКабинет 101');
  eq('E14', 'текст строчного', unk.unknownText(spoiler, false), '2 шт.');
  eq('E14', 'узел без текста', unk.unknownText({ type: 'caption' }, true), '');
  eq('E14', 'только строчные', unk.firstUnknownBlock(docOf(p(spoiler))), null);
  expect(
    'E14',
    unk.firstUnknownBlock(docOf(p(spoiler), panel, { type: 'other' })) === panel,
    'место плашки не после первого неизвестного блочного узла',
  );

  const bodyOf = (d) => JSON.stringify({ v: 1, doc: d });
  const mine = (bodyJson) => msg({ id: 8, seq: 8, isOwn: true, bodyJson });
  for (const [name, d] of unknownDocs) eq('E15', name, pol.isEditable(mine(bodyOf(d))), false);
  eq('E15', 'таблица правится', pol.isEditable(mine(bodyOf(table(cell(p(t('a'))))))), true);
  eq('E15', 'обычный текст правится', pol.isEditable(mine(wire('Привет'))), true);
  eq('E15', 'тело не JSON', pol.isEditable(mine('Привет')), true);
  const withUnknown = { ...mine(bodyOf(docOf(panel))), id: 9 };
  eq('E15', '↑ пропускает', pol.lastEditable([mine(wire('a')), withUnknown])?.id, 8);
  const menuCtx = {
    isOwn: true,
    kind: 'text',
    deleted: false,
    pending: false,
    readOnly: false,
    canPin: false,
    pinned: false,
    hasText: true,
  };
  const hasEdit = (bodyJson) =>
    menu.messageMenuItems({ ...menuCtx, bodyJson }).some((i) => i.id === 'edit');
  eq('E15', 'меню: неизвестный узел', hasEdit(bodyOf(docOf(panel))), false);
  eq('E15', 'меню: обычный текст', hasEdit(wire('Привет')), true);

  // ---- store ----
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const cs = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const ms = await import(pkgUrl('chat', 'stores/messages.svelte.ts'));
  const ed = await import(pkgUrl('chat', 'stores/edit.svelte.ts'));
  const df = await import(pkgUrl('chat', 'stores/draftFiles.svelte.ts'));
  const toast = await import(pkgUrl('chat', 'toast.svelte.ts'));
  const callsOf = (n) => H.calls.filter((c) => c.n === n);
  const reset = () => {
    scoped.resetUserScoped();
    H.calls = [];
    H.handlers = {};
    H.removed = [];
    H.uploads = [];
    H.serverList = [];
    H.lists = 0;
    H.maxBytes = 1000000;
  };
  const att = (id) => ({ id, name: `f${id}.txt`, mime: 'text/plain', size: 10, hasThumb: false });
  const own = msg({
    id: 5,
    seq: 5,
    isOwn: true,
    bodyJson: wire('Привет'),
    bodyText: 'Привет',
    attachments: [att(7)],
  });
  const reply = msg({
    id: 6,
    seq: 6,
    replyToId: 5,
    replyTo: { id: 5, seq: 5, available: true, authorFullName: 'Иванов И.И.', preview: 'Привет' },
  });
  const open = async () => {
    reset();
    cs.upsertConversation({
      id: 1,
      kind: 'dialog',
      title: null,
      lastSeq: 6,
      lastReadSeq: 6,
      readOnly: false,
      leftSeq: null,
      unreadCount: 0,
      memberNames: ['Иванов И.И.', 'Петров П.П.'],
    });
    H.handlers.im_history = () => ({ messages: [own, reply], hasOlder: false, hasNewer: false });
    await ms.openConversation(1);
  };

  // E4
  await open();
  expect('E4', ed.startEdit(msg({ id: 9, seq: 9, isOwn: false })) === false, 'чужое принято');
  expect(
    'E4',
    ed.startEdit(msg({ id: 9, seq: 9, isOwn: true, deleted: true })) === false,
    'удалённое принято',
  );
  expect(
    'E4',
    ed.startEdit(
      msg({
        id: 9,
        seq: 9,
        isOwn: true,
        forwardedFrom: { authorUserId: 3, authorFullName: 'Петров П.П.' },
      }),
    ) === false,
    'пересланная копия принята в правку (D-33)',
  );
  expect('E4', ed.chatEdit.messageId === null, 'после отказов режим включён');
  expect('E4', ed.startEdit(own) === true, 'своё не принято');
  expect('E4', ed.isEditing(1) && !ed.isEditing(2), 'isEditing по беседе');
  expect('E4', ed.chatEdit.body === own.bodyJson, `тело правки: ${ed.chatEdit.body}`);
  expect(
    'E4',
    ed.chatEdit.files.length === 1 && ed.chatEdit.files[0].attachmentId === 7,
    'вложение сообщения не стало чипом правки',
  );
  expect(
    'E4',
    (df.chatDraftFiles.byConversation[1] ?? []).length === 0,
    'чипы правки попали в черновик',
  );

  // E5: сохранение
  H.handlers.im_edit = (a) =>
    msg({
      id: 5,
      seq: 5,
      rev: 3,
      isOwn: true,
      bodyJson: a.doc,
      bodyText: 'Новый текст',
      editedAtUtc: 9,
      attachments: [att(7)],
    });
  ed.setEditBody(wire('Новый текст'));
  const ok = await ed.saveEdit();
  const ec = callsOf('im_edit');
  expect('E5', ok === true && ec.length === 1, `saveEdit: ${ok}, вызовов ${ec.length}`);
  expect(
    'E5',
    ec[0]?.a.conversationId === 1 && ec[0]?.a.messageId === 5 && typeof ec[0]?.a.doc === 'string',
    `аргументы: ${JSON.stringify(ec[0]?.a)}`,
  );
  expect('E5', ec[0]?.a.tablesSupported === true, 'нет признака tablesSupported (ревью 54, WR-01)');
  expect('E5', (ec[0]?.a.doc ?? '').includes('Новый текст'), 'в документе нет нового текста');
  expect('E5', (ec[0]?.a.doc ?? '').includes('"attachmentId":7'), 'вложение 7 не дописано блоком');
  expect('E5', ed.chatEdit.messageId === null, 'режим не сброшен после сохранения');
  const items = ms.chatMessages.items;
  expect(
    'E5',
    items.find((m) => m.id === 5)?.bodyText === 'Новый текст',
    'правка не влита в ленту',
  );
  expect(
    'E5',
    items.find((m) => m.id === 6)?.replyTo?.preview === 'Новый текст',
    `цитата ответа не обновилась: ${items.find((m) => m.id === 6)?.replyTo?.preview}`,
  );

  await open();
  ed.startEdit(own);
  H.handlers.im_edit = () => {
    throw new Error('boom');
  };
  toast.chatToasts.items = [];
  const ok2 = await ed.saveEdit();
  expect('E5', ok2 === false && ed.chatEdit.messageId === 5, 'при ошибке режим не остался');
  expect('E5', ed.chatEdit.saving === false, 'saving завис после ошибки');
  expect('E5', toast.chatToasts.items.length === 1, 'нет тоста ошибки');

  // E6: отмена
  await open();
  ed.startEdit(own);
  await ed.addEditFiles([{ name: 'new.txt', size: 10, type: 'text/plain' }]);
  await until(() => H.uploads.length === 1);
  expect(
    'E6',
    H.uploads[0]?.kind === 'im_draft' && H.uploads[0]?.conv === 1,
    'загрузка не в im_draft беседы',
  );
  H.uploads[0]?.resolve({ attachment: { id: 91, mime: 'text/plain', hasThumbnail: false } });
  await until(() => ed.chatEdit.files.some((c) => c.attachmentId === 91));
  expect('E6', ed.chatEdit.files.length === 2, `чипов правки ${ed.chatEdit.files.length}`);
  H.serverList = [
    { id: 91, originalName: 'new.txt', sizeBytes: 10, mime: 'text/plain', hasThumbnail: false },
  ];
  await df.refreshDraftFiles(1);
  expect(
    'E6',
    (df.chatDraftFiles.byConversation[1] ?? []).every((c) => c.attachmentId !== 91),
    'файл правки показан чипом черновика',
  );
  ed.cancelEdit();
  await until(() => H.removed.length > 0, 500);
  expect('E6', H.removed.join() === '91', `при отмене удалено ${H.removed} (ждали только 91)`);
  expect(
    'E6',
    ed.chatEdit.messageId === null && ed.chatEdit.files.length === 0,
    'режим не сброшен',
  );
  expect('E6', callsOf('im_edit').length === 0, 'отмена звала im_edit');

  // E7: удаление во время правки
  await open();
  ed.startEdit(own);
  // Правка того же сообщения с другой вкладки режим не сбрасывает: сбрасывает только удаление.
  ms.ingestLocal(
    msg({ id: 5, seq: 5, rev: 3, isOwn: true, editedAtUtc: 8, bodyText: 'Чужая правка' }),
  );
  expect('E7', ed.chatEdit.messageId === 5, 'обычная правка сбросила режим');
  ms.ingestLocal(msg({ id: 5, seq: 5, rev: 4, isOwn: true, deleted: true, bodyText: '' }));
  expect('E7', ed.chatEdit.messageId === null, 'режим правки пережил удаление сообщения');
  expect('E7', callsOf('im_edit').length === 0, 'сброс звал сервер');

  // E10 (ревью 50, C-CR-02): отмена правки во время сохранения не удаляет файлы, ушедшие с
  // im_edit: сервер мог уже привязать их к сообщению. Успех — файлы остаются у сообщения;
  // отказ после отмены — брошенные файлы удаляются.
  const editWithFile = async (fileId) => {
    await open();
    ed.startEdit(own);
    await ed.addEditFiles([{ name: 'scan.pdf', size: 10, type: 'application/pdf' }]);
    await until(() => H.uploads.length === 1);
    H.uploads[0]?.resolve({
      attachment: { id: fileId, mime: 'application/pdf', hasThumbnail: false },
    });
    await until(() => ed.chatEdit.files.some((c) => c.attachmentId === fileId));
  };
  let answer10;
  await editWithFile(92);
  H.handlers.im_edit = () => new Promise((res, rej) => (answer10 = { res, rej }));
  const saving10 = ed.saveEdit();
  await until(() => callsOf('im_edit').length === 1);
  ed.cancelEdit();
  await new Promise((r) => setTimeout(r, 30));
  expect('E10', H.removed.length === 0, `отмена в полёте удалила ${H.removed}`);
  expect('E10', ed.chatEdit.messageId === null, 'отмена в полёте не вышла из режима');
  answer10?.res(msg({ id: 5, seq: 5, rev: 3, isOwn: true, editedAtUtc: 9 }));
  await saving10;
  await new Promise((r) => setTimeout(r, 30));
  expect('E10', H.removed.length === 0, `после успеха удалено ${H.removed}`);
  // Следующая правка с отменой не трогает файл, привязанный прежним сохранением.
  ed.startEdit(own);
  ed.cancelEdit();
  await new Promise((r) => setTimeout(r, 30));
  expect('E10', H.removed.length === 0, `следующая отмена удалила ${H.removed}`);
  await editWithFile(93);
  H.handlers.im_edit = () => new Promise((res, rej) => (answer10 = { res, rej }));
  const failing10 = ed.saveEdit();
  await until(() => callsOf('im_edit').length === 1);
  ed.cancelEdit();
  answer10?.rej(new Error('boom'));
  await failing10;
  await until(() => H.removed.length > 0, 500);
  expect('E10', H.removed.join() === '93', `отказ после отмены: удалено ${H.removed}`);

  // E16 (ревью 55.4, IN-05): предел подняли между правками - новая правка берёт новый.
  await open();
  const pick = async () => {
    await ed.addEditFiles([{ name: 'ролик.mp4', size: 2000, type: 'video/mp4' }]);
    return ed.chatEdit.files.at(-1)?.state;
  };
  H.lists = 0;
  H.maxBytes = 1000;
  ed.startEdit(own);
  expect('E16', (await pick()) === 'error', 'файл сверх предела принят');
  await pick();
  expect('E16', H.lists === 1, `за одну правку пределы прочитаны ${H.lists} раз`);
  ed.cancelEdit();
  H.maxBytes = 5000;
  ed.startEdit(own);
  expect('E16', (await pick()) === 'uploading', 'новая правка держит прежний предел');
  ed.cancelEdit();

  // E20: сообщение с файлом
  await open();
  const text = { type: 'paragraph', content: [{ type: 'text', text: 'С файлом' }] };
  const docBody = (content) => JSON.stringify({ v: 1, doc: { type: 'doc', content } });
  ed.startEdit({
    ...own,
    attachments: [att(7)],
    bodyJson: docBody([text, { type: 'attachment', attrs: { attachmentId: 7 } }]),
  });
  const blocks = JSON.parse(ed.chatEdit.body).doc.content.map((n) => n.type);
  expect('E20', blocks.join() === 'paragraph', `в поле попал блок файла: ${blocks}`);
  expect('E20', ed.editReadyIds().join() === '7', 'файл сообщения потерян');
  ed.cancelEdit();

  // E17 (Фаза 56, DSN-11)
  await open();
  const twoFiles = { ...own, attachments: [att(7), att(8), { ...att(9), deleted: true }] };
  expect('E17', ed.hasRemovedSourceFile() === false, 'признак вне правки');
  ed.startEdit(twoFiles);
  expect('E17', ed.hasRemovedSourceFile() === false, 'признак сразу после входа в правку');
  ed.removeEditFile('msg-9');
  expect('E17', ed.hasRemovedSourceFile() === false, 'признак от уже удалённого файла');
  await ed.addEditFiles([{ name: 'new.txt', size: 10, type: 'text/plain' }]);
  await until(() => H.uploads.length === 1);
  H.uploads[0]?.resolve({ attachment: { id: 94, mime: 'text/plain', hasThumbnail: false } });
  await until(() => ed.chatEdit.files.some((c) => c.attachmentId === 94));
  ed.removeEditFile(ed.chatEdit.files.find((c) => c.attachmentId === 94)?.key ?? '');
  expect('E17', ed.hasRemovedSourceFile() === false, 'признак от файла, добавленного при правке');
  ed.removeEditFile('msg-8');
  expect('E17', ed.hasRemovedSourceFile() === true, 'исходный файл убран, признака нет');
  ed.cancelEdit();
  expect('E17', ed.hasRemovedSourceFile() === false, 'признак пережил отмену');
  ed.startEdit(twoFiles);
  expect('E17', ed.hasRemovedSourceFile() === false, 'признак перешёл в следующую правку');
  ed.cancelEdit();

  // E18: ответ сервера в том виде, в каком его отдаёт AppError::Validation.
  const refusal = 'упомянут неизвестный пользователь';
  const editError = async (error) => {
    await open();
    ed.startEdit(own);
    H.handlers.im_edit = () => {
      throw error;
    };
    toast.chatToasts.items = [];
    await ed.saveEdit();
    expect('E18', ed.chatEdit.messageId === 5, 'после отказа правка закрылась');
    return toast.chatToasts.items[0]?.text;
  };
  eq(
    'E18',
    'упоминание',
    await editError({ code: 'VALIDATION', message: `validation [doc]: ${refusal}` }),
    pol.EDIT_MENTION_ERROR_TEXT,
  );
  eq(
    'E18',
    'другая проверка',
    await editError({ code: 'VALIDATION', message: 'validation [doc]: слишком длинное' }),
    pol.EDIT_ERROR_TEXT,
  );
  eq('E18', 'сбой', await editError(new Error('boom')), pol.EDIT_ERROR_TEXT);
  expect(
    'E18',
    fs.readFileSync(path.join(UI, IM_SERVICE), 'utf8').includes(`validation("doc", "${refusal}")`),
    'im_service.rs отказывает на упоминание другим текстом: поправить UNKNOWN_MENTION',
  );

  // E8 (UAT 50, G-1): на переходе в правку и из неё TipTap присылает onUpdate с документом
  // прежнего режима. Без охраны пустое поле затирало тело правки, а текст правки уходил в
  // черновик беседы. Рантайм рун Composer харнесс не исполняет — проверяется исходник.
  const read = (rel) => {
    const abs = path.join(SRC, rel);
    let src = fs.readFileSync(abs, 'utf8');
    for (const [from, to] of overrides[abs] ?? []) {
      const n = src.split(from).length - 1;
      if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в ${rel}: ${from}`);
      src = src.replace(from, () => to);
    }
    return stripComments(src);
  };
  const comp = read(COMP);
  const onDoc = comp.slice(comp.indexOf('function onDoc('), comp.indexOf('setEditBody(r.body)'));
  expect(
    'E8',
    onDoc.includes('if (editing !== wasEditing) return;'),
    'onDoc пишет в стор до загрузки документа нового режима',
  );
  expect(
    'E17',
    comp.includes('$derived(editing && hasRemovedSourceFile() ? removedFileHint : null)') &&
      /\{#if removedHint\}\s*<p class="removed" role="status">\{removedHint\}<\/p>/.test(comp) &&
      comp.includes('removedFileHint = null,') &&
      comp.indexOf('<AttachmentChips') < comp.indexOf('{#if removedHint}') &&
      comp.indexOf('{#if removedHint}') < comp.indexOf('class="field"'),
    'Composer: подсказка об убранном файле не под файлами или не из пропа',
  );
  expect(
    'E17',
    !/заявк/i.test(fs.readFileSync(path.join(SRC, COMP), 'utf8')),
    'Composer знает о заявках: текст обязан приходить снаружи',
  );
  // E9 (UAT 50, G-3): модалка выносится в .lk-root общим действием с destroy; своя копия без
  // destroy оставляла подложку висеть после уничтожения владельца (спиннер «Удалить»).
  const modal = read(MODAL);
  expect(
    'E9',
    modal.includes("import { mountInIsland } from './portal';") &&
      !modal.includes('function mountInIsland'),
    'LkModal выносит узел без снятия при уничтожении',
  );

  // E11 (ревью 50, C-CR-03, D-33): меню сообщения передаёт политике признак пересланной копии,
  // иначе «Изменить» остаётся у копии. Рантайм компонента харнесс не исполняет — исходник.
  const ctxMenu = read(CTXMENU);
  expect(
    'E15',
    ctxMenu.includes('bodyJson: message.bodyJson,'),
    'MessageContextMenu не передаёт messageMenuItems тело сообщения',
  );
  expect(
    'E11',
    ctxMenu.includes('forwarded: message.forwardedFrom != null,'),
    'MessageContextMenu не передаёт messageMenuItems признак пересланной копии',
  );

  expect(
    'E19',
    comp.includes('if (isEditing(ownConversation)) cancelEdit();') &&
      comp.includes('typingStop(ownConversation);\n      stop();'),
    'Composer при уходе читает проп conversationId',
  );

  // E12 (ревью 50, C-WR-02): длина, «Слишком длинное» и счётчик в режиме правки считаются по
  // телу правки, а не по черновику беседы (до первого нажатия liveLen = null). Исходник.
  expect(
    'E12',
    /const length = \$derived\(\s*liveLen \?\? \(editing \? plainLength\(chatEdit\.body\) :/.test(
      comp,
    ),
    'длина поля в режиме правки берётся из черновика беседы',
  );

  // E13 (ревью 50, C-WR-03): подмена документа при входе в правку и выходе из неё идёт с
  // пустой историей отмены — Ctrl+Z в правке не возвращает в поле черновик беседы (и наоборот).
  // withoutHistory исполняется на настоящем prosemirror-history; редактор TipTap без DOM не
  // поднять, поэтому вызов из Editor/Composer проверяется по исходнику.
  const pmDir = path.join(PKGS, 'chat/node_modules/@tiptap/pm/dist');
  const pmUrl = (sub) => pathToFileURL(path.join(pmDir, sub, 'index.js')).href;
  const { Schema } = await import(pmUrl('model'));
  const { EditorState } = await import(pmUrl('state'));
  const { history, undo, undoDepth } = await import(pmUrl('history'));
  const hr = await import(pkgUrl('chat', 'editor/historyReset.ts'));
  const schema = new Schema({
    nodes: { doc: { content: 'paragraph+' }, paragraph: { content: 'text*' }, text: {} },
  });
  const para = (t) =>
    schema.node('doc', null, [schema.node('paragraph', null, t ? [schema.text(t)] : [])]);
  let st13 = EditorState.create({ schema, doc: para('Позже допишу'), plugins: [history()] });
  st13 = st13.apply(st13.tr.insertText('!', 1));
  // Вход в правку: документ заменён телом сообщения, затем история сброшена.
  st13 = st13.apply(st13.tr.replaceWith(0, st13.doc.content.size, para('Привет').content));
  st13 = hr.withoutHistory(st13);
  expect(
    'E13',
    st13.doc.textContent === 'Привет',
    `документ после сброса: ${st13.doc.textContent}`,
  );
  expect('E13', undoDepth(st13) === 0, `история после смены режима: ${undoDepth(st13)} шагов`);
  let undone = st13;
  undo(st13, (tr) => (undone = st13.apply(tr)));
  expect(
    'E13',
    undone.doc.textContent === 'Привет',
    `Ctrl+Z вернул в правку: ${undone.doc.textContent}`,
  );
  st13 = st13.apply(st13.tr.insertText('?', 7));
  expect('E13', undoDepth(st13) === 1, 'правка после сброса не попала в историю');
  const ed13 = read(EDITOR);
  const reset13 = ed13.slice(
    ed13.indexOf('resetContent: (doc) =>'),
    ed13.indexOf('isActive: (name, attrs)'),
  );
  expect(
    'E13',
    reset13.includes('ed.view.updateState(withoutHistory(ed.state));'),
    'Editor.resetContent не сбрасывает историю отмены',
  );
  const sw13 = comp.slice(
    comp.indexOf('let wasEditing = false;'),
    comp.indexOf('function onEditAction('),
  );
  expect(
    'E13',
    sw13.includes('a.resetContent(bodyToDoc(chatEdit.body));') &&
      sw13.includes('a.resetContent(bodyToDoc(value));') &&
      !sw13.includes('a.setContent('),
    'смена режима правки подменяет документ с записью в историю отмены',
  );

  return bad;
}

const MUTANTS = [
  {
    name: 'убранный исходный файл не замечен (DSN-11)',
    file: EDS,
    from: 'return chatEdit.sourceFileIds.some((id) => !chatEdit',
    to: 'return chatEdit.sourceFileIds.some((id) => chatEdit.messageId === id && !chatEdit',
    expect: 'E17',
  },
  {
    name: 'в поле правки попадает невидимый блок файла',
    file: EDS,
    from: 'dropAttachmentBlocks(m.bodyJson)',
    to: 'm.bodyJson',
    expect: 'E20',
  },
  {
    name: 'Composer при уходе читает проп',
    file: COMP,
    from: 'if (isEditing(ownConversation)) cancelEdit();',
    to: 'if (isEditing(conversationId)) cancelEdit();',
    expect: 'E19',
  },
  {
    name: 'признак убранного файла переживает отмену (DSN-11)',
    file: EDS,
    from: '  chatEdit.sourceFileIds = [];\n',
    to: '',
    expect: 'E17',
  },
  {
    name: 'уже удалённый файл даёт подсказку (DSN-11)',
    file: EDS,
    from: '.filter((a) => a.deleted !== true)',
    to: '',
    expect: 'E17',
  },
  {
    name: 'подсказка об убранном файле без пропа (DSN-11)',
    file: COMP,
    from: 'hasRemovedSourceFile() ? removedFileHint : null',
    to: "hasRemovedSourceFile() ? 'Файл исчезнет' : null",
    expect: 'E17',
  },
  {
    name: 'отказ на упоминание с общим текстом',
    file: EDS,
    from: "showChatToast('error', editErrorText(e));",
    to: "showChatToast('error', EDIT_ERROR_TEXT);",
    expect: 'E18',
  },
  {
    name: 'любая проверка сервера читается как упоминание',
    file: POL,
    from: ' && err.message.includes(UNKNOWN_MENTION)',
    to: '',
    expect: 'E18',
  },
  {
    name: 'пределы читаются один раз за сеанс (IN-05)',
    file: EDS,
    from: '  limits = { maxBytes: 0, maxVideoBytes: 0 };\n  chatEdit.saving = false;\n  return true;',
    to: '  chatEdit.saving = false;\n  return true;',
    expect: 'E16',
  },
  {
    name: 'сообщение с неизвестным узлом можно править (RTE-16)',
    file: POL,
    from: '  if (hasUnknownContent(m.bodyJson)) return false;\n',
    to: '',
    expect: 'E15',
  },
  {
    name: 'поиск неизвестного узла не смотрит вглубь (RTE-16)',
    file: UNK,
    from: ' || kids(doc).some(hasUnknownNode);',
    to: ';',
    expect: 'E14',
  },
  {
    name: 'текст неизвестного узла теряется (RTE-16)',
    file: UNK,
    from: '  return plainProjection(JSON.stringify({ doc: node }));',
    to: "  return '';",
    expect: 'E14',
  },
  {
    name: 'меню не передаёт тело сообщения (RTE-16)',
    file: CTXMENU,
    from: 'bodyJson: message.bodyJson,',
    to: '',
    expect: 'E15',
  },
  {
    name: 'пересланную копию можно править (C-CR-03)',
    file: POL,
    from: '  if (m.forwardedFrom != null) return false;\n',
    to: '',
    expect: 'E1',
  },
  {
    name: 'меню не передаёт признак пересланной копии (C-CR-03)',
    file: CTXMENU,
    from: 'forwarded: message.forwardedFrom != null,',
    to: 'forwarded: false,',
    expect: 'E11',
  },
  {
    name: 'правка чужого сообщения',
    file: POL,
    from: 'return m.isOwn && m.kind',
    to: 'return m.kind',
    expect: 'E1',
  },
  {
    name: 'правка удалённого сообщения',
    file: POL,
    from: ' && m.deleted !== true && m.pending !== true;',
    to: ' && m.pending !== true;',
    expect: 'E1',
  },
  {
    name: 'правка неотправленного',
    file: POL,
    from: ' && m.deleted !== true && m.pending !== true;',
    to: ' && m.deleted !== true;',
    expect: 'E1',
  },
  {
    name: 'Esc отменяет и вне правки',
    file: POL,
    from: "if (key === 'Escape' && ctx.editing)",
    to: "if (key === 'Escape')",
    expect: 'E2',
  },
  {
    name: '↑ открывает правку и в непустом поле (политика)',
    file: POL,
    from: "if (key === 'ArrowUp' && !ctx.editing && ctx.fieldEmpty)",
    to: "if (key === 'ArrowUp' && !ctx.editing)",
    expect: 'E2',
  },
  {
    name: '↑ открывает правку и в непустом поле (клавиши)',
    file: KEY,
    from: 'ctx.fieldEmpty === true &&',
    to: 'true &&',
    expect: 'E2',
  },
  {
    name: '↑ забирает клавишу у подсказок',
    file: KEY,
    from: "  if (ctx?.suggestOpen && SUGGEST_KEYS.has(e.key) && !e.isComposing && e.keyCode !== 229)\n    return 'suggest';",
    to: '',
    expect: 'E2',
  },
  {
    name: 'пустую правку можно сохранить',
    file: POL,
    from: 'return canSendDoc(body, chipCount, plainLen, liveInvalid);',
    to: 'return true;',
    expect: 'E3',
  },
  {
    name: 'чужое сообщение входит в режим правки',
    file: EDS,
    from: 'if (!isEditable(m)) return false;',
    to: '',
    expect: 'E4',
  },
  {
    name: 'сохранение не вливает результат в ленту',
    file: EDS,
    from: "if (res && typeof res === 'object' && 'id' in res) ingestUpdate(res);",
    to: '',
    expect: 'E5',
  },
  {
    name: 'режим не сбрасывается после сохранения',
    file: EDS,
    from: '    uploaded.clear();\n    reset();\n    return true;',
    to: '    uploaded.clear();\n    return true;',
    expect: 'E5',
  },
  {
    name: 'при отмене брошенные файлы не удаляются',
    file: EDS,
    from: '  if (chatEdit.messageId === null) return;\n  discardUploaded();',
    to: '  if (chatEdit.messageId === null) return;',
    expect: 'E6',
  },
  {
    name: 'файл правки виден чипом черновика',
    file: DFS,
    from: ' && !isReservedForEdit(a.id)',
    to: '',
    expect: 'E6',
  },
  {
    name: 'удаление не сбрасывает правку (политика)',
    file: POL,
    from: ' && m.deleted === true);',
    to: ');',
    expect: 'E7',
  },
  {
    name: 'удаление не сбрасывает правку (стор сообщений)',
    file: MSG,
    from: 'if (shouldDropEdit(chatEdit.messageId, asDeleted)) cancelEdit();',
    to: '',
    expect: 'E7',
  },
  {
    name: 'отмена в полёте удаляет файлы сохранения (C-CR-02)',
    file: EDS,
    from: '    if (inFlight.has(id)) continue;\n',
    to: '',
    expect: 'E10',
  },
  {
    name: 'отказ после отмены оставляет брошенные файлы (C-CR-02)',
    file: EDS,
    from: '        void removeOnServer(fid);\n      }\n      return false;',
    to: '      }\n      return false;',
    expect: 'E10',
  },
  {
    name: 'длина правки по черновику беседы (C-WR-02)',
    file: COMP,
    from: '(editing ? plainLength(chatEdit.body) : [...plainProjection(value)].length)',
    to: '[...plainProjection(value)].length',
    expect: 'E12',
  },
  {
    name: 'сброс истории сохраняет историю (C-WR-03)',
    file: HRESET,
    from: '  return EditorState.create({',
    to: '  if (state) return state;\n  return EditorState.create({',
    expect: 'E13',
  },
  {
    name: 'resetContent без сброса истории (C-WR-03)',
    file: EDITOR,
    from: 'ed.view.updateState(withoutHistory(ed.state));',
    to: '',
    expect: 'E13',
  },
  {
    name: 'вход в правку через setContent (C-WR-03)',
    file: COMP,
    from: 'a.resetContent(bodyToDoc(chatEdit.body));',
    to: 'a.setContent(bodyToDoc(chatEdit.body));',
    expect: 'E13',
  },
  {
    name: 'выход из правки через setContent (C-WR-03)',
    file: COMP,
    from: 'a.resetContent(bodyToDoc(value));',
    to: 'a.setContent(bodyToDoc(value));',
    expect: 'E13',
  },
  {
    name: 'onDoc без охраны перехода режима (G-1)',
    file: COMP,
    from: 'if (editing !== wasEditing) return;',
    to: '',
    expect: 'E8',
  },
  {
    name: 'LkModal со своим переносом без destroy (G-3)',
    file: MODAL,
    from: "import { mountInIsland } from './portal';",
    to: "function mountInIsland(node) { node.closest('.lk-root')?.appendChild(node); }",
    expect: 'E9',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
