#!/usr/bin/env node
// [check-attachment-limits] Пределы размера в «Настройках» (фаза 55.4, MED-03, D-03). Монтирует
// настоящий AttachmentSettings.svelte в подставной DOM (_component-harness.mjs), отвечает за
// сервер и проверяет, что уходит в запросах.
//
//   [S1] поле «Размер видео» показывает предел с сервера, подраздел стоит в «Хранилище»;
//   [S2] 1 и 500 сохраняются командой attachments_set_video_limit в байтах, ровно одним запросом,
//        после чего кнопка отключена;
//   [S3] вне 1..500 и не целое: текст с границами, кнопка отключена, запроса нет;
//   [S4] отказ сервера оставляет число в поле, показывает ошибку и даёт повторить;
//   [S5] общий предел живёт отдельно: своя граница 100, своя команда;
//   [S6] границы и значение по умолчанию на экране те же, что в trackly-core.
//
// Usage: node scripts/check-attachment-limits.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { installComponents } from './_component-harness.mjs';
import { gateMain, pkgUrl, SRC, UI } from './_rune-harness.mjs';

const TAG = '[check-attachment-limits]';
const PANEL = 'features/settings/AttachmentSettings.svelte';
const STORAGE = 'features/settings/StorageSettings.svelte';
const API = '../../packages/attachments/src/api.ts';
const CORE = '../crates/trackly-core/src/domain/attachments.rs';
const MB = 1024 * 1024;
const VIDEO = 'attachment-video-limit-input';
const GENERAL = 'attachment-limit-input';
const SAVE_VIDEO = 'Сохранить лимит видео';
const SAVE_GENERAL = 'Сохранить лимит';

async function runCases(overrides) {
  const bad = [];
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };
  const ui = await installComponents({ real: [path.join(SRC, PANEL)], overrides });
  const { toastStore } = await import(pkgUrl('kit', 'stores/toast.svelte.ts'));

  let sent = [];
  let refuse = false;
  const limits = {
    maxBytes: 20 * MB,
    defaultBytes: 20 * MB,
    ceilingBytes: 100 * MB,
    maxVideoBytes: 70 * MB,
    defaultVideoBytes: 100 * MB,
    ceilingVideoBytes: 500 * MB,
    path: 'attachments',
  };
  globalThis.fetch = async (url, init) => {
    const name = url.replace('/api/v1/', '');
    const saving = name.startsWith('attachments_set_');
    if (saving) sent.push(`${name} ${JSON.parse(init.body).bytes}`);
    const ok = !(saving && refuse);
    const body = name === 'attachments_get_limit' ? limits : null;
    return {
      ok,
      status: ok ? 200 : 500,
      headers: { get: () => 'application/json' },
      json: async () => (ok ? body : { code: 'INTERNAL', message: 'сбой' }),
    };
  };

  /** Открывает подраздел; `type` вводит текст в поле, `disabled` - состояние кнопки. */
  const open = async () => {
    sent = [];
    toastStore.items.length = 0;
    const view = await ui.open(path.join(SRC, PANEL));
    const field = (id) => {
      const found = ui.seen('Input').filter((p) => p.id === id);
      if (found.length !== 1) throw new Error(`поле ${id}: найдено ${found.length}`);
      return found[0];
    };
    const type = async (id, text) => {
      field(id).oninput(text);
      await ui.settle();
    };
    const all = (n = globalThis.document.body) => [n, ...n.childNodes.flatMap(all)];
    const disabled = (label) => {
      const el = all().find((n) => n.localName === 'button' && n.textContent.trim() === label);
      if (!el) throw new Error(`нет кнопки «${label}»`);
      return el.disabled === true;
    };
    return { ...view, field, type, disabled };
  };

  {
    const v = await open();
    expect('S1', v.field(VIDEO).value === '70', `в поле видео «${v.field(VIDEO).value}»`);
    expect('S1', /Максимальный размер видео в чате/.test(v.text()), 'нет подписи поля видео');
    expect('S1', v.disabled(SAVE_VIDEO), 'без изменений кнопка видео доступна');
    const storage = fs.readFileSync(path.join(SRC, STORAGE), 'utf8');
    expect('S1', /<AttachmentSettings\s*\/>/.test(storage), 'подраздела нет в «Хранилище»');
    await v.close();
  }

  for (const n of [1, 500]) {
    const v = await open();
    await v.type(VIDEO, String(n));
    expect('S2', !v.disabled(SAVE_VIDEO), `${n}: сохранить нельзя`);
    if (!v.disabled(SAVE_VIDEO)) await v.click(SAVE_VIDEO);
    const want = `attachments_set_video_limit ${n * MB}`;
    expect('S2', sent.join() === want, `${n}: ушло «${sent}», ожидалось «${want}»`);
    expect('S2', v.disabled(SAVE_VIDEO), `${n}: после сохранения кнопка доступна`);
    const done = toastStore.items.map((t) => `${t.kind} ${t.message}`).join();
    expect('S2', done === `success Лимит размера видео: ${n} МБ`, `${n}: сообщение «${done}»`);
    await v.close();
  }

  for (const text of ['0', '501', '-5', '1.5', '', '5 МБ', '1e2']) {
    const v = await open();
    await v.type(VIDEO, text);
    expect('S3', v.disabled(SAVE_VIDEO), `«${text}»: кнопка доступна`);
    expect('S3', v.field(VIDEO).invalid === true, `«${text}»: поле не помечено`);
    expect('S3', /целое число от 1 до 500\./.test(v.text()), `«${text}»: нет текста с границами`);
    if (!v.disabled(SAVE_VIDEO)) await v.click(SAVE_VIDEO);
    expect('S3', sent.length === 0, `«${text}»: ушло «${sent}»`);
    await v.close();
  }

  {
    const v = await open();
    await v.type(VIDEO, '5');
    refuse = true;
    await v.click(SAVE_VIDEO);
    refuse = false;
    expect('S4', v.field(VIDEO).value === '5', 'число пропало из поля');
    expect('S4', toastStore.items.map((t) => t.kind).join() === 'error', 'нет ошибки');
    expect('S4', !v.disabled(SAVE_VIDEO), 'повторить нельзя');
    await v.close();
  }

  {
    const v = await open();
    await v.type(GENERAL, '101');
    expect('S5', v.disabled(SAVE_GENERAL), 'общий предел 101 принят');
    await v.type(GENERAL, '100');
    await v.click(SAVE_GENERAL);
    expect('S5', sent.join() === `attachments_set_limit ${100 * MB}`, `общий: ушло «${sent}»`);
    expect('S5', v.field(VIDEO).value === '70', 'общий предел изменил поле видео');
    await v.close();
  }

  {
    const core = fs.readFileSync(path.join(UI, CORE), 'utf8');
    const mb = (name) =>
      new RegExp(`pub const ${name}: u64 = (\\d+) \\* 1024 \\* 1024;`).exec(core)?.[1];
    const v = await open();
    for (const [what, top, start] of [
      ['видео', 'VIDEO_MAX_BYTES_CEILING', 'DEFAULT_VIDEO_MAX_BYTES'],
      ['общий', 'MAX_BYTES_CEILING', 'DEFAULT_MAX_BYTES'],
    ]) {
      const hint = `От 1 до ${mb(top)} МБ. По умолчанию ${mb(start)} МБ.`;
      expect('S6', v.text().includes(hint), `${what}: на экране нет «${hint}»`);
    }
    await v.close();
  }
  return bad;
}

