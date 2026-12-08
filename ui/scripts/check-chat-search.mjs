#!/usr/bin/env node
// [check-chat-search] Гейт поиска сайдбара и названия комнаты (Phase 48, план 13, CHT-07).
//
// Поведение (стенд _rune-harness, настоящие packages/chat/src/policies/{search,roomTitle}.ts,
// данные — fixtures/chat-search/cases.json, ФИО вымышленные):
//   [S1] searchConversations: по названию, имени собеседника, участникам комнаты; без учёта
//        регистра и «ё/е»; пустой запрос — все беседы;
//   [S2] peopleForSearch: без людей с уже открытым диалогом и без себя;
//   [S3] findExistingDialog: диалог по id собеседника; комната не считается;
//   [T1] hasVisibleTitle / roomTitleError: пустое, пробелы, невидимки, подмена, лимит 80;
//   [T2] наборы кодов INVISIBLE_RANGES / SPOOFING_RANGES совпадают с Rust-исходником
//        (is_invisible_title_char в im.rs, is_spoofing_char в im_doc.rs) — разбор текста.
// Ограничение: чистые функции; поле ввода и кнопка «Создать комнату» проверяются в приложении.
//
// Usage: node scripts/check-chat-search.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, PKGS, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-search]';
const POL = path.join(PKGS, 'chat/src/policies');
const REL_S = '../../packages/chat/src/policies/search.ts';
const REL_T = '../../packages/chat/src/policies/roomTitle.ts';
const RS_INVIS = path.join(UI, '../crates/trackly-core/src/domain/im.rs');
const RS_SPOOF = path.join(UI, '../crates/trackly-core/src/domain/im_doc.rs');

/** Диапазоны кодов из `matches!(c as u32, ...)` функции `fn <name>` Rust-файла. */
function rustRanges(file, fn) {
  const src = fs.readFileSync(file, 'utf8');
  const at = src.indexOf(`fn ${fn}(`);
  if (at < 0) throw new Error(`нет fn ${fn} в ${file}`);
  const body = src.slice(at, src.indexOf('\n}\n', at));
  const out = [];
  for (const m of body.matchAll(/0x([0-9A-Fa-f]+)(?:\s*\.\.=\s*0x([0-9A-Fa-f]+))?/g)) {
    const a = parseInt(m[1], 16);
    out.push([a, m[2] ? parseInt(m[2], 16) : a]);
  }
  return out;
}

/** Множество кодовых точек из списка диапазонов. */
function expand(rs) {
  const s = new Set();
  for (const [a, b] of rs) for (let c = a; c <= b; c++) s.add(c);
  return s;
}

function sameSet(a, b) {
  return a.size === b.size && [...a].every((x) => b.has(x));
}

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const search = await import(pathToFileURL(path.join(POL, 'search.ts')).href);
  const title = await import(pathToFileURL(path.join(POL, 'roomTitle.ts')).href);
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-search/cases.json'), 'utf8'),
  );
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  for (const c of fx.search)
    eq(
      'S1',
      `поиск «${c.q}»`,
      search.searchConversations(c.q, fx.convs).map((x) => x.id),
      c.want,
    );
  eq(
    'S2',
    'люди без диалога и без себя',
    search.peopleForSearch(fx.peopleQuery, fx.people, fx.convs, fx.me).map((p) => p.userId),
    fx.peopleWant,
  );
  for (const c of fx.existingDialog)
    eq('S3', `диалог с ${c.peer}`, search.findExistingDialog(c.peer, fx.convs)?.id ?? null, c.want);
  for (const c of fx.titles) {
    eq('T1', `visible ${JSON.stringify(c.t)}`, title.hasVisibleTitle(c.t), c.visible);
    eq('T1', `error ${JSON.stringify(c.t)}`, title.roomTitleError(c.t), c.error);
  }
  eq('T1', 'ровно 80', title.roomTitleError('я'.repeat(80)), null);
  eq('T1', '81 знак', title.roomTitleError('я'.repeat(81)), 'Название не длиннее 80 знаков');
  eq('T1', '80 emoji (кодовые точки)', title.roomTitleError('😀'.repeat(80)), null);
  eq(
    'T2',
    'невидимые коды',
    sameSet(
      expand(title.INVISIBLE_RANGES),
      expand(rustRanges(RS_INVIS, 'is_invisible_title_char')),
    ),
    true,
  );
  eq(
    'T2',
    'коды подмены',
    sameSet(expand(title.SPOOFING_RANGES), expand(rustRanges(RS_SPOOF, 'is_spoofing_char'))),
    true,
  );
  return bad;
}

const MUTANTS = [
  {
    name: 'собеседник с диалогом остаётся в «Люди»',
    file: REL_S,
    from: 'findExistingDialog(p.userId, convs) === null &&',
    to: 'true &&',
    expect: 'S2',
  },
  {
    name: 'себя не исключаем',
    file: REL_S,
    from: 'p.userId !== meId &&',
    to: 'true &&',
    expect: 'S2',
  },
  {
    name: 'ё не нормализуется',
    file: REL_S,
    from: "return raw.trim().toLowerCase().replaceAll('ё', 'е');",
    to: 'return raw.trim().toLowerCase();',
    expect: 'S1',
  },
  {
    name: 'участники комнаты не ищутся',
    file: REL_S,
    from: 'c.memberNames.some((n) => hay(n).includes(q)),',
    to: 'false,',
    expect: 'S1',
  },
  {
    name: 'комната считается диалогом',
    file: REL_S,
    from: "c.kind === 'dialog' && c.peerUserId === peerId",
    to: 'c.peerUserId === peerId',
    expect: 'S3',
  },
  {
    name: 'филлер Hangul считается видимым',
    file: REL_T,
    from: '  [0x3164, 0x3164],\n  [0x115f, 0x115f],',
    to: '  [0x115f, 0x115f],',
    expect: 'T1',
  },
  {
    name: 'набор невидимых расходится с сервером',
    file: REL_T,
    from: '  [0x206a, 0x206f],',
    to: '  [0x206a, 0x206e],',
    expect: 'T2',
  },
  {
    name: 'набор подмены расходится с сервером',
    file: REL_T,
    from: '  [0xfeff, 0xfeff],',
    to: '',
    expect: 'T2',
  },
  {
    name: 'лимит считает единицы UTF-16',
    file: REL_T,
    from: 'if ([...t].length > ROOM_TITLE_MAX)',
    to: 'if (t.length > ROOM_TITLE_MAX)',
    expect: 'T1',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
