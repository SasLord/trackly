#!/usr/bin/env node
// [check-attachment-tile] Меню и подпись удалённого вложения (quick 261230-e56).
//
// Исполняет НАСТОЯЩИЙ packages/attachments/src/AttachmentTile.svelte (_component-harness).
//
//   [T1] обычный удалённый файл: у Администратора есть и «Восстановить», и «Удалить навсегда»,
//        нажатие доходит до обработчика;
//   [T2] файл убран правкой сообщения (`removedByEdit`): «Восстановить» нет, остальное есть;
//   [T3] подпись говорит, кто удалил; если правка была до записи автора - «Убран правкой
//        сообщения», а не «Администратор (приложение)»;
//   [T4] живой файл и чужая роль действий с удалёнными не получают.
//
// Usage: node scripts/check-attachment-tile.mjs [--selftest]

import path from 'node:path';
import { installComponents } from './_component-harness.mjs';
import { gateMain, SRC } from './_rune-harness.mjs';

const TAG = '[check-attachment-tile]';
const TILE = '../../packages/attachments/src/AttachmentTile.svelte';
const ICON = '../../packages/attachments/src/AttachmentTypeIcon.svelte';

const STUBS = {
  './api': `export const attachmentUrl = (id) => 'file:' + id;`,
  '@trackly/kit/utils/date': `export const formatDateTimeShort = (at) => 'время ' + at;`,
  '@trackly/kit/utils/formatFileSize': `export const formatFileSize = (n) => n + ' Б';`,
};

const RESTORE = 'Восстановить';
const PURGE = 'Удалить навсегда';

async function runCases(overrides) {
  const file = path.join(SRC, TILE);
  const ui = await installComponents({
    real: [file, path.join(SRC, ICON)],
    stubs: STUBS,
    overrides,
  });
  const bad = [];
  const need = (code, what, ok) => ok || bad.push(`[${code}] ${what}`);
  const item = {
    id: 5,
    originalName: 'фото.png',
    mime: 'image/png',
    sizeBytes: 9,
    hasThumbnail: false,
    viewable: true,
    missing: false,
    uploadedByName: 'Сидоров С.С.',
    uploadedById: 3,
    createdAtUtc: 10,
    deletedByName: 'Петров П.П.',
    deletedById: 4,
    deletedAtUtc: 20,
    fromMessage: true,
    removedByEdit: false,
  };
  const show = async (over, props, run) => {
    const calls = [];
    const view = await ui.open(file, {
      item: { ...item, ...over },
      state: 'deleted',
      canManageDeleted: true,
      onRestore: (i) => calls.push(`restore ${i.id}`),
      onPurge: (i) => calls.push(`purge ${i.id}`),
      ...props,
    });
    const labels = view.labels().map((l) => l.trim());
    await run({ view, labels, calls, text: view.text() });
    await view.close();
  };

  await show({}, {}, async ({ view, labels, calls, text }) => {
    need('T1', `меню: ${labels}`, labels.includes(RESTORE) && labels.includes(PURGE));
    if (labels.includes(RESTORE)) await view.click(RESTORE);
    if (labels.includes(PURGE)) await view.click(PURGE);
    need('T1', `вызовы: ${calls}`, calls.join() === 'restore 5,purge 5');
    need('T3', `подпись: ${text}`, text.includes('Удалил: Петров П.П. · время 20'));
  });
  await show({ removedByEdit: true }, {}, async ({ view, labels, calls, text }) => {
    need('T2', `«${RESTORE}» у убранного правкой: ${labels}`, !labels.includes(RESTORE));
    need(
      'T2',
      `меню: ${labels}`,
      ['Открыть', 'Скачать', PURGE].every((l) => labels.includes(l)),
    );
    if (labels.includes(PURGE)) await view.click(PURGE);
    need('T2', `вызовы: ${calls}`, calls.join() === 'purge 5');
    need('T3', `подпись: ${text}`, text.includes('Удалил: Петров П.П. · время 20'));
  });
  const nobody = { deletedByName: null, deletedById: null };
  await show({ ...nobody, removedByEdit: true }, {}, ({ text }) => {
    need('T3', `автор не записан: ${text}`, text.includes('Убран правкой сообщения · время 20'));
    need('T3', `приписан приложению: ${text}`, !text.includes('Администратор'));
  });
  await show(nobody, {}, ({ text }) => {
    need('T3', `удаление из приложения: ${text}`, text.includes('Администратор (приложение)'));
  });
  for (const props of [{ canManageDeleted: false }, { state: 'normal' }, { readonly: true }]) {
    await show({}, props, ({ labels }) => {
      const extra = labels.filter((l) => l === RESTORE || l === PURGE);
      need('T4', `${JSON.stringify(props)}: ${extra}`, extra.length === 0);
    });
  }
  return bad;
}

await gateMain({
  tag: TAG,
  scriptUrl: import.meta.url,
  runCases,
  mutants: [
    {
      name: '«Восстановить» предложено и файлу, убранному правкой',
      file: TILE,
      from: '{#if !item.removedByEdit}',
      to: '{#if true}',
      expect: 'T2',
    },
    {
      name: '«Восстановить» пропало у обычного удалённого файла',
      file: TILE,
      from: '{#if !item.removedByEdit}',
      to: '{#if false}',
      expect: 'T1',
    },
    {
      name: 'старая правка приписана приложению',
      file: TILE,
      from: 'removerUnknown(item)\n',
      to: 'false\n',
      expect: 'T3',
    },
    {
      name: 'действия с удалёнными видны всем',
      file: TILE,
      from: "tileState === 'deleted' && canManageDeleted && !readonly",
      to: "tileState === 'deleted'",
      expect: 'T4',
    },
  ],
});
