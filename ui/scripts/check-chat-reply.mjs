#!/usr/bin/env node
// [check-chat-reply] Гейт политики ответа на сообщение (Phase 49, план 16, RTE-06, D-19).
//
// Поведение (стенд _rune-harness, настоящий packages/chat/src/policies/replyPolicy.ts,
// ФИО вымышленные):
//   [R1] canReply: системная, удалённая и неотправленная строки ответа не принимают;
//        обычное сообщение принимает;
//   [R2] replyLabel: автор как есть, текст усечён до 80 знаков, переводы строк схлопнуты;
//   [R3] replyLabel: пустой текст + одна картинка -> «Изображение» (mediaPreview, D-06);
//   [R4] replyLabel: текст приоритетнее вложений (вложение не подменяет непустой текст).
//   [R6] canReply: сообщение с явным полем deleted ответ не принимает (D-06);
//   [R7] requoteReplies после правки оригинала: цитата кэшированного ответа показывает текущий
//        текст из дельты, чужие ответы и сообщения без replyToId не меняются (D-04);
//   [R8] requoteReplies после удаления оригинала: цитата deleted=true, без автора и текста;
//        кейс «маркер»: JSON результата не содержит прежнего текста цитаты.
//   [R5] текстовый разбор MessageGroup.svelte: `.reply-btn` стоит с right >= 72px (время ~34px +
//        галочка 14px + gap 4px + отступ .msg 8px + запас), то есть левее колонки времени (G-8).
// Ограничение: положение на экране гейт не проверяет (закрывает план 49-28); чистая политика; кнопка при наведении, меню и переход к оригиналу проверяются
// в приложении (план 17).
//
// Usage: node scripts/check-chat-reply.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, PKGS, SRC } from './_rune-harness.mjs';

