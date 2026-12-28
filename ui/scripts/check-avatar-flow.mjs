#!/usr/bin/env node
// [check-avatar-flow] Поведенческий гейт потока «выбрать, кадрировать, сохранить» (Фаза 55.3,
// план 11; AVA-01, D-07, D-11, UI-SPEC §3.2, §3.7). Исполняет настоящие avatar/flow.svelte.ts,
// avatar/api.ts, imageDecode.ts, cropGeometry.ts и стор avatars; хосты, fetch, createImageBitmap
// и canvas подставные, каждый ответ приходит по команде гейта.
//
//   [F1] порядок фаз JPEG и HEIC, размеры и стартовый кадр, подсказка о нескольких файлах;
//   [F2] прерывание чтения возвращает прежнее состояние, опоздавший ответ отброшен;
//   [F3] новый файл во время чтения побеждает;
//   [F4] закрытие в каждой фазе; под вопросом о закрытии новый файл не принимается;
//   [F5] отказ файла сохраняет прежние фото и кадр; отказ сохранения оставляет кадр, повтор идёт;
//   [F6] правка: без изменения кадра сохранять нечего и вопроса нет; изменённый кадр уходит
//        запросом avatar_crop_set, файл заново не загружается;
//   [F7] два save - один запрос;
//   [F8] для HEIC отправлен JPEG, а не исходный файл;
//   [F9] чужой userId доходит до запроса, исходника и стора;
//   [F10] своё фото: в запросе null, исходник и стор получают id вошедшего; вошедший неизвестен -
//         нет обращения к исходнику и нет исключения;
//   [F11] отказы до отправки: размер, пустой файл, GIF, не фото, HEIC без поддержки.
//   [F12] обе оболочки: кнопка сохранения во время запроса не отключается и держит фокус, поэтому
//         Enter после отказа повторяет сохранение; нажатия до ответа не действуют (скан разметки).
//   [F13] начальный фокус - [data-avatar-focus]: в «Пусто» кнопка выбора, иначе сам AvatarCropper;
//         :has() в селекторе нет - старые браузеры бросают на нём исключение (скан разметки).
// Ограничение: это логика без DOM. Окно, фокус и настоящий декодер проверяет probe:avatar.
//
// Usage: node scripts/check-avatar-flow.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, pkgUrl, SRC, until } from './_rune-harness.mjs';
import { stripComments } from './_strip.mjs';

const TAG = '[check-avatar-flow]';
const FLOW = '../../packages/chat/src/avatar/flow.svelte.ts';
const SHELLS = [
  'features/profile/AvatarCropModal.svelte',
  '../../link-ui/src/components/AvatarCropDialog.svelte',
];
const CROPPER = '../../packages/link-design/src/AvatarCropper.svelte';
const BUTTONS = [
  '../../packages/kit/src/components/Button.svelte',
  '../../packages/link-design/src/LkButton.svelte',
];

const STUBS = {
  '@trackly/transport/ws': `export const onWsEvent = () => () => {};
  export const onWsResync = () => () => {};`,
};

const { Blob, File, Response } = globalThis;
const JPEG = [0xff, 0xd8, 0xff, 0xe0];
const GIF = [...'GIF89a'].map((c) => c.charCodeAt(0));
const HEIC = [0, 0, 0, 16, ...[...'ftypheic'].map((c) => c.charCodeAt(0)), 0, 0, 0, 0];
const photoFile = (bytes, name = 'a.jpg') => new File([new Uint8Array(bytes)], name);

/** Исходник с наложенной мутацией, без комментариев, пробелы схлопнуты. */
function readFlat(rel, overrides) {
  const abs = path.join(SRC, rel);
  let src = fs.readFileSync(abs, 'utf8');
  for (const [from, to] of overrides[abs] ?? []) {
    if (src.split(from).length !== 2) throw new Error(`якорь мутации не один в ${rel}: ${from}`);
    src = src.replace(from, () => to);
  }
  return stripComments(src).replace(/\s+/g, ' ');
}

