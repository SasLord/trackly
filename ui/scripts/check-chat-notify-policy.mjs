#!/usr/bin/env node
// [check-chat-notify-policy] Гейт политики уведомлений (Phase 51, план 04; D-05/06/09/10/11/17/23/25/27/31).
//
// Поведение (стенд _rune-harness, настоящие packages/chat/src/policies/notify*.ts,
// данные — fixtures/chat-notify/cases.json, ФИО вымышленные):
//   [P1] свои сообщения и реакции — не повод; [P2] «Показывать уведомления» выключено — не пробивает
//        ничто (включая упоминание, добавление, реакцию); [P3] важные поводы пробивают заглушение,
//        обычное — нет; [P4] реакция: не в заглушённой, не при выключенной настройке, без звука;
//   [P5] открытая и в фокусе беседа; [P6] канал; [P7] липкость; [P8] вид звука;
//   [P9] nextSound: интервал 3 с, «зовут» не гасится ранним обычным; [P10] unreadConvCount (D-23, D-31);
//   [P11] rowBadges; [P12] догонка; [P13] cardModel (склонения, «Файл: …», усечение);
//   [P14] stackView/foldBurst/summarize; [P15] systemText; [P16] модули без DOM и рун;
//   [P17] lifeMs (kind x mode); [P18] createCountdown (пауза, двойная пауза, остаток);
//   [P19] девять выключателей поводов: включён и выключен, с заглушением и без; чужой повод не
//        меняется (Фаза 57, D-16/D-18); [P20] поводы заявок: открытая заявка, липкость, звук, сводка;
//   [P21] notifyPrefsFrom: каждая настройка попадает ровно в своё поле;
//   [P22] карточки заявок: складывание (DSN-11), обрезка, один вид с чатом (UI-SPEC §9);
//        тексты §9.1, §9.4, §9.5 - в фикстуре (P12, P13, P15).
// Мутации: удаление (R-ENABLED, R-MUTE, R-OPEN, B-OPEN), ПЕРЕСТАНОВКА (R-ENABLED после ветки реакции).
// Ограничение: чистая политика; вид карточек и звук проверяются в приложении.
//
// Usage: node scripts/check-chat-notify-policy.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, PKGS, SRC, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-notify-policy]';
const POL = path.join(PKGS, 'chat/src/policies/notifyPolicy.ts');
const REL = '../../packages/chat/src/policies/notifyPolicy.ts';
const BADGE = path.join(PKGS, 'chat/src/policies/notifyBadge.ts');
const RELB = '../../packages/chat/src/policies/notifyBadge.ts';
const CARDS = path.join(PKGS, 'chat/src/policies/notifyCards.ts');
const RELC = '../../packages/chat/src/policies/notifyCards.ts';
const PREFS = path.join(PKGS, 'chat/src/policies/notifyPrefs.ts');
const RELP = '../../packages/chat/src/policies/notifyPrefs.ts';
const CARD_VIEW = path.join(PKGS, 'chat/src/components/NotifyCard.svelte');
const LIFE = path.join(PKGS, 'chat/src/policies/notifyLife.ts');
const RELL = '../../packages/chat/src/policies/notifyLife.ts';

const conv = ([id, muted, unreadCount, unreadMentionCount, unreadReactionCount]) => ({
  id,
  muted,
  unreadCount,
  unreadMentionCount,
  unreadReactionCount,
});

/** Настройки случая поверх базовых; группы сливаются по полям. */
function withPrefs(base, over = {}) {
  return {
    ...base,
    ...over,
    chat: { ...base.chat, ...over.chat },
    requests: { ...base.requests, ...over.requests },
  };
}

