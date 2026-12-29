#!/usr/bin/env node
// [check-chat-pending] Поведенческий гейт сверки неотправленного при старте (фаза 48, план 19;
// CHT-09, D-12; угрозы T-48-19-01 дубль после перезагрузки, T-48-19-02 остатки на общем ПК).
// Исполняет НАСТОЯЩИЕ pending.svelte.ts + drafts + draftMerge через _rune-harness; заглушены
// только @trackly/transport/ws, host.call и хранилище (в памяти). «Перезагрузка» = записи,
// положенные в хранилище до старта сверки. Данные — fixtures/chat-pending/cases.json.
//
//   [P1] сообщение с тем же clientMsgId найдено — запись снята, текст НЕ возвращается, im_send не вызван;
//   [P2] не найдено — текст в черновике (в том числе неоткрытой беседы), запись снята, сам не уходит;
//   [P3] несколько записей беседы — склейка по createdAtSec через перевод строки;
//   [P4] последняя страница без указателей; hasNewer — один повтор; всё ещё hasNewer — «не найдено»;
//   [P5] сеть недоступна — запись остаётся и обрабатывается следующим стартом; 403/404 — запись снята без возврата;
//   [P6] записи другого пользователя не трогаются; записи текущего сеанса (failed) не сверяются;
//   [P7] reconcileAll делит один promise (второй вызов ждёт первую сверку); сброс пользователя сбрасывает его;
//        awaitReconcile завершается по таймауту, если сети нет;
//   [P8] возврат склеивается с набранным и с серверным черновиком; равные тексты не удваиваются.
//   [P9] запись, которую держит другая открытая вкладка, в черновик не возвращается; запись,
//        которую другая вкладка уже забрала, отсюда не уходит (WR-13), а её onUnknown зовётся
//        ровно раз (сверка чипов файлов с сервером, WR-04 ревью фазы 49).
//   [P10] запись неотправленного хранит выбор ответа; сверка «не найдено» возвращает его вместе
//        с текстом (IN-04).
//   [P11] беседа вне списка сверяется при открытии: закрытая показывает «Не отправлено» и хранит
//        запись до «Удалить», в том числе после ещё одного перезапуска; открытая получает текст
//        обратно в поле (FE-WR-02 ревью фазы 56).
// Ограничение: настоящая сеть и localStorage — только в приложении (UNVERIFIED до Плана 33).
//
// Usage: node scripts/check-chat-pending.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, until, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-pending]';
const PND = '../../packages/chat/src/stores/pending.svelte.ts';
const DRF = '../../packages/chat/src/stores/drafts.svelte.ts';
const MRG = '../../packages/chat/src/policies/draftMerge.ts';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};

