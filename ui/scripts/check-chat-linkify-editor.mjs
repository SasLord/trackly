#!/usr/bin/env node
// [check-chat-linkify-editor] Поведенческий гейт автоссылок, вставки и подтверждения ссылок
// редактора чата (Phase 49, D-07, D-09, D-12; угрозы T-49-09-1, -2, -3, -4).
// Исполняет НАСТОЯЩИЕ packages/chat/src/policies/linkPolicy.ts и pasteClean.ts (вместе с зеркалом
// схемы docSchema.ts) через _rune-harness; данные — golden-фикстура scripts/fixtures/chat-doc
// (hrefCases) и вымышленные фрагменты Word.
//
//   [L1] linkCandidate(href) не null тогда и только тогда, когда isAllowedHref(href) и в адресе
//        нет пробельных символов (пути с пробелами автоматически не ловятся) — по КАЖДОМУ hrefCase;
//   [L2] хвостовая пунктуация срезается ДО проверки: «\\srv\.» -> null, «https://…/a).» -> без хвоста;
//   [L3] needsLinkConfirm: UNC/file:// всегда, http/https/mailto — при несовпадении видимого адреса;
//   [L4] classifyHref по видам;
//   [P1..P9] cleanPastedHtml: комментарии и условные блоки, o:p, style/script/meta, картинки,
//        таблицы, списки Word, атрибуты, опасные ссылки, внутренняя вставка.
// Ограничение: ProseMirror-плагин linkify, paste.ts и реальный буфер WebView — только в приложении
// (UNVERIFIED до живой UAT плана 17); здесь доказана чистая логика, которой они пользуются.
//
// Usage: node scripts/check-chat-linkify-editor.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { gateMain, installHarness, pkgUrl } from './_rune-harness.mjs';

const TAG = '[check-chat-linkify-editor]';
const LP = '../../packages/chat/src/policies/linkPolicy.ts';
const PC = '../../packages/chat/src/policies/pasteClean.ts';
const FIXTURE = path.resolve(
  path.dirname(fileURLToPath(import.meta.url)),
  '../../scripts/fixtures/chat-doc/cases.json',
);
const MIN_HREF = 100;

// Фрагменты «из Word»: вымышленные.
const PASTE = [
  [
    'P1',
    'комментарии и условные блоки',
    '<p>a<!--[if gte mso 9]><xml>x</xml><![endif]-->b<!-- c --></p>',
    '<p>ab</p>',
  ],
  ['P1', 'нижнеуровневые условия', '<p><![if !supportLists]>x<![endif]></p>', '<p>x</p>'],
  ['P2', 'o:p', '<p>t<o:p></o:p></p>', '<p>t</p>'],
  [
    'P3',
    'style/script/meta',
    '<style>p{}</style><script>alert(1)</script><meta charset=x><p>ok</p>',
    '<p>ok</p>',
  ],
  ['P4', 'img file:// -> пусто', '<p>a<img src="file:///C:/x.png">b</p>', '<p>ab</p>'],
  [
    'P4',
    'img https -> ссылка',
    '<p><img src="https://srv-demo.example/a.png" width=3></p>',
    '<p><a href="https://srv-demo.example/a.png">https://srv-demo.example/a.png</a></p>',
  ],
  [
    'P5',
    'таблица 2x2',
    '<table><tbody><tr><td><p>Иванов И.И.</p></td><td>Петров П.П.</td></tr><tr><td>1</td><td>2</td></tr></tbody></table>',
    '<p>Иванов И.И.\tПетров П.П.</p><p>1\t2</p>',
  ],
  [
    'P6',
    'список Word',
    "<p class=MsoListParagraphCxSpFirst style='mso-list:l0 level1 lfo1'><![if !supportLists]><span style='font-family:Symbol'>·<span>&nbsp;&nbsp;</span></span><![endif]>Первый<o:p></o:p></p><p class=MsoListParagraphCxSpLast style='mso-list:l0 level1 lfo1'><![if !supportLists]><span>·<span>&nbsp;</span></span><![endif]>Второй</p>",
    '<ul><li>Первый</li><li>Второй</li></ul>',
  ],
  [
    'P6',
    'нумерованный список Word',
    "<p class=MsoListParagraph style='mso-list:l1 level1 lfo2'><span>1.<span>&nbsp;</span></span>Один</p>",
    '<ol><li>Один</li></ol>',
  ],
  [
    'P7',
    'атрибуты и font',
    '<p class="x" style="color:red">a <font color=red face=Arial>b</font> <b style="x">c</b></p>',
    '<p>a b <b>c</b></p>',
  ],
  [
    'P8',
    'ссылки',
    '<p><a href="javascript:alert(1)">x</a> <a href="https://srv-demo.example/a?x=1&amp;y=2" onclick="f()">y</a></p>',
    '<p><a>x</a> <a href="https://srv-demo.example/a?x=1&amp;y=2">y</a></p>',
  ],
  [
    'P9',
    'опасные элементы и обработчики',
    '<p onclick="x()">a</p><iframe src="x">y</iframe><object data="x">z</object>',
    '<p>a</p>',
  ],
];

