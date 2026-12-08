#!/usr/bin/env node
// [check-chat-messages] Поведенческий гейт ленты открытой беседы (фаза 48, план 16; CHT-08, D-06,
// ADR 0003 §6-§7). Исполняет НАСТОЯЩИЕ merge.ts (и messages.svelte.ts) через _rune-harness.
// Данные — fixtures/chat-messages/cases.json (вымышленные).
//
// Кейсы политик:
//   [M1] слияние по id: больший rev побеждает, сортировка по seq;
//   [M2] эхо с тем же clientMsgId вытесняет временную запись (без дубля);
//   [M3] потолок: обрезка старых только у низа; maxRev/lowestSeq/highestSeq.
//
// Usage: node scripts/check-chat-messages.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, UI } from './_rune-harness.mjs';

const TAG = '[check-chat-messages]';
const MERGE_REL = '../../packages/chat/src/policies/merge.ts';

const msg = (o) => ({
  conversationId: 1,
  kind: 'text',
  authorUserId: 2,
  clientMsgId: null,
  isOwn: false,
  bodyJson: '{}',
  bodyText: '',
  createdAtUtc: 0,
  ...o,
});

async function runCases(overrides) {
  const cases = JSON.parse(
    fs.readFileSync(path.join(UI, 'scripts/fixtures/chat-messages/cases.json'), 'utf8'),
  );
  installHarness({ stubs: {}, overrides });
  const mg = await import(pkgUrl('chat', 'policies/merge.ts'));

  const bad = [];
  const expect = (code, cond, msg_) => {
    if (!cond) bad.push(`[${code}] ${msg_}`);
  };

  for (const k of cases.merge) {
    const out = mg.mergeMessages(k.existing.map(msg), k.incoming.map(msg));
    const code = k.name.includes('clientMsgId') ? 'M2' : 'M1';
    expect(code, out.length === k.expect.length, `${k.name}: длина ${out.length}`);
    k.expect.forEach((e, i) => {
      for (const key of Object.keys(e)) {
        expect(code, out[i] && out[i][key] === e[key], `${k.name}: [${i}].${key}`);
      }
    });
  }
  for (const k of cases.trim) {
    const items = Array.from({ length: k.count }, (_, i) => msg({ id: i + 1, seq: i + 1, rev: 1 }));
    const r = mg.trimToCeiling(items, 500, k.atBottom);
    expect('M3', r.trimmedOlder === k.trimmed, `${k.name}: trimmedOlder ${r.trimmedOlder}`);
    expect('M3', r.items.length === k.len, `${k.name}: длина ${r.items.length}`);
    expect('M3', r.items[0].seq === k.firstSeq, `${k.name}: первый seq ${r.items[0].seq}`);
  }
  const some = [msg({ id: 4, seq: 8, rev: 2 }), msg({ id: 5, seq: 3, rev: 7 })];
  expect('M3', mg.maxRev(some) === 7, 'maxRev');
  expect('M3', mg.lowestSeq(some) === 3 && mg.highestSeq(some) === 8, 'lowestSeq/highestSeq');
  expect('M3', mg.lowestSeq([]) === null && mg.highestSeq([]) === null, 'пустое окно');
  return bad;
}

const MUTANTS = [
  {
    name: 'побеждает меньший rev',
    file: MERGE_REL,
    from: 'if (!prev || m.rev >= prev.rev) byId.set(m.id, m);',
    to: 'if (!prev || m.rev <= prev.rev) byId.set(m.id, m);',
    expect: 'M1',
  },
  {
    name: 'дубль по clientMsgId',
    file: MERGE_REL,
    from: 'if (e.clientMsgId === m.clientMsgId && id !== m.id) byId.delete(id);',
    to: '',
    expect: 'M2',
  },
  {
    name: 'обрезка при atBottom=false',
    file: MERGE_REL,
    from: 'if (!atBottom || items.length <= ceiling)',
    to: 'if (items.length <= ceiling)',
    expect: 'M3',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