async function runCases(overrides) {
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-pending/cases.json'), 'utf8'),
  );
  const H = {
    ws: new Set(),
    resync: new Set(),
    calls: [],
    history: null,
    drafts: [],
    user: fx.userA,
    hold: null,
  };
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const mem = new Map();
  const st = await import(pkgUrl('chat', 'storage.ts'));
  st.setStorage({
    get: (k) => (mem.has(k) ? mem.get(k) : null),
    set: (k, v) => void mem.set(k, v),
    remove: (k) => void mem.delete(k),
  });
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  hostMod.setChatHost({
    userId: () => H.user,
    now: () => 2000,
    call: async (name, args) => {
      H.calls.push({ name, args });
      if (name === 'im_draft_list') return { drafts: H.drafts };
      if (name === 'im_draft_put') return { updatedAtUtc: 2000 };
      if (name === 'im_history') {
        if (H.hold) await H.hold;
        return H.history(args, H.calls.filter((c) => c.name === 'im_history').length);
      }
      if (name === 'im_send') throw { code: 'HTTP_400', message: 'отказ' };
      return {};
    },
  });
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const d = await import(pkgUrl('chat', 'stores/drafts.svelte.ts'));
  const p = await import(pkgUrl('chat', 'stores/pending.svelte.ts'));
  const D = d.chatDrafts;
  const A = fx.convOpen;
  const B = fx.convOther;
  const keyA = st.pendingKey(fx.userA);
  const keyB = st.pendingKey(fx.userB);

  const bad = [];
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };
  const wait = (ms) => new Promise((r) => setTimeout(r, ms));
  const histories = () => H.calls.filter((c) => c.name === 'im_history');
  const rec = (id, conv, text, at) => ({
    clientMsgId: id,
    conversationId: conv,
    text,
    createdAtSec: at,
  });
  const putRecords = (list, key = keyA) => mem.set(key, JSON.stringify(list));
  const stored = () => JSON.parse(mem.get(keyA) ?? '[]');
  const ownMsg = (id, conv) => ({
    id: 500,
    conversationId: conv,
    seq: 9,
    rev: 1,
    kind: 'text',
    authorUserId: fx.userA,
    clientMsgId: id,
    isOwn: true,
    bodyJson: '{}',
    bodyText: 'x',
    createdAtUtc: 1000,
  });
  const empty = () => ({ messages: [], hasOlder: false, hasNewer: false });
  const reset = () => {
    H.calls = [];
    H.history = () => empty();
    H.drafts = [];
    H.user = fx.userA;
    H.hold = null;
    mem.clear();
    scoped.resetUserScoped();
  };
  await until(() => true);

  // P1: найдено
  reset();
  putRecords([rec('c1', A, fx.textA, 100)]);
  H.history = () => ({ messages: [ownMsg('c1', A)], hasOlder: false, hasNewer: false });
  await p.reconcileAll();
  expect('P1', stored().length === 0, `запись не снята: ${mem.get(keyA)}`);
  expect(
    'P1',
    d.draftPreviewFor(A) === null,
    `текст вернулся при найденном сообщении: ${d.draftPreviewFor(A)}`,
  );
  expect('P1', !H.calls.some((c) => c.name === 'im_send'), 'сверка отправила сообщение');

  // P2: не найдено, неоткрытые беседы тоже
  reset();
  putRecords([rec('c1', A, fx.textA, 100), rec('c2', B, fx.textOther, 101)]);
  await d.openDraft(A);
  await p.reconcileAll();
  expect('P2', histories().length === 2, `запросов im_history: ${histories().length} (обе беседы)`);
  expect('P2', d.draftPreviewFor(B) === fx.textOther, `неоткрытая беседа: ${d.draftPreviewFor(B)}`);
  expect('P2', D.editorValue === fx.textA, `открытая беседа: ${D.editorValue}`);
  expect('P2', stored().length === 0, 'записи не сняты');
  expect('P2', !H.calls.some((c) => c.name === 'im_send'), 'текст ушёл сам');

  // P10: выбор ответа возвращается вместе с текстом (IN-04)
  {
    const rp = await import(pkgUrl('chat', 'stores/reply.svelte.ts'));
    reset();
    const target = { id: 77, seq: 3, author: 'Иванов И.И.', snippet: 'исходное' };
    putRecords([
      { ...rec('c1', A, fx.textA, 100), reply: target },
      rec('c2', B, fx.textOther, 101),
    ]);
    await d.openDraft(A);
    await p.reconcileAll();
    expect('P10', rp.currentReplyId(A) === 77, `ответ не вернулся: ${rp.currentReplyId(A)}`);
    expect('P10', rp.currentReplyId(B) === null, 'ответ появился у беседы без ответа');
    // запись send несёт выбор ответа
    reset();
    await d.openDraft(A);
    rp.setReply(A, { id: 78, seq: 4, kind: 'text', authorName: 'Петров П.П.', bodyText: 'x' });
    d.setText(A, fx.textA);
    p.send(A);
    expect('P10', stored()[0]?.reply?.id === 78, `запись без ответа: ${mem.get(keyA)}`);
    await until(() => p.chatPending.items[0]?.status === 'failed');
  }

  // P3: порядок склейки
  reset();
  putRecords([rec('c2', A, fx.textB, 200), rec('c1', A, fx.textA, 100)]);
  await p.reconcileAll();
  expect(
    'P3',
    d.draftPreviewFor(A) === `${fx.textA}\n${fx.textB}`,
    `склейка: ${d.draftPreviewFor(A)}`,
  );

  // P4: последняя страница без указателей, hasNewer
  reset();
  putRecords([rec('c1', A, fx.textA, 100)]);
  H.history = (args, n) =>
    n === 1
      ? { messages: [], hasOlder: true, hasNewer: true }
      : { messages: [ownMsg('c1', A)], hasOlder: true, hasNewer: false };
  await p.reconcileAll();
  expect('P4', histories().length === 2, `повторов при hasNewer: ${histories().length}`);
  expect(
    'P4',
    histories().every(
      (c) => !('beforeSeq' in c.args) && !('afterSeq' in c.args) && !('aroundSeq' in c.args),
    ),
    `указатели в запросе: ${JSON.stringify(histories().map((c) => c.args))}`,
  );
  expect(
    'P4',
    d.draftPreviewFor(A) === null && stored().length === 0,
    'найденное после повтора восстановлено',
  );
  reset();
  putRecords([rec('c1', A, fx.textA, 100)]);
  H.history = () => ({ messages: [ownMsg('c1', A)], hasOlder: true, hasNewer: true });
  await p.reconcileAll();
  expect('P4', histories().length === 2, `лишние запросы: ${histories().length}`);
  expect(
    'P4',
    d.draftPreviewFor(A) === fx.textA,
    'hasNewer после повтора не расценён как «не найдено»',
  );

  // P5: сеть и 403/404
  reset();
  putRecords([rec('c1', A, fx.textA, 100)]);
  H.history = () => {
    throw { code: 'NETWORK_ERROR', message: 'нет связи' };
  };
  await p.reconcileAll();
  expect('P5', stored().length === 1, 'запись стёрта при недоступной сети');
  expect('P5', d.draftPreviewFor(A) === null, 'текст возвращён при недоступной сети');
  const p2 = await import(pkgUrl('chat', 'stores/pending.svelte.ts', '?reload=1'));
  H.history = () => empty();
  await p2.reconcileAll();
  expect(
    'P5',
    stored().length === 0 && d.draftPreviewFor(A) === fx.textA,
    'следующий старт не обработал запись',
  );
  for (const code of ['HTTP_403', 'HTTP_404']) {
    reset();
    putRecords([rec('c1', fx.convGone, fx.textA, 100)]);
    H.history = () => {
      throw { code, message: 'отказ' };
    };
    await p.reconcileAll();
    expect('P5', stored().length === 0, `${code}: запись не снята`);
    expect('P5', d.draftPreviewFor(fx.convGone) === null, `${code}: текст возвращён`);
  }

  // P6: чужие и живые записи
  reset();
  putRecords([rec('f1', A, fx.foreignText, 100)], keyB);
  putRecords([rec('c1', A, fx.textA, 100)]);
  await p.reconcileAll();
  expect(
    'P6',
    JSON.parse(mem.get(keyB) ?? '[]').length === 1,
    'запись другого пользователя тронута',
  );
  expect('P6', d.draftPreviewFor(A) === fx.textA, 'чужой текст попал в черновик');
  reset();
  await d.openDraft(A);
  d.setText(A, fx.textA);
  p.send(A);
  await until(() => p.chatPending.items[0]?.status === 'failed');
  H.calls = [];
  await p.reconcileAll();
  expect('P6', histories().length === 0, 'запись текущего сеанса сверялась');
  expect('P6', stored().length === 1, 'запись текущего сеанса снята сверкой');

  // P7: общий promise, сброс, таймаут
  reset();
  putRecords([rec('c1', A, fx.textA, 100)]);
  let release;
  H.hold = new Promise((r) => (release = r));
  const r1 = p.reconcileAll();
  let secondDone = false;
  const r2 = p.reconcileAll();
  void r2.then(() => (secondDone = true));
  await wait(50);
  expect('P7', r1 === r2, 'второй вызов вернул другой promise');
  expect('P7', secondDone === false, 'второй вызов не дождался первой сверки');
  release();
  await r1;
  expect('P7', histories().length === 1, `повторная сверка: ${histories().length} запросов`);
  scoped.resetUserScoped();
  expect('P7', p.reconcileAll() !== r1, 'promise не сброшен при смене пользователя');
  reset();
  putRecords([rec('c1', A, fx.textA, 100)]);
  H.hold = new Promise(() => {});
  void p.reconcileAll();
  const t0 = Date.now();
  await Promise.race([p.awaitReconcile(120), wait(2000)]);
  const el = Date.now() - t0;
  expect('P7', el >= 100 && el < 1500, `awaitReconcile ждал ${el} мс при недоступной сети`);
  H.hold = null;

  // P8: склейка с набранным и серверным черновиком
  reset();
  putRecords([rec('c1', A, fx.textA, 100)]);
  await d.openDraft(A);
  d.setText(A, fx.typed);
  await p.reconcileAll();
  expect('P8', D.editorValue === `${fx.textA}\n${fx.typed}`, `набранное затёрто: ${D.editorValue}`);
  reset();
  H.drafts = [{ conversationId: B, body: fx.textOther, format: 'text', updatedAtUtc: 1500 }];
  await d.loadDrafts();
  putRecords([rec('c1', B, fx.textOther, 100)]);
  await p.reconcileAll();
  expect(
    'P8',
    d.draftPreviewFor(B) === fx.textOther,
    `равные тексты удвоены: ${d.draftPreviewFor(B)}`,
  );
  reset();
  H.drafts = [{ conversationId: B, body: fx.serverDraftBody, format: 'text', updatedAtUtc: 1500 }];
  putRecords([rec('c1', B, fx.textOther, 100)]);
  await p.reconcileAll();
  expect(
    'P8',
    d.draftPreviewFor(B) === `${fx.textOther}\n${fx.serverDraftBody}`,
    `серверный черновик потерян: ${d.draftPreviewFor(B)}`,
  );

  // P9: вторая вкладка — второй экземпляр стора над тем же хранилищем
  reset();
  await d.openDraft(A);
  d.setText(A, fx.textA);
  let unknown9 = 0;
  let sent9 = 0;
  const id9 = p.send(A, { onUnknown: () => (unknown9 += 1), onSent: () => (sent9 += 1) });
  await until(() => p.chatPending.items[0]?.status === 'failed');
  await d.openDraft(B);
  const tab2 = await import(pkgUrl('chat', 'stores/pending.svelte.ts', '?tab=2'));
  await tab2.reconcileAll();
  expect('P9', stored().length === 1, 'вторая вкладка забрала запись первой');
  expect('P9', d.draftPreviewFor(A) === null, 'отправка первой вкладки стала черновиком второй');
  mem.delete(keyA);
  H.calls = [];
  p.retry(id9);
  await until(() => p.chatPending.items.length === 0, 500);
  expect('P9', !H.calls.some((c) => c.name === 'im_send'), 'забранная запись отправлена повторно');
  expect('P9', p.chatPending.items.length === 0, 'забранная запись осталась в ленте');
  expect(
    'P9',
    unknown9 === 1 && sent9 === 0,
    `забранная запись: onUnknown ${unknown9}, onSent ${sent9} — чипы не сверяются с сервером (WR-04)`,
  );

  // P11: беседа вне списка (чат заявки). Можно ли в неё писать, видно только при открытии.
  {
    const oc = await import(pkgUrl('chat', 'stores/openContext.svelte.ts'));
    const rp = await import(pkgUrl('chat', 'stores/reply.svelte.ts'));
    const target = { id: 77, seq: 3, author: 'Иванов И.И.', snippet: 'исходное' };
    const show = async (store, readOnly) => {
      oc.setOpenContext({ id: A, kind: 'request', readOnly });
      await store.awaitReconcile(1000, A);
    };
    const view = (store) =>
      store.chatPending.items.map((i) => [i.clientMsgId, i.status, i.previewText]);
    const failed = [['c1', 'failed', fx.textA]];
    const lost = { ...rec('c1', A, fx.textA, 100), out: true, reply: target };

    reset();
    putRecords([lost, { ...rec('c2', A, fx.textOther, 101), out: true }]);
    H.history = () => ({ messages: [ownMsg('c2', A)], hasOlder: false, hasNewer: false });
    await p.reconcileAll();
    expect('P11', d.draftPreviewFor(A) === null, 'текст стал черновиком до открытия беседы');
    expect('P11', stored().length === 1, `до открытия записей: ${stored().length}, нужна одна`);
    await show(p, true);
    expect(
      'P11',
      JSON.stringify(view(p)) === JSON.stringify(failed),
      `закрытая беседа: ${JSON.stringify(view(p))}`,
    );
    expect('P11', d.draftPreviewFor(A) === null, 'закрытая беседа получила черновик');
    expect('P11', stored().length === 1, 'запись стёрта до «Удалить»');
    expect(
      'P11',
      !H.calls.some((c) => c.name === 'im_send' || c.name === 'im_draft_put'),
      'сверка закрытой беседы пишет на сервер',
    );
    // Ещё один перезапуск; беседа уже открыта, когда идёт сверка.
    const again = await import(pkgUrl('chat', 'stores/pending.svelte.ts', '?closed=1'));
    p.chatPending.items = [];
    await again.reconcileAll();
    expect(
      'P11',
      JSON.stringify(view(again)) === JSON.stringify(failed),
      `после второго перезапуска: ${JSON.stringify(view(again))}`,
    );
    again.discard('c1');
    expect('P11', again.chatPending.items.length === 0 && stored().length === 0, '«Удалить»');
    expect('P11', rp.currentReplyId(A) === null, 'ответ выбран в закрытой беседе');

    // Открытая для записи: текст и ответ возвращаются в поле.
    reset();
    putRecords([lost]);
    H.history = () => empty();
    await p.reconcileAll();
    await show(p, false);
    expect('P11', d.draftPreviewFor(A) === fx.textA, `открытая: ${d.draftPreviewFor(A)}`);
    expect('P11', rp.currentReplyId(A) === 77, 'открытая: ответ не вернулся');
    expect('P11', stored().length === 0 && view(p).length === 0, 'открытая: запись осталась');

    // Старт без связи: запись не ждёт следующего запуска, её сверяет открытие беседы.
    reset();
    putRecords([lost]);
    H.history = () => {
      throw { code: 'NETWORK_ERROR', message: 'нет связи' };
    };
    await p.reconcileAll();
    H.history = () => empty();
    await show(p, true);
    expect('P11', JSON.stringify(view(p)) === JSON.stringify(failed), 'старт без связи: пусто');
    oc.clearOpenContext();
  }

  scoped.resetUserScoped();
  return bad;
}

