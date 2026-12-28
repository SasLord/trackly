#!/usr/bin/env node
// [check-avatar-host] Адреса и отправка фото в Trackly и Link (Фаза 55.3; AVA-01, AVA-03, D-09,
// D-11). Исполняет настоящие avatarHost.ts обоих клиентов, linkApi.ts и avatar/api.ts; invoke,
// convertFileSrc и fetch подставные.
//
//   [H1] адрес картинки: пользователь, версия, вид - в браузере, десктопе и Link;
//   [H2] десктоп: команды сохранения и HEIC, байты в теле, кадр в x-avatar-params;
//   [H3] браузер: те же команды формой, отказ приходит кодом HTTP_<status>;
//   [H4] Link: link_avatar_upload с операцией и кадром в заголовках, код отказа сохраняется;
//   [H5] у окон обоих приложений dragDropEnabled: false, иначе файл в окно не перетащить (D-09).
//
// Usage: node scripts/check-avatar-host.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, pkgUrl, SRC, srcUrl, UI } from './_rune-harness.mjs';

const TAG = '[check-avatar-host]';
const HOST = 'features/profile/avatarHost.ts';
const LINK_SRC = path.resolve(UI, '..', 'link-ui', 'src');
const LINK_HOST = '../../link-ui/src/lib/avatarHost.ts';
const LINK_API = '../../link-ui/src/lib/linkApi.ts';
const CONFIGS = ['trackly-app', 'link-app'].map((app) => `../../crates/${app}/tauri.conf.json`);

const STUBS = {
  '@tauri-apps/api/core': `export const convertFileSrc = (p, scheme) => scheme + '://localhost/' + encodeURIComponent(p);
  export const invoke = (...args) => globalThis.__h.invoke(...args);`,
};

