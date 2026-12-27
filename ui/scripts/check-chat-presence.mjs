#!/usr/bin/env node
// [check-chat-presence] Гейт кружка присутствия (Фаза 55.2, план 04; ONL-01, D-09..D-13).
//
// Структура по исходникам без комментариев:
//   [P1] Avatar: состояние читается из источника только при presence, kind === 'person' и
//        числовом id - все условия стоят ДО вызова lookup, соединены &&; presence по
//        умолчанию true;
//   [P2] Avatar: без записи кружка нет; при кружке title, aria-label «В сети»/«Отошёл»/
//        «Не в сети», role="img", без кружка aria-hidden; маска с -webkit- вариантом;
//   [P3] D-10: ForwardModal, все три списка MessageInfoModal и NotifyCard - presence={false};
//   [P4] фиктивный id (номер беседы или сообщения): ConversationRow, ConversationHeader и
//        MessageGroup выключают кружок, когда id пользователя неизвестен;
//   [P5] прочие места вызова кружок не выключают (D-09).
// Ограничение: не рендер. Вид кружка, вырез и подсказка проверяются только в приложении.
//
// Usage: node scripts/check-chat-presence.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, SRC, UI } from './_rune-harness.mjs';
import { walk } from './_roots.mjs';
import { stripComments } from './_strip.mjs';

const TAG = '[check-chat-presence]';
const AV = '../../packages/link-design/src/Avatar.svelte';
const CH = '../../packages/chat/src/components';
const FWD = `${CH}/ForwardModal.svelte`;
const INFO = `${CH}/MessageInfoModal.svelte`;
const CARD = `${CH}/NotifyCard.svelte`;
const ROW = `${CH}/ConversationRow.svelte`;
const HEAD = `${CH}/ConversationHeader.svelte`;
const GRP = `${CH}/MessageGroup.svelte`;

