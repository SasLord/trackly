#!/usr/bin/env node
// [check-avatar-store] Поведенческий гейт стора аватарок и его запросов (Фаза 55.3, план 09;
// AVA-02, AVA-03, D-05, D-11, D-16). Исполняет настоящие stores/avatars.svelte.ts,
// avatar/api.ts и avatar/texts.ts; часы, ws и хосты подставные.
//
//   [V1] событие, пришедшее пока снимок в пути, не теряется;
//   [V2] событие с меньшим или равным rev запись не меняет, в том числе после version: null;
//   [V3] снимок главнее известного: меньший rev и пропавшая строка (база из копии) применяются,
//        событие во время запроса главнее снимка, неизменная запись сохраняет объект;
//   [V4] ресинк перечитывает; до ответа прежний адрес, но объект новый (Avatar повторит загрузку);
//        без ресинка объект один и тот же; ws_lost фото не убирает;
//   [V5] отказ повторяется через 2/5/15 с; 404 старого сервера - нет, ресинк запросы возобновляет;
//   [V6] avatar_policy_changed и access_changed перечитывают снимок, право меняется живьём и
//        держится до ответа;
//   [V7] смена пользователя и остановка очищают, опоздавший ответ отбрасывается;
//   [V8] сигнал своего фото: старт, ресинк, своё событие; чужое событие - нет;
//   [V9] адрес содержит версию; негодная версия в адрес не попадает;
//   [V10] rejectText: 14 кодов, вариант без HEIC, незнакомый код в текст не попадает;
//   [V11] api: параметры загрузки, коды отказов, 401 ведёт на вход, исходник только image/jpeg.
//   [V12] в texts.ts нет текстов без пользователей: правка такого ничего не изменила бы на экране.
// Ограничение: это логика без DOM. Показ фото проверяется только в приложении.
//
// Usage: node scripts/check-avatar-store.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, installHarness, PKGS, pkgUrl, SRC, UI } from './_rune-harness.mjs';
import { stripComments } from './_strip.mjs';
import { installFakeClock } from './_fake-clock.mjs';

const TAG = '[check-avatar-store]';
const STORE = '../../packages/chat/src/stores/avatars.svelte.ts';
const API = '../../packages/chat/src/avatar/api.ts';
const TEXTS = '../../packages/chat/src/avatar/texts.ts';