const TAG = '[check-chat-reply]';
const POL = path.join(PKGS, 'chat/src/policies/replyPolicy.ts');
const REL = '../../packages/chat/src/policies/replyPolicy.ts';
const REL_MG = '../../packages/chat/src/components/MessageGroup.svelte';
const R5_MIN = 72;

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const m = await import(pathToFileURL(POL).href);
  const bad = [];
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      bad.push(`[${code}] ${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  eq('R1', 'обычное', m.canReply({ kind: 'text' }), true);
  eq('R1', 'системная', m.canReply({ kind: 'system' }), false);
  eq('R1', 'удалённая', m.canReply({ kind: 'deleted' }), false);
  eq('R1', 'неотправленная', m.canReply({ kind: 'text', pending: true }), false);

  const base = { id: 7, seq: 3, kind: 'text', authorFullName: 'Иванов И.И.' };
  const long = 'а'.repeat(100);
  eq('R2', 'усечение до 80', m.replyLabel({ ...base, bodyText: long }), {
    author: 'Иванов И.И.',
    snippet: 'а'.repeat(80),
  });
  eq(
    'R2',
    'переводы строк',
    m.replyLabel({ ...base, bodyText: 'первая\n\n  вторая' }).snippet,
    'первая вторая',
  );
  eq(
    'R2',
    'автор не известен',
    m.replyLabel({ ...base, authorFullName: null, bodyText: 'x' }).author,
    '',
  );
  eq(
    'R2',
    'автора больше нет',
    m.replyLabel({ ...base, authorUserId: null, authorFullName: null, bodyText: 'x' }).author,
    'Пользователь удалён',
  );
  const pic = { mime: 'image/png', name: 'a.png' };
  const files = (...attachments) => m.replyLabel({ ...base, bodyText: '', attachments }).snippet;
  eq('R3', 'единственный файл удалён', files({ mime: '', name: '', deleted: true }), 'Файл удалён');
  eq('R3', 'удалённый не считается', files(pic, { ...pic, deleted: true }), 'Изображение');
  eq(
    'R3',
    'одна картинка',
    m.replyLabel({ ...base, bodyText: '', attachments: [{ mime: 'image/png', name: 'a.png' }] })
      .snippet,
    'Изображение',
  );
  eq(
    'R4',
    'текст и картинка',
    m.replyLabel({
      ...base,
      bodyText: 'смотри',
      attachments: [{ mime: 'image/png', name: 'a.png' }],
    }).snippet,
    'смотри',
  );

  eq('R6', 'явное deleted', m.canReply({ kind: 'text', deleted: true }), false);

  const quote = (id, text) => ({
    id,
    seq: id,
    available: true,
    authorFullName: 'Иванов И.И.',
    preview: text,
  });
  const mk = (o) => ({
    conversationId: 1,
    kind: 'text',
    authorUserId: 2,
    clientMsgId: null,
    isOwn: false,
    bodyJson: '{}',
    bodyText: '',
    createdAtUtc: 0,
    rev: 1,
    ...o,
  });
  const MARK = 'СЕКРЕТНЫЙ-МАРКЕР';
  const cache = [
    mk({ id: 1, seq: 1, bodyText: MARK }),
    mk({ id: 2, seq: 2, replyToId: 1, replyTo: quote(1, MARK) }),
    mk({ id: 3, seq: 3, replyToId: 9, replyTo: quote(9, 'чужое') }),
    mk({ id: 4, seq: 4 }),
  ];
  const edited = mk({
    id: 1,
    seq: 1,
    rev: 5,
    bodyText: '  \nНовый текст\nвторая',
    authorFullName: 'Иванов И.И.',
    editedAtUtc: 5,
  });
  const r7 = m.requoteReplies(cache, edited);
  eq('R7', 'правка: текущий текст', r7[1].replyTo.preview, 'Новый текст');
  eq('R7', 'правка: доступна', [r7[1].replyTo.available, r7[1].replyTo.deleted], [true, false]);
  eq('R7', 'правка: чужой ответ', r7[2], cache[2]);
  eq('R7', 'правка: без replyToId', r7[3], cache[3]);
  eq(
    'R7',
    'оригинал вне кэша',
    m.requoteReplies(cache, mk({ id: 77, seq: 77, bodyText: 'x' })),
    cache,
  );
  const gone = mk({ id: 1, seq: 1, rev: 6, bodyText: '', deleted: true });
  const r8 = m.requoteReplies(cache, gone);
  eq('R8', 'удаление: флаги', [r8[1].replyTo.deleted, r8[1].replyTo.available], [true, false]);
  eq(
    'R8',
    'удаление: без автора и текста',
    [r8[1].replyTo.authorFullName, r8[1].replyTo.preview],
    [null, null],
  );
  eq('R8', 'маркер', JSON.stringify(r8.slice(1, 2)).includes(MARK), false);

  // [R5] положение кнопки «Ответить»; правки мутанта применяются к тексту исходника.
  const mgPath = path.join(PKGS, 'chat/src/components/MessageGroup.svelte');
  let src = fs.readFileSync(mgPath, 'utf8');
  for (const [from, to] of overrides[path.join(SRC, REL_MG)] ?? []) {
    if (src.split(from).length - 1 !== 1) bad.push(`[R5] якорь мутации не уникален: ${from}`);
    src = src.replace(from, to);
  }
  const code = src.replace(/\/\*[\s\S]*?\*\//g, '').replace(/<!--[\s\S]*?-->/g, '');
  const rules = [...code.matchAll(/(^|\n)[ \t]*\.reply-btn\s*\{([^}]*)\}/g)];
  if (rules.length !== 1) bad.push(`[R5] правил .reply-btn { } ${rules.length}, ожидалось 1`);
  else {
    const mm = /(?:^|[;\s])right:\s*(\d+)px/.exec(rules[0][2]);
    if (!mm || Number(mm[1]) < R5_MIN)
      bad.push(`[R5] .reply-btn right ${mm ? mm[1] + 'px' : 'не задан'} < ${R5_MIN}px`);
  }
  return bad;
}

const MUTANTS = [
  {
    name: 'явное deleted принимает ответ',
    file: REL,
    from: 'if (m.deleted === true) return false;',
    to: '',
    expect: 'R6',
  },
  {
    name: 'ответы не переписываются',
    file: REL,
    from: 'if (m.replyToId !== changed.id) return m;',
    to: 'return m;',
    expect: 'R7',
  },
  {
    name: 'в превью попадает удалённый файл (D-19)',
    file: REL,
    from: 'items.filter((a) => a.deleted !== true)',
    to: 'items',
    expect: 'R3',
  },
  {
    name: 'переписываются и чужие ответы',
    file: REL,
    from: 'if (m.replyToId !== changed.id) return m;',
    to: 'if (m.replyToId === undefined) return m;',
    expect: 'R7',
  },
  {
    name: 'preview остаётся при удалении',
    file: REL,
    from: 'available: false, deleted: true, authorFullName: null, preview: null }',
    to: 'available: false, deleted: true, authorFullName: null }',
    expect: 'R8',
  },
  {
    name: 'правка не обновляет preview',
    file: REL,
    from: 'preview: quotePreview(changed),',
    to: '',
    expect: 'R7',
  },
  {
    name: 'кнопка «Ответить» возвращена на right: 8px',
    file: REL_MG,
    from: 'right: 80px;',
    to: 'right: 8px;',
    expect: 'R5',
  },
  {
    name: 'системная строка принимает ответ',
    file: REL,
    from: "return m.kind !== 'system' && m.kind !== 'deleted';",
    to: "return m.kind !== 'deleted';",
    expect: 'R1',
  },
  {
    name: 'неотправленное принимает ответ',
    file: REL,
    from: 'if (m.pending === true) return false;',
    to: '',
    expect: 'R1',
  },
  {
    name: 'начало текста не усекается',
    file: REL,
    from: '.slice(0, REPLY_SNIPPET_MAX)',
    to: '.slice(0)',
    expect: 'R2',
  },
  {
    name: 'вложение применяется раньше проверки текста (перестановка)',
    file: REL,
    from: "if (flat === '') {\n    return { author, snippet: filesPreview(m.attachments ?? []) };\n  }",
    to: "const mp = mediaPreview(m.attachments ?? []);\n  if (mp !== '') return { author, snippet: mp };",
    expect: 'R4',
  },
  {
    name: 'картинка без текста даёт пустую строку',
    file: REL,
    from: 'snippet: filesPreview(m.attachments ?? [])',
    to: "snippet: ''",
    expect: 'R3',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