function markupCases(expect, overrides) {
  for (const rel of SHELLS) {
    const src = readFlat(rel, overrides);
    const tag = /<(?:Lk)?Button (?:(?!<(?:Lk)?Button ).)*flow\.save\(\)\}/.exec(src)?.[0] ?? '';
    for (const part of ['loading={saving}', ' keepFocus ', 'disabled={!saving && !flow.canSave}'])
      expect('F12', tag.includes(part), `${rel}: у кнопки сохранения нет «${part.trim()}»`);
    expect('F13', src.includes('initialFocus="[data-avatar-focus]"'), `${rel}: начальный фокус`);
    expect('F13', !src.includes(':has('), `${rel}: :has() в селекторе`);
  }
  const crop = readFlat(CROPPER, overrides);
  expect(
    'F13',
    crop.includes("data-avatar-focus={phase === 'empty' ? undefined : ''} bind:this={rootEl}"),
    'AvatarCropper: вне «Пусто» фокус не на самом компоненте',
  );
  expect(
    'F13',
    /<LkButton (?:(?!<LkButton ).)* data-avatar-focus (?:(?!<LkButton ).)*Выбрать файл/.test(crop),
    'AvatarCropper: в «Пусто» фокус не на кнопке выбора',
  );
  for (const rel of BUTTONS) {
    const src = readFlat(rel, overrides);
    for (const part of [
      'const held = $derived(keepFocus && loading && !disabled);',
      '(disabled || loading) && !held',
      "aria-disabled={held ? 'true' : undefined}",
      'onclick={held ? undefined : onclick}',
    ])
      expect('F12', src.includes(part), `${rel}: нет «${part}»`);
  }
}