// Повод, его выключатель и ответ политики: [включён, выключен, включён + заглушено, выключен +
// заглушено]. '-' - молчит, 'plain' - упоминание показано как обычное сообщение.
const TALK = [
  ['messages', { event: 'message' }, ['normal', '-', '-', '-']],
  [
    'mentions',
    { event: 'message', attention: 'mention' },
    ['attention', 'plain', 'attention', '-'],
  ],
  ['mentions', { event: 'message', attention: 'reply' }, ['attention', 'plain', 'attention', '-']],
  ['mentions', { event: 'message', attention: 'all' }, ['attention', 'plain', 'attention', '-']],
  [
    'mentions',
    { event: 'edit_mention', attention: 'mention' },
    ['attention', 'plain', 'attention', '-'],
  ],
  ['reactions', { event: 'reaction' }, ['reaction', '-', '-', '-']],
];
const REASONS = [
  ...TALK.map((r) => ['chat', ...r]),
  ...TALK.map((r) => ['requests', ...r]),
  ['requests', 'created', { event: 'request_new' }, ['normal', '-', 'normal', '-']],
  ['requests', 'status', { event: 'request_status' }, ['normal', '-', '-', '-']],
  ['requests', 'other', { event: 'request_event' }, ['normal', '-', '-', '-']],
];
const SWITCHES = 9;

function checkReasons(decide, fx, eq) {
  const ask = (group, input, over) => {
    const scope = group === 'chat' ? 'chat' : 'request';
    return decide({ ...fx.baseInput, scope, ...input, prefs: withPrefs(fx.basePrefs, over) });
  };
  const view = (d) =>
    !d.show ? '-' : d.demoted ? `plain${d.priority === 'normal' ? '' : '!'}` : d.priority;
  const switches = [...new Set(REASONS.map(([g, k]) => `${g}.${k}`))];
  eq('P19', 'выключателей', switches.length, SWITCHES);
  for (const [group, key, input, want] of REASONS) {
    const name = `${group}.${key} ${input.event} ${input.attention ?? ''}`;
    const off = { [group]: { [key]: false } };
    const muted = { ...input, convMuted: true };
    const got = [
      ask(group, input),
      ask(group, input, off),
      ask(group, muted),
      ask(group, muted, off),
    ].map(view);
    eq('P19', name, got, want);
    for (const other of switches) {
      if (other === `${group}.${key}`) continue;
      const [g, k] = other.split('.');
      const o = { [g]: { [k]: false } };
      eq('P19', `${name}, выключено ${other}`, view(ask(group, input, o)), want[0]);
    }
  }
  const allOff = Object.fromEntries(
    ['chat', 'requests'].map((g) => [
      g,
      Object.fromEntries(Object.keys(fx.basePrefs[g]).map((k) => [k, false])),
    ]),
  );
  for (const [group, , input] of REASONS)
    eq('P19', `всё выключено: ${group} ${input.event}`, view(ask(group, input, allOff)), '-');
  const added = { event: 'added', attention: 'added' };
  eq('P19', '«добавили» выключателя не имеет', view(ask('chat', added, allOff)), 'attention');

  // Пониженное упоминание: звук и срок обычного сообщения, в догонке - в сводку.
  const plain = { event: 'message', attention: 'mention' };
  const noMentions = { requests: { mentions: false } };
  const p = ask('requests', plain, noMentions);
  eq('P20', 'упоминание как обычное', [p.sound, p.sticky], ['normal', false]);
  const c = ask('requests', { ...plain, catchingUp: true }, noMentions);
  eq('P20', 'и в догонке', [c.show, c.summarize, c.demoted], [false, true, true]);
  for (const event of ['request_new', 'request_status', 'request_event']) {
    const d = ask('requests', { event });
    eq('P20', `${event}: звук и срок`, [d.sound, d.sticky, d.channel], ['normal', false, 'toast']);
    const s = ask('requests', { event }, { mode: 'sticky' });
    eq('P20', `${event}: до закрытия`, s.sticky, true);
    const open = ask('requests', { event, convOpenAndFocused: true });
    eq('P20', `${event}: заявка открыта`, open.show, event === 'request_new');
    const sum = ask('requests', { event, catchingUp: true });
    eq('P20', `${event}: догонка`, [sum.show, sum.summarize], [false, true]);
    eq('P20', `${event}: своё`, ask('requests', { event, isOwn: true }).show, false);
    eq(
      'P20',
      `${event}: общий выключатель`,
      ask('requests', { event }, { enabled: false }).show,
      false,
    );
  }
}

