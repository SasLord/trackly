#!/usr/bin/env node
// [check-chat-media] Аудио и видео в чате (Phase 55.4, план 02). Исполняет настоящие
// packages/attachments/src/media.ts, rejectText.ts и packages/chat/src/policies/attachmentLimits.ts,
// монтирует настоящие AttachmentViewer.svelte и MessageMedia.svelte в подставной DOM
// (_component-harness.mjs) и сверяет текстом проводку плиток, просмотрщика и поля ввода.
//
//   [K1] видео меряется своим пределом, аудио и прочее - общим; предел 0 - решает сервер;
//   [K2] отказ называет сработавший предел, отказ по типу перечисляет аудио и видео; если файл
//        в выбранный предел укладывается или предел неизвестен, число не называется (IN-02);
//   [K3] поле ввода чата предлагает аудио и видео, блок «Вложения» карточек - нет (D-02);
//   [K4] лента ничего не качает до нажатия: у аудио preload="none", тега video в ленте нет;
//   [K5] просмотрщик играет аудио и видео, сбой кодека даёт текст, а не пустое окно (D-07);
//   [K6] «Удалённые сообщения» открывают аудио и видео тем же просмотрщиком (D-08);
//   [K7] новые объекты вложений с теми же id (реакция, правка) не перезапускают просмотр, а смена
//        файла и пометка «потерян» действуют (WR-03);
//   [K8] аудио ленты: по пробе одного байта отличаются обрыв связи, 404 и кодек, «Повторить»
//        возвращает проигрыватель; в Link проба идёт по тому же адресу trackly-att (WR-04);
//   [K9] у всех трёх проигрывателей закрыты своё «Скачать» и контекстное меню, а кнопка «Скачать»
//        спрашивает стража до сохранения (WR-05);
//   [K10] запуск одной записи ставит на паузу остальные, но не себя;
//   [K11] «Скачать» не проводит файл через память окна: пишет приложение, а в браузере качает
//         браузер по ссылке, если проба прошла.
//   [K12] файл, удалённый из «Вложений» (deleted): плитка «Файл удалён» без кнопки и имени, в тексте и
//         блоком, в том числе у стёртого с пустым типом; в просмотрщик он не попадает; чип правки (D-19).
// Ограничение: воспроизведение и кодеки проверяются только вживую, в WebView2 и WKWebView.
//
// Usage: node scripts/check-chat-media.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { installComponents } from './_component-harness.mjs';
import { gateMain, pkgUrl, SRC } from './_rune-harness.mjs';

const TAG = '[check-chat-media]';
const P = '../../packages/';
const MEDIA = `${P}attachments/src/media.ts`;
const REJECT = `${P}attachments/src/rejectText.ts`;
const API = `${P}attachments/src/api.ts`;
const VIEWER = `${P}attachments/src/AttachmentViewer.svelte`;
const BLOCK = `${P}attachments/src/AttachmentsBlock.svelte`;
const QUEUE = `${P}attachments/src/intakeQueue.svelte.ts`;
const LIMITS = `${P}chat/src/policies/attachmentLimits.ts`;
const FEED = `${P}chat/src/render/MessageMedia.svelte`;
const COMPOSER = `${P}chat/src/components/Composer.svelte`;
const CHIPS = `${P}chat/src/editor/AttachmentChips.svelte`;
const DELETED = `${P}chatmod/src/deletedView.ts`;
const ICON = `${P}attachments/src/AttachmentTypeIcon.svelte`;
const MB = 1024 * 1024;

/** Чего нет в подставном DOM: коды ошибок проигрывателя и наблюдатель размеров. */
function installMediaDom() {
  globalThis.HTMLMediaElement = class {};
  globalThis.HTMLIFrameElement = class {};
  globalThis.MediaError = { MEDIA_ERR_NETWORK: 2, MEDIA_ERR_DECODE: 3 };
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
}