/** Файлы, где выключение или условие presence разрешено; во всех прочих - запрещено. */
const GUARDED = new Set([FWD, INFO, CARD, ROW, HEAD, GRP]);
function read(rel, overrides) {
  const abs = path.join(SRC, rel);
  let src = fs.readFileSync(abs, 'utf8');
  for (const [from, to] of overrides[abs] ?? []) {
    const n = src.split(from).length - 1;
    if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в ${rel}: ${from}`);
    src = src.replace(from, () => to);
  }
  return stripComments(src);
}

const calls = (src) => src.match(/<Avatar\b[\s\S]*?\/>/g) ?? [];
const squash = (s) => s.replace(/\s+/g, ' ');

async function runCases(overrides) {
  const bad = [];
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };

  const av = squash(read(AV, overrides));
  const state = /const state = \$derived\( ?(.*?) ?\);/.exec(av)?.[1] ?? '';
  const parts = /^([^?|]+?) \? lookup\(id\) : null,?$/.exec(state.trim())?.[1];
  const conds = (parts ?? '').split('&&').map((c) => c.trim());
  for (const c of ['presence', "kind === 'person'", "typeof id === 'number'", 'lookup'])
    expect('P1', conds.includes(c), `до lookup(id) нет условия ${c}: «${state}»`);
  expect('P1', av.split('lookup(').length === 2, 'lookup вызывается не ровно один раз');
  expect('P1', /\bpresence = true,/.test(av), 'presence не включён по умолчанию');

  expect('P2', /\{#if state\} <span class="dot \{state\}">/.test(av), 'кружок без условия state');
  expect('P2', av.includes('class:cut={state}'), 'вырез без условия state');
  for (const [k, t] of [
    ['online', 'В сети'],
    ['away', 'Отошёл'],
    ['offline', 'Не в сети'],
  ])
    expect('P2', av.includes(`${k}: '${t}'`), `нет подписи «${t}»`);
  for (const a of [
    "role={state ? 'img' : undefined}",
    'title={label}',
    'aria-label={label}',
    "aria-hidden={state ? undefined : 'true'}",
    '-webkit-mask: radial-gradient(',
  ])
    expect('P2', av.includes(a), `в Avatar нет «${a}»`);

  for (const [rel, count] of [
    [FWD, 1],
    [INFO, 3],
    [CARD, 1],
  ]) {
    const c = calls(read(rel, overrides));
    expect('P3', c.length === count, `${path.basename(rel)}: вызовов ${c.length}, нужно ${count}`);
    expect(
      'P3',
      c.every((x) => x.includes('presence={false}')),
      `${path.basename(rel)}: есть аватар без presence={false}`,
    );
  }

  for (const [rel, attr] of [
    [ROW, 'presence={conversation.peerUserId != null}'],
    [HEAD, 'presence={conversation.peerUserId != null}'],
    [GRP, 'presence={group.authorUserId != null}'],
  ]) {
    const c = calls(read(rel, overrides));
    expect('P4', c.length === 1, `${path.basename(rel)}: вызовов ${c.length}, нужен 1`);
    expect('P4', c[0]?.includes(attr), `${path.basename(rel)}: нет ${attr}`);
  }

  const guarded = new Set([...GUARDED].map((r) => path.join(SRC, r)));
  let others = 0;
  // Все корни фронтенда (ui, packages/*, link-ui) - общий обходчик _roots.mjs.
  for (const file of walk({ exts: ['.svelte'] })) {
    if (guarded.has(file)) continue;
    for (const c of calls(read(path.relative(SRC, file), overrides))) {
      others++;
      expect('P5', !/\bpresence\b/.test(c), `${path.relative(UI, file)}: кружок выключен`);
    }
  }
  expect('P5', others >= 8, `прочих вызовов ${others} (< 8) - вакуум`);

  return bad;
}

const MUTANTS = [
  {
    name: 'снято условие kind',
    file: AV,
    from: "presence && kind === 'person' && typeof",
    to: 'presence && typeof',
    expect: 'P1',
  },
  {
    name: 'условие kind переставлено после вызова lookup',
    file: AV,
    from: "presence && kind === 'person' && typeof id === 'number' && lookup ? lookup(id) : null,",
    to: "presence && typeof id === 'number' && lookup ? lookup(id) : kind === 'person' ? null : null,",
    expect: 'P1',
  },
  {
    name: 'кружок выключен по умолчанию',
    file: AV,
    from: 'presence = true,',
    to: 'presence = false,',
    expect: 'P1',
  },
  {
    name: 'нет варианта маски для WKWebView',
    file: AV,
    from: '-webkit-mask: radial-gradient(',
    to: '-webkit-mask-image: none; x: (',
    expect: 'P2',
  },
  {
    name: 'пересылка показывает кружок',
    file: FWD,
    from: 'presence={false}',
    to: '',
    expect: 'P3',
  },
  ...['r', 'u', 'p'].map((v) => ({
    name: `сведения о сообщении: список ${v} показывает кружок`,
    file: INFO,
    from: `id={${v}.userId} size={32} presence={false}`,
    to: `id={${v}.userId} size={32}`,
    expect: 'P3',
  })),
  {
    name: 'карточка уведомления показывает кружок',
    file: CARD,
    from: 'presence={false}',
    to: '',
    expect: 'P3',
  },
  ...[ROW, HEAD].map((file) => ({
    name: `${path.basename(file)}: кружок по номеру беседы`,
    file,
    from: 'presence={conversation.peerUserId != null}',
    to: '',
    expect: 'P4',
  })),
  {
    name: 'лента: кружок по номеру сообщения',
    file: GRP,
    from: 'presence={group.authorUserId != null}',
    to: '',
    expect: 'P4',
  },
  {
    name: 'панель участников выключила кружок',
    file: `${CH}/MembersPanel.svelte`,
    from: 'id={row.userId} size={32}',
    to: 'id={row.userId} size={32} presence={false}',
    expect: 'P5',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
