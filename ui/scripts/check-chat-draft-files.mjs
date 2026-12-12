#!/usr/bin/env node
// [check-chat-draft-files] Поведенческий гейт чипов файлов черновика (Phase 49, план 12; WR-04
// ревью фазы 49). Исполняет НАСТОЯЩИЙ packages/chat/src/stores/draftFiles.svelte.ts (с
// attachmentLimits, rejectText, realtime) через _rune-harness; заглушены только
// @trackly/attachments/api (загрузка, удаление, список, лимит) и @trackly/transport/ws.
//
//   [F1] крестик у загружающегося чипа: после окончания загрузки файл удаляется на сервере, а
//        чип не воскресает (иначе файл остаётся im_draft и занимает слот при следующем чтении);
//   [F2] clearAfterSend снимает только ушедшие в сообщение id: чип, добавленный после нажатия
//        «Отправить», остаётся;
//   [F3] слоты лимита (10) занимают только загружающиеся и готовые чипы, чипы с ошибкой — нет;
//   [F4] refreshDraftFiles сверяет чипы с сервером: ушедшие к сообщению файлы пропадают;
//   [F5] проводка Composer.svelte текстом: onSent снимает только отправленные id, onUnknown
//        (сообщение забрала другая вкладка) зовёт refreshDraftFiles.
// Ограничение: настоящая сеть и загрузка — только в приложении; здесь логика стора.
//
// Usage: node scripts/check-chat-draft-files.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, SRC, until } from './_rune-harness.mjs';

const TAG = '[check-chat-draft-files]';
const DF = '../../packages/chat/src/stores/draftFiles.svelte.ts';
const CO = '../../packages/chat/src/components/Composer.svelte';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent() { return () => {}; }
  export function onWsResync() { return () => {}; }`,
  '@trackly/attachments/api': `const H = () => globalThis.__h;
  export const attachments = {
    getLimit: async () => ({ maxBytes: 1000000 }),
    remove: async (id) => { H().removed.push(id); },
    list: async () => ({ items: H().serverList, maxSizeBytes: 1000000 }),
  };
  export function uploadAttachment(kind, conv, file) {
    return new Promise((resolve) => H().uploads.push({ file, resolve }));
  }`,
};

async function runCases(overrides) {
  const H = { removed: [], uploads: [], serverList: [] };
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const df = await import(pkgUrl('chat', 'stores/draftFiles.svelte.ts'));
  const bad = [];
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };
  const C = 7;
  const file = (name) => ({ name, size: 10, type: 'text/plain' });
  const chips = () => df.chatDraftFiles.byConversation[C] ?? [];
  const att = (id) => ({
    id,
    originalName: `f${id}.txt`,
    sizeBytes: 10,
    mime: 'text/plain',
    hasThumbnail: false,
  });
  const reset = () => {
    H.removed = [];
    H.uploads = [];
    H.serverList = [];
    df.chatDraftFiles.byConversation = {};
  };

  // F1: крестик во время загрузки
  reset();
  await df.addFiles(C, [file('a.txt')]);
  const key = chips()[0]?.key;
  expect('F1', chips()[0]?.state === 'uploading', 'чип не в состоянии загрузки');
  await until(() => H.uploads.length === 1);
  await df.remove(C, key);
  H.uploads[0]?.resolve({ attachment: { id: 41, mime: 'text/plain', hasThumbnail: false } });
  await until(() => H.removed.length > 0, 500);
  expect('F1', H.removed.join() === '41', `файл снятого чипа не удалён на сервере: ${H.removed}`);
  expect('F1', chips().length === 0, `снятый чип воскрес: ${JSON.stringify(chips())}`);

  // F2: снимаются только ушедшие файлы
  reset();
  H.serverList = [att(51), att(52)];
  await df.loadForConversation(C);
  const sentIds = df.readyIds(C);
  H.serverList = [att(51), att(52), att(53)];
  await df.loadForConversation(C);
  df.clearAfterSend(C, sentIds);
  expect(
    'F2',
    chips()
      .map((c) => c.attachmentId)
      .join() === '53',
    `после отправки остались ${chips()
      .map((c) => c.attachmentId)
      .join()}, ждали только добавленный позже 53`,
  );

  // F3: чипы с ошибкой не занимают слоты
  reset();
  df.chatDraftFiles.byConversation = {
    [C]: Array.from({ length: 10 }, (_, i) => ({
      key: `rej-x${i}`,
      attachmentId: null,
      name: `bad${i}.txt`,
      size: 0,
      mime: '',
      state: 'error',
      progress: 0,
      errorText: 'ошибка',
      hasThumb: false,
    })),
  };
  await df.addFiles(C, [file('ok.txt')]);
  expect(
    'F3',
    chips().some((c) => c.name === 'ok.txt' && c.state === 'uploading'),
    'файл отклонён лимитом, хотя все 10 чипов — ошибки',
  );
  H.uploads.forEach((u) => u.resolve({ rejectCode: 'network' }));

  // F4: сверка с сервером без смены открытой беседы
  reset();
  H.serverList = [att(61), att(62)];
  await df.loadForConversation(C);
  H.serverList = [];
  await df.refreshDraftFiles(C);
  expect(
    'F4',
    chips().length === 0,
    `ушедшие к сообщению файлы остались чипами: ${chips().length}`,
  );

  // F5: проводка Composer (комментарии отбрасываются)
  const coPath = path.join(SRC, CO);
  const co = (overrides[coPath] ?? [])
    .reduce((t, [a, b]) => t.replace(a, b), fs.readFileSync(coPath, 'utf8'))
    .split('\n')
    .filter((l) => !/^\s*\/\//.test(l))
    .join('\n');
  expect(
    'F5',
    /const ids = readyIds\(conversationId\);[\s\S]*?attachmentIds: ids,[\s\S]*?onSent: \(\) => clearFiles\(conversationId, ids\)/.test(
      co,
    ),
    'Composer снимает после отправки не те чипы, что ушли',
  );
  expect(
    'F5',
    /onUnknown: \(\) => void refreshDraftFiles\(conversationId\)/.test(co),
    'Composer не сверяет чипы, когда сообщение забрала другая вкладка',
  );
  return bad;
}

const MUTANTS = [
  {
    name: 'Composer без onUnknown',
    file: CO,
    from: '      onUnknown: () => void refreshDraftFiles(conversationId),\n',
    to: '',
    expect: 'F5',
  },
  {
    name: 'загрузка снятого чипа не удаляется на сервере',
    file: DF,
    from: '        void attachments.remove(res.attachment.id).catch(() => {});\n',
    to: '',
    expect: 'F1',
  },
  {
    name: 'clearAfterSend снимает все чипы',
    file: DF,
    from: '    chipsOf(conversationId).filter((c) => c.attachmentId === null || !sent.has(c.attachmentId)),',
    to: '    [],',
    expect: 'F2',
  },
  {
    name: 'чипы с ошибкой занимают слоты',
    file: DF,
    from: "chipsOf(conversationId).filter((c) => c.state === 'uploading' || c.state === 'ready')",
    to: 'chipsOf(conversationId).filter(() => true)',
    expect: 'F3',
  },
  {
    name: 'сверка оставляет прежние готовые чипы',
    file: DF,
    from: "    const local = chipsOf(conversationId).filter((c) => c.state !== 'ready');",
    to: '    const local = chipsOf(conversationId);',
    expect: 'F4',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
