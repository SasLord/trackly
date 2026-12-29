#!/usr/bin/env node
// [check-chat-forward] Гейт пересылки сообщения (Фаза 50, план 15; MOP-06, D-18, D-19, D-23).
// Исполняет НАСТОЯЩИЕ forwardPolicy.ts и stores/forward.svelte.ts через _rune-harness;
// заглушены только @trackly/transport/ws и host.call. Данные — fixtures/chat-forward/cases.json
// (вымышленные).
//
//   [F1] forwardTargets: без архива и «только чтение», порядок сайдбара, поиск по названию (D-18);
//        чат заявки (request) целью не бывает (Фаза 56, D-15);
//   [F2] toggleTarget / targetDisabled: до 10 целей, одиннадцатая игнорируется, повтор снимает;
//   [F3] canSubmit: выбрано от 1 до 10;
//   [F4] buildRequest: цели с уникальными clientMsgId, поля комментария нет (D-19);
//   [F5] submitForward: im_forward с этими аргументами; одна цель и успех — модалка закрыта и тост
//        «Сообщение переслано» со ссылкой «Открыть беседу» (она вызывает открытие беседы);
//        несколько целей — модалка остаётся с результатом по целям;
//   [F7] выбор и поиск модалки в сторе: сброс при открытии, автозакрытии и смене пользователя;
//        ForwardModal не держит их в своём $state (ревью 50, C-WR-01; исходник компонента);
//   [F8] причина отказа по цели: русская, неизвестный код — общий текст (C-IN-03);
//   [F9] настоящая ForwardModal в подставной DOM: предупреждение `note` между поиском и списком, без
//        него строки нет; заявки среди целей нет (DSN-10);
//   [F6] ошибка сети: один тост ошибки, результат false, модалка открыта; повтор шлёт те же clientMsgId.
// Ограничение: вид модалки, подпись «Переслано · автор» и пункт меню проверяются только в приложении
// (UNVERIFIED).
//
// Usage: node scripts/check-chat-forward.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { installComponents } from './_component-harness.mjs';
import { gateMain, pkgUrl, PKGS, SRC, UI } from './_rune-harness.mjs';
import { stripComments } from './_strip.mjs';

const TAG = '[check-chat-forward]';
const POL = '../../packages/chat/src/policies/forwardPolicy.ts';
const STO = '../../packages/chat/src/stores/forward.svelte.ts';
const MODAL = '../../packages/chat/src/components/ForwardModal.svelte';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};