const MUTANTS = [
  {
    name: 'в поле видео общий предел',
    file: PANEL,
    from: 'Math.round(dto.maxVideoBytes / MB)',
    to: 'Math.round(dto.maxBytes / MB)',
    expect: 'S1',
  },
  {
    name: 'видео сохраняется командой общего предела',
    file: PANEL,
    from: 'attachments.setVideoLimit(',
    to: 'attachments.setLimit(',
    expect: 'S2',
  },
  {
    name: 'команда в api не та',
    file: API,
    from: "'attachments_set_video_limit'",
    to: "'attachments_set_limit'",
    expect: 'S2',
  },
  {
    name: 'уходят мегабайты, а не байты',
    file: PANEL,
    from: 'setVideoLimit(videoMb * MB)',
    to: 'setVideoLimit(videoMb)',
    expect: 'S2',
  },
  {
    name: 'верхняя граница видео 100',
    file: PANEL,
    from: 'const MAX_VIDEO_MB = 500;',
    to: 'const MAX_VIDEO_MB = 100;',
    expect: 'S2',
  },
  {
    name: 'верхняя граница видео 501',
    file: PANEL,
    from: 'const MAX_VIDEO_MB = 500;',
    to: 'const MAX_VIDEO_MB = 501;',
    expect: 'S3',
  },
  {
    name: 'ноль принят',
    file: PANEL,
    from: 'videoMb >= MIN_MB',
    to: 'videoMb >= 0',
    expect: 'S3',
  },
  {
    name: 'дробное и «1e2» приняты',
    file: PANEL,
    from: ' && Number.isInteger(n) && String(n) === raw',
    to: ' && !Number.isNaN(n)',
    expect: 'S3',
  },
  {
    name: 'после сохранения кнопка остаётся доступной',
    file: PANEL,
    from: 'savedVideoMb = videoMb;\n',
    to: '',
    expect: 'S2',
  },
  {
    name: 'предел считается сохранённым до ответа',
    file: PANEL,
    from: 'savingVideo = true;\n',
    to: 'savingVideo = true;\n    savedVideoMb = videoMb;\n',
    expect: 'S4',
  },
  {
    name: 'общий предел до 500',
    file: PANEL,
    from: 'const MAX_MB = 100;',
    to: 'const MAX_MB = 500;',
    expect: 'S5',
  },
  {
    name: 'подсказка видео разошлась с сервером',
    file: PANEL,
    from: 'От 1 до 500 МБ. По умолчанию 100 МБ.',
    to: 'От 1 до 500 МБ. По умолчанию 200 МБ.',
    expect: 'S6',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