const MUTANTS = [
  {
    name: 'IN-04: сверка не возвращает ответ',
    file: PND,
    from: '    if (reply) restoreReply(conversationId, reply);\n',
    to: '',
    expect: 'P10',
  },
  {
    name: 'IN-04: запись без ответа',
    file: PND,
    from: '    reply: replyTarget,\n    ...(isOutside',
    to: '    ...(isOutside',
    expect: 'P10',
  },
  {
    name: 'IN-04: чтение записи теряет ответ',
    file: PND,
    from: '          reply: isReplyTarget(r.reply) ? r.reply : null,\n',
    to: '',
    expect: 'P10',
  },
  {
    name: 'WR-04: забранная запись не зовёт onUnknown',
    file: PND,
    from: '      unknownHooks.get(item.clientMsgId)?.();\n',
    to: '',
    expect: 'P9',
  },
  {
    name: 'флаг вместо общего promise',
    file: PND,
    from: '  if (reconcilePromise === null) reconcilePromise = doReconcile();\n  return reconcilePromise;',
    to: '  if (reconcilePromise === null) {\n    reconcilePromise = doReconcile();\n    return reconcilePromise;\n  }\n  return Promise.resolve();',
    expect: 'P7',
  },
  {
    name: 'возврат текста при найденном clientMsgId',
    file: PND,
    from: '(page.complete ? recs.filter((r) => !page.own.has(r.clientMsgId)) : recs)',
    to: '(recs.length > 0 ? recs : recs)',
    expect: 'P1',
  },
  {
    name: 'страница вокруг seq вместо последней',
    file: PND,
    from: "host.call('im_history', { conversationId, limit: 50 })",
    to: "host.call('im_history', { conversationId, limit: 50, aroundSeq: 1 })",
    expect: 'P4',
  },
  {
    name: 'hasNewer игнорируется',
    file: PND,
    edits: [['  if (res.hasNewer) res = await ask();\n', '']],
    expect: 'P4',
  },
  {
    name: 'hasNewer после повтора не считается «не найдено»',
    file: PND,
    from: 'complete: !res.hasNewer',
    to: 'complete: true',
    expect: 'P4',
  },
  {
    name: 'неоткрытые беседы пропускаются',
    file: PND,
    from: '      [...groups].map(([conv, recs]) =>',
    to: '      [...groups].filter(([conv]) => conv === chatDrafts.conversationId).map(([conv, recs]) =>',
    expect: 'P2',
  },
  {
    name: 'порядок склейки потерян',
    file: PND,
    from: '    .sort((a, b) => a.r.createdAtSec - b.r.createdAtSec || a.i - b.i)',
    to: '    .sort(() => 0)',
    expect: 'P3',
  },
  {
    name: 'запись стирается при ошибке сети',
    file: PND,
    from: '    if (sess === session) postponed.set(conversationId, recs);\n    return;',
    to: '    storeRemove(\n      userId,\n      recs.map((r) => r.clientMsgId),\n    );\n    return;',
    expect: 'P5',
  },
  {
    name: '403/404 не снимают запись',
    file: PND,
    from: '    if (sess === session && isGoneOrForbidden(e)) {',
    to: '    if (false) {',
    expect: 'P5',
  },
  {
    name: 'запись не снимается после возврата',
    file: PND,
    from: '    if (reply) restoreReply(conversationId, reply);\n  }\n  storeRemove(\n    userId,\n    recs.map((r) => r.clientMsgId),\n  );',
    to: '    if (reply) restoreReply(conversationId, reply);\n  }',
    expect: 'P2',
  },
  {
    name: 'записи текущего сеанса сверяются',
    file: PND,
    from: '      if (live.has(r.clientMsgId)) continue;\n',
    to: '',
    expect: 'P6',
  },
  {
    name: 'awaitReconcile без таймаута',
    file: PND,
    from: '    const t = setTimeout(resolve, timeoutMs);',
    to: '    const t = setTimeout(resolve, 1e9);',
    expect: 'P7',
  },
  {
    name: 'равные тексты склеиваются',
    file: MRG,
    from: '  if (sent === current) return current;\n',
    to: '',
    expect: 'P8',
  },
  {
    name: 'набранное затирается возвратом',
    file: DRF,
    from: '  const merged = mergeRestore(sentText, cur);',
    to: '  const merged = sentText;',
    expect: 'P8',
  },
  {
    name: 'возврат не учитывает серверный черновик',
    file: DRF,
    from: '      : (latest.get(conv)?.text ?? storedText(conv));',
    to: "      : (latest.get(conv)?.text ?? '');",
    expect: 'P8',
  },
  {
    name: 'сверка не ждёт загрузки серверных черновиков',
    file: PND,
    from: '    if (!chatDrafts.loaded && missing.some((r) => !r.out)) await loadDrafts();\n',
    to: '',
    expect: 'P8',
  },
  {
    name: 'другие вкладки не спрошены (WR-13)',
    file: PND,
    from: '    for (const id of held) live.add(id);\n',
    to: '',
    expect: 'P9',
  },
  {
    name: 'забранная запись уходит повторно (WR-13)',
    file: PND,
    from: 'if (item.stored && !isStored(userId, item.clientMsgId)) {',
    to: 'if (item.stored && userId === -1) {',
    expect: 'P9',
  },
  {
    name: 'закрытая беседа получает невидимый черновик',
    file: PND,
    from: 'if (later || known?.readOnly) {',
    to: 'if (later) {',
    expect: 'P11',
  },
  {
    name: 'неоткрытая беседа вне списка не ждёт открытия',
    file: PND,
    from: 'const later = !opening && known === undefined && missing.some((r) => r.out);',
    to: 'const later = false;',
    expect: 'P11',
  },
  {
    name: 'запись закрытой беседы стёрта до «Удалить»',
    file: PND,
    from: '      const kept = new Set(missing.map((r) => r.clientMsgId));',
    to: '      const kept = new Set<string>();',
    expect: 'P11',
  },
  {
    name: 'старт без связи: открытие беседы не сверяет',
    file: PND,
    from: '    if (sess === session) postponed.set(conversationId, recs);\n',
    to: '',
    expect: 'P11',
  },
  {
    name: '«Удалить» выбирает ответ в закрытой беседе',
    file: PND,
    from: 'it.replyTarget !== null && !findConversation(it.conversationId)?.readOnly',
    to: 'it.replyTarget !== null',
    expect: 'P11',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
