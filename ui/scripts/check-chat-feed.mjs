#!/usr/bin/env node
// [check-chat-feed] Гейт политики ленты чата (Phase 48, план 14, CHT-08, D-06).
//
// Поведение (стенд _rune-harness, настоящие packages/chat/src/policies/{feed,dates}.ts,
// данные — fixtures/chat-feed/cases.json, имена вымышленные, время локальное):
//   [F1] buildFeed: группы автора (пауза ≤ 5 минут, тот же день), разделители дня,
//        системная строка по центру разрывает группу, подпись автора только в комнате у чужих;
//   [N1] placeNewDivider: «Новые сообщения» перед первым непрочитанным ЧУЖИМ текстовым,
//        группа режется надвое; firstUnreadSeq согласован;
//   [N2] repositionNewDivider: возврат во вкладку переставляет разделитель, склеивая группы;
//   [T1] ownTick: ✓/✓✓ только у своих в диалоге;
//   [S1] anchorScrollTop: вставка сверху сдвигает ТЕКУЩУЮ позицию на сдвиг якоря (план 22, WR-15);
//   [S2] isNearBottom: допуск 40 px от низа;
//   [S3] tailAction: подгруженная страница ленту вниз не тянет (CR-06);
//   [S4] shouldStickOnMediaLoad: после загрузки картинки тянем вниз, только если лента была
//        у низа, позиция задана, хвост в окне и нет подгрузки страницы (G-4, план 49-18);
//   [S5] проводка в Feed.svelte (текстовый гейт): слушатели load/error в фазе перехвата на
//        контейнере ленты и вызов shouldStickOnMediaLoad. Проверяется проводка, а не живая
//        прокрутка (её закрывает UAT-план 49-23);
//   [F2] ключи ленты уникальны и при переводе часов сервера назад (WR-17).
// Ограничение: чистые функции, не рендер (вид ленты проверяется в приложении).
//
// Usage: node scripts/check-chat-feed.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, PKGS, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-feed]';
const POL = path.join(PKGS, 'chat/src/policies');
const REL_F = '../../packages/chat/src/policies/feed.ts';
const REL_D = '../../packages/chat/src/policies/dates.ts';
const REL_FEED = '../../packages/chat/src/components/Feed.svelte';
const REL_S = '../../packages/chat/src/policies/scroll.ts';
const sec = (a) =>
  Math.floor(new Date(a[0], a[1] - 1, a[2], a[3] ?? 0, a[4] ?? 0, a[5] ?? 0).getTime() / 1000);

function toMsgs(fx, rows) {
  return rows.map(([id, author, kind, t]) => ({
    id,
    conversationId: 1,
    seq: id,
    rev: 0,
    kind,
    authorUserId: author,
    clientMsgId: null,
    isOwn: author === fx.me,
    bodyJson: '',
    bodyText: 'x',
    createdAtUtc: sec(t),
    authorFullName: author === 2 ? 'Петров П.П.' : null,
  }));
}

