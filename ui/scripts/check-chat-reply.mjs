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
// Ограничение: чистая политика; кнопка при наведении, меню и переход к оригиналу проверяются
// в приложении (план 17).
//
// Usage: node scripts/check-chat-reply.mjs [--selftest]

import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, PKGS } from './_rune-harness.mjs';

const TAG = '[check-chat-reply]';
const POL = path.join(PKGS, 'chat/src/policies/replyPolicy.ts');
const REL = '../../packages/chat/src/policies/replyPolicy.ts';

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
  return bad;
}

const MUTANTS = [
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
    from: "if (flat === '') {\n    return { author, snippet: mediaPreview(m.attachments ?? []) };\n  }",
    to: "const mp = mediaPreview(m.attachments ?? []);\n  if (mp !== '') return { author, snippet: mp };",
    expect: 'R4',
  },
  {
    name: 'картинка без текста даёт пустую строку',
    file: REL,
    from: 'snippet: mediaPreview(m.attachments ?? [])',
    to: "snippet: ''",
    expect: 'R3',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