const STUBS = {
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }`,
};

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

  const H = { ws: new Set(), resync: new Set(), calls: [], waiting: [], me: 1, logins: 0 };
  globalThis.__h = H;
  installHarness({ stubs: STUBS, overrides });
  const { setChatHost } = await import(pkgUrl('chat', 'host.ts'));
  const { setAvatarHost } = await import(pkgUrl('chat', 'avatar/host.ts'));
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  const s = await import(pkgUrl('chat', 'stores/avatars.svelte.ts'));
  const api = await import(pkgUrl('chat', 'avatar/api.ts'));
  const texts = await import(pkgUrl('chat', 'avatar/texts.ts'));
  const { rejectText } = texts;
  const queued = (name, args) => {
    H.calls.push(name);
    H.args = args;
    return new Promise((resolve, reject) => H.waiting.push({ resolve, reject }));
  };
  setChatHost({
    call: queued,
    userId: () => H.me,
    now: () => 0,
    onUnauthorized: () => H.logins++,
  });
  setAvatarHost({
    url: (id, version, kind) => `/a/${id}/${version}/${kind}`,
    send: (op, file, params) => queued(op, params),
  });

  textCases(expect, rejectText);
  unusedTextCases(expect, texts);
  await apiCases(H, same, api);

  const clock = installFakeClock();
  H.calls.length = 0;
  let signals = 0;
  s.onOwnAvatarSignal(() => signals++);
  const emit = (ev) => {
    for (const h of [...H.ws]) h(ev);
  };
  const changed = (userId, rev, version) => emit({ type: 'avatar_changed', userId, rev, version });
  const resync = () => {
    for (const h of [...H.resync]) h();
  };
  const snap = (items, canChange = true) => ({
    items: items.map(([userId, rev, version]) => ({ userId, rev, version })),
    canChange,
    heicSupported: true,
    maxBytes: 1000,
  });
  const answer = async (value) => {
    H.waiting.shift()?.resolve(value);
    await clock.flush();
  };
  const fail = async (code) => {
    H.waiting.shift()?.reject({ code });
    await clock.flush();
  };
  const versions = (code, text, want, ids = [5, 6]) =>
    same(
      code,
      text,
      ids.map((id) => s.avatarVersionOf(id)),
      want,
    );
  /** Сколько запросов ушло за время работы fn. */
  const during = async (fn) => {
    const before = H.calls.length;
    await fn();
    return H.calls.length - before;
  };

  // --- старт, слияние ---
  same('V8', 'до старта', s.avatarPolicy.status, 'loading');
  let stop = s.startAvatars();
  same('V1', 'запрос снимка', H.calls, ['avatar_snapshot']);
  changed(5, 4, 'e4');
  changed(7, 1, 'g1');
  await answer(
    snap([
      [5, 3, 'e3'],
      [6, 2, 'f2'],
    ]),
  );
  versions('V1', 'событие во время снимка', ['e4', 'f2', 'g1'], [5, 6, 7]);
  same('V8', 'сигнал после первого снимка', signals, 1);
  const { status, canChange, heicSupported, maxBytes } = s.avatarPolicy;
  same('V6', 'право', [status, canChange, heicSupported, maxBytes], ['ready', true, true, 1000]);

  changed(5, 4, 'xx');
  changed(5, 3, 'yy');
  versions('V2', 'равный и меньший rev', ['e4', 'f2']);
  changed(5, 5, null);
  same('V2', 'стёртое фото', s.avatarOf(5), null);
  changed(5, 4, 'e4');
  versions('V2', 'опоздавшее событие после удаления', [null, 'f2']);
  s.applyAvatarChange({ userId: 5, rev: 6, version: 'e6' });
  versions('V2', 'своё сохранение', ['e6', 'f2']);

  // --- адреса и объекты ---
  same('V9', 'адреса', s.avatarOf(5), { small: '/a/5/e6/small', large: '/a/5/e6/large' });
  const before = [s.avatarOf(5), s.avatarOf(6)];
  expect('V4', s.avatarOf(5) === before[0], 'новый объект на каждое чтение');
  changed(5, 7, 'e7');
  same('V9', 'адрес новой версии', s.avatarOf(5)?.small, '/a/5/e7/small');
  expect('V4', s.avatarOf(6) === before[1], 'чужое событие сменило объект');
  changed(6, 9, '../../secret');
  versions('V9', 'негодная версия', ['e7', 'f2']);

  // --- ресинк ---
  emit({ type: 'ws_lost' });
  await clock.advance(120_000);
  versions('V4', 'после обрыва', ['e7', 'f2']);
  same('V4', 'запросов на ресинк', await during(resync), 1);
  same('V4', 'адрес до ответа', s.avatarOf(6), before[1]);
  expect('V4', s.avatarOf(6) !== before[1], 'после ресинка объект прежний');
  same('V8', 'ресинк без ответа', signals, 1);
  await answer(
    snap([
      [5, 6, 'e6'],
      [6, 3, 'f3'],
    ]),
  );
  versions('V3', 'меньший rev в снимке', ['e6', 'f3']);
  same('V8', 'сигнал после ресинка', signals, 2);

  // --- база восстановлена из копии: rev на сервере пошёл назад ---
  resync();
  const kept = s.avatarOf(6);
  changed(5, 4, 'r4');
  versions('V3', 'до ответа меньший rev не применяется', ['e6', 'f3']);
  await answer(
    snap([
      [5, 3, 'r3'],
      [6, 3, 'f3'],
    ]),
  );
  versions('V3', 'событие во время запроса, rev меньше прежнего', ['r4', 'f3']);
  expect('V3', s.avatarOf(6) === kept, 'снимок сменил объект неизменной записи');
  changed(5, 5, 'r5');
  versions('V3', 'следующее изменение после копии', ['r5', 'f3']);
  // Удаление и опоздавшее прежнее событие: снимок уже знает об удалении.
  resync();
  changed(5, 7, 'r7');
  changed(5, 6, 'r6');
  await answer(
    snap([
      [5, 8, null],
      [6, 3, 'f3'],
    ]),
  );
  versions('V3', 'событие старее снимка', [null, 'f3']);
  // Событие до повторного запроса в нём уже учтено и снимок не перевешивает.
  resync();
  changed(5, 9, 'r9');
  emit({ type: 'avatar_policy_changed' });
  await answer(snap([[5, 1, 'x1']]));
  versions('V3', 'ответ на заменённый запрос', ['r9', 'f3']);
  await answer(snap([[5, 2, 'q2']]));
  versions('V3', 'событие до последнего запроса, строки 6 нет', ['q2', null]);
  changed(5, 7, 'e7');
  changed(6, 3, 'f3');
  same('V8', 'сигнал после каждого ресинка', signals, 5);
  signals = 2;

  // --- право ---
  for (const [type, allowed] of [
    ['avatar_policy_changed', false],
    ['access_changed', true],
  ]) {
    same('V6', `${type}: запросов`, await during(() => emit({ type })), 1);
    same('V6', `${type}: право до ответа`, s.avatarPolicy.canChange, !allowed);
    same('V6', `${type}: статус до ответа`, s.avatarPolicy.status, 'ready');
    await answer(
      snap(
        [
          [5, 7, 'e7'],
          [6, 3, 'f3'],
        ],
        allowed,
      ),
    );
    same('V6', `${type}: право`, s.avatarPolicy.canChange, allowed);
  }
  same('V8', 'перечитывание права - не сигнал', signals, 2);

  // --- сигнал ---
  changed(6, 4, 'f4');
  same('V8', 'чужое событие', signals, 2);
  changed(1, 1, 'a1');
  same('V8', 'своё событие', signals, 3);
  changed(1, 1, 'a1');
  same('V8', 'своё событие после своего сохранения', signals, 4);

  // --- отказы ---
  resync();
  await fail('HTTP_503');
  versions('V5', 'отказ фото не убирает', ['e7', 'f4']);
  same('V5', 'отказ при известном праве', s.avatarPolicy.status, 'ready');
  for (const pause of [2000, 5000, 15_000, 15_000]) {
    same('V5', `раньше ${pause}`, await during(() => clock.advance(pause - 1)), 0);
    same('V5', `через ${pause}`, await during(() => clock.advance(1)), 1);
    await fail('HTTP_503');
  }
  await clock.advance(15_000);
  same('V8', 'сигнала до удачи нет', signals, 4);
  await answer(snap([]));
  same('V8', 'сигнал после удачного повтора', signals, 5);
  same('V5', 'повтор после удачи', await during(() => clock.advance(60_000)), 0);

  resync();
  await fail('HTTP_404');
  versions('V5', 'старый сервер: фото нет', [null, null]);
  same(
    'V5',
    'старый сервер: право',
    [s.avatarPolicy.status, s.avatarPolicy.canChange],
    ['error', false],
  );
  same('V5', 'повтор при 404', await during(() => clock.advance(60_000)), 0);
  same('V5', 'ресинк после 404', await during(resync), 1);
  await answer('<!doctype html>');
  same('V5', 'не снимок в ответе', s.avatarPolicy.status, 'error');
  void s.reloadAvatars();
  same('V5', '«Повторить»', s.avatarPolicy.status, 'loading');
  await answer(snap([[5, 8, 'e8']]));
  same('V5', 'после «Повторить»', [s.avatarPolicy.status, s.avatarVersionOf(5)], ['ready', 'e8']);

  // --- смена пользователя, остановка ---
  emit({ type: 'access_changed' });
  H.me = 2;
  same('V7', 'снимок новому пользователю', await during(scoped.resetUserScoped), 1);
  versions('V7', 'сброс', [null, null]);
  same(
    'V7',
    'право сброшено',
    [s.avatarPolicy.status, s.avatarPolicy.canChange],
    ['loading', false],
  );
  await answer(snap([[5, 9, 'e9']]));
  versions('V7', 'ответ прежнему пользователю', [null, null]);
  await answer(snap([[6, 1, 'f1']], false));
  versions('V7', 'ответ новому', [null, 'f1']);
  emit({ type: 'access_changed' });
  H.me = null;
  same('V7', 'запрос после выхода', await during(scoped.resetUserScoped), 0);
  await answer(snap([[6, 2, 'f2']]));
  versions('V7', 'ответ после выхода', [null, null]);
  H.me = 2;

  const second = s.startAvatars();
  second();
  second();
  changed(5, 1, 'e1');
  versions('V7', 'вторая остановка чужую подписку не снимает', ['e1', null]);
  stop();
  versions('V7', 'остановка очищает', [null, null]);
  changed(5, 2, 'e2');
  versions('V7', 'событие после остановки', [null, null]);

  // Первый отказ: права ещё не было.
  stop = s.startAvatars();
  await fail('HTTP_503');
  same('V5', 'отказ без права', s.avatarPolicy.status, 'error');
  stop();
  same('V7', 'повтор после остановки', await during(() => clock.advance(60_000)), 0);
  return bad;
}

const CODES = {
  too_large: 'Файл больше 20 МБ',
  empty: 'Файл пустой',
  gif: 'GIF не подходит',
  type_not_allowed: 'Это не фото',
  broken: 'файл повреждён',
  too_small: '96 × 96',
  too_many_pixels: 'слишком большое разрешение',
  heic_unsupported: 'не умеет открывать HEIC',
  heic_failed: 'Не удалось преобразовать HEIC',
  changes_disabled: 'запретил администратор',
  forbidden: 'Нет прав',
  user_gone: 'Пользователь удалён',
  source_missing: 'на сервере уже нет',
  storage: 'не смог записать',
};

function textCases(expect, rejectText) {
  const ctx = { heic: true, maxMb: 20, op: 'save' };
  for (const [code, part] of Object.entries(CODES))
    expect('V10', rejectText(code, ctx).includes(part), `${code}: «${rejectText(code, ctx)}»`);
  for (const code of ['gif', 'type_not_allowed']) {
    expect('V10', rejectText(code, ctx).endsWith('WebP или HEIC.'), `${code}: нет HEIC`);
    expect(
      'V10',
      rejectText(code, { ...ctx, heic: false }).endsWith('Нужен JPEG, PNG или WebP.'),
      `${code}: HEIC обещан серверу без HEIC`,
    );
  }
  for (const [op, part] of [
    ['save', 'сохранить'],
    ['delete', 'удалить'],
    ['source', 'загрузить'],
  ])
    for (const code of ['network', 'sql_error_42', 'constructor', null])
      expect(
        'V10',
        rejectText(code, { ...ctx, op }) ===
          `Не удалось ${part} фото. Проверьте связь и повторите.`,
        `${op}/${code}: «${rejectText(code, { ...ctx, op })}»`,
      );
}

/** Исходники, которые импортируют avatar/texts. */
function textUsers() {
  const out = [];
  for (const root of [path.join(PKGS, 'chat/src'), SRC, path.resolve(UI, '../link-ui/src')])
    for (const rel of fs.readdirSync(root, { recursive: true })) {
      if (!/\.(svelte|ts)$/.test(rel)) continue;
      const src = fs.readFileSync(path.join(root, rel), 'utf8');
      if (/from '[^']*\/texts'/.test(src)) out.push(stripComments(src));
    }
  return out.join('\n');
}

function unusedTextCases(expect, texts) {
  const users = textUsers();
  const used = (re) => new RegExp(re).test(users);
  for (const name of Object.keys(texts)) expect('V12', used(`\\b${name}\\b`), `не нужен ${name}`);
  for (const [group, value] of Object.entries(texts.AVATAR_TEXTS)) {
    // Группа целиком: `const T = AVATAR_TEXTS.settings`.
    const whole = used(`\\.${group}\\b(?!\\.)`);
    const keys = typeof value === 'string' ? [] : Object.keys(value);
    expect('V12', whole || keys.length > 0, `не нужен ${group}`);
    for (const key of keys)
      expect('V12', whole || used(`\\.${group}\\.${key}\\b`), `не нужен ${group}.${key}`);
  }
}

async function apiCases(H, same, api) {
  const file = new globalThis.Blob(['x']);
  const frame = { cx: 0.5, cy: 1 / 3, size: 0.8, rotation: 90 };
  /** Запрос с готовым исходом. */
  const ask = async (run, outcome) => {
    const p = run();
    const w = H.waiting.shift();
    if (outcome.error !== undefined) w.reject(outcome.error);
    else w.resolve(outcome.ok);
    return p;
  };
  const save = (userId) => () => api.saveAvatar(userId, file, { w: 480, h: 320 }, frame);
  const done = { rejectCode: null, version: 'v1', rev: 3 };
  same('V11', 'сохранение', await ask(save(7), { ok: done }), done);
  const own = 'cx=0.500000&cy=0.333333&size=0.800000&rotation=90&view_w=480&view_h=320';
  same('V11', 'параметры чужого фото', H.args, `user_id=7&${own}`);
  await ask(save(null), { ok: done });
  same('V11', 'параметры своего фото', H.args, own);

  for (const [outcome, want] of [
    [{ ok: { rejectCode: 'broken', version: null, rev: null } }, 'broken'],
    [{ ok: '<!doctype html>' }, 'network'],
    [{ error: { code: 'Forbidden' } }, 'forbidden'],
    [{ error: { code: 'HTTP_403' } }, 'forbidden'],
    [{ error: { code: 'HTTP_413' } }, 'too_large'],
    [{ error: { code: 'VALIDATION' } }, 'network'],
    [{ error: null }, 'network'],
  ])
    same(
      'V11',
      `отказ ${JSON.stringify(outcome)}`,
      (await ask(save(null), outcome)).rejectCode,
      want,
    );
  const logins = H.logins;
  same(
    'V11',
    '401',
    [(await ask(save(null), { error: { code: 'UNAUTHORIZED' } })).rejectCode, H.logins - logins],
    ['network', 1],
  );
  same(
    'V11',
    'удаление, когда фото не было',
    await ask(() => api.deleteAvatar(null), { ok: { rejectCode: null, version: null, rev: null } }),
    { rejectCode: null, version: null, rev: null },
  );
  same('V11', 'удаление: null в запросе', H.args, { userId: null });
  const gone = { rejectCode: null, version: null, rev: 9 };
  same('V11', 'удаление чужого фото', await ask(() => api.deleteAvatar(7), { ok: gone }), gone);
  same('V11', 'удаление: чужой id в запросе', H.args, { userId: 7 });
  same(
    'V11',
    'кадр',
    await ask(() => api.getAvatarCrop(7), { ok: { rejectCode: null, version: 'v1', ...frame } }),
    { rejectCode: null, version: 'v1', frame },
  );
  const heic = await ask(() => api.convertHeic(file), {
    ok: { rejectCode: null, jpegBase64: '/9j/' },
  });
  const bytes = [...new Uint8Array(await heic.jpeg.arrayBuffer())];
  same('V11', 'HEIC', [heic.jpeg.type, bytes], ['image/jpeg', [255, 216, 255]]);
  same(
    'V11',
    'негодный base64',
    await ask(() => api.convertHeic(file), { ok: { rejectCode: null, jpegBase64: '%%' } }),
    { rejectCode: 'network', jpeg: null },
  );

  const realFetch = globalThis.fetch;
  for (const [text, reply, want] of [
    [
      'исходник',
      () => new globalThis.Response('j', { headers: { 'content-type': 'image/jpeg' } }),
      'blob',
    ],
    ['404', () => new globalThis.Response('', { status: 404 }), 'source_missing'],
    ['403', () => new globalThis.Response('', { status: 403 }), 'forbidden'],
    [
      'страница',
      () => new globalThis.Response('h', { headers: { 'content-type': 'text/html' } }),
      'network',
    ],
    ['обрыв', () => Promise.reject(new TypeError('fetch')), 'network'],
  ]) {
    globalThis.fetch = async (url) => {
      H.url = url;
      return reply();
    };
    const got = await api.fetchAvatarSource(7, 'v1').then(
      () => 'blob',
      (e) => e.code,
    );
    same('V11', `исходник: ${text}`, got, want);
  }
  globalThis.fetch = realFetch;
  same('V11', 'адрес исходника', H.url, '/a/7/v1/source');
}

const store = (name, expect, from, to) => ({ name, file: STORE, from, to, expect });

const MUTANTS = [
  store(
    'снимок заменяет записи, события во время чтения потеряны',
    'V1',
    '[...items.map(parseChange), ...sinceRequest.values()]',
    'items.map(parseChange)',
  ),
  store('равный rev применяется', 'V2', 'c.rev > known.rev', 'c.rev >= known.rev'),
  store('rev события не сравнивается', 'V2', 'if (!isNewer(c, photos.get(c.userId))) return;', ''),
  store(
    'снимок с меньшим rev отброшен',
    'V3',
    'const latest = new Map<number, AvatarChange>();',
    'const latest = new Map<number, AvatarChange>(\n    [...photos].map(([userId, p]) => [userId, { userId, rev: p.rev, version: p.version }]),\n  );',
  ),
  store(
    'событие во время запроса сверяется с прежним rev',
    'V3',
    'if (isNewer(c, sinceRequest.get(c.userId))) sinceRequest.set(c.userId, c);\n  if (!isNewer(c, photos.get(c.userId))) return;',
    'if (!isNewer(c, photos.get(c.userId))) return;\n  sinceRequest.set(c.userId, c);',
  ),
  store(
    'событие во время запроса главнее при любом rev',
    'V3',
    'if (c !== null && isNewer(c, latest.get(c.userId))) latest',
    'if (c !== null) latest',
  ),
  store(
    'события до запроса главнее снимка',
    'V3',
    'const mine = ++token;\n  sinceRequest.clear();',
    'const mine = ++token;',
  ),
  store('снимок меняет все объекты', 'V3', 'same ? old : {', '{'),
  store(
    'стёртое фото забывается вместе с rev',
    'V2',
    'photos = new Map(photos).set(c.userId, { rev: c.rev, version: c.version, urls: null });',
    'const next = new Map(photos).set(c.userId, { rev: c.rev, version: c.version, urls: null });\n  if (c.version === null) next.delete(c.userId);\n  photos = next;',
  ),
  store('ресинк не меняет объекты', 'V4', '[id, { ...p, urls: null }]', '[id, p]'),
  store('новый объект на каждое чтение', 'V4', 'if (photo.urls === null) {', '{'),
  store(
    'ресинк убирает фото до ответа',
    'V4',
    'photos = new Map([...photos].map(',
    'photos = new Map([].map(',
  ),
  store(
    '404 старого сервера повторяется',
    'V5',
    'missing = isMissingRoute(e);',
    'missing = false;',
  ),
  store(
    'пауза повтора не растёт',
    'V5',
    'SNAPSHOT_RETRY_MS[Math.min(retryAttempt, SNAPSHOT_RETRY_MS.length - 1)]',
    'SNAPSHOT_RETRY_MS[0]',
  ),
  store(
    'отказ сбрасывает известное право',
    'V5',
    "if (avatarPolicy.status !== 'ready') avatarPolicy.status = 'error';",
    "avatarPolicy.status = 'error';",
  ),
  store('забыт access_changed', 'V6', "    case 'access_changed':\n", ''),
  store('забыт avatar_policy_changed', 'V6', "    case 'avatar_policy_changed':\n", ''),
  store(
    'сброс без смены токена',
    'V7',
    'function clearState(): void {\n  token += 1;',
    'function clearState(): void {',
  ),
  store('опоздавший ответ применяется', 'V7', 'if (mine !== token) return;', ''),
  store(
    'новому пользователю снимок не запрошен',
    'V7',
    'if (started > 0 && getChatHost().userId() !== null) void loadSnapshot();',
    '',
  ),
  store(
    'сигнал на чужое событие',
    'V8',
    'if (ev.userId === getChatHost().userId()) emitOwnSignal();',
    'emitOwnSignal();',
  ),
  store(
    'нет сигнала после ресинка',
    'V8',
    '  signalDue = true;\n  retryAttempt = 0;\n  void',
    '  retryAttempt = 0;\n  void',
  ),
  store(
    'адрес без версии',
    'V9',
    "host.url(userId, photo.version, 'small')",
    "host.url(userId, '', 'small')",
  ),
  store('версия не проверяется', 'V9', '|| !VERSION_RE.test(version)', ''),
  {
    name: 'незнакомый код показан пользователю',
    file: TEXTS,
    from: 'return GENERAL[op];',
    to: 'return code ?? GENERAL[op];',
    expect: 'V10',
  },
  {
    name: 'HEIC обещан всегда',
    file: TEXTS,
    from: "const needed = heic ? 'Нужен JPEG, PNG, WebP или HEIC.' : 'Нужен JPEG, PNG или WebP.';",
    to: "const needed = 'Нужен JPEG, PNG, WebP или HEIC.';",
    expect: 'V10',
  },
  {
    name: 'копия текста окна кадрирования',
    file: TEXTS,
    from: "    cancel: 'Отмена',\n",
    to: "    cancel: 'Отмена',\n    rotate: 'Повернуть',\n",
    expect: 'V12',
  },
  {
    name: '401 не ведёт на вход',
    file: API,
    from: 'getChatHost().onUnauthorized?.();',
    to: '',
    expect: 'V11',
  },
  {
    name: 'вместо чужого фото удаляется своё',
    file: API,
    from: "call('avatar_delete', { userId })",
    to: "call('avatar_delete', { userId: null })",
    expect: 'V11',
  },
  {
    name: 'страница приложения принята за фото',
    file: API,
    from: "if (type !== 'image/jpeg') throw new AvatarSourceError('network');",
    to: '',
    expect: 'V11',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