const PREF_PATHS = {
  notifEnabled: 'enabled',
  notifSound: 'sound',
  notifChatMessages: 'chat.messages',
  notifChatMentions: 'chat.mentions',
  notifChatReactions: 'chat.reactions',
  notifReqMessages: 'requests.messages',
  notifReqMentions: 'requests.mentions',
  notifReqReactions: 'requests.reactions',
  notifReqNew: 'requests.created',
  notifReqStatus: 'requests.status',
  notifReqOther: 'requests.other',
};

function checkPrefsMap(from, eq) {
  const flat = (p) => {
    const { chat, requests, ...rest } = p;
    const out = { ...rest };
    for (const [k, v] of Object.entries(chat)) out[`chat.${k}`] = v;
    for (const [k, v] of Object.entries(requests)) out[`requests.${k}`] = v;
    return out;
  };
  const on = Object.fromEntries(Object.keys(PREF_PATHS).map((k) => [k, true]));
  // Прежнее общее поле выключено: оно ни на что не влияет.
  const base = { ...on, notifReactions: false, notifKind: 'own', notifMode: 'timed' };
  const all = flat(from(base));
  const wantPaths = [...Object.values(PREF_PATHS), 'kind', 'mode'].sort();
  eq('P21', 'поля', Object.keys(all).sort(), wantPaths);
  eq('P21', 'вид и срок', [all.kind, all.mode], ['own', 'timed']);
  for (const [field, want] of Object.entries(PREF_PATHS)) {
    const got = flat(from({ ...base, [field]: false }));
    const off = Object.keys(got).filter((k) => got[k] === false);
    eq('P21', field, off, [want]);
  }
}

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const pol = await import(pathToFileURL(POL).href);
  const badge = await import(pathToFileURL(BADGE).href);
  const cards = await import(pathToFileURL(CARDS).href);
  const life = await import(pathToFileURL(LIFE).href);
  const prefs = await import(pathToFileURL(PREFS).href);
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-notify/cases.json'), 'utf8'),
  );
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const sub = (got, want) => Object.fromEntries(Object.keys(want).map((k) => [k, got[k]]));

  for (const c of fx.decide) {
    const input = { ...fx.baseInput, ...c.in, prefs: withPrefs(fx.basePrefs, c.prefs) };
    eq(c.code, c.name, sub(pol.decideNotify(input), c.want), c.want);
  }
  checkReasons(pol.decideNotify, fx, eq);
  checkPrefsMap(prefs.notifyPrefsFrom, eq);
  for (const c of fx.sound) {
    const r = pol.nextSound({ lastNormalAt: c.state[0], lastCallAt: c.state[1] }, c.want, c.now);
    eq('P9', c.name, r.play, c.play);
  }
  {
    // «Зовут» и обычный подряд: второй обычный гасится, состояние ведётся.
    let s = { lastNormalAt: null, lastCallAt: null };
    const a = pol.nextSound(s, 'call', 1000);
    const b = pol.nextSound(a.state, 'normal', 1500);
    const c2 = pol.nextSound(b.state, 'call', 5000);
    eq('P9', 'цепочка', [a.play, b.play, c2.play], [true, false, true]);
  }
  for (const c of fx.unread)
    eq('P10', c.name, badge.unreadConvCount(c.convs.map(conv), c.open), c.want);
  for (const c of fx.badges) eq('P11', c.name, badge.rowBadges(conv(c.conv)), c.want);
  for (const c of fx.summarize)
    eq(
      'P12',
      c.name,
      cards.summarize(
        c.events.map(([convId, muted, kind]) => ({ convId, muted, kind })),
        c.requests,
      ),
      c.want,
    );
  const item = (o) => ({
    key: 'k',
    kind: 'message',
    convId: 1,
    convKind: 'room',
    convTitle: 'Комната',
    authorName: 'Иванов И.И.',
    text: '',
    count: 1,
    createdAt: 0,
    ...o,
  });
  for (const c of fx.cards) eq('P13', c.name, sub(cards.cardModel(item(c.item)), c.want), c.want);
  eq('P13', 'усечение', [...cards.cardModel(item({ text: 'я'.repeat(200) })).text].length, 161);
  for (const c of fx.system) eq('P15', c.name, cards.systemText(item(c.item)), c.want);

  const five = [1, 2, 3, 4].map((n) => item({ key: `k${n}`, convId: n, text: 'т' }));
  const sv = cards.stackView(five);
  eq(
    'P14',
    'стопка',
    [sv.visible.map((i) => i.key), sv.moreCount, sv.moreLabel],
    [['k2', 'k3', 'k4'], 1, 'Ещё 1 уведомление'],
  );
  eq(
    'P14',
    'плашка 5',
    cards.stackView(Array.from({ length: 8 }, (_, n) => item({ key: `x${n}` }))).moreLabel,
    'Ещё 5 уведомлений',
  );
  eq(
    'P14',
    'плашка 2',
    cards.stackView(Array.from({ length: 5 }, (_, n) => item({ key: `x${n}` }))).moreLabel,
    'Ещё 2 уведомления',
  );
  const f1 = cards.foldBurst([item({ key: 'a', text: 'раз' })], item({ key: 'b', text: 'два' }));
  eq('P14', 'свёртка обычных', [f1.length, f1[0].count, f1[0].text], [1, 2, 'два']);
  const f2 = cards.foldBurst([item({ key: 'a' })], item({ key: 'b', kind: 'mention' }));
  eq('P14', 'важное не сворачивается', f2.length, 2);
  const f3 = cards.foldBurst([item({ key: 'a', kind: 'mention' })], item({ key: 'b' }));
  eq('P14', 'после важного не сворачивается', f3.length, 2);
  const f4 = cards.foldBurst([item({ key: 'a' })], item({ key: 'b', convId: 2 }));
  eq('P14', 'другая беседа', f4.length, 2);

  // [P22] складывание карточек заявок (DSN-11).
  const onReq = (kind, id, o) =>
    item({ kind, convId: 0, convKind: 'dm', request: { id, type: 'Ремонт', tab: 'chat' }, ...o });
  const stackOf = (...list) => list.reduce((s, i) => cards.foldBurst(s, i), []);
  const brief = (s) => s.map((i) => `${i.key}x${i.count}`).join();
  const st = (key, id) => onReq('request_status', id, { key });
  const ev = (key, id) => onReq('request_event', id, { key });
  const ms = (key, id) => onReq('message', id, { key });
  eq('P22', 'новый статус вместо прежнего', brief(stackOf(st('a', 1), st('b', 1))), 'bx1');
  eq(
    'P22',
    'прежний статус найден не последним',
    brief(stackOf(st('a', 1), ms('m', 2), st('c', 2), st('b', 1))),
    'mx1,cx1,bx1',
  );
  eq('P22', 'события подряд', brief(stackOf(ev('a', 1), ev('b', 1), ev('c', 1))), 'ax3');
  eq('P22', 'события разных заявок', brief(stackOf(ev('a', 1), ev('b', 2))), 'ax1,bx1');
  eq('P22', 'события не подряд', brief(stackOf(ev('a', 1), ms('m', 1), ev('b', 1))), 'ax1,mx1,bx1');
  eq('P22', 'сообщения одной заявки', brief(stackOf(ms('a', 1), ms('b', 1))), 'ax2');
  eq('P22', 'сообщения разных заявок', brief(stackOf(ms('a', 1), ms('b', 2))), 'ax1,bx1');
  eq(
    'P22',
    'беседа и заявка',
    brief(stackOf(item({ key: 'a', convId: 0 }), ms('b', 1))),
    'ax1,bx1',
  );
  const news = ['a', 'b'].map((key) => onReq('request_new', 1, { key }));
  eq('P22', 'новые заявки не складываются', brief(stackOf(...news)), 'ax1,bx1');
  eq(
    'P22',
    'текст последнего события',
    stackOf(ev('a', 1), onReq('request_event', 1, { key: 'b', text: 'два' }))[0].text,
    'два',
  );
  // Обрезка: текст, метка статуса и строка «где» не длиннее 160 знаков; разметка - просто текст.
  const long = 'я'.repeat(200);
  const lc = cards.cardModel(onReq('request_status', 1, { text: long, eventText: long }));
  eq('P22', 'обрезка статуса', [[...lc.text].length, [...lc.label].length], [161, 161]);
  const ln = onReq('request_new', 1, {});
  ln.request.subject = long;
  eq('P22', 'обрезка предмета', [...cards.cardModel(ln).roomLine].length, 161);
  eq('P22', 'обрезка предмета в системном', cards.systemText(ln).body.length <= 180, true);
  const tag = '<img src=x onerror=alert(1)>';
  eq(
    'P22',
    'разметка как текст',
    cards.cardModel(onReq('request_event', 1, { text: tag })).text,
    tag,
  );
  // Карточка заявки - та же: своих веток, стилей и HTML в компоненте нет (D-17).
  const svelte = fs.readFileSync(CARD_VIEW, 'utf8');
  if (/\{@html|innerHTML/.test(svelte)) bad.push('[P22] HTML в NotifyCard');
  if (/item\.request\b/.test(svelte)) bad.push('[P22] отдельный вид карточки заявки в NotifyCard');

  // [P17] время жизни карточки: kind x mode.
  for (const c of fx.life) eq('P17', c.name, life.lifeMs({ kind: c.kind }, c.mode), c.want);
  // [P18] обратный отсчёт с паузой.
  {
    let t = 0;
    const cd = life.createCountdown({ ms: 6000, now: () => t });
    cd.start();
    t = 2000;
    cd.pause();
    t = 12000; // 10 с на паузе
    eq('P18', 'пауза не сжигает остаток', cd.remaining(), 4000);
    cd.pause(); // двойная пауза безопасна
    t = 13000;
    eq('P18', 'двойная пауза', [cd.remaining(), cd.expired()], [4000, false]);
    cd.resume();
    t = 15000;
    eq('P18', 'остаток после resume', cd.remaining(), 2000);
    t = 17000;
    eq('P18', 'доживает остаток', [cd.remaining(), cd.expired()], [0, true]);
    t = 99000;
    eq('P18', 'остаток не отрицателен', cd.remaining(), 0);
    const inf = life.createCountdown({ ms: null, now: () => t });
    inf.start();
    t = 999999;
    eq('P18', 'без срока', [inf.remaining(), inf.expired()], [null, false]);
  }

  for (const f of [POL, BADGE, CARDS, LIFE, PREFS]) {
    const src = fs.readFileSync(f, 'utf8');
    if (/\b(document|window)\b|\$state|\$derived|\$effect/.test(src))
      bad.push(`[P16] DOM или руны в ${path.basename(f)}`);
  }
  // Якоря мутаций уникальны (иначе замена снимет гейт у соседнего правила).
  for (const [file, edits] of Object.entries(overrides)) {
    const src = fs.readFileSync(path.resolve(SRC, path.relative(SRC, file)), 'utf8');
    for (const [from] of edits) {
      const n = src.split(from).length - 1;
      if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз: ${from}`);
    }
  }
  return bad;
}

const ENABLED = '  // [R-ENABLED]\n  if (!i.prefs.enabled) return NONE;\n';

const MUTANTS = [
  { name: 'удалено R-ENABLED', file: REL, from: ENABLED, to: '', expect: 'P2' },
  {
    name: 'перестановка: R-ENABLED после ветки реакции',
    file: REL,
    edits: [
      [ENABLED, ''],
      ['  // [R-DEMOTE]', `${ENABLED}  // [R-DEMOTE]`],
    ],
    expect: 'P2',
  },
  {
    name: 'удалено R-MUTE',
    file: REL,
    from: '  if (i.convMuted && !important && !isNew) return NONE;\n',
    to: '',
    expect: 'P3',
  },
  { name: 'удалено R-OWN', file: REL, from: '  if (i.isOwn) return NONE;\n', to: '', expect: 'P1' },
  {
    name: 'удалено R-OPEN',
    file: REL,
    from: '  if (i.convOpenAndFocused && !isNew) return NONE;\n',
    to: '',
    expect: 'P5',
  },
  {
    name: 'удалено R-REACT-MUTED',
    file: REL,
    from: '    if (i.convMuted) return NONE;\n',
    to: '',
    expect: 'P4',
  },
  {
    name: 'удалено R-REACT-PREF',
    file: REL,
    from: '    if (!reasonsOf(i).reactions) return NONE;\n',
    to: '',
    expect: 'P4',
  },
  {
    name: 'реакция со звуком',
    file: REL,
    from: "      priority: 'reaction',\n      sticky: i.prefs.mode === 'sticky',\n      sound: 'none',",
    to: "      priority: 'reaction',\n      sticky: i.prefs.mode === 'sticky',\n      sound: 'normal',",
    expect: 'P4',
  },
  {
    name: 'догонка не сворачивает обычные',
    file: REL,
    from: '  if (i.catchingUp && !important) {',
    to: '  if (false) {',
    expect: 'P12',
  },
  {
    name: 'удалено R-REASON',
    file: REL,
    from: '  if (!reasonOn(i, important)) return NONE;\n',
    to: '',
    expect: 'P19',
  },
  {
    name: 'упоминания не понижаются (R-DEMOTE)',
    file: REL,
    from: 'const demoted = isMention(i) && !reasonsOf(i).mentions;',
    to: 'const demoted = false;',
    expect: 'P19',
  },
  {
    name: 'заявка берёт группу «Чат»',
    file: REL,
    from: "i.scope === 'request' ? i.prefs.requests : i.prefs.chat",
    to: 'i.prefs.chat',
    expect: 'P19',
  },
  {
    name: 'новая заявка заглушается (R-NEW)',
    file: REL,
    from: '!important && !isNew',
    to: '!important',
    expect: 'P19',
  },
  {
    name: 'новая заявка молчит при открытой заявке (R-NEW)',
    file: REL,
    from: 'i.convOpenAndFocused && !isNew',
    to: 'i.convOpenAndFocused',
    expect: 'P20',
  },
  {
    name: 'статус пробивает заглушение (R-REQ-PLAIN)',
    file: REL,
    from: 'if (isRequestEvent(i.event)) return false;',
    to: "if (i.event === 'request_status') return true;",
    expect: 'P19',
  },
  {
    name: 'статус по выключателю прочих событий',
    file: REL,
    from: 'return i.prefs.requests.status;',
    to: 'return i.prefs.requests.other;',
    expect: 'P19',
  },
  {
    name: 'реакции чата и заявок перепутаны при переводе',
    file: RELP,
    from: 'reactions: p.notifReqReactions',
    to: 'reactions: p.notifChatReactions',
    expect: 'P21',
  },
  {
    name: '«зовут» гасится ранним обычным',
    file: REL,
    from: '    if (within(state.lastCallAt)) return { play: false, state };\n    return { play: true, state: { ...state, lastCallAt: now } };',
    to: '    if (within(state.lastCallAt) || within(state.lastNormalAt)) return { play: false, state };\n    return { play: true, state: { ...state, lastCallAt: now } };',
    expect: 'P9',
  },
  {
    name: 'открытая беседа считается',
    file: RELB,
    from: '    if (c.id === openId) continue;\n',
    to: '',
    expect: 'P10',
  },
  {
    name: 'заглушённая считается без упоминания',
    file: RELB,
    from: '      if (c.unreadMentionCount > 0) n += 1;',
    to: '      if (c.unreadCount > 0) n += 1;',
    expect: 'P10',
  },
  {
    name: 'реакция не считается беседой',
    file: RELB,
    from: 'c.unreadCount > 0 || c.unreadReactionCount > 0',
    to: 'c.unreadCount > 0',
    expect: 'P10',
  },
  {
    name: 'сводка без «Пока не было связи»',
    file: RELC,
    from: "          title: 'Пока не было связи',\n          roomLine: '',\n          text: `${msgs(s.messages)} в",
    to: "          title: 'Связь',\n          roomLine: '',\n          text: `${msgs(s.messages)} в",
    expect: 'P13',
  },
  {
    name: 'важное сворачивается',
    file: RELC,
    from: 'folds(incoming.kind) && last.kind === incoming.kind &&',
    to: "incoming.kind !== 'reaction' &&",
    expect: 'P14',
  },
  {
    name: 'прежний статус остаётся',
    file: RELC,
    from: '    return [...rest, incoming];',
    to: '    return [...items, incoming];',
    expect: 'P22',
  },
  {
    name: 'статус снимает чужую заявку',
    file: RELC,
    from: "i.kind !== 'request_status' || !sameThread(i, incoming)",
    to: "i.kind !== 'request_status'",
    expect: 'P22',
  },
  {
    name: 'события заявки не складываются',
    file: RELC,
    from: "kind === 'message' || kind === 'request_event'",
    to: "kind === 'message'",
    expect: 'P22',
  },
  {
    name: 'сообщения складываются по номеру беседы, а не заявки',
    file: RELC,
    from: '  if (a.request || b.request) return a.request?.id === b.request?.id;\n',
    to: '',
    expect: 'P22',
  },
  {
    name: 'статус без текста события',
    file: RELC,
    from: "label: clip(it.eventText ?? '')",
    to: "label: ''",
    expect: 'P13',
  },
  {
    name: '«Прочитано» у новой заявки',
    file: RELC,
    from: "label: 'Новая заявка', canRead: false",
    to: "label: 'Новая заявка'",
    expect: 'P13',
  },
  {
    name: 'предмет у всех карточек заявки',
    file: RELC,
    from: "it.kind === 'request_new' ? r.subject?.trim() : ''",
    to: 'r.subject?.trim()',
    expect: 'P13',
  },
  {
    name: 'неизвестный автор без подписи',
    file: RELC,
    from: "it.request ? 'Участник' : ''",
    to: "''",
    expect: 'P13',
  },
  {
    name: 'заявки потеряны в сводке с беседами',
    file: RELC,
    from: ', новое в ${inRequests(requests)}`',
    to: '`',
    expect: 'P13',
  },
  {
    name: 'сводка с заявками ведёт в беседу',
    file: RELC,
    from: '    targetConvId: null,\n    requests: byId.size,',
    to: '    targetConvId: only,\n    requests: byId.size,',
    expect: 'P12',
  },
  {
    name: 'системный заголовок без номера заявки',
    file: RELC,
    from: '`${authorOf(it)} в заявке №${it.request.id}`',
    to: 'it.authorName',
    expect: 'P15',
  },
  {
    name: 'важные не висят до закрытия',
    file: RELL,
    from: '  if (HOLD_KINDS.includes(item.kind)) return null;\n',
    to: '',
    expect: 'P17',
  },
  {
    name: 'перестановка: пауза учитывает остаток после остановки',
    file: RELL,
    edits: [
      [
        '      left = rest();\n      running = false;\n',
        '      running = false;\n      left = rest();\n',
      ],
    ],
    expect: 'P18',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
