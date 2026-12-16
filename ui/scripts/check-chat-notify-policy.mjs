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
//   [P17] lifeMs (kind x mode); [P18] createCountdown (пауза, двойная пауза, остаток).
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
const LIFE = path.join(PKGS, 'chat/src/policies/notifyLife.ts');
const RELL = '../../packages/chat/src/policies/notifyLife.ts';

const conv = ([id, muted, unreadCount, unreadMentionCount, unreadReactionCount]) => ({
  id,
  muted,
  unreadCount,
  unreadMentionCount,
  unreadReactionCount,
});

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const pol = await import(pathToFileURL(POL).href);
  const badge = await import(pathToFileURL(BADGE).href);
  const cards = await import(pathToFileURL(CARDS).href);
  const life = await import(pathToFileURL(LIFE).href);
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
    const input = { ...fx.baseInput, ...c.in, prefs: { ...fx.basePrefs, ...(c.prefs ?? {}) } };
    eq(c.code, c.name, sub(pol.decideNotify(input), c.want), c.want);
  }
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
      cards.summarize(c.events.map(([convId, muted, kind]) => ({ convId, muted, kind }))),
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

  for (const f of [POL, BADGE, CARDS, LIFE]) {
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
      ['  const important = isImportant(i);\n', `${ENABLED}  const important = isImportant(i);\n`],
    ],
    expect: 'P2',
  },
  {
    name: 'удалено R-MUTE',
    file: REL,
    from: '  if (i.convMuted && !important) return NONE;\n',
    to: '',
    expect: 'P3',
  },
  { name: 'удалено R-OWN', file: REL, from: '  if (i.isOwn) return NONE;\n', to: '', expect: 'P1' },
  {
    name: 'удалено R-OPEN',
    file: REL,
    from: '  if (i.convOpenAndFocused) return NONE;\n',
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
    from: '    if (!i.prefs.reactions) return NONE;\n',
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
    from: "    last.kind === 'message' &&\n    incoming.kind === 'message' &&",
    to: "    incoming.kind !== 'reaction' &&",
    expect: 'P14',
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