async function runCases(overrides) {
  installMediaDom();
  const ui = await installComponents({
    real: [VIEWER, FEED, ICON, CHIPS].map((rel) => path.join(SRC, rel)),
    overrides,
  });
  const { checkAddFiles } = await import(pkgUrl('chat', 'policies/attachmentLimits.ts'));
  const { chatRejectLine } = await import(pkgUrl('attachments', 'rejectText.ts'));
  const attHost = await import(pkgUrl('attachments', 'host.ts'));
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
  const neutral = (size, l) => {
    const t = chatRejectLine({ name: 'голос.webm', size, type: 'video/webm' }, 'too_large', l);
    return /файл больше допустимого размера/.test(t) && !/больше \d/.test(t);
  };
  expect('K2', neutral(30 * MB, limits), 'назван предел видео, хотя сработал общий');
  expect('K2', neutral(100 * MB, limits), 'назван предел, в который файл укладывается ровно');
  expect('K2', neutral(30 * MB, { maxBytes: 0, maxVideoBytes: 0 }), 'назван неизвестный предел');
  const types = line('a.avi', 'type_not_allowed');
  expect('K2', /MP4/.test(types) && /MP3/.test(types), 'отказ по типу молчит про аудио и видео');

  expect('K3', /const ACCEPT = `[^`]*\$\{MEDIA_ACCEPT\}/.test(read(COMPOSER)), 'выбор файлов чата');
  const card = read(BLOCK) + read(QUEUE);
  expect('K3', /CARD_ACCEPT =\s*'\.jpg/.test(card), 'нет списка выбора файлов карточки');
  expect('K3', !/MEDIA_ACCEPT|\.mp4|\.mp3/.test(card), 'карточка предлагает аудио/видео');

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

  // Настоящие компоненты: `probes` - запросы пробы, `answer` - что отвечает на них сервер.
  const probes = [];
  let answer = async () => ({ ok: true, status: 206 });
  globalThis.fetch = (url, init) => {
    probes.push({ url, range: init?.headers?.Range });
    return answer();
  };
  const all = (n = globalThis.document.body) => [n, ...n.childNodes.flatMap(all)];
  const tags = (name) => all().filter((n) => n.localName === name);
  const signals = await import('svelte/internal/client');

  const dto = (id, over = {}) => ({
    id,
    originalName: `ролик-${id}.mp4`,
    mime: 'video/mp4',
    sizeBytes: 10 * MB,
    missing: false,
    createdAtUtc: 0,
    deletedAtUtc: null,
    ...over,
  });
  {
    const items = signals.state([dto(1), dto(2)]);
    const setItems = async (next) => {
      signals.set(items, next);
      await ui.settle();
    };
    const view = await ui.open(path.join(SRC, VIEWER), {
      get items() {
        return signals.get(items);
      },
      startId: 1,
      open: true,
      onClose() {},
    });
    const video = tags('video')[0];
    expect('K7', video !== undefined && probes.length === 1, 'видео не открылось после пробы');
    await setItems([dto(1), dto(2)]);
    expect('K7', probes.length === 1, 'новые объекты с теми же id вызвали повторную пробу');
    expect('K7', tags('video')[0] === video, 'проигрыватель пересоздан, просмотр начат сначала');
    await view.click('›');
    expect('K7', probes.length === 2 && /\/2\/file$/.test(probes[1].url), 'сосед не загружен');
    await setItems([dto(1), dto(2, { missing: true })]);
    expect('K7', /Файл не найден/.test(view.text()), 'пометка «потерян» не показана');
    await view.close();
  }

  // Щелчок правой кнопкой: событие идёт вверх, как в браузере; false - меню браузера закрыто.
  const browserMenuOpens = (el) => {
    const chain = [];
    for (let x = el; x; x = x.parentNode) chain.push(x);
    chain.push(globalThis.document, globalThis.window);
    const event = {
      type: 'contextmenu',
      target: el,
      defaultPrevented: false,
      cancelBubble: false,
      composedPath: () => chain,
      preventDefault() {
        this.defaultPrevented = true;
      },
    };
    for (const node of chain) {
      Object.defineProperty(event, 'currentTarget', { configurable: true, value: node });
      node.fire(event, false);
    }
    return !event.defaultPrevented;
  };
  const guarded = (name, el) => {
    if (!el) return expect('K9', false, `${name}: проигрывателя нет`);
    const list = el.getAttribute('controlslist') ?? '';
    expect('K9', list.split(' ').includes('nodownload'), `${name}: своё «Скачать» не убрано`);
    expect('K9', !browserMenuOpens(el), `${name}: открывается меню браузера`);
  };
  for (const [tag, mime] of [
    ['video', 'video/mp4'],
    ['audio', 'audio/mpeg'],
  ]) {
    const view = await ui.open(path.join(SRC, VIEWER), {
      items: [dto(3, { mime })],
      startId: 3,
      open: true,
      onClose() {},
    });
    guarded(`просмотрщик, ${tag}`, tags(tag)[0]);
    const order = [];
    let allow = false;
    const release = attHost.setDownloadGuard(async (id) => {
      order.push(`страж ${id}`);
      return allow;
    });
    attHost.setAttachmentsHost({
      currentUser: () => null,
      saveById: async () => {
        order.push('сохранение');
        throw new Error('нет места');
      },
    });
    answer = async () => ({ ok: true, status: 200, arrayBuffer: async () => new ArrayBuffer(1) });
    await view.click('Скачать');
    allow = true;
    await view.click('Скачать');
    expect(
      'K9',
      order.join() === 'страж 3,страж 3,сохранение',
      `${tag}: «Скачать» идёт мимо стража: ${order}`,
    );
    expect('K9', /Не удалось скачать файл/.test(view.text()), `${tag}: сбой скачивания не виден`);
    release();
    await view.close();
  }

  const CODEC = 4;
  const feedOf = async () => {
    probes.length = 0;
    const view = await ui.open(path.join(SRC, FEED), {
      attachments: [{ id: 7, name: 'запись.mp3', mime: 'audio/mpeg', size: MB, hasThumb: false }],
      messageId: 1,
      conversationId: 1,
      ids: [7],
      mode: 'blocks',
    });
    const fail = async (code) => {
      const el = tags('audio')[0];
      el.error = { code };
      el.fire({ type: 'error', target: el, currentTarget: el, composedPath: () => [el] }, false);
      await ui.settle();
    };
    return { ...view, fail };
  };
  const LOAD = /Не удалось загрузить запись/;
  for (const [name, reply, code, want, retry] of [
    ['нет связи', () => Promise.reject(new TypeError('нет сети')), CODEC, LOAD, true],
    ['ответ 500', async () => ({ ok: false, status: 500 }), CODEC, LOAD, true],
    ['ответ 404', async () => ({ ok: false, status: 404 }), CODEC, /Файл не найден/, true],
    ['обрыв в пути', async () => ({ ok: true, status: 206 }), 2, LOAD, true],
    ['незнакомый кодек', async () => ({ ok: true, status: 206 }), CODEC, /нужного кодека/, false],
  ]) {
    answer = reply;
    const view = await feedOf();
    const src = tags('audio')[0].getAttribute('src');
    expect('K8', probes.length === 0, `${name}: проба до нажатия`);
    guarded(`лента, ${name}`, tags('audio')[0]);
    await view.fail(code);
    const sent = probes.length === 1 && probes[0].url === src && probes[0].range === 'bytes=0-0';
    expect('K8', sent, `${name}: пробы ${JSON.stringify(probes)}, адрес записи ${src}`);
    expect('K8', want.test(view.text()), `${name}: текст «${view.text()}»`);
    const has = view.labels().includes('Повторить');
    expect('K8', has === retry, `${name}: «Повторить» ${has ? 'есть' : 'нет'}`);
    if (has) {
      await view.click('Повторить');
      expect('K8', tags('audio').length === 1, `${name}: «Повторить» не вернул проигрыватель`);
      expect('K8', !want.test(view.text()), `${name}: после «Повторить» остался текст ошибки`);
    }
    await view.close();
  }

  {
    const clip = (id) => ({ id, name: `${id}.mp3`, mime: 'audio/mpeg', size: MB, hasThumb: false });
    const view = await ui.open(path.join(SRC, FEED), {
      attachments: [clip(7), clip(8), clip(9)],
      messageId: 1,
      conversationId: 1,
      ids: [7, 8, 9],
      mode: 'blocks',
    });
    const players = tags('audio');
    const paused = [];
    players.forEach((el, i) => {
      el.paused = i === 2;
      el.pause = () => paused.push(i);
    });
    globalThis.document.querySelectorAll = () => players;
    const el = players[1];
    el?.fire({ type: 'play', target: el, currentTarget: el, composedPath: () => [el] }, false);
    delete globalThis.document.querySelectorAll;
    expect('K10', players.length === 3 && paused.join() === '0', `на паузе: ${paused}`);
    await view.close();
  }

  {
    const files = [
      { id: 7, name: 'счёт.pdf', mime: 'application/pdf', size: MB, hasThumb: false },
      { id: 8, name: 'фото.png', mime: 'image/png', size: MB, hasThumb: true, deleted: true },
      { id: 9, name: 'голос.mp3', mime: 'audio/mpeg', size: MB, hasThumb: false, deleted: true },
      { id: 10, name: '', mime: '', size: 0, hasThumb: false, deleted: true },
    ];
    const show = (ids, mode) =>
      ui.open(path.join(SRC, FEED), {
        attachments: files,
        messageId: 1,
        conversationId: 1,
        ids,
        mode,
      });
    const count = (view) => view.text().split('Файл удалён').length - 1;
    const clean = (view) =>
      !/фото|голос|недоступен/.test(view.text()) && tags('audio').length + tags('img').length === 0;
    const blocks = await show([7, 8, 9, 10], 'blocks');
    expect('K12', count(blocks) === 3 && clean(blocks), `блоками: «${blocks.text()}»`);
    expect('K12', blocks.labels().length === 1, `кнопки: ${blocks.labels()}`);
    if (blocks.labels().length === 1) {
      await blocks.click(blocks.labels()[0]);
      // В подписи просмотрщика «1 из N» удалённых быть не должно: сосед не открывается.
      expect('K12', !blocks.labels().includes('›'), 'просмотрщик листает удалённые файлы');
    }
    await blocks.close();
    const inline = await show([8], 'inline');
    expect('K12', count(inline) === 1 && clean(inline), `в тексте: «${inline.text()}»`);
    expect('K12', inline.labels().length === 0, 'удалённая картинка нажимается');
    await inline.close();
    const lost = await show([77], 'blocks');
    expect('K12', lost.text() === 'Файл недоступен', `потерянный: «${lost.text()}»`);
    await lost.close();

    const chip = { key: 'msg-8', attachmentId: 8, state: 'ready', progress: 1, errorText: '' };
    const chips = await ui.open(path.join(SRC, CHIPS), {
      conversationId: 1,
      onInsertImage() {},
      source: {
        chips: [{ ...chip, ...files[1] }],
        onRemove() {},
        onRetry() {},
        canRetry: () => false,
      },
    });
    expect('K12', chips.text() === 'Файл удалён', `чип правки: «${chips.text()}»`);
    expect('K12', chips.labels().join() === 'Убрать файл', `кнопки чипа: ${chips.labels()}`);
    await chips.close();
  }

  {
    const { downloadAttachment } = await import(pkgUrl('attachments', 'api.ts'));
    const run = async (saveById, status) => {
      const seen = [];
      probes.length = 0;
      attHost.setAttachmentsHost({
        currentUser: () => null,
        saveById: saveById && (async (id) => saveById(seen, id)),
      });
      answer = async () => ({ ok: status < 300, status });
      const real = globalThis.document.createElement;
      globalThis.document.createElement = (tag) => {
        const el = real.call(globalThis.document, tag);
        if (tag === 'a') el.click = () => seen.push(`ссылка ${el.href} ${el.download}`);
        return el;
      };
      await downloadAttachment(dto(7)).catch(() => seen.push('ошибка'));
      globalThis.document.createElement = real;
      return `${seen.join()}|${probes.map((p) => p.range).join()}`;
    };
    const link = 'ссылка /api/v1/attachments/7/file ролик-7.mp4';
    const app = await run((seen, id) => seen.push(`приложение ${id}`), 206);
    expect('K11', app === 'приложение 7|', `приложение: ${app}`);
    const web = await run(undefined, 206);
    expect('K11', web === `${link}|bytes=0-0`, `браузер: ${web}`);
    const gone = await run(undefined, 404);
    expect('K11', gone === 'ошибка|bytes=0-0', `файла нет: ${gone}`);
  }

  // Link: адрес даёт схема trackly-att, проба обязана идти туда же, а не на HTTP-маршрут.
  globalThis.window.__TAURI_INTERNALS__ = {
    convertFileSrc: (file, scheme) => `${scheme}://localhost/${file}`,
  };
  answer = async () => ({ ok: false, status: 404 });
  const link = await feedOf();
  await link.fail(CODEC);
  expect('K8', probes[0]?.url === 'trackly-att://localhost/7/file', `Link: ${probes[0]?.url}`);
  await link.close();
  delete globalThis.window.__TAURI_INTERNALS__;
  return bad;
}

