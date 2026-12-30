#!/usr/bin/env node
// [check-attachment-history] Строки «Истории» о файлах (quick 261230-r56).
//
// Исполняет НАСТОЯЩИЙ packages/attachments/src/AttachmentHistory.svelte (_component-harness).
//
//   [A1] имя есть: прежние подписи всех четырёх событий, автор на месте;
//   [A2] имя стёрто («Удалить навсегда»): вместо имени сказано «имя стёрто», автор и время на
//        месте, пустых кавычек и кнопки без подписи нет.
//
// Usage: node scripts/check-attachment-history.mjs [--selftest]

import path from 'node:path';
import { installComponents } from './_component-harness.mjs';
import { gateMain, SRC } from './_rune-harness.mjs';

const TAG = '[check-attachment-history]';
const HISTORY = '../../packages/attachments/src/AttachmentHistory.svelte';

const STUBS = {
  './host': `export const currentUser = () => ({ role: 'admin' });`,
  '@trackly/kit/utils/date': `export const formatDateTimeShort = (at) => 'время ' + at;`,
};

async function runCases(overrides) {
  const file = path.join(SRC, HISTORY);
  const ui = await installComponents({ real: [file], stubs: STUBS, overrides });
  const bad = [];
  const show = async (code, action, name, state, want) => {
    const ev = { attachmentId: 5, action, name, state, userName: 'Петров П.П.', createdAtUtc: 10 };
    const view = await ui.open(file, { events: [ev], onOpen() {} });
    if (view.text() !== want) bad.push(`[${code}] ${action}: ${view.text()} != ${want}`);
    if (view.labels().includes('')) bad.push(`[${code}] ${action}: кнопка без подписи`);
    await view.close();
  };
  const line = (text) => `время 10 — ${text}; Петров П.П.`;
  await show('A1', 'added', 'фото.png', 'active', line('Приложен файл «фото.png»'));
  await show('A1', 'added', 'фото.png', 'purged', line('Приложен файл «фото.png»'));
  await show('A1', 'deleted', 'фото.png', 'purged', line('Удалён файл «фото.png»'));
  await show('A1', 'restored', 'фото.png', 'purged', line('Восстановлен файл «фото.png»'));
  await show('A1', 'purged', 'фото.png', 'purged', line('Файл «фото.png» удалён навсегда'));
  await show('A2', 'added', '', 'purged', line('Приложен файл, имя стёрто'));
  await show('A2', 'deleted', '', 'purged', line('Удалён файл, имя стёрто'));
  await show('A2', 'restored', '', 'purged', line('Восстановлен файл, имя стёрто'));
  await show('A2', 'purged', '', 'purged', line('Файл удалён навсегда, имя стёрто'));
  return bad;
}

await gateMain({
  tag: TAG,
  scriptUrl: import.meta.url,
  runCases,
  mutants: [
    {
      name: 'стёртое имя показано пустыми кавычками',
      file: HISTORY,
      from: "{#if ev.name === ''}",
      to: '{#if false}',
      expect: 'A2',
    },
    {
      name: 'вместо имени всегда «имя стёрто»',
      file: HISTORY,
      from: "{#if ev.name === ''}",
      to: '{#if true}',
      expect: 'A1',
    },
  ],
});
