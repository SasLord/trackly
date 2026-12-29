#!/usr/bin/env node
// [check-chat-drafts] Поведенческий гейт стора черновиков (фаза 48, план 18; CHT-10, CHT-07,
// D-01..D-04; угрозы T-48-18-01 остатки на общем ПК, T-48-18-02 эхо затирает ввод).
// Исполняет НАСТОЯЩИЕ drafts.svelte.ts + storage.ts + draftMerge.ts + conversations + realtime
// через _rune-harness; заглушены только @trackly/transport/ws, host.call и хранилище (в памяти).
// Данные — fixtures/chat-drafts/cases.json (вымышленные).
//
//   [T1] дебаунс 500 мс: серия вводов — один im_draft_put с последним текстом; пустой текст — put с пустым телом;
//   [T2] обрыв сети: копия лежит под trackly:chat:draft:<id>; flushLocal отправляет и стирает после успеха;
//   [T3] сигнал scope=draft: обновляется только serverDrafts и превью; редактор открытой беседы не меняется (D-02);
//   [T4] отправка: beginSend синхронно очищает поле и копию; put в полёте — ready ждёт его; более поздний put из
//        очереди отброшен; набранное во время отправки сохраняется и переутверждается; ошибка put не воскрешает копию;
//   [T5] смена/выход пользователя стирает копии ЗАПОМНЕННОГО id, копии нового целы; простая перезагрузка копии сохраняет;
//        401 без выхода копии сохраняет (WR-12), явный выход стирает, вход другого стирает и их;
//        put из очереди прежнего пользователя не уходит под новым (CR-04);
//   [T7] доставка сообщения не стирает новый черновик закрытой беседы (CR-03);
//   [T8] уходящий текст не возвращается в поле при переключении бесед (WR-05);
//   [T9] 403 на черновик: копия снята, повторов нет, список перечитан (WR-10);
//   [T10] отставание часов ПК не уничтожает копию; версия с другого места её вытесняет (WR-11);
//        копии другой вкладки в общем ключе целы (WR-13);
//   [T6] restoreText / pickInitial; открытие берёт новейшую из локальной и серверной версий;
//   [T11] checkAddFiles (фаза 49-12, D-01/D-02): лимит 10 файлов с учётом уже загруженных, граница размера,
//        пустой файл, порядок проверок (размер раньше количества);
//   [T14] склейка возвращаемого с таблицами (фаза 54-14): сверх пределов таблиц таблицы отправленного
//        разворачиваются в абзацы с табами, текст не теряется; в пределах лимита таблицы сохраняются.
//   Черновик ветки вне im_draft_list (фаза 56, план 25, D-20):
//   [W1] переход А -> Б -> А возвращает текст А, даже если ответ с беседой прочитан до записи;
//   [W2] im_draft_list ради ветки не читается, его поздний ответ её черновик не стирает;
//   [W3] сигнал при набранном тексте поле не меняет;
//   [W4] сигнал при пустом или нетронутом поле подставляет чужую версию, а удаление убирает её;
//   [W5] dropDraft: поле, копия и превью пусты, im_draft_put не уходит, поздний ответ не воскрешает;
//   [W6] отказ 403 в ветке не перечитывает im_list; сверка неотправленного склеивает текст с черновиком;
//   [W7] перезапуск: копия без связи и более новая версия с другого ПК - до открытия ни одного put, после -
//        оба текста; копия поверх той же версии побеждает без удвоения;
//   [W8] то же в живом сеансе через ресинк; у бесед из списка побеждает сервер, как раньше.
// Ограничение: реальный localStorage, фокус и рендер редактора — только в приложении (UNVERIFIED до Плана 33).
//
// Usage: node scripts/check-chat-drafts.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, until, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-drafts]';
const DRF = '../../packages/chat/src/stores/drafts.svelte.ts';
const STO = '../../packages/chat/src/storage.ts';
const MRG = '../../packages/chat/src/policies/draftMerge.ts';
const LIM = '../../packages/chat/src/policies/attachmentLimits.ts';
const DOC = '../../packages/chat/src/policies/draftDoc.ts';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};

