#!/usr/bin/env node
// [check-chat-feed] Гейт политики ленты чата (Phase 48, план 14, CHT-08, D-06).
//
// Поведение (стенд _rune-harness, настоящие packages/chat/src/policies/{feed,dates}.ts,
// данные — fixtures/chat-feed/cases.json, имена вымышленные, время локальное):
//   [F1] buildFeed: группы автора (пауза ≤ 5 минут, тот же день), разделители дня,
//        системная строка по центру и смена movedFromRequestId разрывают группу, подпись автора только в комнате у чужих;
//   [N1] placeNewDivider: «Новые сообщения» перед первым непрочитанным ЧУЖИМ текстовым,
//        группа режется надвое; firstUnreadSeq согласован;
//   [N2] repositionNewDivider: возврат во вкладку переставляет разделитель, склеивая группы;
//   [T1] ownTick: ✓/✓✓ только у своих в диалоге и заявке; в заявке ✓✓ даёт и readByOther;
//   [S1] anchorScrollTop: вставка сверху сдвигает ТЕКУЩУЮ позицию на сдвиг якоря (план 22, WR-15);
//   [S2] isNearBottom: допуск 40 px от низа;
//   [S3] tailAction: подгруженная страница ленту вниз не тянет (CR-06);
//   [S4] shouldStickOnMediaLoad: после загрузки картинки тянем вниз, только если лента была
//        у низа, позиция задана, хвост в окне и нет подгрузки страницы (G-4, план 49-18);
//   [S5] проводка в Feed.svelte (текстовый гейт): слушатели load/error в фазе перехвата на
//        контейнере ленты и вызов shouldStickOnMediaLoad. Проверяется проводка, а не живая
//        прокрутка (её закрывает UAT-план 49-23);
//   [R1] исчезновение строки (Фаза 52, D-10): removalAnchorSeq держит прокрутку за первое видимое
//        сообщение, только если оно пережило и стёртая строка была выше; nextFocusSeq: следующее,
//        иначе предыдущее, иначе null; buildFeed пересобирает группы, пустой разделитель дня
//        исчезает, новый на пустом месте не появляется; проводка в Feed.svelte (текстовый гейт);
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
  return rows.map(([id, author, kind, t, moved]) => ({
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
    ...(moved === undefined ? {} : { movedFromRequestId: moved }),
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
    if (c.moved)
      eq(
        'F1',
        `${c.name} (из заявки)`,
        items.filter((i) => i.type === 'group').map((g) => g.movedFromRequestId),
        c.moved,
      );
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
    const msg = {
      seq: c.msg.seq,
      isOwn: c.msg.own,
      kind: c.msg.kind,
      readByOther: c.msg.readByOther,
    };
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
  // [R1] исчезновение строки (Фаза 52, D-10).
  const P = [1, 2, 3, 4, 5, 6];
  eq(
    'R1',
    'выше видимой: держимся за первое видимое',
    scroll.removalAnchorSeq(P, [1, 3, 4, 5, 6], 4),
    4,
  );
  eq(
    'R1',
    'в видимой области: позиция не двигается',
    scroll.removalAnchorSeq(P, [1, 2, 3, 4, 6], 3),
    null,
  );
  eq(
    'R1',
    'ниже видимой: позиция не двигается',
    scroll.removalAnchorSeq(P, [1, 2, 3, 4, 5], 3),
    null,
  );
  eq('R1', 'исчезло само первое видимое', scroll.removalAnchorSeq(P, [1, 2, 3, 5, 6], 4), null);
  eq(
    'R1',
    'исчезло и первое видимое, и выше него',
    scroll.removalAnchorSeq(P, [1, 3, 5, 6], 4),
    null,
  );
  eq('R1', 'нет видимых', scroll.removalAnchorSeq(P, [1, 3, 4, 5, 6], null), null);
  eq('R1', 'исчезло несколько выше видимой', scroll.removalAnchorSeq(P, [3, 4, 5, 6], 5), 5);
  eq('R1', 'фокус: следующее сообщение', scroll.nextFocusSeq(P, [1, 2, 4, 5, 6], 3), 4);
  eq('R1', 'фокус: следующее пропускает тоже стёртое', scroll.nextFocusSeq(P, [1, 2, 6], 3), 6);
  eq('R1', 'фокус: нет следующего — предыдущее', scroll.nextFocusSeq(P, [1, 2, 3, 4, 5], 6), 5);
  eq('R1', 'фокус: единственная строка — лента', scroll.nextFocusSeq([7], [], 7), null);
  eq('R1', 'фокус: строки нет в старом списке', scroll.nextFocusSeq(P, P, 99), null);
  const rows = (list) => toMsgs(fx, list);
  const t0 = [2026, 12, 8, 10, 0];
  const t1 = [2026, 12, 8, 10, 1];
  const t2 = [2026, 12, 8, 10, 2];
  const base = [
    [1, fx.me, 'text', t0],
    [2, 2, 'text', t1],
    [3, fx.me, 'text', t2],
  ];
  const mk = (list) =>
    feed.buildFeed(rows(list), { meId: fx.me, nowSec: sec([2026, 12, 8, 12]), kind: 'dialog' });
  const withoutId = (id) => base.filter((r) => r[0] !== id);
  eq('R1', 'группы: до удаления три группы', mk(base).filter((i) => i.type === 'group').length, 3);
  const merged = mk(withoutId(2)).filter((i) => i.type === 'group');
  eq('R1', 'группы: соседи одного автора склеиваются', merged.length, 1);
  eq('R1', 'группы: в склейке оба сообщения', [merged[0].firstId, merged[0].lastId], [1, 3]);
  const twoDays = [
    [1, fx.me, 'text', [2026, 12, 7, 10, 0]],
    [2, 2, 'text', t0],
  ];
  const daysOf = (list) => mk(list).filter((i) => i.type === 'day').length;
  eq('R1', 'разделитель дня: два дня', daysOf(twoDays), 2);
  eq('R1', 'разделитель дня: пустой день исчезает', daysOf(twoDays.filter((r) => r[0] !== 2)), 1);
  eq('R1', 'разделитель дня: пустая лента без разделителей', mk([]).length, 0);
  eq(
    'R1',
    'последняя группа дня удалена: лента кончается предыдущей группой',
    shape(mk(withoutId(3))).filter((k) => k.startsWith('grp')).length,
    2,
  );
  // [R1] проводка в Feed.svelte проверяется ниже вместе с S5.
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
  // Обработчик самой картинки срабатывает после перехвата: плитка появляется лишь следующей задачей.
  eq(
    'S5',
    'повтор после ошибки картинки',
    count(/if \(e\.type === 'error'\) setTimeout\(stick\);/g),
    1,
  );
  eq('R1', 'вызов removalAnchorSeq(', count(/removalAnchorSeq\(/g), 1);
  eq('R1', 'вызов nextFocusSeq(', count(/nextFocusSeq\(/g), 1);
  eq('R1', 'эффект до перерисовки', count(/\$effect\.pre\(/g), 1);
  eq('S2', 'константа допуска', scroll.NEAR_BOTTOM_PX, 40);
  return bad;
}

const MUTANTS = [
  {
    name: 'исчезновение: компенсация не нужна выше видимой (R1)',
    file: REL_S,
    from: 'if (!kept.has(prevSeqs[i] as number)) return firstVisibleSeq;',
    to: 'if (!kept.has(prevSeqs[i] as number)) return null;',
    expect: 'R1',
  },
  {
    name: 'исчезновение: держимся за стёртое первое видимое (R1)',
    file: REL_S,
    from: 'if (!kept.has(firstVisibleSeq)) return null;',
    to: '',
    expect: 'R1',
  },
  {
    name: 'фокус: сначала предыдущее вместо следующего (R1)',
    file: REL_S,
    from: 'for (let i = at + 1; i < prevSeqs.length; i++) {',
    to: 'for (let i = at + 1; i < at + 1; i++) {',
    expect: 'R1',
  },
  {
    name: 'фокус: предыдущее не рассматривается (R1)',
    file: REL_S,
    from: 'for (let i = at - 1; i >= 0; i--) {',
    to: 'for (let i = at - 1; i >= at; i--) {',
    expect: 'R1',
  },
  {
    name: 'Feed: нет вызова removalAnchorSeq (R1)',
    file: REL_FEED,
    from: 'removalAnchorSeq(prev, next,',
    to: 'Number(prev, next,',
    expect: 'R1',
  },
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
    name: 'Feed: после ошибки картинки лента не доезжает до низа',
    file: REL_FEED,
    from: "if (e.type === 'error') setTimeout(stick);",
    to: '',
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
    name: 'перенесённое из другой заявки сливается с соседями (D-29)',
    file: REL_F,
    from: '      cur.movedFromRequestId === (m.movedFromRequestId ?? null) &&\n',
    to: '',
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
    from: "if (conv.kind !== 'dialog' && !request) return null;",
    to: '',
    expect: 'T1',
  },
  {
    name: 'в заявке нет галочек',
    file: REL_F,
    from: "if (conv.kind !== 'dialog' && !request) return null;",
    to: "if (conv.kind !== 'dialog') return null;",
    expect: 'T1',
  },
  {
    name: 'readByOther не учитывается',
    file: REL_F,
    from: "if (request && msg.readByOther === true) return 'read';",
    to: '',
    expect: 'T1',
  },
  {
    name: 'в заявке учитывается только readByOther',
    file: REL_F,
    from: "if (request && msg.readByOther === true) return 'read';",
    to: "if (request) return msg.readByOther === true ? 'read' : 'sent';",
    expect: 'T1',
  },
  {
    name: 'readByOther действует и в диалоге',
    file: REL_F,
    from: 'if (request && msg.readByOther === true)',
    to: 'if (msg.readByOther === true)',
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