async function runCases(overrides) {
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-forward/cases.json'), 'utf8'),
  );
  const H = { ws: new Set(), resync: new Set(), calls: [], handlers: {} };
  globalThis.__h = H;
  const ui = await installComponents({
    real: [path.join(SRC, MODAL)],
    stubs: STUBS,
    overrides,
  });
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
  const pol = await import(pkgUrl('chat', 'policies/forwardPolicy.ts'));
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };

  for (const c of fx.targets)
    eq(
      'F1',
      c.name,
      pol.forwardTargets(fx.convs, c.query).map((x) => x.id),
      c.want,
    );
  for (const c of fx.toggle) eq('F2', c.name, pol.toggleTarget(c.selected, c.id), c.want);
  for (const c of fx.disabled) eq('F2', c.name, pol.targetDisabled(c.selected, c.id), c.want);
  for (const c of fx.canSubmit) eq('F3', c.name, pol.canSubmit(c.selected), c.want);

  // F4
  const req = pol.buildRequest({ conversationId: 7, messageId: 42 }, [1, 3], (id) => 'id-' + id);
  eq('F4', 'запрос', req, {
    sourceConversationId: 7,
    messageId: 42,
    targets: [
      { conversationId: 1, clientMsgId: 'id-1' },
      { conversationId: 3, clientMsgId: 'id-3' },
    ],
  });
  expect('F4', !('comment' in req), 'в запросе есть поле комментария (D-19)');
  expect('F4', Object.keys(req).length === 3, 'в запросе лишние поля');

  // F8 (C-IN-03): причина отказа по цели русская; неизвестный код и пустое значение не
  // показываются сырыми.
  eq('F8', 'известная причина', pol.forwardFailReason('Беседа не найдена'), 'Беседа не найдена.');
  eq('F8', 'код сервера', pol.forwardFailReason('forbidden'), 'В эту беседу нельзя писать.');
  eq(
    'F8',
    'неизвестный код',
    pol.forwardFailReason('ERR_X_42'),
    'Не удалось переслать. Повторите.',
  );
  eq('F8', 'пусто', pol.forwardFailReason(null), 'Не удалось переслать. Повторите.');
  eq('F8', 'без значения', pol.forwardFailReason(undefined), 'Не удалось переслать. Повторите.');

  // ---- store ----
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const fs_ = await import(pkgUrl('chat', 'stores/forward.svelte.ts'));
  const toast = await import(pkgUrl('chat', 'toast.svelte.ts'));
  const callsOf = (n) => H.calls.filter((c) => c.n === n);
  const open = () => {
    scoped.resetUserScoped();
    H.calls = [];
    H.handlers = {};
    toast.chatToasts.items = [];
    fs_.openForward({ conversationId: 7, id: 42 });
  };

  // F5: одна цель
  open();
  H.handlers.im_forward = (a) => ({
    results: a.targets.map((t) => ({ conversationId: t.conversationId, ok: true })),
  });
  let opened = null;
  const ok = await fs_.submitForward([3], (id) => (opened = id));
  const sent = callsOf('im_forward')[0]?.a;
  expect('F5', ok === true, 'submitForward не вернул true');
  eq('F5', 'источник и сообщение', [sent?.sourceConversationId, sent?.messageId], [7, 42]);
  eq(
    'F5',
    'цель',
    sent?.targets?.map((t) => t.conversationId),
    [3],
  );
  expect(
    'F5',
    typeof sent?.targets?.[0]?.clientMsgId === 'string' && sent.targets[0].clientMsgId !== '',
    'нет clientMsgId',
  );
  expect('F5', fs_.forwardState.open === false, 'модалка не закрылась после одной успешной цели');
  eq(
    'F5',
    'тост',
    toast.chatToasts.items.map((t) => t.text),
    ['Сообщение переслано'],
  );
  const act = toast.chatToasts.items[0]?.action;
  eq('F5', 'ссылка тоста', act?.label, 'Открыть беседу');
  act?.run();
  eq('F5', 'ссылка открывает целевую беседу', opened, 3);

  // F5: несколько целей, одна с ошибкой
  open();
  H.handlers.im_forward = (a) => ({
    results: a.targets.map((t, i) => ({
      conversationId: t.conversationId,
      ok: i === 0,
      error: i === 0 ? null : 'Нет права записи',
    })),
  });
  await fs_.submitForward([1, 3]);
  expect('F5', fs_.forwardState.open === true, 'модалка закрылась при нескольких целях');
  eq(
    'F5',
    'результат по целям',
    fs_.forwardState.results?.map((r) => [r.conversationId, r.ok]),
    [
      [1, true],
      [3, false],
    ],
  );
  expect('F5', toast.chatToasts.items.length === 0, 'тост при нескольких целях');

  // F6
  open();
  H.handlers.im_forward = () => {
    throw new Error('boom');
  };
  const ok2 = await fs_.submitForward([1, 3]);
  expect('F6', ok2 === false, 'ошибка не вернула false');
  eq(
    'F6',
    'тост ошибки',
    toast.chatToasts.items.map((t) => t.text),
    ['Не удалось переслать сообщение.'],
  );
  expect('F6', fs_.forwardState.open === true, 'модалка закрылась при ошибке');
  expect('F6', fs_.forwardState.busy === false, 'busy не снят');
  H.handlers.im_forward = (a) => ({
    results: a.targets.map((t) => ({ conversationId: t.conversationId, ok: true })),
  });
  await fs_.submitForward([1, 3]);
  const [c1, c2] = callsOf('im_forward');
  eq('F6', 'повтор шлёт те же clientMsgId', c2?.a.targets, c1?.a.targets);
  expect(
    'F6',
    c1.a.targets[0].clientMsgId !== c1.a.targets[1].clientMsgId,
    'clientMsgId не уникальны',
  );

  // F5: пустой выбор и 11 целей не уходят
  open();
  H.handlers.im_forward = () => ({ results: [] });
  await fs_.submitForward([]);
  await fs_.submitForward([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
  expect('F5', callsOf('im_forward').length === 0, 'пустой выбор или 11 целей ушли на сервер');

  // F7 (ревью 50, C-WR-01): выбор и поиск модалки живут в сторе и сбрасываются при каждом
  // открытии, автозакрытии после одной цели и смене пользователя: иначе следующее «Переслать»
  // открывается с прежней отмеченной беседой.
  open();
  H.handlers.im_forward = (a) => ({
    results: a.targets.map((t) => ({ conversationId: t.conversationId, ok: true })),
  });
  fs_.toggleForwardTarget(3);
  fs_.forwardState.query = 'Петров';
  eq('F7', 'выбор в сторе', fs_.forwardState.selected, [3]);
  await fs_.submitForward(fs_.forwardState.selected);
  expect('F7', fs_.forwardState.open === false, 'модалка не закрылась после одной цели');
  fs_.openForward({ conversationId: 7, id: 43 });
  eq('F7', 'выбор после повторного открытия', fs_.forwardState.selected, []);
  eq('F7', 'поиск после повторного открытия', fs_.forwardState.query, '');
  fs_.toggleForwardTarget(5);
  scoped.resetUserScoped();
  eq('F7', 'выбор после смены пользователя', fs_.forwardState.selected, []);
  const modal = stripComments(
    fs.readFileSync(path.join(PKGS, 'chat/src/components/ForwardModal.svelte'), 'utf8'),
  );
  let modalSrc = modal;
  for (const [from, to] of overrides[path.join(SRC, MODAL)] ?? []) {
    const n = modalSrc.split(from).length - 1;
    if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в ForwardModal: ${from}`);
    modalSrc = modalSrc.replace(from, () => to);
  }
  expect(
    'F7',
    !/let (selected|query) = \$state/.test(modalSrc) && modalSrc.includes('forwardState.selected'),
    'ForwardModal держит выбор в своём $state (компонент не уничтожается при закрытии)',
  );

  expect(
    'F8',
    modalSrc.includes('forwardFailReason(r.error)') && !modalSrc.includes('r.error ??'),
    'ForwardModal показывает сырой r.error вместо причины из политики',
  );

  // F9
  const NOTE = 'Получатели увидят сообщение, даже если у них нет доступа к заявке.';
  const shown = async (props) => {
    open();
    const view = await ui.open(path.join(SRC, MODAL), { conversations: fx.convs, ...props });
    const text = view.text();
    await view.close();
    return text;
  };
  const withNote = await shown({ note: NOTE });
  expect('F9', withNote.startsWith(NOTE), `предупреждение не перед списком: «${withNote}»`);
  expect('F9', withNote.includes('Бухгалтерия'), 'список бесед пуст');
  expect('F9', !withNote.includes('Заявка №'), 'заявка предложена как цель');
  const plain = await shown({});
  expect('F9', plain === withNote.replace(NOTE, '').trim(), `окно «Чата» изменилось: «${plain}»`);

  return bad;
}

const MUTANTS = [
  {
    name: 'чат заявки среди целей (D-15)',
    file: POL,
    from: ' && !isRequest(c.kind)',
    to: '',
    expect: 'F1',
  },
  {
    name: 'предупреждение о доступе не показано (DSN-10)',
    file: MODAL,
    from: '{#if note}',
    to: '{#if false}',
    expect: 'F9',
  },
  {
    name: 'неизвестный код пересылки показывается сырым (C-IN-03)',
    file: POL,
    from: 'return FORWARD_REASONS[error.trim()] ?? FORWARD_FAIL_GENERIC;',
    to: 'return FORWARD_REASONS[error.trim()] ?? error;',
    expect: 'F8',
  },
  {
    name: 'ForwardModal выводит r.error напрямую (C-IN-03)',
    file: MODAL,
    from: 'forwardFailReason(r.error)',
    to: "(r.error ?? 'ошибка')",
    expect: 'F8',
  },
  {
    name: 'выбор пересылки не сбрасывается (C-WR-01)',
    file: STO,
    from: '  forwardState.selected = [];\n',
    to: '',
    expect: 'F7',
  },
  {
    name: 'ForwardModal со своим $state выбора (C-WR-01)',
    file: MODAL,
    from: 'const selected = $derived(forwardState.selected);',
    to: 'let selected = $state<number[]>([]);',
    expect: 'F7',
  },
  {
    name: 'лимит 10 снят',
    file: POL,
    from: 'if (selected.length >= FORWARD_MAX) return selected;',
    to: '',
    expect: 'F2',
  },
  {
    name: 'read-only не фильтруется',
    file: POL,
    from: '!c.readOnly && c.archived !== true',
    to: 'c.archived !== true',
    expect: 'F1',
  },
  {
    name: 'архив не фильтруется',
    file: POL,
    from: '!c.readOnly && c.archived !== true',
    to: '!c.readOnly',
    expect: 'F1',
  },
  {
    name: 'в запрос добавлено поле комментария',
    file: POL,
    from: '    messageId: source.messageId,\n',
    to: "    messageId: source.messageId,\n    comment: '',\n",
    expect: 'F4',
  },
  {
    name: 'ноль целей разрешён',
    file: POL,
    from: 'return selected.length >= 1 && selected.length <= FORWARD_MAX;',
    to: 'return selected.length <= FORWARD_MAX;',
    expect: 'F3',
  },
  {
    name: 'одна цель: тост без ссылки',
    file: STO,
    from: 'openConversation\n          ? { label: FORWARD_OPEN_LABEL, run: () => openConversation(target) }\n          : undefined,',
    to: 'undefined,',
    expect: 'F5',
  },
  {
    name: 'ошибка без тоста',
    file: STO,
    from: "showChatToast('error', FORWARD_ERROR_TEXT);",
    to: '',
    expect: 'F6',
  },
  {
    name: 'clientMsgId не закрепляется за целью',
    file: STO,
    from: '    ids.set(conversationId, id);\n',
    to: '',
    expect: 'F6',
  },
  {
    name: 'модалка не закрывается при одной цели',
    file: STO,
    from: '      closeForward();\n      showChatToast(',
    to: '      showChatToast(',
    expect: 'F5',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
