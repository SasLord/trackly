#!/usr/bin/env node
// [check-chat-typing] Гейт набора сообщения (Фаза 55.2, план 06; ONL-02, ONL-04, D-14..D-20).
// Исполняет НАСТОЯЩИЕ policies/typingLine.ts, stores/realtime.svelte.ts и потребителей кадров
// через _rune-harness; заглушены только @trackly/transport/ws и host.call. Данные -
// fixtures/chat-typing/cases.json (вымышленные).
//
//   [T1] shortName по таблице UI-SPEC §3.5;
//   [T2] typingLine: личная и комната, склонение, «и ещё N», пусто - null (D-19, D-20);
//        случаи с kind идут через typingWithNames: заявка и «для всех» с именами (D-22);
//   [T3] parseImFrame: im_presence, im_presence_batch, im_typing, ws_lost; битые поля;
//   [T4] кадры набора, присутствия и обрыва не перечитывают список бесед и пометки упоминаний.
//   [T5] стор набора: TTL 6 с от последнего кадра (не раньше), stop сразу, порядок по началу;
//   [T6] стор набора: ws_lost и ресинк гасят всё; смена пользователя и остановка очищают.
//   [S1] отправитель: вводы не чаще раза в 3 с; повтор typing по таймеру; stop через 5 с паузы;
//   [S2] стикер повторяется каждые 3 с и гаснет при закрытии; typingStop без сигнала молчит;
//   [S3] не больше одного запроса на беседу в полёте, stop не обгоняет typing; ошибка не мешает;
//   [S4] скрытие вкладки и stopAllTyping - stop; pagehide - stop сразу, минуя очередь;
//   [S5] в скрытой вкладке повторов нет; смена пользователя отменяет таймеры;
//   [S6] im_typing уходит в fetch с keepalive, прочие вызовы - без него;
//   [S8] IN-05: держатели 'reaction' считаются; update переносит сигнал в новую беседу;
//   [S7] IN-01: каждый im_typing несёт ключ устройства, один на окно, не длиннее 64.
// Структура интерфейса по исходникам без комментариев (план 07):
//   [U1] Composer: .typing всегда в DOM; .hint - последний элемент правой группы (DSN-03);
//   [U2] TypingLine: reduced motion, три скрытые точки, без aria-live и {@html};
//   [U3] ConversationRow: набор вытесняет черновик и превью; хвост присутствия в aria-label;
//   [U4] ChatShell: под полосой «только чтение» строки нет для archived, left, peer_disabled.
// Источники сигнала (D-14..D-17):
//   [U5] Composer: typingInput после гарда смены режима и до ветки правки; stop при отправке,
//        сохранении, отмене (Esc и EditBar) и в cleanup; emojiOpen меняет только setEmojiOpen;
//   [U7] D-22: строка набора в ConversationRow, Composer и под «только чтение» берёт имена из
//        typingWithNames(kind), а Composer - из своего пропа typingNames, не из roomTitle;
//   [U6] облачко «☺+» и полное окно эмодзи меню держат сигнал; меню по правому клику,
//        ReactionPopover и чужая лента не сигналят.
// Ограничение: рантайм WebView не проверяется (UNVERIFIED до живой проверки).
//
// Usage: node scripts/check-chat-typing.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, SRC, UI } from './_rune-harness.mjs';
import { installFakeClock } from './_fake-clock.mjs';
import { stripComments } from './_strip.mjs';

const TAG = '[check-chat-typing]';
const CHAT = '../../packages/chat/src';
const LINE = `${CHAT}/policies/typingLine.ts`;
const RT = `${CHAT}/stores/realtime.svelte.ts`;
const TYPING = `${CHAT}/stores/typing.svelte.ts`;
const SENDER = `${CHAT}/stores/typingSender.ts`;
const CLIENT = '../../packages/transport/src/client.ts';
const CONVS = `${CHAT}/stores/conversations.svelte.ts`;
const NOTICE = `${CHAT}/stores/mentionNotice.svelte.ts`;
const COMPOSER = `${CHAT}/components/Composer.svelte`;
const TLINE = `${CHAT}/components/TypingLine.svelte`;
const ROW = `${CHAT}/components/ConversationRow.svelte`;
const SHELL = `${CHAT}/components/ChatShell.svelte`;
const GROUP = `${CHAT}/components/MessageGroup.svelte`;
const CTX = `${CHAT}/components/MessageContextMenu.svelte`;
const POP = `${CHAT}/components/ReactionPopover.svelte`;