async function runCases(overrides) {
  const bad = [];
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };
  const same = (code, text, got, want) =>
    expect(
      code,
      JSON.stringify(got) === JSON.stringify(want),
      `${text}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`,
    );

  markupCases(expect, overrides);
  installHarness({ stubs: STUBS, overrides });
  const { setChatHost } = await import(pkgUrl('chat', 'host.ts'));
  const { setAvatarHost } = await import(pkgUrl('chat', 'avatar/host.ts'));
  const store = await import(pkgUrl('chat', 'stores/avatars.svelte.ts'));
  const { rejectText } = await import(pkgUrl('chat', 'avatar/texts.ts'));
  const { createAvatarFlow } = await import(pkgUrl('chat', 'avatar/flow.svelte.ts'));

  // --- Подставное окружение: запросы копятся, ответ даёт take(). ---
  let me = 7;
  /** Все обращения наружу по порядку. */
  const log = [];
  const waiting = [];
  const ask = (name, args, file) =>
    new Promise((resolve, reject) => {
      const w = { name, args, file, resolve, reject };
      log.push(w);
      waiting.push(w);
    });
  setChatHost({ call: ask, userId: () => me, now: () => 0 });
  setAvatarHost({
    url: (id, version, kind) => `/a/${id}/${version}/${kind}`,
    send: (op, file, params) => ask(op, params, file),
  });
  globalThis.fetch = (url) => ask('fetch', url);
  globalThis.createImageBitmap = (blob) => ask('decode', null, blob);
  const ctx = { fillRect() {}, drawImage() {}, setTransform() {}, resetTransform() {} };
  globalThis.document = { createElement: () => ({ getContext: () => ctx }) };

  const quiet = async () => {
    for (let i = 0; i < 20; i++) await new Promise((r) => globalThis.setImmediate(r));
  };
  const take = async (name) => {
    const at = () => waiting.findIndex((w) => w.name === name);
    if (!(await until(() => at() >= 0, 1000))) throw new Error(`нет обращения ${name}`);
    return waiting.splice(at(), 1)[0];
  };
  const reply = async (name, value) => {
    const w = await take(name);
    w.resolve(value);
    await quiet();
    return w;
  };
  const bitmap = (width = 400, height = 200) => ({ width, height, close() {} });
  const source = () =>
    new Response(new Uint8Array(JPEG), { headers: { 'content-type': 'image/jpeg' } });
  const count = (name) => log.filter((w) => w.name === name).length;
  const setPolicy = async (heicSupported) => {
    const done = store.reloadAvatars();
    (await take('avatar_snapshot')).resolve({
      items: [],
      canChange: true,
      heicSupported,
      maxBytes: 2 * 1024 * 1024,
    });
    await done;
  };
  const text = (code, op = 'source', heic = true) => rejectText(code, { heic, maxMb: 2, op });

  let saved = 0;
  const make = (target) => {
    const f = createAvatarFlow({ onsaved: () => saved++ });
    f.start(target);
    return f;
  };
  const OWN = { userId: null, mode: 'new' };
  /** Поток с готовым новым фото. */
  const ready = async (target = OWN, w = 400, h = 200) => {
    const f = make(target);
    f.pick(photoFile(JPEG), 0);
    await reply('decode', bitmap(w, h));
    return f;
  };
  const FRAME = { cx: 0.5, cy: 0.5, size: 0.6, rotation: 90 };
  const MOVED = { ...FRAME, cx: 0.4 };
  const crop = (version = 'v1') => ({ rejectCode: null, version, ...FRAME });
  /** Поток с загруженным для правки фото. */
  const editing = async (userId) => {
    const f = make({ userId, mode: 'edit' });
    await reply('avatar_crop_get', crop());
    await reply('fetch', source());
    await reply('decode', bitmap());
    return f;
  };
  const group = async (code, run) => {
    try {
      await run();
    } catch (e) {
      bad.push(`[${code}] ${e.message}`);
    }
    waiting.length = 0;
  };

  await setPolicy(true);

  await group('F1', async () => {
    const f = make(OWN);
    same('F1', 'старт', [f.open, f.mode, f.phase, f.canSave], [true, 'new', 'empty', false]);
    f.pick(photoFile(JPEG), 2);
    same('F1', 'чтение', [f.phase, f.canSave], ['reading', false]);
    await reply('decode', bitmap(3200, 1600));
    same('F1', 'готово', [f.phase, f.canSave, f.dirty], ['ready', true, true]);
    same('F1', 'стартовый кадр', f.frame, { cx: 0.5, cy: 0.5, size: 0.8, rotation: 0 });
    same('F1', 'несколько файлов', f.notice, 'Выбрано несколько файлов, взят первый.');
    f.setFrame({ ...f.frame });
    expect('F1', f.notice !== null, 'щелчок без сдвига убрал подсказку о файлах');
    f.setFrame({ ...f.frame, cx: 0.45, rotation: 90 });
    same('F1', 'сдвиг убирает подсказку о файлах', f.notice, null);
    f.pick(photoFile(JPEG), 0);
    await reply('decode', bitmap());
    same('F1', 'новый файл сбрасывает кадр', f.frame, { cx: 0.5, cy: 0.5, size: 0.8, rotation: 0 });
    f.pick(photoFile(HEIC, 'a.jpg'), 0);
    expect('F1', await until(() => f.phase === 'heic', 1000), `HEIC: фаза ${f.phase}`);
    await reply('heic', { rejectCode: null, jpegBase64: '/9j/' });
    await reply('decode', bitmap());
    same('F1', 'HEIC готов', f.phase, 'ready');
  });

  await group('F2', async () => {
    const f = make(OWN);
    f.pick(photoFile(JPEG), 0);
    const late = await take('decode');
    f.requestClose();
    same('F2', 'прерывание без фото', [f.open, f.phase, f.confirmClose], [true, 'empty', false]);
    late.resolve(bitmap());
    await quiet();
    same('F2', 'опоздавший декодер', [f.phase, f.photo], ['empty', null]);

    const g = await ready();
    g.setFrame(MOVED);
    const before = g.photo;
    g.pick(photoFile(HEIC), 0);
    const heic = await take('heic');
    g.requestClose();
    same('F2', 'прерывание HEIC', [g.open, g.phase, g.frame], [true, 'ready', MOVED]);
    heic.resolve({ rejectCode: 'heic_failed', jpegBase64: null });
    await quiet();
    same('F2', 'опоздавший отказ', [g.phase, g.error], ['ready', null]);
    expect('F2', g.photo === before, 'прежнее фото потеряно');

    g.pick(photoFile(GIF), 0);
    await quiet();
    g.pick(photoFile(JPEG), 0);
    same('F2', 'при чтении прежней ошибки нет', g.error, null);
    await take('decode');
    g.requestClose();
    same('F2', 'после прерывания ошибка вернулась', g.error, text('gif'));

    const h = make(OWN);
    h.pick(photoFile(JPEG), 0);
    const gone = await take('decode');
    h.dispose();
    gone.resolve(bitmap());
    await quiet();
    same('F2', 'ответ после закрытия', [h.open, h.phase], [false, 'empty']);
  });

  await group('F3', async () => {
    const f = make(OWN);
    f.pick(photoFile(JPEG), 0);
    const first = await take('decode');
    f.pick(photoFile(JPEG), 0);
    const second = await take('decode');
    second.resolve(bitmap(300, 200));
    await quiet();
    first.resolve(bitmap(500, 200));
    await quiet();
    same('F3', 'взят второй файл', [f.phase, f.photo?.width], ['ready', 300]);
  });

  await group('F4', async () => {
    let f = make(OWN);
    f.requestClose();
    same('F4', 'пусто', [f.open, f.confirmClose], [false, false]);

    f = make({ userId: 5, mode: 'edit' });
    same('F4', 'загрузка', f.phase, 'loading');
    f.requestClose();
    same('F4', 'загрузка закрывается сразу', [f.open, f.confirmClose], [false, false]);
    waiting.length = 0;

    f = await ready();
    f.requestClose();
    same('F4', 'готово: вопрос', [f.open, f.confirmClose], [true, true]);
    const { photo } = f;
    f.pick(photoFile(JPEG), 0);
    await quiet();
    expect('F4', f.phase === 'ready' && f.photo === photo, 'под вопросом принят новый файл');
    waiting.length = 0;
    f.keep();
    same('F4', 'остаться', [f.open, f.confirmClose, f.phase], [true, false, 'ready']);
    f.requestClose();
    f.discard();
    same('F4', 'закрыть без сохранения', [f.open, f.confirmClose, f.photo], [false, false, null]);

    f = await ready();
    void f.save();
    same('F4', 'сохранение', [f.phase, f.canSave], ['saving', false]);
    f.requestClose();
    f.pick(photoFile(JPEG), 0);
    same('F4', 'во время сохранения', [f.open, f.confirmClose, f.phase], [true, false, 'saving']);
    const n = saved;
    await reply('save', { rejectCode: null, version: 'n1', rev: 1 });
    same('F4', 'после сохранения', [f.open, saved - n], [false, 1]);
  });

  await group('F5', async () => {
    const f = await ready();
    f.setFrame(MOVED);
    const before = f.photo;
    f.pick(photoFile(JPEG), 0);
    (await take('decode')).reject(new Error('bad'));
    await quiet();
    same(
      'F5',
      'битый файл',
      [f.phase, f.error, f.frame, f.canSave],
      ['ready', text('broken'), MOVED, true],
    );
    expect('F5', f.photo === before, 'отказ убрал прежнее фото');
    void f.save();
    same('F5', 'повтор снимает ошибку', f.error, null);
    await reply('save', { rejectCode: 'storage' });
    same(
      'F5',
      'отказ сохранения',
      [f.open, f.phase, f.error, f.frame],
      [true, 'ready', text('storage', 'save'), MOVED],
    );
    const n = count('save');
    void f.save();
    await reply('save', { rejectCode: null, version: 'n2', rev: 2 });
    same('F5', 'повтор той же кнопкой', [count('save') - n, f.open], [1, false]);
  });

  await group('F6', async () => {
    const f = await editing(5);
    same('F6', 'загружено', [f.mode, f.phase, f.frame], ['edit', 'ready', FRAME]);
    f.setFrame({ ...FRAME });
    same('F6', 'без изменения', [f.canSave, f.dirty], [false, false]);
    const n = log.length;
    void f.save();
    await quiet();
    same('F6', 'save без изменения', log.length - n, 0);
    f.setFrame(MOVED);
    same('F6', 'кадр изменён', f.canSave, true);
    f.setFrame(FRAME);
    f.requestClose();
    same('F6', 'закрытие без вопроса', [f.open, f.confirmClose], [false, false]);

    const g = await editing(5);
    g.setFrame(MOVED);
    void g.save();
    const req = await reply('avatar_crop_set', { rejectCode: null, version: 'v2', rev: 20 });
    same('F6', 'запрос кадра', req.args, { userId: 5, version: 'v1', ...MOVED });

    const h = await editing(5);
    h.pick(photoFile(JPEG), 0);
    await reply('decode', bitmap());
    same('F6', 'новый файл при правке', [h.mode, h.canSave], ['new', true]);
    void h.save();
    await reply('save', { rejectCode: null, version: 'v3', rev: 21 });

    for (const [name, value, code] of [
      ['avatar_crop_get', { rejectCode: 'source_missing' }, 'source_missing'],
      ['fetch', new Response('', { status: 404 }), 'source_missing'],
      ['fetch', new Response('', { status: 503 }), 'network'],
    ]) {
      const e = make({ userId: 5, mode: 'edit' });
      if (name === 'fetch') await reply('avatar_crop_get', crop());
      await reply(name, value);
      same('F6', `отказ ${name}`, [e.open, e.phase, e.error], [true, 'empty', text(code)]);
      e.pick(photoFile(JPEG), 0);
      await reply('decode', bitmap());
      same('F6', 'после отказа выбран файл', [e.phase, e.error], ['ready', null]);
      e.dispose();
    }
  });

  await group('F7', async () => {
    const f = await ready();
    const n = count('save');
    void f.save();
    void f.save();
    await quiet();
    same('F7', 'запросов', count('save') - n, 1);
    await reply('save', { rejectCode: null, version: 'n3', rev: 3 });
  });

  await group('F8', async () => {
    const f = make(OWN);
    const heic = photoFile(HEIC);
    f.pick(heic, 0);
    const conv = await reply('heic', { rejectCode: null, jpegBase64: '/9j/' });
    expect('F8', conv.file === heic, 'на преобразование ушёл не выбранный файл');
    await reply('decode', bitmap());
    void f.save();
    const { file } = await reply('save', { rejectCode: null, version: 'n4', rev: 4 });
    const bytes = file instanceof Blob ? [...new Uint8Array(await file.arrayBuffer())] : null;
    same('F8', 'отправлен JPEG', bytes, [255, 216, 255]);
  });

  await group('F9', async () => {
    const f = await ready({ userId: 5, mode: 'new' }, 3200, 1600);
    void f.save();
    const req = await reply('save', { rejectCode: null, version: 'z1', rev: 30 });
    same(
      'F9',
      'параметры',
      req.args,
      'user_id=5&cx=0.500000&cy=0.500000&size=0.800000&rotation=0&view_w=3200&view_h=1600',
    );
    same('F9', 'стор', [store.avatarVersionOf(5), store.avatarVersionOf(7)], ['z1', 'n4']);
    const g = make({ userId: 5, mode: 'edit' });
    same('F9', 'кадр', (await reply('avatar_crop_get', crop())).args, { userId: 5 });
    same('F9', 'исходник', (await take('fetch')).args, '/a/5/v1/source');
    g.dispose();
  });

  await group('F10', async () => {
    const f = make({ userId: null, mode: 'edit' });
    // Вошедший сменился при открытом окне: цель остаётся прежней.
    me = 8;
    same('F10', 'кадр', (await reply('avatar_crop_get', crop())).args, { userId: null });
    const src = await reply('fetch', source());
    same('F10', 'исходник', src.args, '/a/7/v1/source');
    await reply('decode', bitmap());
    f.setFrame(MOVED);
    void f.save();
    const req = await reply('avatar_crop_set', { rejectCode: null, version: 'w1', rev: 40 });
    same('F10', 'запрос', req.args.userId, null);
    same('F10', 'стор', [store.avatarVersionOf(7), store.avatarVersionOf(8)], ['w1', null]);

    me = null;
    const n = log.length;
    const g = make({ userId: null, mode: 'edit' });
    await quiet();
    same('F10', 'нет обращений', log.length - n, 0);
    same('F10', 'отказ загрузки', [g.open, g.phase, g.error], [true, 'empty', text('network')]);
    const h = await ready();
    const was = saved;
    void h.save();
    await reply('save', { rejectCode: null, version: 'q', rev: 50 });
    same('F10', 'сохранено без id', [h.open, saved - was], [false, 1]);
    same('F10', 'стор не тронут', store.avatarVersionOf(0), null);
    me = 7;
  });

  await group('F11', async () => {
    const big = new File([new Uint8Array(2 * 1024 * 1024 + 1).fill(1)], 'b.jpg');
    const refuse = async (file, code, heic = true) => {
      const f = make(OWN);
      const n = log.length;
      f.pick(file, 0);
      await until(() => f.phase === 'empty', 1000);
      same('F11', code, [f.phase, f.error], ['empty', text(code, 'source', heic)]);
      same('F11', `${code}: обращений`, log.length - n, 0);
    };
    await refuse(big, 'too_large');
    await refuse(photoFile([]), 'empty');
    await refuse(photoFile(GIF), 'gif');
    await refuse(photoFile([1, 2, 3]), 'type_not_allowed');
    await setPolicy(false);
    await refuse(photoFile(HEIC), 'heic_unsupported', false);
  });

  return bad;
}