function shape(items) {
  return items.map((it) => {
    if (it.type === 'group') return `grp:${it.firstId}-${it.lastId}`;
    return it.type === 'day' ? `day:${it.dayKey}` : it.key;
  });
}

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const feed = await import(pathToFileURL(path.join(POL, 'feed.ts')).href);
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-feed/cases.json'), 'utf8'),
  );
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const build = (c) =>
    feed.buildFeed(toMsgs(fx, c.msgs), {
      meId: fx.me,
      nowSec: sec([2026, 12, 8, 12]),
      kind: c.kind,
    });

  for (const c of fx.feed) {
    const items = build(c);
    eq('F1', c.name, shape(items), c.want);
    eq('F2', `${c.name} (ключи)`, new Set(items.map((i) => i.key)).size, items.length);
    if (c.showAuthor)
      eq(
        'F1',
        `${c.name} (подпись)`,
        items.filter((i) => i.type === 'group').map((g) => g.showAuthor),
        c.showAuthor,
      );
  }
  for (const c of fx.divider) {
    const items = build(c);
    eq('N1', c.name, shape(feed.placeNewDivider(items, c.lastRead)), c.want);
    eq('N1', `${c.name} (firstUnreadSeq)`, feed.firstUnreadSeq(items, c.lastRead), c.firstUnread);
  }
  for (const c of fx.reposition) {
    const placed = feed.placeNewDivider(build(c), c.from);
    eq('N2', c.name, shape(feed.repositionNewDivider(placed, c.to)), c.want);
  }
  for (const c of fx.tick) {
    const msg = { seq: c.msg.seq, isOwn: c.msg.own, kind: c.msg.kind };
    eq('T1', c.name, feed.ownTick(msg, c.conv), c.want);
  }
  const scroll = await import(pathToFileURL(path.join(POL, 'scroll.ts')).href);
  for (const c of fx.scroll.anchor) {
    const [prevOffset, newOffset, scrollTop] = c.in;
    eq('S1', c.name, scroll.anchorScrollTop({ prevOffset, newOffset, scrollTop }), c.want);
  }
  for (const c of fx.scroll.nearBottom) {
    const [scrollHeight, scrollTop, clientHeight] = c.m;
    eq('S2', c.name, scroll.isNearBottom({ scrollHeight, scrollTop, clientHeight }), c.want);
  }
  for (const c of fx.scroll.tail) {
    const [grew, ownTail, sentNow, fromPage, nearBottom, hasNewer] = c.in;
    eq(
      'S3',
      c.name,
      scroll.tailAction({ grew, ownTail, sentNow, fromPage, nearBottom, hasNewer }),
      c.want,
    );
  }
  for (let bits = 0; bits < 16; bits++) {
    const c = {
      positioned: !!(bits & 1),
      nearBottom: !!(bits & 2),
      hasNewer: !!(bits & 4),
      paging: !!(bits & 8),
    };
    const want = c.positioned && c.nearBottom && !c.hasNewer && !c.paging;
    eq('S4', `media ${JSON.stringify(c)}`, scroll.shouldStickOnMediaLoad(c), want);
  }
  // [S5] проводка в Feed.svelte (текст без комментариев; мутант подменяется через overrides).
  const feedPath = path.join(PKGS, 'chat/src/components/Feed.svelte');
  let feedSrc = fs.readFileSync(feedPath, 'utf8');
  for (const [from, to] of overrides[path.join(UI, 'src', REL_FEED)] ?? []) {
    if (feedSrc.split(from).length - 1 !== 1) bad.push(`[CRASH] якорь S5 не уникален: ${from}`);
    feedSrc = feedSrc.replace(from, to);
  }
  const code = feedSrc
    .split('\n')
    .filter((l) => !/^\s*\/\//.test(l))
    .join('\n');
  const count = (re) => (code.match(re) ?? []).length;
  eq('S5', 'вызов shouldStickOnMediaLoad(', count(/shouldStickOnMediaLoad\(/g), 1);
  eq(
    'S5',
    'импорт shouldStickOnMediaLoad',
    /import\s*\{[^}]*shouldStickOnMediaLoad[^}]*\}\s*from '..\/policies\/scroll'/.test(code),
    true,
  );
  for (const ev of ['load', 'error']) {
    eq(
      'S5',
      `add ${ev} в перехвате`,
      count(new RegExp(`addEventListener\\('${ev}', onMediaSettled, true\\)`, 'g')),
      1,
    );
    eq(
      'S5',
      `remove ${ev} в перехвате`,
      count(new RegExp(`removeEventListener\\('${ev}', onMediaSettled, true\\)`, 'g')),
      1,
    );
  }
  eq('S2', 'константа допуска', scroll.NEAR_BOTTOM_PX, 40);
  return bad;
}

