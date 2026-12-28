#!/usr/bin/env node
// [check-chat-media] Аудио и видео в чате (Phase 55.4, план 02). Исполняет настоящие
// packages/attachments/src/media.ts, rejectText.ts и packages/chat/src/policies/attachmentLimits.ts
// и сверяет текстом проводку плиток, просмотрщика и поля ввода.
//
//   [K1] видео меряется своим пределом, аудио и прочее - общим; предел 0 - решает сервер;
//   [K2] отказ называет сработавший предел, отказ по типу перечисляет аудио и видео;
//   [K3] поле ввода чата предлагает аудио и видео, блок «Вложения» карточек - нет (D-02);
//   [K4] лента ничего не качает до нажатия: у аудио preload="none", тега video в ленте нет;
//   [K5] просмотрщик играет аудио и видео, сбой кодека даёт текст, а не пустое окно (D-07);
//   [K6] «Удалённые сообщения» открывают аудио и видео тем же просмотрщиком (D-08).
// Ограничение: воспроизведение и кодеки проверяются только вживую, в WebView2 и WKWebView.
//
// Usage: node scripts/check-chat-media.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, SRC } from './_rune-harness.mjs';

const TAG = '[check-chat-media]';
const P = '../../packages/';
const MEDIA = `${P}attachments/src/media.ts`;
const REJECT = `${P}attachments/src/rejectText.ts`;
const VIEWER = `${P}attachments/src/AttachmentViewer.svelte`;
const BLOCK = `${P}attachments/src/AttachmentsBlock.svelte`;
const LIMITS = `${P}chat/src/policies/attachmentLimits.ts`;
const FEED = `${P}chat/src/render/MessageMedia.svelte`;
const COMPOSER = `${P}chat/src/components/Composer.svelte`;
const DELETED = `${P}chatmod/src/deletedView.ts`;
const MB = 1024 * 1024;

async function runCases(overrides) {
  installHarness({ stubs: {}, overrides });
  const { checkAddFiles } = await import(pkgUrl('chat', 'policies/attachmentLimits.ts'));
  const { chatRejectLine } = await import(pkgUrl('attachments', 'rejectText.ts'));
  const { isViewable } = await import(pkgUrl('chatmod', 'deletedView.ts'));
  const bad = [];
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };
  const read = (rel) => {
    const p = path.join(SRC, rel);
    return (overrides[p] ?? []).reduce((t, [a, b]) => t.replace(a, b), fs.readFileSync(p, 'utf8'));
  };

  const limits = { maxBytes: 20 * MB, maxVideoBytes: 100 * MB };
  const ok = (name, mb, type = '', l = limits) =>
    checkAddFiles({ existing: 0, incoming: [{ name, size: mb * MB, type }], limits: l }).accepted
      .length === 1;
  expect('K1', ok('a.mp4', 90), 'видео 90 МБ отклонено при пределе 100');
  expect('K1', !ok('a.MOV', 101), 'видео сверх своего предела принято');
  expect('K1', ok('a.bin', 90, 'video/webm'), 'тип от системы не учтён');
  expect('K1', !ok('a.mp3', 21), 'аудио сверх общего предела принято');
  expect('K1', !ok('a.pdf', 21), 'PDF сверх общего предела принят');
  const small = { maxBytes: 20 * MB, maxVideoBytes: 5 * MB };
  expect('K1', !ok('a.mp4', 10, '', small), 'видео меряется общим пределом');
  expect('K1', ok('a.mp4', 400, '', { maxBytes: 0, maxVideoBytes: 0 }), 'предел 0 не пропущен');

  const line = (name, code) => chatRejectLine({ name, size: 200 * MB }, code, limits);
  expect('K2', /видео больше 100 МБ/.test(line('a.mp4', 'too_large')), 'отказ видео без предела');
  expect('K2', /больше 20 МБ/.test(line('a.zip', 'too_large')), 'отказ файла без предела');
  const types = line('a.avi', 'type_not_allowed');
  expect('K2', /MP4/.test(types) && /MP3/.test(types), 'отказ по типу молчит про аудио и видео');

  expect('K3', /const ACCEPT = `[^`]*\$\{MEDIA_ACCEPT\}/.test(read(COMPOSER)), 'выбор файлов чата');
  expect('K3', !/MEDIA_ACCEPT|\.mp4|\.mp3/.test(read(BLOCK)), 'карточка предлагает аудио/видео');

  const feed = read(FEED).replace(/<style[\s\S]*$/, '');
  const audio = feed.match(/<audio[\s\S]*?<\/audio>/g) ?? [];
  expect('K4', audio.length === 1, 'в ленте нет проигрывателя аудио');
  expect(
    'K4',
    audio.every((t) => /\bcontrols\b/.test(t) && /preload="none"/.test(t) && !/autoplay/.test(t)),
    'аудио ленты качается до нажатия',
  );
  expect('K4', !/<video/.test(feed), 'в ленте есть тег video');

  const v = read(VIEWER);
  for (const tag of ['video', 'audio']) {
    const t = v.match(new RegExp(`<${tag}[\\s\\S]*?</${tag}>`))?.[0] ?? '';
    expect('K5', /\bcontrols\b/.test(t), `${tag}: нет управления`);
    expect('K5', /onerror=\{onMediaError\}/.test(t), `${tag}: сбой не обработан`);
  }
  expect('K5', /status === 'codec'[\s\S]{0,120}\{CODEC_TEXT\}/.test(v), 'нет текста про кодек');
  expect('K5', /videoWidth === 0\) status = 'codec'/.test(v), 'видео без картинки не распознано');

  for (const mime of ['video/mp4', 'audio/ogg', 'image/png', 'application/pdf']) {
    expect('K6', isViewable({ mime, unavailable: false }), `${mime} не открывается`);
  }
  expect('K6', !isViewable({ mime: 'video/mp4', unavailable: true }), 'открыт стёртый файл');
  expect('K6', !isViewable({ mime: 'application/zip' }), 'открыт архив');
  return bad;
}

const MUTANTS = [
  {
    name: 'видео меряется общим пределом',
    file: MEDIA,
    from: '? limits.maxVideoBytes : limits.maxBytes',
    to: '? limits.maxBytes : limits.maxBytes',
    expect: 'K1',
  },
  {
    name: 'предел 0 отклоняет всё',
    file: LIMITS,
    from: 'if (max > 0 && f.size > max)',
    to: 'if (f.size > max)',
    expect: 'K1',
  },
  {
    name: 'отказ видео без слова «видео»',
    file: REJECT,
    from: '— видео больше',
    to: '— больше',
    expect: 'K2',
  },
  {
    name: 'поле ввода без аудио и видео',
    file: COMPOSER,
    from: '${MEDIA_ACCEPT},',
    to: '',
    expect: 'K3',
  },
  {
    name: 'аудио ленты качается сразу',
    file: FEED,
    from: 'preload="none"\n',
    to: 'preload="auto"\n',
    expect: 'K4',
  },
  {
    name: 'сбой видео не обработан',
    file: VIEWER,
    from: 'onloadedmetadata={onVideoMeta}\n                onerror={onMediaError}',
    to: 'onloadedmetadata={onVideoMeta}',
    expect: 'K5',
  },
  {
    name: 'в «Удалённых» видео не открывается',
    file: DELETED,
    from: '(image|audio|video)',
    to: '(image)',
    expect: 'K6',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
