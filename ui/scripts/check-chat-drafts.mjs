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
//   [T6] restoreText / pickInitial; открытие берёт новейшую из локальной и серверной версий.
// Ограничение: реальный localStorage, фокус и рендер редактора — только в приложении (UNVERIFIED до Плана 33).
//
// Usage: node scripts/check-chat-drafts.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, until, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-drafts]';
const DRF = '../../packages/chat/src/stores/drafts.svelte.ts';
const MRG = '../../packages/chat/src/policies/draftMerge.ts';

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
        if (H.fail) throw new Error('сеть');
        return { updatedAtUtc: 2000 };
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
  d.clearAfterSend(A);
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
  d.clearAfterSend(A);

  // T4: набранное во время отправки
  reset();
  await d.openDraft(A);
  d.setText(A, 'Уходит');
  const s4 = d.beginSend(A);
  d.setText(A, 'Новый ввод');
  await s4.ready;
  d.clearAfterSend(A);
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
  // выход: null
  reset();
  await d.openDraft(A);
  d.setText(A, 'Копия A');
  H.user = null;
  scoped.resetUserScoped();
  expect('T5', !mem.has(keyA), 'копии не стёрты при выходе');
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

  stopDrafts();
  stopConv();
  return bad;
}

const MUTANTS = [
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
    from: '    dropLocal(conv, stamp);\n  } catch {',
    to: '  } catch {',
    expect: 'T2',
  },
  {
    name: 'копии не стираются при смене пользователя',
    file: DRF,
    from: 'registerUserScopedReset(() => {\n  purgeRememberedUser();\n',
    to: 'registerUserScopedReset(() => {\n',
    expect: 'T5',
  },
  {
    name: 'стирание по текущему id вместо запомненного',
    file: DRF,
    from: 'registerUserScopedReset(() => {\n  purgeRememberedUser();\n',
    to: 'registerUserScopedReset(() => {\n  purgeUser(getChatHost().userId());\n',
    expect: 'T5',
  },
  {
    name: 'старт стирает копии (простая перезагрузка)',
    file: DRF,
    from: '  started += 1;\n  if (started === 1) {\n    offs = [',
    to: '  started += 1;\n  getChatHost().userId();\n  purgeRememberedUser();\n  if (started === 1) {\n    offs = [',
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
    from: "  if (open) chatDrafts.editorValue = '';\n  const t = timers.get(conv);",
    to: '  const t = timers.get(conv);',
    expect: 'T4',
  },
  {
    name: 'clearAfterSend затирает набранное во время отправки',
    file: DRF,
    from: "  const typed = conv === chatDrafts.conversationId ? chatDrafts.editorValue : '';",
    to: "  if (conv === chatDrafts.conversationId) chatDrafts.editorValue = '';\n  const typed = conv === chatDrafts.conversationId ? chatDrafts.editorValue : '';",
    expect: 'T4',
  },
  {
    name: 'ready не ждёт put в полёте',
    file: DRF,
    from: '  clearedAt.set(conv, ++clock);\n  dropLocal(conv);\n  return { text, ready: tails.get(conv) ?? Promise.resolve() };',
    to: '  clearedAt.set(conv, ++clock);\n  dropLocal(conv);\n  return { text, ready: Promise.resolve() };',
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
    from: 'if (local && (!server || local.ts > server.ts)) return local.body;',
    to: 'if (false) return local!.body;',
    expect: 'T6',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
