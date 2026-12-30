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
//   [L8] linkParts: адреса в простом тексте, текст вокруг не теряется, опасные схемы не ссылки;
//   [L5] открытие ссылки в рекурсивном DocView (CR-01): render/linkOpen.ts исполняется по цепочке
//        экземпляров doc -> paragraph -> text; клик/Enter по UNC, file://, подменённой и недопустимой
//        ссылке из экземпляра `text` открывает окно КОРНЯ, а не локальное состояние потомка;
//   [L6] проводка DocView.svelte (текст без комментариев): окно LinkConfirm только в `{#if root}` и
//        читает состояние корня; потомкам уходит ctx={childCtx} с openConfirm: opener; opener —
//        confirmOpener(root, openOwn, ctx.openConfirm); обработчики ссылок зовут opener, а не
//        пишут confirmHref; confirmHref пишут только openOwn и onClose окна;
//   [L7] WR-02: ссылка, разбитая метками на несколько text-узлов, сравнивается с адресом ЦЕЛИКОМ:
//        linkRunTexts склеивает соседние узлы с одним href, DocView передаёт склейку потомку
//        (linkText={runs[i]}) и клик берёт её (linkText ?? t); склейка + needsLinkConfirm по кейсам.
//   [P1..P9] cleanPastedHtml: комментарии и условные блоки, o:p, style/script/meta, картинки,
//        таблицы, списки Word, атрибуты, опасные ссылки, внутренняя вставка;
//   [P10..P17] таблицы Word/Excel (Phase 54, D-09): span, оформление, блоки в ячейке, вложенность,
//        скрытая строка и mso-ignore Excel.
// Ограничение: ProseMirror-плагин linkify, paste.ts и реальный буфер WebView — только в приложении
// (UNVERIFIED до живой UAT плана 17); здесь доказана чистая логика, которой они пользуются.
// L6 — текстовая проверка проводки (DOM-стенда для .svelte в проекте нет): вместе с L5 она держит
// путь «клик в некорневом DocView -> окно корня»; открытие окна в WebView проверяет живая UAT.
//
// Usage: node scripts/check-chat-linkify-editor.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { gateMain, installHarness, pkgUrl, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-linkify-editor]';
const LP = '../../packages/chat/src/policies/linkPolicy.ts';
const PC = '../../packages/chat/src/policies/pasteClean.ts';
const LO = '../../packages/chat/src/render/linkOpen.ts';
const DV = '../../packages/chat/src/render/DocView.svelte';
const LC = '../../packages/chat/src/render/LinkConfirm.svelte';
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
    'таблица 2x2 остаётся таблицей',
    '<table><tbody><tr><td><p>Иванов И.И.</p></td><td>Петров П.П.</td></tr><tr><td>1</td><td>2</td></tr></tbody></table>',
    '<table><tbody><tr><td><p>Иванов И.И.</p></td><td>Петров П.П.</td></tr><tr><td>1</td><td>2</td></tr></tbody></table>',
  ],
  [
    'P10',
    'colspan и rowspan: целые в 1..101',
    '<table><tr><td colspan=3 rowspan="2">a</td><th colspan=\'1000\' rowspan=101>b</th></tr><tr><td colspan=0 rowspan=-1>c</td><td colspan="abc" rowspan="2.5" data-colspan="7">d</td></tr></table>',
    '<table><tr><td colspan="3" rowspan="2">a</td><th colspan="101" rowspan="101">b</th></tr><tr><td>c</td><td>d</td></tr></table>',
  ],
  [
    'P11',
    'оформление таблицы, colgroup, col, thead, подпись',
    '<table class=x style="width:9pt" width=10 border=1 bgcolor=red><caption>Итог</caption><colgroup><col width=5 style="x"></colgroup><col span=2><thead><tr height=20 bgcolor=red><th class=y width=5 style="color:red"><b style="x">h</b></th></tr></thead></table>',
    '<p>Итог</p><table><tr><th><b>h</b></th></tr></table>',
  ],
  [
    'P12',
    'заголовок, pre и цитата в ячейке -> абзац, вне таблицы остаются',
    '<h2>до</h2><table><tr><td><h1 class=a>A</h1><h6>B</h6></td><td><pre>x\ny</pre></td><td><blockquote>q</blockquote><blockquote><blockquote><p>r</p></blockquote></blockquote></td></tr></table><blockquote>после</blockquote><pre>k</pre>',
    '<h2>до</h2><table><tr><td><p>A</p><p>B</p></td><td><p>x<br>y</p></td><td><p>q</p><p>r</p></td></tr></table><blockquote>после</blockquote><pre>k</pre>',
  ],
  [
    'P13',
    'вложенная таблица -> строки текста',
    '<table><tr><td><table><tr><td>a</td><td>b</td></tr><tr><td><table><tr><td>c</td></tr></table></td></tr></table></td><td>z</td></tr></table><p>хвост</p>',
    '<table><tr><td><p>a\tb</p><p>c</p></td><td>z</td></tr></table><p>хвост</p>',
  ],
  [
    'P14',
    'скрытая строка выравнивания Excel',
    "<table><tr><td>a</td></tr><![if supportMisalignedColumns]><tr height=0 style='display:none'><td width=87 style='width:65pt'></td></tr><![endif]></table>",
    '<table><tr><td>a</td></tr></table>',
  ],
  [
    'P15',
    'mso-ignore:colspan не объединение',
    "<table><tr><td colspan=3 style='mso-ignore:colspan'>длинный текст</td><td colspan=2>объединение</td></tr></table>",
    '<table><tr><td>длинный текст</td><td></td><td></td><td colspan="2">объединение</td></tr></table>',
  ],
  [
    'P16',
    'фрагмент Word',
    "<html xmlns:o=\"urn:o\"><head><style>td{}</style></head><body><!--StartFragment--><table class=MsoTableGrid border=1 cellspacing=0 style='border-collapse:collapse;mso-yfti-tbllook:1184'><tr style='mso-yfti-irow:0'><td width=312 valign=top style='width:233.75pt'><p class=MsoNormal><b style='mso-bidi-font-weight:normal'><span lang=RU>Устройство<o:p></o:p></span></b></p></td></tr></table><!--EndFragment--></body></html>",
    '<html><body><table><tr><td><p><b><span>Устройство</span></b></p></td></tr></table></body></html>',
  ],
  [
    'P17',
    'фрагмент Excel',
    "<table border=0 cellpadding=0 width=174 style='border-collapse:collapse'><!--StartFragment--><col width=87 span=2 style='width:65pt'><tr height=20 style='height:15.0pt'><td height=20 class=xl65 width=87 style='height:15.0pt'>Картридж</td><td class=xl65 align=right x:num>12</td></tr><!--EndFragment--></table>",
    '<table><tr><td>Картридж</td><td>12</td></tr></table>',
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

  // L8: простой текст комментария -> куски (Фаза 56)
  const parts = [
    ['Готово.', []],
    ['См. https://srv-demo.example/a, проверено', ['https://srv-demo.example/a']],
    [
      '(«https://srv-demo.example/a»).\nещё mailto:ivanov@srv-demo.example',
      ['https://srv-demo.example/a', 'mailto:ivanov@srv-demo.example'],
    ],
    ['папка \\\\srv-demo\\share', ['\\\\srv-demo\\share']],
    // Перенесено из check-chat-linkify вместе с прежней лентой заявки.
    ['см. https://srv-demo.example/a?b=1, и всё', ['https://srv-demo.example/a?b=1']],
    ['(http://srv-demo.example)', ['http://srv-demo.example']],
    ['HTTPS://Srv-Demo.example', ['HTTPS://Srv-Demo.example']],
    ['www.srv-demo.example https:// http://. file:///etc/passwd', []],
    ['строка\nвторая https://srv-demo.example/c\nтретья', ['https://srv-demo.example/c']],
    ['   ', []],
    ['javascript:alert(1) data:text/html,x <b>https</b>', []],
    ['', []],
  ];
  for (const [text, want] of parts) {
    const got = lp.linkParts(text);
    const hrefs = got.filter((p) => p.href !== null).map((p) => p.href);
    expect(
      'L8',
      JSON.stringify(hrefs) === JSON.stringify(want) && got.map((p) => p.text).join('') === text,
      `linkParts(${JSON.stringify(text)}) = ${JSON.stringify(got)}`,
    );
  }

  // P: очистка вставки
  for (const [code, name, input, want] of PASTE) {
    const got = pc.cleanPastedHtml(input);
    expect(code, got === want, `${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  }
  // P15: раскрытие mso-ignore ограничено по числу добавляемых ячеек (T-54-20)
  {
    const wide = "<td colspan=101 style='mso-ignore:colspan'>a</td>".repeat(200);
    const cells = (pc.cleanPastedHtml(`<table><tr>${wide}</tr></table>`).match(/<td\b/g) ?? [])
      .length;
    expect('P15', cells <= 1200, `раскрытие mso-ignore не ограничено: ${cells} ячеек`);
  }
  expect(
    'P9',
    pc.isInternalPaste('<p data-pm-slice="1 1 []">x</p>') && !pc.isInternalPaste('<p>x</p>'),
    'isInternalPaste не узнаёт копирование внутри редактора',
  );
  // L5: открытие ссылки по цепочке экземпляров DocView (CR-01)
  const lo = await import(pkgUrl('chat', 'render/linkOpen.ts'));
  const chain = () => {
    const st = { root: null, para: null, text: null };
    const oRoot = lo.confirmOpener(true, (h) => (st.root = h), undefined);
    const oPara = lo.confirmOpener(false, (h) => (st.para = h), oRoot);
    const oText = lo.confirmOpener(false, (h) => (st.text = h), oPara);
    return { st, oText };
  };
  const ev = (key) => ({
    key,
    prevented: false,
    preventDefault() {
      this.prevented = true;
    },
  });
  for (const [href, visible, why] of [
    ['\\\\srv-demo\\share', 'x', 'UNC'],
    ['file://srv-demo/share/a.txt', 'Общая папка', 'file://'],
    ['https://srv-demo.example/a', 'docs.example.org', 'подмена домена'],
    ['javascript:x', 'x', 'недопустимый адрес'],
  ]) {
    const { st, oText } = chain();
    const e = ev();
    const ext = [];
    lo.activateLink(e, href, visible, oText, (u) => ext.push(u));
    expect(
      'L5',
      st.root === href && st.para === null && st.text === null,
      `клик (${why}) из экземпляра text: окно корня ${JSON.stringify(st.root)}, потомки ${JSON.stringify([st.para, st.text])}`,
    );
    expect(
      'L5',
      e.prevented && ext.length === 0,
      `клик (${why}): переход не погашен или открыт хостом`,
    );
    const k = chain();
    const ke = ev('Enter');
    lo.keyActivateLink(ke, href, k.oText);
    expect('L5', k.st.root === href && ke.prevented, `Enter (${why}) не открывает окно корня`);
    const k2 = chain();
    lo.keyActivateLink(ev('a'), href, k2.oText);
    expect('L5', k2.st.root === null, `клавиша «a» (${why}) открыла окно`);
  }
  {
    const { st, oText } = chain();
    const e = ev();
    const ext = [];
    lo.activateLink(e, 'https://srv-demo.example/a', 'документация', oText, (u) => ext.push(u));
    expect(
      'L5',
      st.root === null && e.prevented && ext.join() === 'https://srv-demo.example/a',
      'обычная web-ссылка: ждали открытие хостом без окна',
    );
    const e2 = ev();
    lo.activateLink(e2, 'https://srv-demo.example/a', 'документация', oText, undefined);
    expect('L5', !e2.prevented && st.root === null, 'без хоста web-ссылка не уходит браузеру');
  }

  // L9: «Открыть» в окне подтверждения. window.open webview десктопа молча гасит, поэтому без
  // хоста щёлкается ссылка target=_blank, стоящая в body (её клик ловит plugin-shell).
  {
    const fakeDoc = () => {
      const log = [];
      const body = {
        kids: [],
        appendChild(n) {
          this.kids.push(n);
          return n;
        },
      };
      const createElement = (tag) => ({
        tag,
        click() {
          log.push([this.tag, this.href, this.target, this.rel, body.kids.includes(this)].join());
        },
        remove() {
          body.kids = body.kids.filter((n) => n !== this);
        },
      });
      return { log, body, createElement };
    };
    for (const href of ['https://srv-demo.example/a', 'mailto:ivanov@srv-demo.example']) {
      const d = fakeDoc();
      lo.openWebHref(href, undefined, d);
      expect(
        'L9',
        d.log.join('|') === `a,${href},_blank,noopener noreferrer,true` && d.body.kids.length === 0,
        `без хоста: клики ${JSON.stringify(d.log)}, осталось в body ${d.body.kids.length}`,
      );
      const h = fakeDoc();
      const ext = [];
      lo.openWebHref(href, (u) => ext.push(u), h);
      expect(
        'L9',
        ext.join() === href && h.log.length === 0,
        `с хостом: открыто ${JSON.stringify(ext)}, кликов ${h.log.length}`,
      );
    }
    for (const href of ['javascript:x', 'file://srv-demo/share', '\\\\srv-demo\\share']) {
      const d = fakeDoc();
      const ext = [];
      lo.openWebHref(href, undefined, d);
      lo.openWebHref(href, (u) => ext.push(u), d);
      expect('L9', d.log.length === 0 && ext.length === 0, `открыт недопустимый адрес ${href}`);
    }
    const lcPath = path.resolve(UI, 'src', LC);
    const lc = (overrides[lcPath] ?? []).reduce(
      (t, [a, b]) => t.replace(a, b),
      fs.readFileSync(lcPath, 'utf8'),
    );
    expect(
      'L9',
      /openWebHref\(href, h\.openExternal\?\.bind\(h\)\);/.test(lc) && !/window\.open/.test(lc),
      'LinkConfirm открывает адрес не через openWebHref',
    );
  }

  // L7: ссылка, разбитая метками (WR-02)
  {
    const EVIL = 'https://evil.example/a';
    const lt = (text, href, extra = []) => ({
      type: 'text',
      text,
      marks: [...extra, ...(href ? [{ type: 'link', attrs: { href } }] : [])],
    });
    const kids = [
      lt('см. '),
      lt('bank.r', EVIL, [{ type: 'bold' }]),
      lt('u', EVIL),
      { type: 'emoji', attrs: { char: 'x' } },
      lt('a', 'https://srv-demo.example/'),
      lt('b', 'https://srv-demo.example/x'),
    ];
    const runs = lo.linkRunTexts(kids);
    expect(
      'L7',
      JSON.stringify(runs) === JSON.stringify([null, 'bank.ru', 'bank.ru', null, 'a', 'b']),
      `linkRunTexts: ${JSON.stringify(runs)}`,
    );
    expect(
      'L7',
      lp.needsLinkConfirm(EVIL, runs[1] ?? '') && lp.needsLinkConfirm(EVIL, runs[2] ?? ''),
      'склеенный «bank.ru» при чужом адресе не требует подтверждения',
    );
  }

  // L6: проводка DocView.svelte (комментарии отбрасываются)
  const dvPath = path.resolve(UI, 'src', DV);
  const dv = (overrides[dvPath] ?? [])
    .reduce((t, [a, b]) => t.replace(a, b), fs.readFileSync(dvPath, 'utf8'))
    .replace(/<!--[\s\S]*?-->/g, '')
    .split('\n')
    .filter((l) => !/^\s*\/\//.test(l))
    .join('\n');
  expect(
    'L6',
    /\{#if root\}\s*<LinkConfirm href=\{confirmHref\}/.test(dv) &&
      (dv.match(/<LinkConfirm\b/g) ?? []).length === 1,
    'LinkConfirm не в {#if root} или читает не состояние корня',
  );
  expect(
    'L6',
    /const opener = \$derived\(confirmOpener\(root, openOwn, ctx\.openConfirm\)\);/.test(dv),
    'opener не из confirmOpener(root, openOwn, ctx.openConfirm)',
  );
  expect(
    'L6',
    /const childCtx = \$derived\(\{[^}]*\bopenConfirm: opener\b[^}]*\}\)/.test(dv),
    'childCtx не передаёт потомкам openConfirm: opener',
  );
  const dvUses = [...dv.matchAll(/<DocView\b[^>]*>/g)].map((m) => m[0]);
  expect(
    'L6',
    dvUses.length > 0 && dvUses.every((u) => /\bctx=\{childCtx\}/.test(u)),
    `потомки DocView не получают ctx={childCtx}: ${dvUses.join(' | ')}`,
  );
  const writes = [...dv.matchAll(/(?<!let )\bconfirmHref\s*=(?!=)/g)].length;
  expect(
    'L6',
    writes === 2 &&
      /const openOwn: OpenConfirm = \(h\) => \(confirmHref = h\);/.test(dv) &&
      /onClose=\{\(\) => \(confirmHref = null\)\}/.test(dv),
    `confirmHref пишется не только в openOwn и onClose (${writes} записей)`,
  );
  expect(
    'L6',
    /activateLink\(e, href, visible, opener\b/.test(dv) &&
      /onclick=\{\(e\) => openLink\(e, href, /.test(dv),
    'клик по ссылке с href не идёт через activateLink(…, opener)',
  );
  expect(
    'L6',
    /onclick=\{\(\) => opener\(href\)\}/.test(dv) &&
      /onkeydown=\{\(e\) => keyActivateLink\(e, href, opener\)\}/.test(dv),
    'ссылка без href (UNC/file) не открывает окно через opener',
  );
  expect(
    'L7',
    /const runs = \$derived\(linkRunTexts\(children\)\);/.test(dv) &&
      dvUses.length > 0 &&
      dvUses.every((u) => /\blinkText=\{runs\[i\]\}/.test(u)) &&
      /openLink\(e, href, linkText \?\? t\)/.test(dv),
    'DocView не сравнивает адрес с полным текстом ссылки (linkText)',
  );
  return bad;
}

const MUTANTS = [
  {
    name: 'окно подтверждения открывает через window.open',
    file: LC,
    from: 'openWebHref(href, h.openExternal?.bind(h));',
    to: "window.open(href, '_blank');",
    expect: 'L9',
  },
  {
    name: 'временная ссылка щёлкается вне body',
    file: LO,
    from: '  doc.body.appendChild(a);\n',
    to: '',
    expect: 'L9',
  },
  {
    name: 'openWebHref без проверки вида адреса',
    file: LO,
    from: "  if (k !== 'web' && k !== 'mail') return;\n",
    to: '',
    expect: 'L9',
  },
  {
    name: 'linkParts теряет скобку перед адресом',
    file: LP,
    from: '    plain += token.slice(0, from);\n',
    to: '',
    expect: 'L8',
  },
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
    name: 'CR-01: некорневой экземпляр открывает своё окно',
    file: LO,
    from: '  return inherited ?? own;',
    to: '  return own;',
    expect: 'L5',
  },
  {
    name: 'CR-01: клик с подтверждением не открывает окно',
    file: LO,
    from: '    e.preventDefault();\n    open(href);\n    return;\n',
    to: '    e.preventDefault();\n    return;\n',
    expect: 'L5',
  },
  {
    name: 'CR-01: Enter не открывает окно',
    file: LO,
    from: "  if (e.key !== 'Enter' && e.key !== ' ') return;\n  e.preventDefault();\n  open(href);",
    to: "  if (e.key !== 'Enter' && e.key !== ' ') return;\n  e.preventDefault();",
    expect: 'L5',
  },
  {
    name: 'CR-01: потомки без openConfirm в ctx',
    file: DV,
    from: ', openConfirm: opener, noticeAt });',
    to: ', noticeAt });',
    expect: 'L6',
  },
  {
    name: 'CR-01: исходный дефект — opener всегда свой',
    file: DV,
    from: 'const opener = $derived(confirmOpener(root, openOwn, ctx.openConfirm));',
    to: 'const opener = openOwn;',
    expect: 'L6',
  },
  {
    name: 'CR-01: клик по ссылке пишет локальное состояние',
    file: DV,
    from: 'activateLink(e, href, visible, opener, ',
    to: 'activateLink(e, href, visible, openOwn, ',
    expect: 'L6',
  },
  {
    name: 'CR-01: UNC-ссылка пишет confirmHref напрямую',
    file: DV,
    from: 'onclick={() => opener(href)}',
    to: 'onclick={() => (confirmHref = href)}',
    expect: 'L6',
  },
  {
    name: 'CR-01: окно не только в корне',
    file: DV,
    from: '{#if root}\n  <LinkConfirm',
    to: '{#if !root}\n  <LinkConfirm',
    expect: 'L6',
  },
  {
    name: 'WR-02: соседние куски ссылки не склеиваются',
    file: LO,
    from: '    while (j < children.length && linkHref(children[j] as Obj) === href) {',
    to: '    while (j < i + 1 && j < children.length && linkHref(children[j] as Obj) === href) {',
    expect: 'L7',
  },
  {
    name: 'WR-02: клик сравнивает только свой кусок',
    file: DV,
    from: 'openLink(e, href, linkText ?? t)',
    to: 'openLink(e, href, t)',
    expect: 'L7',
  },
  {
    name: 'WR-02: склейка не передаётся потомку',
    file: DV,
    from: ' linkText={runs[i]}',
    to: '',
    expect: 'L7',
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
    name: 'таблицы не очищаются',
    file: PC,
    from: '  h = cleanTables(h);\n',
    to: '',
    expect: 'P11',
  },
  {
    name: 'таблица снова разворачивается в абзацы',
    file: PC,
    from: '  h = cleanTables(h);\n',
    to: '  h = tableToRows(h);\n',
    expect: 'P5',
  },
  {
    name: 'span без верхней границы',
    file: PC,
    from: 'Math.min(n, MAX_SPAN)',
    to: 'n',
    expect: 'P10',
  },
  {
    name: 'span 0 не снимается',
    file: PC,
    from: 'n < 1 ? null : ',
    to: '',
    expect: 'P10',
  },
  {
    name: 'span ячейки срезается вместе с атрибутами',
    file: PC,
    from: "if (tag === 'td' || tag === 'th') {",
    to: "if (tag === 'xx') {",
    expect: 'P10',
  },
  {
    name: 'вложенная таблица не разворачивается',
    file: PC,
    from: '  t = flattenNested(t);\n',
    to: '',
    expect: 'P13',
  },
  {
    name: 'скрытая строка остаётся',
    file: PC,
    from: "  t = t.replace(HIDDEN_ROW, '');\n",
    to: '',
    expect: 'P14',
  },
  {
    name: 'mso-ignore:colspan остаётся объединением',
    file: PC,
    from: '  t = expandIgnoredColspan(t, budget);\n',
    to: '',
    expect: 'P15',
  },
  {
    name: 'раскрытие mso-ignore без предела',
    file: PC,
    from: ' || extra > budget.left',
    to: '',
    expect: 'P15',
  },
  {
    name: 'блоки в ячейке не заменяются',
    file: PC,
    from: '  t = blocksToParagraphs(t);\n',
    to: '',
    expect: 'P12',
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
