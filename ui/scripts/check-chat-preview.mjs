#!/usr/bin/env node
// [check-chat-preview] Гейт дат и превью сайдбара чата (Phase 48, план 13, CHT-07, CHT-10).
//
// Поведение (стенд _rune-harness, настоящие packages/chat/src/policies/{dates,preview}.ts,
// данные — fixtures/chat-preview/cases.json, ФИО вымышленные):
//   [D1] listTime: сегодня «ЧЧ:мм», вчера «вчера», текущая календарная неделя «пн»…,
//        раньше «дд.мм», прошлый год «дд.мм.гг»;
//   [D2] dayLabel: «Сегодня», «Вчера», «Четверг, 3 декабря», прошлый год «3 декабря 2025»;
//   [D3] sameGroup: граница 5 минут;
//   [D5] timeHHmm и подписи дней - в местном времени, а не в UTC (пояс прогона задан явно);
//   [D4] fullDateTitle: «3 декабря 2026, 14:32» для title времени сообщения (план 22);
//   [P1] previewLine: автор в комнате, «Вы: », системная строка, удалённое, пустой черновик;
//   [P1] явное поле deleted у lastMessage (D-06): курсив, текст не читается;
//   [P2] непустой черновик вытесняет превью;
//   [M1] mediaPreview (D-06): все кейсы общей golden-фикстуры scripts/fixtures/chat-preview/cases.json,
//        той же, что у Rust media_preview (склонение, имя, усечение до 40 знаков).
//   [M2] previewText (D-15): все кейсы scripts/fixtures/chat-preview/table-cases.json, той же, что
//        у Rust preview_text (текст до таблицы, ячейки через « · », «Таблица»).
// Даты строятся локальным конструктором Date: результат не зависит от пояса. Пояс всё же задан:
// в UTC (как на CI) подмена местного времени на UTC осталась бы незамеченной.
// Ограничение: чистые функции, не рендер (вид строки беседы проверяется в приложении).
//
// Usage: node scripts/check-chat-preview.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, PKGS, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-preview]';
const POL = path.join(PKGS, 'chat/src/policies');
const REL_D = '../../packages/chat/src/policies/dates.ts';
const REL_P = '../../packages/chat/src/policies/preview.ts';
const sec = (a) =>
  Math.floor(new Date(a[0], a[1] - 1, a[2], a[3] ?? 0, a[4] ?? 0).getTime() / 1000);

async function runCases(overrides) {
  process.env.TZ = 'Asia/Vladivostok';
  installHarness({ stubs: {}, overrides });
  const dates = await import(pathToFileURL(path.join(POL, 'dates.ts')).href);
  const prev = await import(pathToFileURL(path.join(POL, 'preview.ts')).href);
  const fx = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-preview/cases.json'), 'utf8'),
  );
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const now = sec(fx.now);
  for (const c of fx.listTime) eq('D1', `listTime ${c.ts}`, dates.listTime(now, sec(c.ts)), c.want);
  const wed = fx.listTimeNowWednesday;
  for (const c of wed.cases)
    eq('D1', `listTime(ср) ${c.ts}`, dates.listTime(sec(wed.now), sec(c.ts)), c.want);
  for (const c of fx.dayLabel) eq('D2', `dayLabel ${c.ts}`, dates.dayLabel(sec(c.ts), now), c.want);
  if (new Date(0).getTimezoneOffset() === 0) bad.push('[D5] пояс прогона не задан');
  eq('D5', 'timeHHmm', dates.timeHHmm(sec([2026, 11, 18, 9, 5])), '09:05');
  eq('D5', 'timeHHmm поздно', dates.timeHHmm(sec([2026, 11, 18, 23, 59])), '23:59');
  const noon = sec([2026, 11, 18, 15, 0]);
  eq('D5', 'dayKey', dates.dayKey(sec([2026, 1, 3, 0, 30])), '2026-01-03');
  eq('D5', 'сегодня после полуночи', dates.dayLabel(sec([2026, 11, 18, 0, 1]), noon), 'Сегодня');
  eq('D5', 'вчера до полуночи', dates.dayLabel(sec([2026, 11, 17, 23, 59]), noon), 'Вчера');
  eq('D3', 'sameGroup 5m', dates.sameGroup(1000, 1300), true);
  eq('D3', 'sameGroup >5m', dates.sameGroup(1000, 1301), false);
  eq('D3', 'sameDay', dates.sameDay(sec([2026, 12, 8, 0, 1]), sec([2026, 12, 8, 23, 59])), true);
  eq(
    'D3',
    'sameDay разные',
    dates.sameDay(sec([2026, 12, 8, 23, 59]), sec([2026, 12, 9, 0, 1])),
    false,
  );
  for (const c of fx.fullDateTitle)
    eq('D4', `fullDateTitle ${c.ts}`, dates.fullDateTitle(sec(c.ts)), c.want);
  for (const c of fx.preview) {
    const code = c.draft && c.draft.trim() ? 'P2' : 'P1';
    eq(code, c.name, prev.previewLine(c.conv, c.me, c.draft), c.want);
  }
  // [P1] явное deleted: «Сообщение удалено» курсивом, bodyText не читается (D-06).
  const delConv = (extra) => ({
    kind: 'room',
    lastMessage: {
      kind: 'text',
      authorUserId: 2,
      bodyText: 'СЕКРЕТ',
      authorFullName: 'Иванов И.И.',
      ...extra,
    },
  });
  eq('P1', 'удалённое по полю', prev.previewLine(delConv({ deleted: true }), 1), {
    draft: false,
    prefix: '',
    text: 'Сообщение удалено',
    italic: true,
  });
  eq(
    'P1',
    'не удалённое при deleted=false',
    prev.previewLine(delConv({ deleted: false }), 1).text,
    'СЕКРЕТ',
  );
  const media = JSON.parse(
    fs.readFileSync(path.join(UI, '../scripts/fixtures/chat-preview/cases.json'), 'utf8'),
  );
  for (const c of media) eq('M1', `mediaPreview ${c.id}`, prev.mediaPreview(c.items), c.expect);
  // [M2] превью сообщения с таблицей (D-15): общая фикстура с Rust preview_text.
  const tables = JSON.parse(
    fs.readFileSync(path.join(UI, '../scripts/fixtures/chat-preview/table-cases.json'), 'utf8'),
  );
  if (tables.length < 13) bad.push(`[M2] фикстура table-cases.json мала: ${tables.length}`);
  for (const c of tables) {
    const bodyJson = c.doc ? JSON.stringify({ v: 1, doc: c.doc }) : c.bodyJson;
    eq('M2', `previewText ${c.id}`, prev.previewText(bodyJson, c.bodyText), c.expect);
  }
  return bad;
}