const MUTANTS = [
  {
    name: 'удалённый файл показан обычной плиткой (D-19)',
    file: FEED,
    from: 'const isRemoved = (a: ImMessageAttachment) => a.deleted === true;',
    to: 'const isRemoved = (_a: ImMessageAttachment) => false;',
    expect: 'K12',
  },
  {
    name: 'просмотрщик листает удалённые файлы',
    file: FEED,
    from: '.filter((a) => a.deleted !== true)',
    to: '',
    expect: 'K12',
  },
  {
    name: 'чип правки показывает имя удалённого файла',
    file: CHIPS,
    from: "{chip.deleted ? 'Файл удалён' : chip.name}</span",
    to: '{chip.name}</span',
    expect: 'K12',
  },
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
    name: 'назван предел, который не сработал (IN-02)',
    file: REJECT,
    from: 'max <= 0 || file.size <= max',
    to: 'max <= 0',
    expect: 'K2',
  },
  {
    name: 'назван неизвестный предел (IN-02)',
    file: REJECT,
    from: 'max <= 0 || file.size <= max',
    to: 'max > 0 && file.size <= max',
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
  {
    name: 'загрузка следит за объектом вложения (WR-03)',
    file: VIEWER,
    from: 'const id = liveId;',
    to: 'const id = live?.id ?? liveId;',
    expect: 'K7',
  },
  {
    name: 'загрузка не следит за пометкой «потерян» (WR-03)',
    file: VIEWER,
    from: 'const flaggedMissing = liveMissing;',
    to: 'const flaggedMissing = untrack(() => liveMissing);',
    expect: 'K7',
  },
  {
    name: 'сбой аудио без пробы считается кодеком (WR-04)',
    file: FEED,
    from: 'const found = await probeAttachment(id);',
    to: "const found: string = 'ok';",
    expect: 'K8',
  },
  {
    name: 'проба не отличает 404 (WR-04)',
    file: API,
    from: "    if (res.status === 404) return 'missing';\n",
    to: '',
    expect: 'K8',
  },
  {
    name: 'проба качает файл целиком (WR-04)',
    file: API,
    from: "      headers: { Range: 'bytes=0-0' },\n",
    to: '',
    expect: 'K8',
  },
  {
    name: 'проба мимо схемы Link (WR-04)',
    file: API,
    from: "await fetch(attachmentUrl(id, 'file'), {\n      credentials: 'same-origin',\n      headers: { Range: 'bytes=0-0' },",
    to: "await fetch(`/api/v1/attachments/${id}/file`, {\n      credentials: 'same-origin',\n      headers: { Range: 'bytes=0-0' },",
    expect: 'K8',
  },
  {
    name: 'обрыв в пути считается кодеком (WR-04)',
    file: FEED,
    from: "found === 'error' || code === globalThis.MediaError.MEDIA_ERR_NETWORK",
    to: "found === 'error'",
    expect: 'K8',
  },
  {
    name: '«Повторить» не возвращает проигрыватель (WR-04)',
    file: FEED,
    from: '() => delete mute[a.id]',
    to: '() => undefined',
    expect: 'K8',
  },
  {
    name: 'видео: в меню проигрывателя есть «Скачать» (WR-05)',
    file: VIEWER,
    from: 'class="video"\n                src={fileUrl}\n                controls\n                controlslist="nodownload"\n',
    to: 'class="video"\n                src={fileUrl}\n                controls\n                ',
    expect: 'K9',
  },
  {
    name: 'аудио: в меню проигрывателя есть «Скачать» (WR-05)',
    file: VIEWER,
    from: 'class="audio"\n                src={fileUrl}\n                controls\n                controlslist="nodownload"\n',
    to: 'class="audio"\n                src={fileUrl}\n                controls\n                ',
    expect: 'K9',
  },
  {
    name: 'аудио ленты: в меню проигрывателя есть «Скачать» (WR-05)',
    file: FEED,
    from: 'controls\n          controlslist="nodownload"\n',
    to: 'controls\n          ',
    expect: 'K9',
  },
  {
    name: 'видео: открывается меню браузера (WR-05)',
    file: VIEWER,
    from: 'oncontextmenu={(e) => e.preventDefault()}\n                onloadedmetadata',
    to: 'onloadedmetadata',
    expect: 'K9',
  },
  {
    name: 'аудио: открывается меню браузера (WR-05)',
    file: VIEWER,
    from: 'oncontextmenu={(e) => e.preventDefault()}\n                onerror',
    to: 'onerror',
    expect: 'K9',
  },
  {
    name: 'аудио ленты: открывается меню браузера (WR-05)',
    file: FEED,
    from: 'oncontextmenu={(ev) => ev.preventDefault()}',
    to: '',
    expect: 'K9',
  },
  {
    name: 'запись не останавливает остальные',
    file: FEED,
    from: 'onplay={(ev) => pauseOthers(ev.currentTarget)}',
    to: '',
    expect: 'K10',
  },
  {
    name: 'приложение сохранило, но браузер качает ещё раз',
    file: API,
    from: '    await byApp;\n    return;',
    to: '    await byApp;',
    expect: 'K11',
  },
  {
    name: 'скачивание потерянного файла не даёт ошибки',
    file: API,
    from: "if (state !== 'ok') throw",
    to: "if (state === 'x') throw",
    expect: 'K11',
  },
  {
    name: 'запись останавливает сама себя',
    file: MEDIA,
    from: 'el !== current && ',
    to: '',
    expect: 'K10',
  },
  {
    name: '«Скачать» без стража (WR-05)',
    file: VIEWER,
    from: 'if (!(await allowDownload(item.id))) return;',
    to: 'void allowDownload(item.id);',
    expect: 'K9',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