function readConfig(rel, overrides) {
  const abs = path.join(SRC, rel);
  let src = fs.readFileSync(abs, 'utf8');
  for (const [from, to] of overrides[abs] ?? []) {
    const n = src.split(from).length - 1;
    if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в ${rel}: ${from}`);
    src = src.replace(from, () => to);
  }
  return JSON.parse(src);
}

async function runCases(overrides) {
  const bad = [];
  const same = (code, text, got, want) => {
    const [a, b] = [JSON.stringify(got), JSON.stringify(want)];
    if (a !== b) bad.push(`[${code}] ${text}: ${a} != ${b}`);
  };

  const H = { calls: [], answer: async () => ({ ok: 1 }) };
  H.invoke = (command, body, options) => {
    H.calls.push([
      command,
      body instanceof Uint8Array ? [...body] : body,
      options?.headers ?? null,
    ]);
    return H.answer();
  };
  globalThis.__h = H;
  const desktop = { __TAURI_INTERNALS__: {} };
  globalThis.window = {};
  installHarness({ stubs: STUBS, overrides, roots: [LINK_SRC] });
  const { getAvatarHost, setAvatarHost } = await import(pkgUrl('chat', 'avatar/host.ts'));
  const { saveAvatar } = await import(pkgUrl('chat', 'avatar/api.ts'));
  const { installAvatarHost } = await import(srcUrl(HOST));
  const { linkAvatarHost } = await import(
    pathToFileURL(path.join(LINK_SRC, 'lib', 'avatarHost.ts')).href
  );
  installAvatarHost();
  const trackly = getAvatarHost();

  const urls = (host) => ['small', 'large', 'source'].map((kind) => host.url(7, 'v1', kind));
  const under = (root) => ['small', 'large', 'source'].map((kind) => `${root}/7/v1/${kind}`);
  same('H1', 'браузер', urls(trackly), under('/api/v1/avatars'));
  globalThis.window = desktop;
  same('H1', 'десктоп', urls(trackly), under('trackly-att://localhost/avatar'));
  same('H1', 'Link', urls(linkAvatarHost), under('trackly-att://localhost/avatar'));

  const photo = new globalThis.Blob([new Uint8Array([255, 216, 255])]);
  const BYTES = [255, 216, 255];
  const took = (code, text, want) => same(code, text, H.calls.splice(0), want);
  const failure = (p) =>
    p.then(
      () => 'без отказа',
      (e) => e.code,
    );

  same('H2', 'ответ', await trackly.send('save', photo, 'user_id=5&cx=0.5'), { ok: 1 });
  took('H2', 'сохранение', [['avatar_upload', BYTES, { 'x-avatar-params': 'user_id=5&cx=0.5' }]]);
  await trackly.send('heic', photo, '');
  took('H2', 'HEIC', [['avatar_heic_convert', BYTES, null]]);

  await linkAvatarHost.send('save', photo, 'cx=0.5');
  await linkAvatarHost.send('heic', photo, '');
  took('H4', 'запросы Link', [
    ['link_avatar_upload', BYTES, { 'x-avatar-op': 'save', 'x-avatar-params': 'cx=0.5' }],
    ['link_avatar_upload', BYTES, { 'x-avatar-op': 'heic', 'x-avatar-params': '' }],
  ]);
  const frame = { cx: 0.5, cy: 0.5, size: 0.8, rotation: 0 };
  const save = async (host) => {
    setAvatarHost(host);
    return (await saveAvatar(null, photo, { w: 40, h: 40 }, frame)).rejectCode;
  };
  // Код в другом виде дал бы «нет связи» вместо «файл слишком большой».
  H.answer = () => Promise.reject({ code: 'HTTP_413', message: 'too large' });
  same('H4', 'отказ Link', await save(linkAvatarHost), 'too_large');
  same('H2', 'отказ десктопа', await save(trackly), 'too_large');

  globalThis.window = {};
  let status = 200;
  const sent = [];
  globalThis.fetch = async (url, init) => {
    const file = init.body.get('file');
    const bytes = [...new Uint8Array(await file.arrayBuffer())];
    sent.push([url, init.method, init.credentials, file.name, bytes]);
    return new globalThis.Response('{"ok":2}', { status });
  };
  same('H3', 'ответ', await trackly.send('save', photo, 'cx=0.5'), { ok: 2 });
  await trackly.send('heic', photo, '');
  same('H3', 'запросы', sent, [
    ['/api/v1/avatar_upload?cx=0.5', 'POST', 'same-origin', 'avatar', BYTES],
    ['/api/v1/avatar_heic_convert', 'POST', 'same-origin', 'avatar', BYTES],
  ]);
  for (status of [403, 413])
    same('H3', `отказ ${status}`, await failure(trackly.send('save', photo, '')), `HTTP_${status}`);
  same('H3', 'отказ 413 после api.ts', await save(trackly), 'too_large');

  for (const rel of CONFIGS) {
    const { windows } = readConfig(rel, overrides).app;
    same('H5', `${rel}: есть окна`, windows.length > 0, true);
    for (const w of windows) same('H5', `${rel}: ${w.title}`, w.dragDropEnabled, false);
  }
  return bad;
}

const mu = (expect, file, name, from, to) => ({ name, file, from, to, expect });
const PATH = '${userId}/${version}/${kind}';
const SWAPPED = '${version}/${userId}/${kind}';

const MUTANTS = [
  mu('H1', HOST, 'Trackly: версия перед пользователем', PATH, SWAPPED),
  mu('H1', LINK_HOST, 'Link: версия перед пользователем', PATH, SWAPPED),
  mu(
    'H2',
    HOST,
    'десктоп не отправляет кадр',
    "params ? { headers: { 'x-avatar-params': params } } : undefined",
    'undefined',
  ),
  mu(
    'H2',
    HOST,
    'HEIC уходит в сохранение',
    "heic: 'avatar_heic_convert'",
    "heic: 'avatar_upload'",
  ),
  mu('H3', HOST, 'код отказа потерян', '`HTTP_${status}`', "'NETWORK'"),
  mu('H3', HOST, 'браузер не отправляет кадр', "${params ? `?${params}` : ''}", ''),
  mu(
    'H4',
    LINK_API,
    'Link не отправляет кадр',
    "'x-avatar-params': params",
    "'x-avatar-params': ''",
  ),
  mu('H4', LINK_API, 'Link не называет операцию', "'x-avatar-op': op", "'x-avatar-op': 'save'"),
  ...CONFIGS.map((file) =>
    mu(
      'H5',
      file,
      `перетаскивание перехвачено окном: ${path.basename(path.dirname(file))}`,
      '"dragDropEnabled": false',
      '"dragDropEnabled": true',
    ),
  ),
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