const MUTANTS = [
  {
    name: 'время по UTC',
    file: REL_D,
    from: 'return `${pad(d.getHours())}:${pad(d.getMinutes())}`;',
    to: 'return `${pad(d.getUTCHours())}:${pad(d.getUTCMinutes())}`;',
    expect: 'D5',
  },
  {
    name: 'удалённое по полю deleted не учитывается',
    file: REL_P,
    from: "if (m.deleted === true || m.kind === 'deleted')",
    to: "if (m.kind === 'deleted')",
    expect: 'P1',
  },
  {
    name: 'title времени без года',
    file: REL_D,
    from: 'return `${d.getDate()} ${MONTHS[d.getMonth()]} ${d.getFullYear()}, ${timeHHmm(tsSec)}`;',
    to: 'return `${d.getDate()} ${MONTHS[d.getMonth()]}, ${timeHHmm(tsSec)}`;',
    expect: 'D4',
  },
  {
    name: 'граница «вчера» сдвинута',
    file: REL_D,
    from: "if (diff === 1) return 'вчера';",
    to: "if (diff === 2) return 'вчера';",
    expect: 'D1',
  },
  {
    name: 'неделя — скользящие 7 дней вместо календарной',
    file: REL_D,
    from: 'if (diff <= sinceMonday(nowSec)) return',
    to: 'if (diff <= 6) return',
    expect: 'D1',
  },
  {
    name: 'прошлый год без года',
    file: REL_D,
    from: 'return d.getFullYear() === now.getFullYear() ? dm :',
    to: 'return true ? dm :',
    expect: 'D1',
  },
  {
    name: 'разделитель без дня недели',
    file: REL_D,
    from: 'return `${WEEKDAYS_FULL[d.getDay()]}, ${base}`;',
    to: 'return base;',
    expect: 'D2',
  },
  {
    name: 'группа ≤ 6 минут',
    file: REL_D,
    from: 'return nextSec - prevSec <= 300;',
    to: 'return nextSec - prevSec <= 360;',
    expect: 'D3',
  },
  {
    name: 'черновик не вытесняет превью',
    file: REL_P,
    from: "if (dr) return { draft: true, prefix: '', text: dr, italic: false };",
    to: 'if (false) return { draft: true, prefix: "", text: dr, italic: false };',
    expect: 'P2',
  },
  {
    name: 'своё без «Вы: »',
    file: REL_P,
    from: "if (own) prefix = 'Вы: ';",
    to: "if (own) prefix = '';",
    expect: 'P1',
  },
  {
    name: 'в диалоге префикс автора',
    file: REL_P,
    from: 'else if (isRoomLike(conv.kind) && m.authorFullName)',
    to: 'else if (m.authorFullName)',
    expect: 'P1',
  },
  {
    name: 'склонение без формы «few»',
    file: REL_P,
    from: "return `${items.length} ${plural(items.length, ['файл', 'файла', 'файлов'])}`;",
    to: "return `${items.length} ${plural(items.length, ['файл', 'файлов', 'файлов'])}`;",
    expect: 'M1',
  },
  {
    name: '«Файл:» без имени',
    file: REL_P,
    from: ': `Файл: ${it.name}`;',
    to: ': `Файл:`;',
    expect: 'M1',
  },
  {
    name: 'перестановка: усечение имени раньше проверки одной картинки',
    file: REL_P,
    edits: [
      [
        "    if (it.mime.startsWith('image/')) return 'Изображение';\n    const chars = [...it.name];",
        "    const chars = [...it.name];\n    if (chars.length > MEDIA_NAME_MAX) return `Файл: ${chars.slice(0, MEDIA_NAME_MAX).join('')}…`;\n    if (it.mime.startsWith('image/')) return 'Изображение';",
      ],
    ],
    expect: 'M1',
  },
  {
    name: 'ячейки превью без разделителя « · »',
    file: REL_P,
    from: "const TABLE_CELL_SEPARATOR = ' · ';",
    to: "const TABLE_CELL_SEPARATOR = ' ';",
    expect: 'M2',
  },
  {
    name: 'текст до таблицы не учитывается',
    file: REL_P,
    from: "if (before.trim() !== '') return before;",
    to: "if (before === '\\u0000') return before;",
    expect: 'M2',
  },
  {
    name: 'предел имени 41 знак',
    file: REL_P,
    from: 'const MEDIA_NAME_MAX = 40;',
    to: 'const MEDIA_NAME_MAX = 41;',
    expect: 'M1',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
