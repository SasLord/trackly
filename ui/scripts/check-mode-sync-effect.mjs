#!/usr/bin/env node
// [check-mode-sync-effect] startModeSync() не зацикливает вызывающий $effect (фаза 52, показ D-20).
//
// Зачем: Layout запускает сверку режима расследования из $effect и в очистке зовёт resetMode().
// refresh() синхронно читает и пишет modeStore.state. Без untrack эффект подписывался на стор
// и перезапускал сам себя: у администратора падал весь интерфейс (effect_update_depth_exceeded).
// svelte-check, eslint, сборка и текстовые гейты этого не видят.
//
// Исполняет НАСТОЯЩИЙ modeStore.svelte.ts на клиентском рантайме Svelte; заменены modApi, тосты и ws.
//   [S1] эффект с телом как в Layout отрабатывает один раз, ошибки глубины нет;
//   [S2] ответы сервера «включён» и «выключен» доходят до стора и эффект не перезапускают;
//   [S3] остановка: стор забыт, повторный запуск возможен;
//   [S4] Layout зовёт startModeSync из $effect с очисткой stop() + resetMode().
//
// Usage: node scripts/check-mode-sync-effect.mjs [--selftest]

import fs from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, SRC, srcUrl, UI, until } from './_rune-harness.mjs';

const TAG = '[check-mode-sync-effect]';
const STORE = 'features/link/moderation/modeStore.svelte.ts';
const LAYOUT = 'features/layout/Layout.svelte';

// В Node пакет svelte отдаёт серверную сборку, где untrack ничего не снимает: берём клиентскую.
const req = createRequire(pathToFileURL(path.join(UI, 'package.json')));
const CLIENT = pathToFileURL(
  path.join(path.dirname(req.resolve('svelte/package.json')), 'src/internal/client/index.js'),
).href;

async function runCases(overrides) {
  installHarness({
    stubs: {
      svelte: `export { untrack } from '${CLIENT}';`,
      '@trackly/kit/stores/toast.svelte': 'export const pushToast = () => {};',
      '@trackly/transport/ws': 'export const onWsResync = () => () => {};',
      './modApi': 'export const modApi = { modeGet: () => globalThis.__modeGet() };',
    },
    overrides,
  });
  const bad = [];
  const expect = (code, cond, msg) => {
    if (!cond) bad.push(`[${code}] ${msg}`);
  };
  let reply = { active: true, expiresAtUtc: Math.floor(Date.now() / 1000) + 3600, via: 'browser' };
  globalThis.__modeGet = async () => reply;
  const $ = await import(CLIENT);
  const store = await import(srcUrl(STORE));

  let runs = 0;
  const mount = () =>
    $.effect_root(() => {
      $.user_effect(() => {
        runs += 1;
        const stop = store.startModeSync();
        return () => {
          stop();
          store.resetMode();
        };
      });
    });
  const settle = async () => {
    await new Promise((r) => setTimeout(r, 0));
    $.flush();
  };

  let destroy;
  try {
    destroy = mount();
    $.flush();
  } catch (e) {
    return [`[S1] эффект зациклился: ${e && e.message}`];
  }
  expect('S1', runs === 1, `эффект выполнен ${runs} раз вместо одного`);

  expect('S2', await until(() => store.modeStore.state === 'on'), 'ответ «включён» не применён');
  await settle();
  reply = { active: false };
  await store.refresh();
  await settle();
  expect('S2', store.modeStore.state === 'off', `после «выключен»: ${store.modeStore.state}`);
  expect('S2', runs === 1, `смена режима перезапустила эффект (${runs})`);

  destroy();
  expect('S3', store.modeStore.state === 'unknown', `после остановки: ${store.modeStore.state}`);
  const destroy2 = mount();
  $.flush();
  expect('S3', runs === 2, `повторный запуск: ${runs}`);
  destroy2();

  const layout = fs.readFileSync(path.join(SRC, LAYOUT), 'utf8');
  expect(
    'S4',
    /\$effect\(\(\) => \{\s*if \(!isAdmin\) return;\s*const stop = startModeSync\(\);\s*return \(\) => \{\s*stop\(\);[^}]*resetMode\(\);\s*\};\s*\}\);/.test(
      layout,
    ),
    'Layout: форма эффекта сверки изменилась — обновите тело эффекта в этом гейте',
  );
  return bad;
}

const MUTANTS = [
  {
    name: 'сверка на старте без untrack',
    file: STORE,
    from: 'untrack(() => void refresh());',
    to: 'void refresh();',
    expect: 'S1',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