async function runCases(overrides) {
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-drafts/cases.json'), 'utf8'),
  );
  const H = {
    ws: new Set(),
    resync: new Set(),
    calls: [],
    fail: false,
    forbid: false,
    serverNow: 2000,
    hold: null,
    user: fx.userA,
    drafts: [],
  };
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const mem = new Map();
  const storage = {
    get: (k) => (mem.has(k) ? mem.get(k) : null),
    set: (k, v) => void mem.set(k, v),
    remove: (k) => void mem.delete(k),
  };
  const st = await import(pkgUrl('chat', 'storage.ts'));
  st.setStorage(storage);
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  hostMod.setChatHost({
    userId: () => H.user,
    now: () => 2000,
    call: async (name, args) => {
      H.calls.push({ name, args });
      if (name === 'im_draft_list') return { drafts: H.drafts };
      if (name === 'im_draft_put') {
        if (H.hold) await H.hold;
        if (H.forbid) throw { code: 'FORBIDDEN', message: 'нет прав' };
        if (H.fail) throw new Error('сеть');
        return { updatedAtUtc: H.serverNow };
      }
      return {};
    },
  });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const conv = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const d = await import(pkgUrl('chat', 'stores/drafts.svelte.ts'));
  const merge = await import(pkgUrl('chat', 'policies/draftMerge.ts'));
  const D = d.chatDrafts;
  const A = fx.convOpen;
  const B = fx.convOther;

  const bad = [];
  const expect = (code, cond, msgText) => {
    if (!cond) bad.push(`[${code}] ${msgText}`);
  };
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const puts = () => H.calls.filter((c) => c.name === 'im_draft_put');
  const keyA = st.draftKey(fx.userA);
  const keyB = st.draftKey(fx.userB);
  const emit = (ev) => {
    for (const h of [...H.ws]) h(ev);
  };
  const reset = () => {
    H.calls = [];
    H.fail = false;
    H.forbid = false;
    H.serverNow = 2000;
    H.hold = null;
    H.drafts = [];
    H.user = fx.userA;
    mem.clear();
    scoped.resetUserScoped();
  };

  const stopConv = conv.startChatConversations();
  const stopDrafts = d.startChatDrafts();
  await until(() => D.loaded);

  // T1
  reset();
  await d.openDraft(A);
  H.calls = [];
  for (const t of fx.typed) d.setText(A, t);
  expect('T1', D.editorValue === 'Привет', `editorValue: ${D.editorValue}`);
  await wait(100);
  expect('T1', puts().length === 0, `put раньше 500 мс: ${puts().length}`);
  await wait(550);
  expect('T1', puts().length === 1, `put после серии: ${puts().length}`);
  expect(
    'T1',
    JSON.stringify(puts()[0]?.args) ===
      JSON.stringify({ conversationId: A, body: 'Привет', format: 'text' }),
    `аргументы put: ${JSON.stringify(puts()[0]?.args)}`,
  );
  d.setText(A, '');
  await wait(650);
  expect(
    'T1',
    puts().length === 2 && puts()[1].args.body === '',
    `пустой текст не удалил черновик: ${JSON.stringify(puts().map((p) => p.args.body))}`,
  );

  // T2
  reset();
  await d.openDraft(A);
  H.fail = true;
  d.setText(A, 'Текст без сети');
  await wait(650);
  const raw = mem.get(keyA);
  expect(
    'T2',
    !!raw && JSON.parse(raw)[String(A)]?.body === 'Текст без сети',
    `локальной копии нет: ${raw}`,
  );
  H.fail = false;
  H.calls = [];
  await d.flushLocal();
  expect(
    'T2',
    puts().length === 1 && puts()[0].args.body === 'Текст без сети',
    `flushLocal: ${JSON.stringify(puts().map((p) => p.args))}`,
  );
  expect('T2', !mem.has(keyA), 'копия не стёрта после успешной записи');

  // T3
  reset();
  H.drafts = [fx.serverDraftOther];
  await d.loadDrafts();
  await d.openDraft(A);
  d.setText(A, 'Мой ввод');
  await wait(650);
  H.calls = [];
  H.drafts = [fx.serverDraftOpen, fx.serverDraftOther];
  emit({ type: 'im_state_changed', conversationId: A, scope: 'draft' });
  await until(() => D.serverDrafts[A]?.body === fx.serverDraftOpen.body);
  expect('T3', D.editorValue === 'Мой ввод', `чужая версия в редакторе: ${D.editorValue}`);
  expect(
    'T3',
    D.serverDrafts[A]?.body === fx.serverDraftOpen.body,
    'serverDrafts не обновлён сигналом',
  );
  expect(
    'T3',
    H.calls.some((c) => c.name === 'im_draft_list') && !H.calls.some((c) => c.name === 'im_list'),
    `сигнал draft вызвал: ${H.calls.map((c) => c.name)}`,
  );
  expect('T3', d.draftPreviewFor(B) === fx.serverDraftOther.body, 'превью другой беседы');
  expect('T3', d.draftPreviewFor(A) === 'Мой ввод', 'превью открытой беседы — не editorValue');
  expect('T3', d.draftPreviewFor(999) === null, 'превью беседы без черновика');

  // T4: синхронность и повторный Enter
  reset();
  await d.openDraft(A);
  d.setText(A, 'Первое');
  const s1 = d.beginSend(A);
  expect('T4', s1.text === 'Первое', `снимок: ${s1.text}`);
  expect('T4', D.editorValue === '', 'поле не очищено синхронно');
  expect('T4', !mem.has(keyA), 'локальная копия не стёрта синхронно');
  const s2 = d.beginSend(A);
  expect('T4', s2.text === '', `повторная отправка получила текст: ${s2.text}`);
  await s1.ready;
  d.clearAfterSend(A, s1.stamp);
  await wait(650);
  expect('T4', puts().length === 0, `put после отправки: ${puts().length}`);

  // T4: put в полёте, более поздний put в очереди
  reset();
  await d.openDraft(A);
  let release;
  H.hold = new Promise((r) => (release = r));
  d.setText(A, 'a');
  await wait(650);
  d.setText(A, 'ab');
  await wait(650);
  expect('T4', puts().length === 1, `в полёте должен быть один put: ${puts().length}`);
  const s3 = d.beginSend(A);
  let ready = false;
  void s3.ready.then(() => (ready = true));
  await wait(60);
  expect('T4', ready === false, 'ready не дождался put в полёте');
  H.hold = null;
  release();
  await s3.ready;
  expect('T4', puts().length === 1, `put из очереди ушёл после отправки: ${puts().length}`);
  expect('T4', D.serverDrafts[A] === undefined, 'put после отправки воскресил серверный черновик');
  expect('T4', !mem.has(keyA), 'put после отправки воскресил локальную копию');
  d.clearAfterSend(A, s3.stamp);

  // T4: набранное во время отправки
  reset();
  await d.openDraft(A);
  d.setText(A, 'Уходит');
  const s4 = d.beginSend(A);
  d.setText(A, 'Новый ввод');
  await s4.ready;
  d.clearAfterSend(A, s4.stamp);
  expect('T4', D.editorValue === 'Новый ввод', `ввод во время отправки потерян: ${D.editorValue}`);
  H.calls = [];
  await wait(650);
  expect(
    'T4',
    puts().length === 1 && puts()[0].args.body === 'Новый ввод',
    `набранное не переутверждено: ${JSON.stringify(puts().map((p) => p.args))}`,
  );

  // T4: ошибка put после beginSend не возвращает копию
  reset();
  await d.openDraft(A);
  H.hold = new Promise((r) => (release = r));
  H.fail = true;
  d.setText(A, 'Теряется');
  await wait(650);
  const s5 = d.beginSend(A);
  H.hold = null;
  release();
  await s5.ready;
  expect('T4', !mem.has(keyA), 'неудачный put воскресил локальную копию после отправки');

  // T5
  reset();
  await d.openDraft(A);
  d.setText(A, 'Копия A');
  mem.set(keyB, JSON.stringify({ [String(A)]: { body: 'Копия B', ts: 1 } }));
  expect('T5', mem.has(keyA), 'копия пользователя A не записана');
  H.user = fx.userB; // к моменту сброса хост уже отдаёт нового пользователя
  scoped.resetUserScoped();
  expect('T5', !mem.has(keyA), 'копии прежнего пользователя пережили смену');
  expect('T5', mem.has(keyB), 'копии нового пользователя стёрты');
  // сессия отозвана (401): копии ждут возвращения
  reset();
  await d.openDraft(A);
  d.setText(A, 'Копия A');
  H.user = null;
  scoped.resetUserScoped();
  expect('T5', mem.has(keyA), 'отзыв сессии стёр копии');
  H.user = fx.userB;
  await d.openDraft(A);
  expect('T5', !mem.has(keyA), 'вход другого пользователя не стёр копии прежнего');
  // явный выход
  reset();
  await d.openDraft(A);
  d.setText(A, 'Копия A');
  st.forgetLocalUser();
  H.user = null;
  scoped.resetUserScoped();
  expect('T5', mem.size === 0, `после выхода осталось: ${[...mem.keys()]}`);
  // put из очереди прежнего пользователя
  reset();
  await d.openDraft(A);
  H.hold = new Promise((r) => (release = r));
  d.setText(A, 'a');
  await wait(650);
  d.setText(A, 'ab');
  await wait(650);
  H.user = fx.userB;
  scoped.resetUserScoped();
  H.hold = null;
  release();
  await wait(50);
  expect('T5', puts().length === 1, 'черновик прежнего пользователя ушёл под новым');

  // T7: новый черновик закрытой беседы, связи не было
  for (const online of [false, true]) {
    const tag = online ? 'put опередил im_send' : 'без связи';
    reset();
    await d.openDraft(A);
    d.setText(A, 'Отправлено');
    const s7 = d.beginSend(A);
    H.fail = !online;
    d.setText(A, 'Новый черновик');
    await wait(650);
    await d.openDraft(B);
    H.fail = false;
    H.calls = [];
    d.clearAfterSend(A, s7.stamp);
    await wait(650);
    expect(
      'T7',
      puts().length === 1 && puts()[0].args.body === 'Новый черновик',
      `${tag}: черновик не переутверждён: ${JSON.stringify(puts().map((x) => x.args))}`,
    );
    await d.openDraft(A);
    expect('T7', D.editorValue === 'Новый черновик', `${tag}: в поле: ${D.editorValue}`);
  }
  // уходящий текст новым черновиком не становится
  reset();
  await d.openDraft(A);
  d.setText(A, 'Отправлено');
  await wait(650);
  const s7b = d.beginSend(A);
  await d.openDraft(B);
  H.calls = [];
  d.clearAfterSend(A, s7b.stamp);
  await wait(650);
  expect('T7', puts().length === 0, 'отправленный текст сохранён черновиком');

  // T8
  reset();
  await d.openDraft(A);
  d.setText(A, 'Уходит');
  await wait(650);
  H.drafts = [{ conversationId: A, body: 'Уходит', format: 'text', updatedAtUtc: 2000 }];
  const s8 = d.beginSend(A);
  await d.openDraft(B);
  await d.openDraft(A);
  expect('T8', D.editorValue === '', `уходящий текст вернулся в поле: ${D.editorValue}`);
  await d.openDraft(B);
  await d.loadDrafts();
  await d.openDraft(A);
  expect('T8', D.editorValue === '', `после ресинка текст вернулся в поле: ${D.editorValue}`);
  H.calls = [];
  d.endSend(A, s8.stamp, true);
  await wait(30);
  expect(
    'T8',
    puts().length === 1 && puts()[0].args.body === '',
    'удалённое сообщение осталось черновиком на сервере',
  );

  // T9
  reset();
  await d.openDraft(A);
  H.forbid = true;
  d.setText(A, 'Исключён');
  await wait(650);
  expect('T9', !mem.has(keyA), 'копия не снята после 403');
  expect('T9', H.calls.filter((c) => c.name === 'im_list').length > 0, 'список не перечитан');
  H.calls = [];
  d.setText(A, 'Исключён и пишет');
  await wait(650);
  await d.flushLocal();
  expect('T9', puts().length === 0, `после 403 черновик шлётся снова: ${puts().length}`);

  // T10: часы сервера впереди
  const server10 = (ts, body) => {
    H.drafts = [{ conversationId: A, body, format: 'text', updatedAtUtc: ts }];
  };
  for (const other of [false, true]) {
    reset();
    H.serverNow = 5000;
    await d.openDraft(A);
    d.setText(A, 'На сервере');
    await wait(650);
    H.fail = true;
    d.setText(A, 'На сервере и дописано');
    await wait(650);
    await d.openDraft(B);
    H.fail = false;
    if (other) server10(6000, 'С другого места');
    else server10(5000, 'На сервере');
    await d.loadDrafts();
    H.calls = [];
    await d.flushLocal();
    if (other) expect('T10', puts().length === 0, 'копия затёрла версию с другого места');
    else
      expect(
        'T10',
        puts()[0]?.args.body === 'На сервере и дописано',
        'отставание часов уничтожило копию',
      );
  }
  // общий ключ: копия другой вкладки
  reset();
  await d.openDraft(A);
  H.fail = true;
  d.setText(A, 'Вкладка 1');
  const shared = JSON.parse(mem.get(keyA));
  shared[String(B)] = { body: 'Вкладка 2', ts: 2000 };
  mem.set(keyA, JSON.stringify(shared));
  d.setText(A, 'Вкладка 1 дальше');
  expect('T10', JSON.parse(mem.get(keyA))[String(B)]?.body === 'Вкладка 2', 'чужая копия затёрта');
  d.beginSend(A);
  expect(
    'T10',
    JSON.parse(mem.get(keyA) ?? '{}')[String(B)]?.body === 'Вкладка 2',
    'отправка стёрла копию другой вкладки',
  );
  H.fail = false;
  // простая перезагрузка: свежий экземпляр модуля, reset не вызывается
  reset();
  await d.openDraft(A);
  H.fail = true;
  d.setText(A, 'Пережить перезагрузку');
  await wait(650);
  const d2 = await import(pkgUrl('chat', 'stores/drafts.svelte.ts', '?reload=1'));
  const stop2 = d2.startChatDrafts();
  await d2.openDraft(A);
  expect('T5', mem.has(keyA), 'перезагрузка стёрла копии');
  expect(
    'T5',
    d2.chatDrafts.editorValue === 'Пережить перезагрузку',
    `после перезагрузки редактор: ${d2.chatDrafts.editorValue}`,
  );
  stop2();

  // T6
  for (const k of fx.mergeCases) {
    const got = merge.restoreText(k.sent, k.current);
    expect('T6', got === k.expect, `restoreText(${k.sent},${k.current}) = ${got}`);
  }
  const pk = merge.pickInitial({ body: 'локальная', ts: 20 }, { body: 'серверная', ts: 10 });
  expect('T6', pk === 'локальная', `новее локальная: ${pk}`);
  expect(
    'T6',
    merge.pickInitial({ body: 'локальная', ts: 5 }, { body: 'серверная', ts: 10 }) === 'серверная',
    'новее серверная',
  );
  expect('T6', merge.pickInitial(null, null) === '', 'нет ни одной версии');
  reset();
  H.drafts = [{ ...fx.serverDraftOpen, updatedAtUtc: 3000 }];
  await d.loadDrafts();
  mem.set(keyA, JSON.stringify({ [String(A)]: { body: 'Локальная новее', ts: 4000 } }));
  await d.openDraft(A);
  expect('T6', D.editorValue === 'Локальная новее', `открытие, локальная новее: ${D.editorValue}`);
  reset();
  H.drafts = [{ ...fx.serverDraftOpen, updatedAtUtc: 3000 }];
  await d.loadDrafts();
  mem.set(keyA, JSON.stringify({ [String(A)]: { body: 'Локальная старее', ts: 1000 } }));
  await d.openDraft(A);
  expect(
    'T6',
    D.editorValue === fx.serverDraftOpen.body,
    `открытие, серверная новее: ${D.editorValue}`,
  );
  scoped.resetUserScoped();

  // T11: клиентская подсказка лимитов файлов (D-01, D-02)
  {
    const lim = await import(pkgUrl('chat', 'policies/attachmentLimits.ts'));
    const MAXB = 5 * 1024 * 1024;
    const LIM = { maxBytes: MAXB, maxVideoBytes: MAXB };
    const mk = (n, size = 100) =>
      Array.from({ length: n }, (_, i) => ({ name: `f${i}.txt`, size }));
    const codes = (r) => r.rejected.map((x) => x.code).join(',');
    let r = lim.checkAddFiles({ existing: 0, incoming: mk(10), limits: LIM });
    expect(
      'T11',
      r.accepted.length === 10 && r.rejected.length === 0,
      `10 из 10: ${r.accepted.length}/${r.rejected.length}`,
    );
    r = lim.checkAddFiles({ existing: 0, incoming: mk(11), limits: LIM });
    expect(
      'T11',
      r.accepted.length === 10 && codes(r) === 'too_many' && r.rejected[0].name === 'f10.txt',
      `11-й файл: ${r.accepted.length} ${codes(r)}`,
    );
    expect(
      'T11',
      r.rejected[0]?.text === 'Не больше 10 файлов в сообщении',
      `текст too_many: ${r.rejected[0]?.text}`,
    );
    r = lim.checkAddFiles({ existing: 3, incoming: mk(9), limits: LIM });
    expect(
      'T11',
      r.accepted.length === 7 && r.rejected.length === 2 && r.accepted[0].name === 'f0.txt',
      `3 + 9: принято ${r.accepted.length}, отклонено ${r.rejected.length}`,
    );
    r = lim.checkAddFiles({ existing: 0, incoming: mk(1, MAXB), limits: LIM });
    expect('T11', r.accepted.length === 1, 'файл ровно maxBytes должен приниматься');
    r = lim.checkAddFiles({ existing: 0, incoming: mk(1, MAXB + 1), limits: LIM });
    expect('T11', r.accepted.length === 0 && codes(r) === 'too_large', `maxBytes+1: ${codes(r)}`);
    expect(
      'T11',
      /больше 5 МБ/.test(r.rejected[0]?.text ?? ''),
      `текст too_large: ${r.rejected[0]?.text}`,
    );
    r = lim.checkAddFiles({ existing: 0, incoming: mk(1, 0), limits: LIM });
    expect('T11', r.accepted.length === 0 && codes(r) === 'empty', `пустой файл: ${codes(r)}`);
    r = lim.checkAddFiles({ existing: 10, incoming: mk(1, MAXB + 1), limits: LIM });
    expect('T11', codes(r) === 'too_large', `размер раньше количества: ${codes(r)}`);
    r = lim.checkAddFiles({ existing: 10, incoming: mk(1), limits: LIM });
    expect('T11', codes(r) === 'too_many', `10 существующих + 1: ${codes(r)}`);
  }

  // T12: черновик как документ (фаза 49, RTE-01)
  {
    const dd = await import(pkgUrl('chat', 'policies/draftDoc.ts'));
    const docBody = dd.stableStringify({
      v: 1,
      doc: {
        type: 'doc',
        content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Док' }] }],
      },
    });
    // сервер отдаёт обёртку с другим порядком ключей: в сторе она в нашей канонической форме
    reset();
    H.drafts = [
      {
        conversationId: A,
        body: '{"v":1,"doc":{"content":[{"content":[{"text":"Док","type":"text"}],"type":"paragraph"}],"type":"doc"}}',
        format: 'doc',
        updatedAtUtc: 1900,
      },
    ];
    await d.loadDrafts();
    expect(
      'T12',
      d.chatDrafts.serverDrafts[A]?.body === docBody,
      `канон: ${d.chatDrafts.serverDrafts[A]?.body}`,
    );
    // прежний текст остаётся текстом и читается в документ через textToDoc
    reset();
    H.drafts = [{ ...fx.serverDraftOpen, updatedAtUtc: 1900 }];
    await d.loadDrafts();
    expect(
      'T12',
      d.chatDrafts.serverDrafts[A]?.body === fx.serverDraftOpen.body,
      'текст изменён при чтении',
    );
    const asDoc = dd.bodyToDoc(fx.serverDraftOpen.body);
    expect(
      'T12',
      asDoc.type === 'doc' && asDoc.content[0].content[0].text === fx.serverDraftOpen.body,
      'text -> doc',
    );
    // пустой документ редактора — пустое тело
    expect(
      'T12',
      dd.editorJsonToBody({ type: 'doc', content: [{ type: 'paragraph' }] }).body === '',
      'пустой документ',
    );
    // запись: документ уходит форматом doc, пустое тело — text (удаление)
    reset();
    await d.openDraft(A);
    d.setDoc(A, docBody);
    await wait(650);
    expect('T12', puts().at(-1)?.args.format === 'doc', `format: ${puts().at(-1)?.args.format}`);
    expect('T12', puts().at(-1)?.args.body === docBody, 'тело put не равно документу');
    d.setDoc(A, '');
    await wait(650);
    expect(
      'T12',
      puts().at(-1)?.args.format === 'text' && puts().at(-1)?.args.body === '',
      'удаление черновика',
    );
    // превью сайдбара — проекция, не JSON
    reset();
    await d.openDraft(A);
    d.setDoc(A, docBody);
    expect('T12', d.draftPreviewFor(A) === 'Док', `превью: ${d.draftPreviewFor(A)}`);
    // черновик с таблицей идёт по D-15: ячейки через « · », пустая таблица - «Таблица»
    const tableBody = (...texts) => {
      const cells = texts.map((t) => ({
        type: 'tableCell',
        content: [
          t ? { type: 'paragraph', content: [{ type: 'text', text: t }] } : { type: 'paragraph' },
        ],
      }));
      return dd.stableStringify({
        v: 1,
        doc: {
          type: 'doc',
          content: [{ type: 'table', content: [{ type: 'tableRow', content: cells }] }],
        },
      });
    };
    d.setDoc(A, tableBody('Картридж', 'CE285A'));
    expect('T13', d.draftPreviewFor(A) === 'Картридж · CE285A', `таблица: ${d.draftPreviewFor(A)}`);
    d.setDoc(A, tableBody('', ''));
    expect('T13', d.draftPreviewFor(A) === 'Таблица', `пустая таблица: ${d.draftPreviewFor(A)}`);
    d.setDoc(A, docBody);
    // склейка возвращаемого: документ + текст -> документ с обоими абзацами
    const mr = dd.mergeRestore('первый', docBody);
    expect('T12', dd.bodyPlain(mr) === 'первый\nДок', `склейка: ${dd.bodyPlain(mr)}`);
    expect('T12', dd.mergeRestore('a', 'b') === 'a\nb', 'два текста склеиваются прежним способом');
    expect('T12', dd.mergeRestore(docBody, docBody) === docBody, 'равные тела удваиваются');
    reset();
    await d.openDraft(A);
    d.setDoc(A, docBody);
    d.restore(A, 'возвращённый');
    expect('T12', dd.bodyPlain(D.editorValue) === 'возвращённый\nДок', `restore: ${D.editorValue}`);
    scoped.resetUserScoped();
  }

  // T14: склейка с таблицами не теряет возвращённое (фаза 54-14, T-54-27)
  {
    const dd = await import(pkgUrl('chat', 'policies/draftDoc.ts'));
    const para = (t) =>
      t ? { type: 'paragraph', content: [{ type: 'text', text: t }] } : { type: 'paragraph' };
    const table = (rows) => ({
      type: 'table',
      content: rows.map((r) => ({
        type: 'tableRow',
        content: r.map((t) => ({ type: 'tableCell', content: [para(t)] })),
      })),
    });
    const wire = (...content) => dd.stableStringify({ v: 1, doc: { type: 'doc', content } });
    const tables = (body) => body.split('"type":"table"').length - 1;
    const three = (p) => wire(...[1, 2, 3].map((n) => table([[`${p}${n}а`, `${p}${n}б`]])));
    const lines = (p) => [1, 2, 3].map((n) => `${p}${n}а\t${p}${n}б`).join('\n');

    const six = dd.mergeRestore(three('отпр'), three('набр'));
    expect(
      'T14',
      dd.bodyPlain(six) === `${lines('отпр')}\n${lines('набр')}`,
      `6 таблиц: ${JSON.stringify(dd.bodyPlain(six))}`,
    );
    expect('T14', tables(six) === 3, `6 таблиц: осталось таблиц ${tables(six)}, ждали 3 набранных`);

    // площадь: 20×15 + 20×15 = 600 > 500
    const big = (p) =>
      wire(
        table(
          Array.from({ length: 15 }, (_, r) =>
            Array.from({ length: 20 }, (_, c) => (r === 0 && c === 0 ? p : '')),
          ),
        ),
      );
    const area = dd.mergeRestore(big('отправленное'), big('набранное'));
    expect(
      'T14',
      dd.bodyPlain(area).includes('отправленное') && dd.bodyPlain(area).includes('набранное'),
      'площадь больше 500: потерян текст',
    );
    expect('T14', tables(area) === 1, `площадь: таблиц ${tables(area)}, ждали 1 набранную`);

    const fit = dd.mergeRestore(wire(table([['х', 'у']])), wire(table([['z', 'w']])));
    expect('T14', tables(fit) === 2, `в пределах лимита таблицы сохранены: ${tables(fit)}`);

    // оформление и упоминание внутри ячейки переживают разворачивание; перенос — пробелом
    const rich = wire(
      {
        type: 'table',
        content: [
          {
            type: 'tableRow',
            content: [
              {
                type: 'tableCell',
                content: [
                  {
                    type: 'paragraph',
                    content: [
                      { type: 'text', text: 'жирный', marks: [{ type: 'bold' }] },
                      { type: 'hardBreak' },
                      { type: 'mention', attrs: { kind: 'all', label: 'все' } },
                    ],
                  },
                  para('второй'),
                ],
              },
              { type: 'tableCell', content: [para('')] },
            ],
          },
        ],
      },
      ...[1, 2].map(() => table([['']])),
    );
    const flat = dd.mergeRestore(rich, three('набр'));
    expect(
      'T14',
      dd.bodyPlain(flat).split('\n')[0] === 'жирный @все второй\t',
      `ячейка: ${JSON.stringify(dd.bodyPlain(flat).split('\n')[0])}`,
    );
    expect(
      'T14',
      flat.includes('"type":"bold"') && flat.includes('"type":"mention"'),
      'оформление или упоминание потеряны',
    );

    const emptyOnly = wire(table([['', '']]));
    expect(
      'T14',
      tables(dd.mergeRestore(emptyOnly, '')) === 1,
      'пустая таблица вернулась пустым телом',
    );

    // тот же путь через стор
    reset();
    await d.openDraft(A);
    d.setDoc(A, three('набр'));
    d.restore(A, three('отпр'));
    expect(
      'T14',
      dd.bodyPlain(D.editorValue) === `${lines('отпр')}\n${lines('набр')}`,
      `restore: ${JSON.stringify(dd.bodyPlain(D.editorValue))}`,
    );
    scoped.resetUserScoped();
  }

  // W1-W6: черновик ветки (фаза 56). Беседы 901 и 902 в im_draft_list не бывают.
  {
    const X = 901;
    const Y = 902;
    const srv = (conversationId, body, updatedAtUtc) => ({
      conversationId,
      body,
      format: 'text',
      updatedAtUtc,
    });
    const typeAndSave = async (conversationId, text) => {
      d.setText(conversationId, text);
      await wait(650);
    };

    // W1: ответ с беседой прочитан до записи черновика (null) или до последней правки (старый текст)
    for (const [name, stale] of [
      ['черновика ещё не было', null],
      ['прежний текст', srv(X, 'Прежний', 1500)],
    ]) {
      reset();
      await d.openDraft(X, { server: stale });
      expect('W1', D.editorValue === (stale?.body ?? ''), `${name}: открытие: ${D.editorValue}`);
      await typeAndSave(X, 'Текст А');
      await d.openDraft(Y, { server: null });
      expect('W1', D.editorValue === '', `${name}: в Б текст А: ${D.editorValue}`);
      d.setText(Y, 'Текст Б');
      await d.openDraft(X, { server: stale });
      expect('W1', D.editorValue === 'Текст А', `${name}: возврат в А: ${D.editorValue}`);
      await d.openDraft(Y, { server: null });
      expect('W1', D.editorValue === 'Текст Б', `${name}: возврат в Б: ${D.editorValue}`);
    }

    // W2
    reset();
    await d.openDraft(X, { server: srv(X, 'С сервера', 1900) });
    expect('W2', D.editorValue === 'С сервера', `открытие: ${D.editorValue}`);
    expect('W2', !H.calls.some((c) => c.name === 'im_draft_list'), 'ветка читает im_draft_list');
    H.drafts = [fx.serverDraftOther];
    await d.loadDrafts();
    expect('W2', d.draftPreviewFor(B) === fx.serverDraftOther.body, 'черновик чата не загружен');
    expect('W2', D.serverDrafts[X]?.body === 'С сервера', 'im_draft_list стёр черновик ветки');
    expect('W2', D.editorValue === 'С сервера', `поле после im_draft_list: ${D.editorValue}`);

    // W3: набранное, ещё не ушедшее и уже сохранённое
    reset();
    await d.openDraft(X, { server: null });
    d.setText(X, 'Набрано');
    d.applyServerDraft(X, srv(X, 'С другого ПК', 2100));
    expect('W3', D.editorValue === 'Набрано', `не ушло: ${D.editorValue}`);
    await wait(650);
    d.applyServerDraft(X, srv(X, 'С другого ПК', 2200));
    expect('W3', D.editorValue === 'Набрано', `сохранено: ${D.editorValue}`);

    // W4
    reset();
    await d.openDraft(X, { server: null });
    d.applyServerDraft(X, srv(X, 'С другого ПК', 2100));
    expect('W4', D.editorValue === 'С другого ПК', `пустое поле: ${D.editorValue}`);
    d.applyServerDraft(X, srv(X, 'Дописано там же', 2101));
    expect('W4', D.editorValue === 'Дописано там же', `нетронутое поле: ${D.editorValue}`);
    d.applyServerDraft(Y, srv(Y, 'Чужая беседа', 2102));
    expect('W4', D.editorValue === 'Дописано там же', 'черновик другой беседы попал в поле');
    d.applyServerDraft(X, null);
    expect('W4', D.editorValue === '', `отправлено с другого ПК: ${D.editorValue}`);
    expect('W4', puts().length === 0, 'подстановка ушла обратно на сервер');

    // W5
    reset();
    await d.openDraft(X, { server: null });
    await typeAndSave(X, 'Сохранено');
    H.fail = true;
    await typeAndSave(X, 'Сохранено и дописано');
    d.setText(X, 'Сохранено и ещё');
    H.fail = false;
    H.calls = [];
    d.dropDraft(X);
    expect('W5', D.editorValue === '', `поле не пусто: ${D.editorValue}`);
    expect('W5', d.draftPreviewFor(X) === null, 'превью осталось');
    expect('W5', !mem.has(keyA), 'локальная копия осталась');
    await wait(650);
    await d.flushLocal();
    expect('W5', puts().length === 0, `dropDraft пишет на сервер: ${puts().length}`);
    d.applyServerDraft(X, srv(X, 'Сохранено', 2000));
    expect('W5', D.editorValue === '', `поздний ответ воскресил черновик: ${D.editorValue}`);

    // W6
    reset();
    await d.openDraft(X, { server: null });
    H.forbid = true;
    await typeAndSave(X, 'Доступ закрыт');
    expect('W6', !H.calls.some((c) => c.name === 'im_list'), '403 в ветке перечитал im_list');
    reset();
    d.applyServerDraft(X, srv(X, 'Черновик', 1900));
    d.restore(X, 'Неотправленное');
    await d.openDraft(X, { server: srv(X, 'Черновик', 1900) });
    expect(
      'W6',
      D.editorValue === 'Неотправленное\nЧерновик',
      `сверка потеряла черновик: ${D.editorValue}`,
    );

    // W7: сброс пользователя стирает ключи, поэтому хранилище возвращается руками, как после F5
    const offline = async (server) => {
      reset();
      await d.openDraft(X, { server });
      H.fail = true;
      await typeAndSave(X, 'Без связи');
      H.fail = false;
      expect('W7', puts().length === 1, `попыток записи: ${puts().length}`);
    };
    const restart = async () => {
      d.closeDraft();
      const kept = new Map(mem);
      scoped.resetUserScoped();
      for (const [k, v] of kept) mem.set(k, v);
      H.calls = [];
      await d.loadDrafts();
      await d.flushLocal();
    };
    const base = srv(X, 'Основа', 1500);
    const other = srv(X, 'С другого ПК', 1990);
    const both = 'Без связи\nС другого ПК';
    for (const [name, server, want] of [
      ['версии не было', null, both],
      ['версию обогнали', base, both],
    ]) {
      await offline(server);
      await restart();
      expect('W7', puts().length === 0, `${name}: копия ушла до открытия`);
      expect('W7', d.draftPreviewFor(X) === 'Без связи', `${name}: копия пропала`);
      await d.openDraft(X, { server: other });
      expect('W7', D.editorValue === want, `${name}: в поле: ${D.editorValue}`);
      await wait(650);
      expect('W7', puts().at(-1)?.args.body === want, `${name}: на сервер ушли не оба текста`);
    }
    for (const [name, server] of [
      ['та же версия', base],
      ['черновика нет', null],
    ]) {
      await offline(server);
      await restart();
      await d.openDraft(X, { server });
      await wait(0);
      expect('W7', D.editorValue === 'Без связи', `${name}: в поле: ${D.editorValue}`);
      expect('W7', puts().at(-1)?.args.body === 'Без связи', `${name}: копия не ушла`);
      expect('W7', !mem.has(keyA), `${name}: копия осталась`);
    }

    // W8
    const resync = async () => {
      for (const h of [...H.resync]) h();
      await wait(0);
    };
    await offline(base);
    H.calls = [];
    await resync();
    expect('W8', puts().length === 0, 'копия ушла до ответа сервера');
    d.applyServerDraft(X, other);
    expect('W8', D.editorValue === both, `в поле: ${D.editorValue}`);
    await wait(650);
    expect('W8', puts().at(-1)?.args.body === both, 'на сервер ушли не оба текста');
    await offline(null);
    H.calls = [];
    await resync();
    d.applyServerDraft(X, null);
    await wait(0);
    expect('W8', puts().at(-1)?.args.body === 'Без связи', 'копия не ушла после ответа');
    reset();
    await d.loadDrafts();
    await d.openDraft(B);
    H.fail = true;
    await typeAndSave(B, 'Без связи');
    H.fail = false;
    H.calls = [];
    H.drafts = [srv(B, 'С другого ПК', 1990)];
    await resync();
    expect('W8', puts().length === 0 && !mem.has(keyA), 'беседа из списка: правило изменилось');
    scoped.resetUserScoped();
  }

  stopDrafts();
  stopConv();
  return bad;
}