const MUTANTS = [
  {
    name: 'картинка: nearBottom не учитывается',
    file: REL_S,
    from: 'if (!c.nearBottom) return false;',
    to: '',
    expect: 'S4',
  },
  {
    name: 'картинка: hasNewer не учитывается',
    file: REL_S,
    from: 'if (c.hasNewer) return false;',
    to: '',
    expect: 'S4',
  },
  {
    name: 'картинка: paging не учитывается',
    file: REL_S,
    from: 'if (c.paging) return false;',
    to: '',
    expect: 'S4',
  },
  {
    name: 'Feed: нет вызова shouldStickOnMediaLoad',
    file: REL_FEED,
    from: 'shouldStickOnMediaLoad({',
    to: 'Boolean({',
    expect: 'S5',
  },
  {
    name: 'Feed: слушатель load без перехвата',
    file: REL_FEED,
    from: "listEl.addEventListener('load', onMediaSettled, true);",
    to: "listEl.addEventListener('load', onMediaSettled);",
    expect: 'S5',
  },
  {
    name: 'якорь: знак прироста',
    file: REL_S,
    from: 'return a.scrollTop + (a.newOffset - a.prevOffset);',
    to: 'return a.scrollTop - (a.newOffset - a.prevOffset);',
    expect: 'S1',
  },
  {
    name: 'подгруженная страница тянет вниз (CR-06)',
    file: REL_S,
    from: 'if (c.grew === 0 || c.fromPage)',
    to: 'if (c.grew === 0)',
    expect: 'S3',
  },
  {
    name: 'новое сообщение при прокрутке вверх тянет вниз',
    file: REL_S,
    from: '(c.nearBottom && !c.hasNewer)',
    to: '!c.hasNewer',
    expect: 'S3',
  },
  {
    name: 'ключ дня без id (WR-17)',
    file: REL_F,
    from: '`day:${dayKey(m.createdAtUtc)}:${m.id}`',
    to: '`day:${dayKey(m.createdAtUtc)}`',
    expect: 'F2',
  },
  {
    name: 'допуск у низа 40 -> 4',
    file: REL_S,
    from: 'export const NEAR_BOTTOM_PX = 40;',
    to: 'export const NEAR_BOTTOM_PX = 4;',
    expect: 'S2',
  },
  {
    name: 'у низа: строгое сравнение',
    file: REL_S,
    from: '- m.clientHeight <= tolerancePx;',
    to: '- m.clientHeight < tolerancePx;',
    expect: 'S2',
  },
  {
    name: 'порог группы 300 -> 301',
    file: REL_D,
    from: 'return nextSec - prevSec <= 300;',
    to: 'return nextSec - prevSec <= 301;',
    expect: 'F1',
  },
  {
    name: 'системная строка не разрывает группу',
    file: REL_F,
    from: "out.push({ type: 'system', key: `sys:${m.id}`, message: m });\n      cur = null;",
    to: "out.push({ type: 'system', key: `sys:${m.id}`, message: m });",
    expect: 'F1',
  },
  {
    name: 'разделитель перед своим сообщением',
    file: REL_F,
    from: "return m.seq > lastReadSeq && m.kind === 'text' && !m.isOwn;",
    to: "return m.seq > lastReadSeq && m.kind === 'text';",
    expect: 'N1',
  },
  {
    name: 'разделитель не режет группу',
    file: REL_F,
    from: 'if (at === 0) {',
    to: 'if (true) {',
    expect: 'N1',
  },
  {
    name: 'возврат не склеивает разрезанные группы',
    file: REL_F,
    from: "if (it.type === 'group' && it.continued && last && last.type === 'group') {",
    to: 'if (false) {',
    expect: 'N2',
  },
  {
    name: 'неверный знак ✓✓',
    file: REL_F,
    from: "return msg.seq <= (conv.peerLastReadSeq ?? 0) ? 'read' : 'sent';",
    to: "return msg.seq >= (conv.peerLastReadSeq ?? 0) ? 'read' : 'sent';",
    expect: 'T1',
  },
  {
    name: '✓✓ в комнате',
    file: REL_F,
    from: "conv.kind !== 'dialog' ||",
    to: '',
    expect: 'T1',
  },
  {
    name: 'нет подписи автора у своих',
    file: REL_F,
    from: 'showAuthor: true,',
    to: 'showAuthor: !m.isOwn,',
    expect: 'F1',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