const CONFIRM = [
  ['\\\\srv-demo\\share', 'x', true, 'UNC всегда'],
  ['file://srv-demo/share/a.txt', 'Общая папка', true, 'file:// всегда'],
  ['https://srv-demo.example/a', 'docs.example.org', true, 'подмена домена'],
  ['https://srv-demo.example/a', 'https://evil.example/a', true, 'подмена адреса'],
  ['https://srv-demo.example/a', 'документация', false, 'обычный текст'],
  ['https://srv-demo.example/a', 'https://srv-demo.example/a', false, 'совпадает'],
  ['https://srv-demo.example/', 'srv-demo.example', false, 'совпадает без схемы'],
  ['mailto:ivanov@srv-demo.example', 'ivanov@srv-demo.example', false, 'почта совпадает'],
  ['mailto:ivanov@srv-demo.example', 'petrov@srv-demo.example', true, 'почта подменена'],
  ['javascript:x', 'x', true, 'недопустимый адрес не открывается молча'],
];

async function runCases(overrides) {
  installHarness({ overrides });
  const lp = await import(pkgUrl('chat', 'policies/linkPolicy.ts'));
  const pc = await import(pkgUrl('chat', 'policies/pasteClean.ts'));
  const ds = await import(pkgUrl('chat', 'doc/docSchema.ts'));
  const bad = [];
  // Не больше 5 сообщений на код: гейт печатает JSON в конвейер и завершается process.exit,
  // а на Node 20 длинный вывод в pipe при этом обрезается.
  const shown = new Map();
  const expect = (code, cond, text) => {
    if (cond) return;
    const n = shown.get(code) ?? 0;
    shown.set(code, n + 1);
    if (n < 5) bad.push(`[${code}] ${text}`);
  };

  // L1: все hrefCases фикстуры
  const hrefCases = JSON.parse(fs.readFileSync(FIXTURE, 'utf8')).hrefCases ?? [];
  expect('L1', hrefCases.length >= MIN_HREF, `hrefCases ${hrefCases.length} < ${MIN_HREF}`);
  for (const c of hrefCases) {
    const allowed = ds.isAllowedHref(c.href) && !/\s/u.test(c.href);
    const got = lp.linkCandidate(c.href);
    expect(
      'L1',
      allowed ? got === c.href : got === null,
      `${c.id}: linkCandidate(${JSON.stringify(c.href)}) = ${JSON.stringify(got)}, ждали ${allowed ? 'сам адрес' : 'null'}`,
    );
  }

  // L2: хвостовая пунктуация
  const trail = [
    ['https://srv-demo.example/a).', 'https://srv-demo.example/a'],
    ['https://srv-demo.example/a,', 'https://srv-demo.example/a'],
    ['mailto:ivanov@srv-demo.example!', 'mailto:ivanov@srv-demo.example'],
    ['\\\\srv-demo\\share.', '\\\\srv-demo\\share'],
    ['\\\\srv-demo\\.', null],
    ['mailto:.', null],
    ['C:\\x', null],
    ['javascript:alert(1)', null],
    ['просто', null],
    ['', null],
  ];
  for (const [tok, want] of trail)
    expect(
      'L2',
      lp.linkCandidate(tok) === want,
      `linkCandidate(${JSON.stringify(tok)}) = ${JSON.stringify(lp.linkCandidate(tok))}, ждали ${JSON.stringify(want)}`,
    );

  // L3: подтверждение
  for (const [href, text, want, why] of CONFIRM)
    expect(
      'L3',
      lp.needsLinkConfirm(href, text) === want,
      `needsLinkConfirm(${JSON.stringify(href)}, ${JSON.stringify(text)}) (${why}) ждали ${want}`,
    );

  // L4: виды
  const kinds = [
    ['https://srv-demo.example/a', 'web'],
    ['mailto:ivanov@srv-demo.example', 'mail'],
    ['\\\\srv-demo\\share', 'unc'],
    ['file://srv-demo/share/a.txt', 'file'],
    ['javascript:x', 'bad'],
    ['C:\\x', 'bad'],
  ];
  for (const [href, want] of kinds)
    expect(
      'L4',
      lp.classifyHref(href) === want,
      `classifyHref(${JSON.stringify(href)}) != ${want}`,
    );

  // P: очистка вставки
  for (const [code, name, input, want] of PASTE) {
    const got = pc.cleanPastedHtml(input);
    expect(code, got === want, `${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  }
  expect(
    'P9',
    pc.isInternalPaste('<p data-pm-slice="1 1 []">x</p>') && !pc.isInternalPaste('<p>x</p>'),
    'isInternalPaste не узнаёт копирование внутри редактора',
  );
  return bad;
}

const MUTANTS = [
  {
    name: 'linkCandidate без isAllowedHref',
    file: LP,
    from: '  return isAllowedHref(cand) ? cand : null;',
    to: '  return cand;',
    expect: 'L1',
  },
  {
    name: 'хвостовая пунктуация не срезается',
    file: LP,
    from: '  while (end > 0 && TRAILING_PUNCT.has(token[end - 1] as string)) end -= 1;\n',
    to: '',
    expect: 'L2',
  },
  {
    name: 'перестановка: проверка адреса до среза пунктуации',
    file: LP,
    from: '  return isAllowedHref(cand) ? cand : null;',
    to: '  return isAllowedHref(token) ? cand : null;',
    expect: 'L2',
  },
  {
    name: 'UNC и file:// не требуют подтверждения',
    file: LP,
    from: "  if (kind === 'unc' || kind === 'file' || kind === 'bad') return true;",
    to: "  if (kind === 'bad') return true;",
    expect: 'L3',
  },
  {
    name: 'подмена текста ссылки не замечается',
    file: LP,
    from: '  return normalizeAddress(visibleText) !== normalizeAddress(href);',
    to: '  return false;',
    expect: 'L3',
  },
  {
    name: 'комментарии не удаляются',
    file: PC,
    from: '  h = stripComments(h);\n',
    to: '',
    expect: 'P1',
  },
  {
    name: 'style/script не удаляются',
    file: PC,
    from: '  h = dropBlocks(h);\n',
    to: '',
    expect: 'P3',
  },
  {
    name: 'картинка не заменяется',
    file: PC,
    from: '  h = imagesToLinks(h);\n',
    to: '',
    expect: 'P4',
  },
  {
    name: 'перестановка: картинка удаляется до превращения в ссылку',
    file: PC,
    from: '  h = imagesToLinks(h);\n',
    to: "  h = h.replace(/<img\\b[^>]*>/giu, '');\n  h = imagesToLinks(h);\n",
    expect: 'P4',
  },
  {
    name: 'таблица не разворачивается',
    file: PC,
    from: '  h = tablesToRows(h);\n',
    to: '',
    expect: 'P5',
  },
  {
    name: 'списки Word не распознаются',
    file: PC,
    from: '  h = listParagraphs(h);\n',
    to: '',
    expect: 'P6',
  },
  {
    name: 'атрибуты не снимаются',
    file: PC,
    from: '  h = stripAttributes(h);\n',
    to: '',
    expect: 'P7',
  },
  {
    name: 'href в ссылке без isAllowedHref',
    file: PC,
    from: "        return href !== '' && isAllowedHref(href) ? `<a href=",
    to: "        return href !== '' ? `<a href=",
    expect: 'P8',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