const flow = (name, expect, from, to) => ({ name, file: FLOW, from, to, expect });

const MUTANTS = [
  ...SHELLS.flatMap((file) => [
    {
      name: `кнопка сохранения теряет фокус: ${path.basename(file)}`,
      file,
      from: '      keepFocus\n',
      to: '',
      expect: 'F12',
    },
    {
      name: `кнопка отключена на время сохранения: ${path.basename(file)}`,
      file,
      from: 'disabled={!saving && !flow.canSave}',
      to: 'disabled={!flow.canSave}',
      expect: 'F12',
    },
  ]),
  ...SHELLS.map((file) => ({
    name: `:has() в селекторе фокуса: ${path.basename(file)}`,
    file,
    from: 'initialFocus="[data-avatar-focus]"',
    to: 'initialFocus="[data-avatar-focus], :not(:has([data-avatar-pick]))"',
    expect: 'F13',
  })),
  {
    name: 'в «Пусто» фокус на самом компоненте',
    file: CROPPER,
    from: "data-avatar-focus={phase === 'empty' ? undefined : ''}",
    to: 'data-avatar-focus',
    expect: 'F13',
  },
  {
    name: 'кнопка выбора без начального фокуса',
    file: CROPPER,
    from: '          data-avatar-focus\n',
    to: '',
    expect: 'F13',
  },
  ...BUTTONS.map((file) => ({
    name: `keepFocus не действует: ${path.basename(file)}`,
    file,
    from: '(disabled || loading) && !held',
    to: 'disabled || loading',
    expect: 'F12',
  })),
  flow('для HEIC остаётся исходный файл', 'F8', 'file = image;', 'file = picked;'),
  flow('фаза HEIC не показана', 'F1', "phase = 'heic';", ''),
  flow('кадр не сбрасывается', 'F1', 'frame = startFrame(', 'frame ??= startFrame('),
  flow('прерывание не отменяет чтение', 'F2', 'token += 1;\n        settle();', 'settle();'),
  flow('закрытие не отменяет чтение', 'F2', 'token += 1;\n    phase', 'phase'),
  flow(
    'новый файл не отменяет прежний',
    'F3',
    'const mine = ++token;\n    phase',
    'const mine = token;\n    phase',
  ),
  flow(
    'под вопросом принимается файл',
    'F4',
    "if (!open || confirmClose || phase === 'saving') return;\n      void readFile",
    "if (!open || phase === 'saving') return;\n      void readFile",
  ),
  flow(
    'окно закрывается во время сохранения',
    'F4',
    "if (!open || confirmClose || phase === 'saving') return;\n      if (phase",
    'if (!open || confirmClose) return;\n      if (phase',
  ),
  flow('закрытие без вопроса', 'F4', 'else if (dirty) confirmClose = true;', ''),
  flow(
    'чтение убирает прежнее фото',
    'F5',
    "phase = 'reading';",
    "phase = 'reading';\n    photo = null;",
  ),
  flow(
    'отказ сохранения закрывает окно',
    'F5',
    "error = describe(res.rejectCode, 'save');",
    'close();',
  ),
  flow(
    'правка без изменения считается изменением',
    'F6',
    '!sameFrame(frame, original.frame)',
    'frame !== original.frame',
  ),
  flow(
    'второй save шлёт запрос',
    'F7',
    "if (phase !== 'ready' || confirmClose || !dirty || photo === null || frame === null) return;",
    'if (photo === null || frame === null) return;',
  ),
  flow(
    'исходник запрошен по requestId',
    'F10',
    'fetchAvatarSource(ownerId,',
    'fetchAvatarSource(requestId as number,',
  ),
  flow(
    'в запрос ушёл id вместо null',
    'F10',
    'requestId = userId;',
    'requestId = userId ?? getChatHost().userId();',
  ),
  flow(
    'цель читается заново при сохранении',
    'F10',
    'applyAvatarChange({ userId: ownerId,',
    'applyAvatarChange({ userId: requestId ?? getChatHost().userId()!,',
  ),
  flow(
    'чужое фото применено к своему',
    'F9',
    'ownerId = userId ?? getChatHost().userId();',
    'ownerId = getChatHost().userId();',
  ),
  flow(
    'HEIC отправлен серверу без поддержки',
    'F11',
    'if (!avatarPolicy.heicSupported)',
    'if (false)',
  ),
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