const MUTANTS = [
  {
    name: 'копия ветки уходит до сравнения',
    file: DRF,
    from: '  return outside.has(conv) && !fresh.has(conv);',
    to: '  return false;',
    expect: 'W7',
  },
  {
    name: 'признак ветки не переживает перезапуск',
    file: DRF,
    from: '    if (e.out) outside.add(Number(k));\n',
    to: '',
    expect: 'W7',
  },
  {
    name: 'разошедшаяся копия пропадает молча',
    file: DRF,
    from: '  else setText(conv, merged);',
    to: '  else dropLocal(conv);',
    expect: 'W7',
  },
  {
    name: 'копия поверх той же версии удваивает текст',
    file: DRF,
    from: ' || isStale(conv, e.stamp) || !isOutdated(e, server)) {\n    void flushOne',
    to: ') {\n    void flushOne',
    expect: 'W7',
  },
  {
    name: 'после обрыва копия не сравнивается',
    file: DRF,
    from: '  for (const conv of local.keys()) fresh.delete(conv);\n',
    to: '',
    expect: 'W8',
  },
  {
    name: 'сверх пределов таблиц возвращённое отбрасывается',
    file: DOC,
    from: '  if (!childrenOf(a).some(hasTable)) return current;',
    to: '  return current;',
    expect: 'T14',
  },
  {
    name: 'серверный документ без канонического порядка ключей',
    file: DRF,
    from: '      const body = canonBody(d.body, d.format);',
    to: '      const body = d.body;',
    expect: 'T12',
  },
  {
    name: 'превью сайдбара показывает JSON документа',
    file: DRF,
    from: '    const t = bodyPlain(body);',
    to: '    const t = body;',
    expect: 'T12',
  },
  {
    name: 'склейка документов как простого текста',
    file: DRF,
    from: '  const merged = mergeRestore(sentText, cur);',
    to: '  const merged = `${sentText}\\n${cur}`;',
    expect: 'T12',
  },
  {
    name: 'чужая версия вталкивается в редактор (D-02)',
    file: DRF,
    from: '    chatDrafts.serverDrafts = next;\n    chatDrafts.loaded = true;',
    to: '    chatDrafts.serverDrafts = next;\n    if (chatDrafts.conversationId !== null && next[chatDrafts.conversationId]) chatDrafts.editorValue = next[chatDrafts.conversationId].body;\n    chatDrafts.loaded = true;',
    expect: 'T3',
  },
  {
    name: 'нет дебаунса',
    file: DRF,
    from: '    }, DRAFT_DEBOUNCE_MS),',
    to: '    }, 0),',
    expect: 'T1',
  },
  {
    name: 'локальная копия не стирается после успеха',
    file: DRF,
    from: '    dropLocal(conv, stamp);\n  } catch (e) {',
    to: '  } catch (e) {',
    expect: 'T2',
  },
  {
    name: 'копии не стираются при смене пользователя',
    file: DRF,
    from: '  releaseUser(getChatHost().userId());\n',
    to: '',
    expect: 'T5',
  },
  {
    name: 'стирание по текущему id вместо запомненного',
    file: STO,
    from: 'nextId !== rememberedId) purgeUser(rememberedId);',
    to: 'nextId !== rememberedId) purgeUser(nextId);',
    expect: 'T5',
  },
  {
    name: 'старт стирает копии (простая перезагрузка)',
    file: DRF,
    from: '  if (list) withList += 1;\n  if (started === 1) {\n    offs = [',
    to: '  if (list) withList += 1;\n  releaseUser(-1);\n  if (started === 1) {\n    offs = [',
    expect: 'T5',
  },
  {
    name: 'put после отправки воскрешает черновик',
    file: DRF,
    from: 'function isStale(conv: number, stamp: number): boolean {\n  return stamp < (clearedAt.get(conv) ?? 0);',
    to: 'function isStale(conv: number, stamp: number): boolean {\n  return false && stamp < (clearedAt.get(conv) ?? 0);',
    expect: 'T4',
  },
  {
    name: 'beginSend очищает поле не синхронно',
    file: DRF,
    from: "  if (open) chatDrafts.editorValue = '';\n  cancelTimer(conv);",
    to: '  cancelTimer(conv);',
    expect: 'T4',
  },
  {
    name: 'clearAfterSend затирает набранное во время отправки',
    file: DRF,
    from: '  const open = conv === chatDrafts.conversationId;\n  const typed',
    to: "  const open = conv === chatDrafts.conversationId;\n  if (open) chatDrafts.editorValue = '';\n  const typed",
    expect: 'T4',
  },
  {
    name: 'ready не ждёт put в полёте',
    file: DRF,
    from: '  return { text: sendBody ?? text, ready, stamp };',
    to: '  return { text, ready: Promise.resolve(), stamp };',
    expect: 'T4',
  },
  {
    name: 'равные тексты склеиваются',
    file: MRG,
    from: '  if (sent === current) return current;\n',
    to: '',
    expect: 'T6',
  },
  {
    name: 'открытие игнорирует локальную копию',
    file: MRG,
    from: 'if (local && !isOutdated(local, server)) return local.body;',
    to: 'if (false) return local!.body;',
    expect: 'T6',
  },
  {
    name: 'отзыв сессии стирает копии (WR-12)',
    file: STO,
    from: 'if (nextId !== null && nextId !== rememberedId)',
    to: 'if (nextId !== rememberedId)',
    expect: 'T5',
  },
  {
    name: 'вход другого не стирает копии прежнего',
    file: STO,
    from: '    purgeUser(owner);\n',
    to: '',
    expect: 'T5',
  },
  {
    name: 'put прежнего пользователя уходит под новым (CR-04)',
    file: DRF,
    from: 'prev.then(() => (sess === session ? fn() : undefined))',
    to: 'prev.then(() => (sess >= 0 ? fn() : undefined))',
    expect: 'T5',
  },
  {
    name: 'доставка стирает новый черновик закрытой беседы (CR-03)',
    file: DRF,
    from: 'const newer = typedAfter(conv, sentStamp);\n  releaseHold(conv',
    to: "const newer = '';\n  releaseHold(conv",
    expect: 'T7',
  },
  {
    name: 'ушедший put не учтён при доставке (CR-03)',
    file: DRF,
    from: '    putBody.get(conv),\n  ];',
    to: '  ];',
    expect: 'T7',
  },
  {
    name: 'отправленный текст становится черновиком',
    file: DRF,
    from: '  let best = sentStamp;',
    to: '  let best = -1;',
    equivalent: true,
    reason: 'beginSend сам снимает всё, что старше метки; сравнение — второй слой',
  },
  {
    name: 'серверный черновик не снят при отправке (WR-05)',
    file: DRF,
    from: '  setServerDraft(conv, null);\n  return { text: sendBody ?? text, ready, stamp };',
    to: '  return { text: sendBody ?? text, ready, stamp };',
    expect: 'T8',
  },
  {
    name: 'ресинк возвращает уходящий текст (WR-05)',
    file: DRF,
    from: "if (body !== '' && !isHeld(conv, body)) {",
    to: "if (body !== '') {",
    expect: 'T8',
  },
  {
    name: '403 не снимает копию (WR-10)',
    file: DRF,
    from: 'if (sess !== session || !isGoneOrForbidden(e)) return;',
    to: 'if (sess !== session || e !== null) return;',
    expect: 'T9',
  },
  {
    name: 'сравнение по часам ПК (WR-11)',
    file: MRG,
    from: 'server.ts > (local.base ?? local.ts)',
    to: 'server.ts > local.ts',
    expect: 'T10',
  },
  {
    name: 'ключ перезаписывается картой одной вкладки (WR-13)',
    file: DRF,
    from: '  const obj = readStored(id);\n  edit(obj);',
    to: '  const obj: StoredDrafts = {};\n  for (const [c, l] of local) obj[String(c)] = l;\n  edit(obj);',
    expect: 'T10',
  },
  {
    name: 'лимит не учитывает уже загруженные файлы',
    file: LIM,
    from: 'args.existing + accepted.length >= DRAFT_MAX_FILES',
    to: 'accepted.length >= DRAFT_MAX_FILES',
    expect: 'T11',
  },
  {
    name: 'граница размера включает maxBytes',
    file: LIM,
    from: 'f.size > max',
    to: 'f.size >= max',
    expect: 'T11',
  },
  {
    name: 'черновик с таблицей показывается проекцией, а не по D-15',
    file: DRF,
    from: 'const line = isWireBody(body) ? previewText(body, t) : t;',
    to: 'const line = t;',
    expect: 'T13',
  },
  {
    name: 'количество проверяется раньше размера',
    file: LIM,
    from: 'max > 0 && f.size > max',
    to: 'args.existing + accepted.length < DRAFT_MAX_FILES && max > 0 && f.size > max',
    expect: 'T11',
  },
  {
    name: 'граница количества сдвинута на единицу',
    file: LIM,
    from: 'accepted.length >= DRAFT_MAX_FILES',
    to: 'accepted.length > DRAFT_MAX_FILES',
    expect: 'T11',
  },
  {
    name: 'ответ, прочитанный до своей записи, принят за свежий',
    file: DRF,
    from: '  if (!isOldAnswer(conv, got)) noteServerDraft(conv, got);\n  else if (!waited) return;\n',
    to: '  noteServerDraft(conv, got);\n',
    expect: 'W1',
  },
  {
    name: 'отсутствие черновика в позднем ответе принято сразу после своей записи',
    file: DRF,
    from: "  return (draft?.body ?? '') !== own.body && (draft === null || draft.ts <= seen);",
    to: '  return false;',
    expect: 'W1',
  },
  {
    name: 'im_draft_list стирает черновик ветки',
    file: DRF,
    from: '      if (known) next[conv] = known;\n',
    to: '',
    expect: 'W2',
  },
  {
    name: 'ради ветки читается im_draft_list',
    file: DRF,
    from: '  else if (!chatDrafts.loaded) await loadDrafts();',
    to: '  if (!chatDrafts.loaded) await loadDrafts();',
    expect: 'W2',
  },
  {
    name: 'сигнал затирает неушедшее',
    file: DRF,
    from: '  if (conv !== chatDrafts.conversationId || latest.has(conv)) return;\n  if (chatDrafts.editorValue',
    to: '  if (conv !== chatDrafts.conversationId) return;\n  if (false && chatDrafts.editorValue',
    expect: 'W3',
  },
  {
    name: 'сигнал затирает набранное и сохранённое',
    file: DRF,
    from: "  if (chatDrafts.editorValue !== '' && chatDrafts.editorValue !== shown) return;\n",
    to: '',
    expect: 'W3',
  },
  {
    name: 'сигнал не доходит до нетронутого поля',
    file: DRF,
    from: "chatDrafts.editorValue !== '' && chatDrafts.editorValue !== shown",
    to: 'chatDrafts.editorValue === shown',
    expect: 'W4',
  },
  {
    name: 'черновик другой беседы встаёт в открытое поле',
    file: DRF,
    from: 'if (conv !== chatDrafts.conversationId || latest.has(conv)) return;',
    to: 'if (latest.has(conv)) return;',
    expect: 'W4',
  },
  {
    name: 'dropDraft пишет на сервер',
    file: DRF,
    from: "  if (conv === chatDrafts.conversationId) chatDrafts.editorValue = '';\n}",
    to: "  if (conv === chatDrafts.conversationId) chatDrafts.editorValue = '';\n  void queue(conv, () => doPut(conv, '', ++clock));\n}",
    expect: 'W5',
  },
  {
    name: 'dropDraft оставляет отложенную запись',
    file: DRF,
    from: '  clearedAt.set(conv, ++clock);\n  cancelTimer(conv);\n  latest.delete(conv);\n  putBody.delete(conv);\n  attempted',
    to: '  putBody.delete(conv);\n  attempted',
    expect: 'W5',
  },
  {
    name: 'отказ в ветке перечитывает im_list',
    file: DRF,
    from: 'if (!outside.has(conv)) void loadConversations();',
    to: 'void loadConversations();',
    expect: 'W6',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