/** Исходник с применёнными правками мутанта, без комментариев, пробелы схлопнуты. */
function source(rel, overrides) {
  const abs = path.join(SRC, rel);
  let src = fs.readFileSync(abs, 'utf8');
  for (const [from, to] of overrides[abs] ?? []) {
    const n = src.split(from).length - 1;
    if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в ${rel}: ${from}`);
    src = src.replace(from, () => to);
  }
  return stripComments(src).replace(/\s+/g, ' ');
}

const STUBS = {
  // client.ts импортирует транспорт относительным путём.
  './transport.svelte': 'export const isTauri = false;',
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};

const sleep = (ms) => new Promise((r) => setTimeout(r, ms));

async function runCases(overrides) {
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-typing/cases.json'), 'utf8'),
  );
  const H = {
    ws: new Set(),
    resync: new Set(),
    calls: [],
    sent: [],
    held: [],
    hold: false,
    fail: false,
    t0: 0,
  };
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const hostMod = await import(pkgUrl('chat', 'host.ts'));
  hostMod.setChatHost({
    call: async (n, a) => {
      H.calls.push({ n, a });
      if (n === 'im_typing') {
        H.sent.push([Date.now() - H.t0, a.conversationId, a.state]);
        if (H.fail) throw { code: 'HTTP_404' };
        if (H.hold) return new Promise((resolve) => H.held.push(resolve));
      }
      if (n === 'im_list') return { conversations: [] };
      if (n === 'im_mention_notices') return { notices: [] };
      return {};
    },
    userId: () => 1,
    now: () => 0,
  });
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const emit = (ev) => {
    for (const h of [...H.ws]) h(ev);
  };
  const count = (n) => H.calls.filter((c) => c.n === n).length;

  const line = await import(pkgUrl('chat', 'policies/typingLine.ts'));
  for (const c of fx.shortName) eq('T1', `«${c.name}»`, line.shortName(c.name), c.want);
  for (const c of fx.typingLine) {
    const withNames = 'kind' in c ? line.typingWithNames(c.kind) : c.isRoom;
    eq('T2', c.name, line.typingLine(c.entries, withNames), c.want);
  }
  eq('T2', 'случаи D-22 по виду есть', fx.typingLine.filter((c) => c.kind === 'request').length, 2);

  const rt = await import(pkgUrl('chat', 'stores/realtime.svelte.ts'));
  for (const c of fx.frames) eq('T3', c.name, rt.parseImFrame(c.frame), c.want);

  const convs = await import(pkgUrl('chat', 'stores/conversations.svelte.ts'));
  const notice = await import(pkgUrl('chat', 'stores/mentionNotice.svelte.ts'));
  const stop = convs.startChatConversations();
  const unwatch = notice.watchMentionNotices(7);
  await sleep(50);
  H.calls = [];
  for (const c of fx.frames) if (c.want) emit(c.frame);
  await sleep(700);
  eq('T4', 'im_list после кадров набора и присутствия', count('im_list'), 0);
  eq('T4', 'im_mention_notices после кадров набора и присутствия', count('im_mention_notices'), 0);
  // Контроль против вакуума: сигнал беседы те же вызовы делает.
  emit({ type: 'im_changed', conversationId: 7, rev: 1 });
  await sleep(700);
  eq('T4', 'контроль im_list', count('im_list'), 1);
  eq('T4', 'контроль im_mention_notices', count('im_mention_notices'), 1);
  unwatch();
  stop();

  // ---- приём набора ----
  const clock = installFakeClock();
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const ty = await import(pkgUrl('chat', 'stores/typing.svelte.ts'));
  const ids = (c = 7) => ty.typingEntries(c).map((e) => e.userId);
  const sig = (userId, state = 'typing', conversationId = 7) =>
    emit({ type: 'im_typing', conversationId, userId, userName: 'Иванов И.И.', state });

  const stopTyping = ty.startChatTyping();
  sig(2);
  await clock.advance(5999);
  eq('T5', 'за 1 мс до TTL', ids(), [2]);
  await clock.advance(1);
  eq('T5', 'на 6 с', ids(), []);
  sig(2);
  await clock.advance(4000);
  sig(2);
  await clock.advance(5999);
  eq('T5', 'TTL считается от последнего кадра', ids(), [2]);
  sig(2, 'stop');
  eq('T5', 'stop гасит сразу', ids(), []);
  sig(2);
  sig(3);
  sig(4);
  sig(2, 'sticker');
  eq('T5', 'повтор не меняет позицию', ids(), [2, 3, 4]);
  eq('T5', 'повтор меняет состояние', ty.typingEntries(7)[0]?.state, 'sticker');
  sig(3, 'stop');
  eq('T5', 'порядок после ухода среднего', ids(), [2, 4]);
  sig(3);
  eq('T5', 'вернувшийся встаёт в конец', ids(), [2, 4, 3]);
  sig(5, 'typing', 8);
  eq('T5', 'беседы не смешиваются', [ids(7), ids(8)], [[2, 4, 3], [5]]);

  emit({ type: 'ws_lost' });
  eq('T6', 'ws_lost', [ids(7), ids(8)], [[], []]);
  sig(2);
  for (const h of [...H.resync]) h();
  eq('T6', 'ресинк', ids(), []);
  sig(2);
  scoped.resetUserScoped();
  eq('T6', 'смена пользователя', ids(), []);
  const stopSecond = ty.startChatTyping();
  stopSecond();
  stopSecond();
  sig(2);
  eq('T6', 'повторная остановка не снимает чужую подписку', ids(), [2]);
  stopTyping();
  eq('T6', 'остановка очищает', ids(), []);
  sig(2);
  eq('T6', 'после остановки кадры не принимаются', ids(), []);

  await senderCases(H, clock, scoped, eq);
  await keepaliveCase(eq);
  markupCases(overrides, (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  });

  return bad;
}

function markupCases(overrides, expect) {
  const composer = source(COMPOSER, overrides);
  expect(
    'U1',
    /<div class="foot"> <div class="typing"> \{#if typing\}<TypingLine line=\{typing\} \/>\{\/if\} <\/div> <div class="right">/.test(
      composer,
    ),
    'Composer: .typing обёрнут в условие или стоит не первым',
  );
  expect(
    'U1',
    /<span class="hint" class:accent>\{hint\}<\/span> <\/div> <\/div>/.test(composer),
    'Composer: подсказка не последняя в правой группе',
  );

  const tl = source(TLINE, overrides);
  expect(
    'U2',
    /@media \(prefers-reduced-motion: reduce\) \{ \.dot \{ animation: none; opacity: 1; \} \}/.test(
      tl,
    ),
    'TypingLine: нет правила reduced motion',
  );
  expect('U2', tl.split('class="dot" aria-hidden="true"').length === 4, 'TypingLine: не три точки');
  expect('U2', !/aria-live|\{@html/.test(tl), 'TypingLine: aria-live или {@html}');

  const row = source(ROW, overrides);
  expect(
    'U3',
    /<span class="prev"> \{#if typing\} <TypingLine line=\{typing\} \/> \{:else\} \{#if preview\.draft\}/.test(
      row,
    ),
    'ConversationRow: набор не вытесняет черновик и превью',
  );
  expect(
    'U3',
    row.includes('aria-label={ariaTail || everyone || presenceTail ? ariaLabel : undefined}') &&
      row.includes('${ariaTail}${presenceTail}'),
    'ConversationRow: нет хвоста присутствия в aria-label',
  );
  for (const t of [', в сети', ', отошёл', ', не в сети'])
    expect('U3', row.includes(`'${t}'`), `ConversationRow: нет «${t}»`);

  const shell = source(SHELL, overrides);
  expect(
    'U7',
    row.includes('typingLine(typingEntries(conversation.id), typingWithNames(conversation.kind))'),
    'ConversationRow: имена в строке набора не по typingWithNames(kind)',
  );
  expect(
    'U7',
    composer.includes(
      'const typing = $derived(typingLine(typingEntries(conversationId), typingNames));',
    ) && composer.includes('typingNames = false,'),
    'Composer: строка набора не по пропу typingNames (или он включён по умолчанию)',
  );
  expect(
    'U7',
    shell.includes('return { line: typingLine(typingEntries(c.id), typingWithNames(c.kind)) };') &&
      /<Composer [^>]*typingNames=\{typingWithNames\(conversation\.kind\)\}[^>]*\/>/.test(shell),
    'ChatShell: строка под «только чтение» или проп Composer не по typingWithNames(kind)',
  );
  expect(
    'U4',
    shell.includes(
      "if (reason === 'archived' || reason === 'left' || reason === 'peer_disabled') return null;",
    ),
    'ChatShell: строка под «только чтение» не исключает причины',
  );

  expect(
    'U5',
    composer.includes(
      'if (editing !== wasEditing) return; typingInput(conversationId, liveLen > 0); if (editing) {',
    ) && composer.split('typingInput(').length === 2,
    'Composer: typingInput не между гардом смены режима и веткой правки',
  );
  for (const [text, at] of [
    ['if (id === null) return; typingStop(conversationId);', 'отправке'],
    ['if (!(await saveEdit())) return; typingStop(ownConversation);', 'сохранении правки'],
    ['cancelEdit(); typingStop(conversationId); return true;', 'отмене по Esc'],
    ['onclear={() => { typingStop(conversationId);', 'отмене из EditBar'],
    ['typingStop(ownConversation); stop(); };', 'уходе из беседы (cleanup)'],
  ])
    expect('U5', composer.includes(text), `Composer: нет typingStop при ${at}`);
  expect(
    'U5',
    composer.includes("emojiOpen = v; stickerOpen(ownConversation, 'composer', v);") &&
      (composer.match(/emojiOpen = (?!\$state)/g) ?? []).length === 1,
    'Composer: emojiOpen меняется мимо setEmojiOpen',
  );

  const group = source(GROUP, overrides);
  expect(
    'U6',
    group.includes(
      '{#if reactPop && popMsg} <span hidden use:holdReactionSignal={popMsg.conversationId}></span>',
    ) && group.split('use:holdReactionSignal').length === 2,
    'MessageGroup: сигнал не привязан к облачку «☺+»',
  );
  expect('U6', group.includes('if (foreign) return false;'), 'MessageGroup: реакции в чужой ленте');
  const ctx = source(CTX, overrides);
  expect(
    'U6',
    ctx.includes(
      '{#if reactable && fullEmoji} <span hidden use:holdReactionSignal={message.conversationId}></span> {/if}',
    ) &&
      ctx.split('use:holdReactionSignal').length === 2 &&
      !/stickerOpen|typingInput/.test(ctx),
    'MessageContextMenu: сигнал не только от полного окна эмодзи',
  );
  expect('U6', /const reactable = \$derived\( !foreign &&/.test(ctx), 'меню: сигнал в чужой ленте');
  expect(
    'U6',
    !/stickerOpen|holdReactionSignal|typingSender/.test(source(POP, overrides)),
    'ReactionPopover подаёт сигнал сам (он открывается и по правому клику)',
  );
}

async function senderCases(H, clock, scoped, eq) {
  const listeners = {};
  const on = (name, fn) => (listeners[name] ??= []).push(fn);
  const fire = (name) => (listeners[name] ?? []).forEach((f) => f());
  globalThis.document = { visibilityState: 'visible', addEventListener: on };
  globalThis.window = { addEventListener: on };
  const tx = await import(pkgUrl('chat', 'stores/typingSender.ts'));
  const start = () => {
    H.sent = [];
    H.t0 = Date.now();
  };
  const states = () => H.sent.map((x) => x[2]);
  const release = async () => {
    H.held.shift()?.({});
    await clock.flush();
  };

  start();
  tx.typingStop(10);
  tx.stickerOpen(10, 'composer', false);
  tx.typingInput(10, false);
  tx.stopAllTyping();
  await clock.advance(10_000);
  eq('S2', 'stop без предшествующего сигнала', H.sent, []);

  start();
  for (let i = 0; i < 10; i++) {
    tx.typingInput(11, true);
    await clock.advance(100);
  }
  eq('S1', '10 вводов за 1 с - один запрос', states(), ['typing']);
  await clock.advance(10_000);

  start();
  tx.typingInput(12, true);
  await clock.advance(20_000);
  eq('S1', 'один ввод', H.sent, [
    [0, 12, 'typing'],
    [3000, 12, 'typing'],
    [5000, 12, 'stop'],
  ]);

  start();
  for (let i = 0; i < 4; i++) {
    tx.typingInput(13, true);
    await clock.advance(4000);
  }
  eq(
    'S1',
    'ввод раз в 4 с',
    H.sent.map((x) => [x[0], x[2]]),
    [0, 3000, 6000, 9000, 12000, 15000].map((t) => [t, 'typing']),
  );
  tx.typingInput(13, false);
  await clock.flush();
  eq('S1', 'пустое поле - stop', H.sent.at(-1), [16000, 13, 'stop']);

  start();
  tx.stickerOpen(14, 'reaction', true);
  await clock.advance(7000);
  tx.stickerOpen(14, 'composer', true);
  tx.stickerOpen(14, 'reaction', false);
  await clock.advance(2500);
  tx.stickerOpen(14, 'composer', false);
  await clock.advance(10_000);
  eq(
    'S2',
    'стикер',
    H.sent.map((x) => [x[0], x[2]]),
    [
      [0, 'sticker'],
      [3000, 'sticker'],
      [6000, 'sticker'],
      [9000, 'sticker'],
      [9500, 'stop'],
    ],
  );

  start();
  H.hold = true;
  tx.typingInput(15, true);
  tx.typingStop(15);
  await clock.flush();
  eq('S3', 'пока typing в полёте, stop ждёт', states(), ['typing']);
  await release();
  eq('S3', 'порядок typing -> stop', states(), ['typing', 'stop']);
  await release();
  eq('S3', 'лишнего после stop нет', states(), ['typing', 'stop']);
  H.hold = false;

  start();
  H.fail = true;
  tx.typingInput(16, true);
  await clock.advance(3000);
  H.fail = false;
  tx.typingStop(16);
  await clock.flush();
  eq('S3', 'после 404 отправка идёт', states(), ['typing', 'typing', 'stop']);

  start();
  tx.typingInput(17, true);
  tx.stickerOpen(18, 'composer', true);
  await clock.flush();
  tx.stopAllTyping();
  await clock.advance(10_000);
  eq(
    'S4',
    'stopAllTyping',
    H.sent.map((x) => [x[1], x[2]]),
    [
      [17, 'typing'],
      [18, 'sticker'],
      [17, 'stop'],
      [18, 'stop'],
    ],
  );
  tx.stickerOpen(18, 'composer', false);

  start();
  tx.stickerOpen(24, 'composer', true);
  await clock.flush();
  document.visibilityState = 'hidden';
  fire('visibilitychange');
  await clock.advance(5000);
  document.visibilityState = 'visible';
  fire('visibilitychange');
  await clock.flush();
  eq('S4', 'открытая панель после возврата вкладки', states(), ['sticker', 'stop', 'sticker']);
  tx.stopAllTyping();
  await clock.flush();
  fire('focus');
  await clock.flush();
  eq('S4', 'открытая панель после возврата окна', states().slice(3), ['stop', 'sticker']);
  tx.stickerOpen(24, 'composer', false);
  await clock.flush();
  fire('focus');
  await clock.advance(10_000);
  eq('S4', 'закрытая панель не возвращается', states().slice(5), ['stop']);

  start();
  const held = tx.holdReactionSignal(null, 25);
  await clock.flush();
  held.destroy();
  await clock.flush();
  eq('S2', 'сигнал живёт вместе с узлом', states(), ['sticker', 'stop']);

  // IN-05: облачко «☺+» и окно эмодзи меню открыты вместе - снятие одного сигнал не гасит.
  start();
  const bubble = tx.holdReactionSignal(null, 26);
  const menu = tx.holdReactionSignal(null, 26);
  await clock.flush();
  bubble.destroy();
  bubble.destroy();
  await clock.advance(3000);
  eq('S8', 'второй держатель держит сигнал', states(), ['sticker', 'sticker']);
  menu.destroy();
  await clock.flush();
  eq('S8', 'последний держатель гасит', states(), ['sticker', 'sticker', 'stop']);
  // Смена беседы без размонтирования переносит сигнал.
  start();
  const moved = tx.holdReactionSignal(null, 27);
  await clock.flush();
  moved.update(27);
  moved.update(28);
  await clock.flush();
  moved.destroy();
  await clock.flush();
  eq(
    'S8',
    'update переносит сигнал',
    H.sent.map((x) => [x[1], x[2]]),
    [
      [27, 'sticker'],
      [27, 'stop'],
      [28, 'sticker'],
      [28, 'stop'],
    ],
  );

  start();
  tx.typingInput(19, true);
  await clock.flush();
  document.visibilityState = 'hidden';
  fire('visibilitychange');
  await clock.flush();
  eq('S4', 'скрытие вкладки - stop сразу', states(), ['typing', 'stop']);
  await clock.advance(10_000);
  eq('S4', 'после скрытия ничего', states(), ['typing', 'stop']);
  document.visibilityState = 'visible';

  start();
  H.hold = true;
  tx.typingInput(20, true);
  await clock.flush();
  fire('pagehide');
  eq('S4', 'pagehide при запросе в полёте', states(), ['typing', 'stop']);
  while (H.held.length) await release();
  await clock.advance(10_000);
  eq('S4', 'после pagehide ничего', states(), ['typing', 'stop']);

  start();
  tx.typingInput(21, true);
  await clock.flush();
  document.visibilityState = 'hidden';
  fire('visibilitychange');
  eq('S4', 'stop в очереди', states(), ['typing']);
  fire('pagehide');
  eq('S4', 'pagehide не ждёт очереди', states(), ['typing', 'stop']);
  while (H.held.length) await release();
  eq('S4', 'очередь stop не повторяет', states(), ['typing', 'stop']);
  H.hold = false;
  document.visibilityState = 'visible';

  start();
  tx.stickerOpen(22, 'composer', true);
  await clock.flush();
  document.visibilityState = 'hidden';
  await clock.advance(9000);
  eq('S5', 'в скрытой вкладке повторов нет', states(), ['sticker']);
  document.visibilityState = 'visible';
  tx.stickerOpen(22, 'composer', false);
  await clock.flush();

  start();
  tx.typingInput(23, true);
  await clock.flush();
  scoped.resetUserScoped();
  await clock.advance(10_000);
  eq('S5', 'смена пользователя', states(), ['typing']);

  const keys = H.calls.filter((c) => c.n === 'im_typing').map((c) => c.a.device);
  eq(
    'S7',
    'ключ устройства: есть у всех, один на окно, строка до 64',
    [
      keys.length > 10,
      keys.every((k) => typeof k === 'string' && k.length > 0 && k.length <= 64),
      new Set(keys).size,
    ],
    [true, true, 1],
  );
}

async function keepaliveCase(eq) {
  const seen = [];
  globalThis.fetch = async (url, init) => {
    seen.push([url, init.keepalive === true]);
    return {
      ok: true,
      headers: { get: () => 'application/json' },
      json: async () => ({}),
    };
  };
  const client = await import(pkgUrl('transport', 'client.ts'));
  await client.apiCall('im_typing', { conversationId: 1, state: 'stop' });
  await client.apiCall('im_list', {});
  eq('S6', 'keepalive', seen, [
    ['/api/v1/im_typing', true],
    ['/api/v1/im_list', false],
  ]);
}

const MUTANTS = [
  {
    name: 'IN-05: снятие одного держателя гасит сигнал другого',
    file: SENDER,
    from: "    if (n === 1) stickerOpen(conversationId, 'reaction', false);\n  } else reactionHolds.set(conversationId, n - 1);",
    to: "    if (n === 1) stickerOpen(conversationId, 'reaction', false);\n  } else stickerOpen(conversationId, 'reaction', false);",
    expect: 'S8',
  },
  {
    name: 'IN-05: повторное снятие держателя уменьшает чужой счёт',
    file: SENDER,
    from: '      if (!held) return;\n      held = false;',
    to: '      held = false;',
    expect: 'S8',
  },
  {
    name: 'IN-05: update не переносит сигнал',
    file: SENDER,
    from: '      releaseReaction(current);\n      current = next;',
    to: '      current = next;',
    expect: 'S8',
  },
  {
    name: 'IN-01: im_typing без ключа устройства',
    file: SENDER,
    from: "call('im_typing', { conversationId, state, device: TYPING_DEVICE })",
    to: "call('im_typing', { conversationId, state })",
    expect: 'S7',
  },
  {
    name: 'IN-01: новый ключ устройства на каждый сигнал',
    file: SENDER,
    from: "call('im_typing', { conversationId, state, device: TYPING_DEVICE })",
    to: "call('im_typing', { conversationId, state, device: makeDeviceKey() + Math.random() })",
    expect: 'S7',
  },
  {
    name: 'короткое имя без инициала',
    file: LINE,
    from: 'return second ? `${first} ${[...second][0]}.` : first;',
    to: 'return first;',
    expect: 'T1',
  },
  {
    name: 'в личной беседе стикер не различается',
    file: LINE,
    from: "verb: last.state === 'sticker' ? 'выбирает стикер' : 'печатает'",
    to: "verb: 'печатает'",
    expect: 'T2',
  },
  {
    name: 'трое и больше перечисляются как двое',
    file: LINE,
    from: 'if (names.length === 2)',
    to: 'if (names.length >= 2)',
    expect: 'T2',
  },
  {
    name: 'неизвестное состояние набора проходит',
    file: RT,
    from: "if (s !== 'typing' && s !== 'sticker' && s !== 'stop') return null;",
    to: '',
    expect: 'T3',
  },
  {
    name: 'пачка присутствия не разбирается',
    file: RT,
    from: "if (r.type === 'im_presence_batch') {",
    to: "if (r.type === 'im_presence_batch' && false) {",
    expect: 'T3',
  },
  {
    name: 'пачка присутствия пропускает запись без числового id',
    file: RT,
    from: "if (typeof x?.userId !== 'number') continue;",
    to: 'if (x == null) continue;',
    expect: 'T3',
  },
  {
    name: 'D-22: имена только в комнатах',
    file: LINE,
    from: "return kind !== 'dialog';",
    to: "return kind === 'room' || kind === 'everyone';",
    expect: 'T2',
  },
  {
    name: 'D-22: строка беседы по isRoom',
    file: ROW,
    from: 'typingLine(typingEntries(conversation.id), typingWithNames(conversation.kind))',
    to: 'typingLine(typingEntries(conversation.id), isRoom)',
    expect: 'U7',
  },
  {
    name: 'D-22: Composer по roomTitle',
    file: COMPOSER,
    from: 'typingLine(typingEntries(conversationId), typingNames)',
    to: 'typingLine(typingEntries(conversationId), showAt)',
    expect: 'U7',
  },
  {
    name: 'D-22: Composer с именами по умолчанию',
    file: COMPOSER,
    from: 'typingNames = false,',
    to: 'typingNames = true,',
    expect: 'U7',
  },
  {
    name: 'D-22: строка под «только чтение» по isRoomLike',
    file: SHELL,
    from: 'typingLine(typingEntries(c.id), typingWithNames(c.kind))',
    to: 'typingLine(typingEntries(c.id), isRoomLike(c.kind))',
    expect: 'U7',
  },
  {
    name: 'D-22: ChatShell не передаёт typingNames',
    file: SHELL,
    from: '            typingNames={typingWithNames(conversation.kind)}\n',
    to: '',
    expect: 'U7',
  },
  {
    name: 'ws_lost не разбирается',
    file: RT,
    from: "if (r.type === 'ws_lost') return { type: 'ws_lost' };",
    to: '',
    expect: 'T3',
  },
  {
    name: 'пометки перечитываются на кадр набора',
    file: NOTICE,
    from: 'if (!relevant) return;',
    to: "if (f.type === 'im_state_changed' && f.scope !== 'mention_notice') return;",
    expect: 'T4',
  },
  {
    name: 'список бесед перечитывается на кадр набора',
    file: CONVS,
    from: "if (frame.type !== 'im_state_changed') return;",
    to: "if (frame.type !== 'im_state_changed') {\n    scheduleRefresh();\n    return;\n  }",
    expect: 'T4',
  },
  {
    name: 'без TTL',
    file: TYPING,
    from: 'setTimeout(() => remove(conversationId, userId), TYPING_TTL_MS),',
    to: '0 as never,',
    expect: 'T5',
  },
  {
    name: 'TTL 5 с вместо 6',
    file: TYPING,
    from: 'export const TYPING_TTL_MS = 6000;',
    to: 'export const TYPING_TTL_MS = 5000;',
    expect: 'T5',
  },
  {
    name: 'повтор переставляет в конец',
    file: TYPING,
    from: 'i < 0 ? [...list, entry] : list.map((e, n) => (n === i ? entry : e))',
    to: '[...list.filter((e) => e.userId !== userId), entry]',
    expect: 'T5',
  },
  {
    name: 'набор переживает обрыв',
    file: TYPING,
    from: "if (frame.type === 'ws_lost') clearAll();",
    to: '',
    expect: 'T6',
  },
  {
    name: 'набор переживает смену пользователя',
    file: TYPING,
    from: 'registerUserScopedReset(clearAll);',
    to: '',
    expect: 'T6',
  },
  {
    name: 'без повтора typing по таймеру',
    file: SENDER,
    from: 'c.timer = undefined;\n      evaluate(id, c);',
    to: "c.timer = undefined;\n      if (desired(c, Date.now()) === 'stop') evaluate(id, c);",
    expect: 'S1',
  },
  {
    name: 'каждый ввод шлёт запрос',
    file: SENDER,
    from: 'if (repeat && now - c.wantAt < TYPING_REPEAT_MS) {',
    to: 'if (false) {',
    expect: 'S1',
  },
  {
    name: 'без очереди',
    file: SENDER,
    from: 'if (c.busy) c.queued = true;\n  else void send(id, c);',
    to: 'void post(id, c.want);',
    expect: 'S3',
  },
  {
    name: 'pagehide идёт через очередь',
    file: SENDER,
    from: "window.addEventListener('pagehide', stopNow);",
    to: "window.addEventListener('pagehide', stopAllTyping);",
    expect: 'S4',
  },
  {
    name: 'скрытие вкладки не останавливает',
    file: SENDER,
    from: 'if (hidden()) stopAllTyping();',
    to: '',
    expect: 'S4',
  },
  {
    name: 'повторы из скрытой вкладки',
    file: SENDER,
    from: "if (repeat && state !== 'stop' && hidden()) return;",
    to: '',
    expect: 'S5',
  },
  {
    name: 'таймеры переживают смену пользователя',
    file: SENDER,
    from: 'registerUserScopedReset(reset);',
    to: '',
    expect: 'S5',
  },
  {
    name: 'без keepalive',
    file: CLIENT,
    from: "...(name === 'im_typing' ? { keepalive: true } : {}),",
    to: '',
    expect: 'S6',
  },
  {
    name: 'строка набора появляется только с текстом',
    file: COMPOSER,
    from: '<div class="typing">',
    to: '{#if typing}<div class="typing">',
    expect: 'U1',
  },
  {
    name: 'подсказка стоит перед счётчиком',
    file: COMPOSER,
    edits: [
      ['      <span class="hint" class:accent>{hint}</span>\n', ''],
      [
        '      {#if counter}',
        '      <span class="hint" class:accent>{hint}</span>\n      {#if counter}',
      ],
    ],
    expect: 'U1',
  },
  {
    name: 'точки не слушают reduced motion',
    file: TLINE,
    from: 'animation: none;',
    to: '',
    expect: 'U2',
  },
  {
    name: 'строка набора объявляется читалкой',
    file: TLINE,
    from: '<span class="typing-line">',
    to: '<span class="typing-line" aria-live="polite">',
    expect: 'U2',
  },
  {
    name: 'черновик важнее набора',
    file: ROW,
    from: '{#if typing}',
    to: '{#if typing && !preview.draft}',
    expect: 'U3',
  },
  {
    name: 'подпись без присутствия',
    file: ROW,
    from: 'everyone || presenceTail ?',
    to: 'everyone ?',
    expect: 'U3',
  },
  {
    name: 'открытая панель молчит после возврата окна',
    file: SENDER,
    from: "window.addEventListener('focus', resumeTyping);",
    to: '',
    expect: 'S4',
  },
  {
    name: 'сигнал набора до гарда смены режима',
    file: COMPOSER,
    edits: [
      ['    typingInput(conversationId, liveLen > 0);\n', ''],
      [
        '    if (editing !== wasEditing) return;\n',
        '    typingInput(conversationId, liveLen > 0);\n    if (editing !== wasEditing) return;\n',
      ],
    ],
    expect: 'U5',
  },
  {
    name: 'уход из беседы не гасит сигнал',
    file: COMPOSER,
    from: '      typingStop(ownConversation);\n      stop();',
    to: '      stop();',
    expect: 'U5',
  },
  {
    name: 'клик вне панели закрывает её молча',
    file: COMPOSER,
    from: "if (t?.closest('[data-emoji-pop], [data-emoji-btn]')) return;\n    setEmojiOpen(false);",
    to: "if (t?.closest('[data-emoji-pop], [data-emoji-btn]')) return;\n    emojiOpen = false;",
    expect: 'U5',
  },
  {
    name: 'правый клик сигналит о стикере',
    file: CTX,
    from: '{#if reactable && fullEmoji}',
    to: '{#if reactable}',
    expect: 'U6',
  },
  {
    name: 'облачко реакций сигналит само при монтировании',
    file: POP,
    from: 'const GAP = 6;',
    to: "const GAP = 6;\n  onMount(() => stickerOpen(1, 'reaction', true));",
    expect: 'U6',
  },
  {
    name: 'облачко «☺+» без сигнала',
    file: GROUP,
    from: '<span hidden use:holdReactionSignal={popMsg.conversationId}></span>',
    to: '',
    expect: 'U6',
  },
  {
    name: 'строка есть и в архивной комнате',
    file: SHELL,
    from: "reason === 'archived' || ",
    to: '',
    expect: 'U4',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
