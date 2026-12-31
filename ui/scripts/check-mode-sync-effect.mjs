#!/usr/bin/env node
// [check-mode-sync-effect] startModeSync() не зацикливает вызывающий $effect (фаза 52, показ D-20).
//
// Зачем: Layout запускает сверку режима расследования из $effect и в очистке зовёт resetMode().
// refresh() синхронно читает и пишет modeStore.state. Без untrack эффект подписывался на стор
// и перезапускал сам себя: у администратора падал весь интерфейс (effect_update_depth_exceeded).
// svelte-check, eslint, сборка и текстовые гейты этого не видят.
//
// Исполняет НАСТОЯЩИЙ modeStore.svelte.ts (пакет chatmod) на клиентском рантайме Svelte; заменены
// modApi и ws, тост внедряется через setModToast, как это делает клиент.
//   [S1] эффект с телом как в Layout отрабатывает один раз, ошибки глубины нет;
//   [S2] ответы сервера «включён» и «выключен» доходят до стора и эффект не перезапускают;
//   [S3] остановка: стор забыт, повторный запуск возможен;
//   [S4] Layout зовёт startModeSync из $effect с очисткой stop() + resetMode();
//   [S5] выключение режима сервером показывает info-тост через внедрённую функцию.
//
// Link (план 52-46): исполняет НАСТОЯЩИЙ link-ui/src/lib/moderation.svelte.ts в двух эффектах,
// как в App.svelte.
//   [S6] App зовёт followLinkState и startModeration из эффектов той же формы, что здесь;
//   [S7] один запуск сверки, нет effect_update_depth_exceeded;
//   [S8] connected -> offline -> connected не перезапускает сверку и не сбрасывает режим;
//   [S9] окно в трее и обратно: чужое стёрто, режим жив, reload растёт; уход с экрана — тоже
//        очистка без выключения; выход и потеря прав гасят сверку.
//   [S10] смена пользователя без выхода (resetUserScoped, Фаза 57): режим и экран прежнего забыты,
//        у следующего администратора режим спрошен заново, у вошедшего без прав - не спрошен и
//        тоста «нет прав» нет. То же для формы эффекта Layout.
//
// Usage: node scripts/check-mode-sync-effect.mjs [--selftest]

import fs from 'node:fs';
import { createRequire } from 'node:module';
import path from 'node:path';
import { pathToFileURL } from 'node:url';
import { gateMain, installHarness, pkgUrl, SRC, srcUrl, UI, until } from './_rune-harness.mjs';

const TAG = '[check-mode-sync-effect]';
const STORE = '../../packages/chatmod/src/modeStore.svelte.ts';
const LAYOUT = 'features/layout/Layout.svelte';
const LINK = '../../link-ui/src/lib/moderation.svelte.ts';
const LINK_APP = '../../link-ui/src/App.svelte';

// В Node пакет svelte отдаёт серверную сборку, где untrack ничего не снимает: берём клиентскую.
const req = createRequire(pathToFileURL(path.join(UI, 'package.json')));
const CLIENT = pathToFileURL(
  path.join(path.dirname(req.resolve('svelte/package.json')), 'src/internal/client/index.js'),
).href;

async function runLinkCases($, store, scoped) {
  const bad = [];
  const expect = (code, cond, msg) => {
    if (!cond) bad.push(`[${code}] ${msg}`);
  };
  const app = fs.readFileSync(path.join(SRC, LINK_APP), 'utf8');
  expect(
    'S6',
    /\$effect\(\(\) => \{\s*followLinkState\(st\);\s*\}\);\s*const canModerate = \$derived\(moderation\.canModerate\);\s*\$effect\(\(\) => \{\s*if \(!canModerate\) return;\s*return startModeration\(\);\s*\}\);/.test(
      app,
    ),
    'App: форма эффектов модерации изменилась — обновите тело эффектов в этом гейте',
  );

  const lk = await import(srcUrl(LINK));
  const m = lk.moderation;
  const forbidden = [];
  globalThis.__chatToast = (kind, text) => forbidden.push([kind, text]);
  let asked = 0;
  const reply = { active: true, expiresAtUtc: Math.floor(Date.now() / 1000) + 3600, via: 'link' };
  globalThis.__modeGet = async () => {
    asked += 1;
    return reply;
  };
  let cleared = 0;
  const unregister = store.registerClear(() => (cleared += 1));
  const user = { id: 1, display_name: 'Петров П.П.', login: 'petrov', can_moderate: true };
  const connected = (more = {}) => ({
    kind: 'connected',
    user: { ...user, ...more },
    method: 'password',
    server: 'srv',
  });

  const src = $.state({ kind: 'starting' });
  let runs = 0;
  let destroy;
  const settle = async () => {
    await new Promise((r) => setTimeout(r, 0));
    $.flush();
  };
  const go = async (st) => {
    $.set(src, st);
    $.flush();
    await settle();
  };
  try {
    destroy = $.effect_root(() => {
      // Как в App: сброс раньше остальных эффектов.
      let last = null;
      $.user_pre_effect(() => {
        const st = $.get(src);
        $.untrack(() => {
          // linkUserId держит id при обрыве и запуске.
          const kept = st.kind === 'offline' || st.kind === 'starting';
          const id = kept ? last : (st.user?.id ?? null);
          if (last !== null && last !== id) scoped.resetUserScoped();
          last = id;
        });
      });
      $.user_effect(() => {
        lk.followLinkState($.get(src));
      });
      const can = $.derived(() => m.canModerate);
      $.user_effect(() => {
        if (!$.get(can)) return;
        runs += 1;
        return lk.startModeration();
      });
    });
    $.flush();
    expect('S7', m.canModerate === false, 'пункт виден до подключения');
    await go(connected());
    expect('S7', await until(() => store.modeStore.state === 'on'), 'режим не сверен');
    await settle();
    expect('S7', runs === 1, `сверка запущена ${runs} раз вместо одного`);

    await go({ kind: 'offline', server: 'srv' });
    expect('S8', m.offline && m.canModerate, 'в offline потерян признак администратора');
    expect('S8', store.modeStore.state === 'on', `offline сбросил режим: ${store.modeStore.state}`);
    let before = m.reload;
    await go(connected());
    expect('S8', runs === 1, `обрыв связи перезапустил сверку (${runs})`);
    expect('S8', !m.offline && m.reload === before + 1, 'после связи вкладка не перечитана');

    lk.openModeration();
    before = m.reload;
    let was = cleared;
    lk.onWindowHidden();
    lk.onWindowHidden();
    expect('S9', m.hidden && cleared === was + 1, 'окно в трее: чужое не стёрто ровно один раз');
    expect('S9', m.open && store.modeStore.state === 'on', 'трей закрыл экран или выключил режим');
    const askedBefore = asked;
    lk.onWindowShown();
    lk.onWindowShown();
    await settle();
    expect('S9', !m.hidden && m.reload === before + 1, `после показа reload: ${m.reload}`);
    expect('S9', asked === askedBefore + 1, 'после показа режим не сверен');
    was = cleared;
    lk.leaveModeration();
    expect('S9', !m.open && cleared === was + 1, 'уход с экрана не стёр чужое');
    expect('S9', store.modeStore.state === 'on', 'уход с экрана выключил режим');

    lk.openModeration();
    lk.onModerationForbidden();
    lk.onModerationForbidden();
    $.flush();
    expect('S9', !m.canModerate && !m.open, '403 не убрал пункт и экран');
    expect('S9', store.modeStore.state === 'unknown', `после 403: ${store.modeStore.state}`);
    expect('S9', forbidden.length === 1, `тост «нет прав»: ${forbidden.length}`);
    await go(connected());
    expect('S9', !m.canModerate && runs === 1, '403 забыт без переподключения');

    await go({ kind: 'needs_login' });
    await go(connected());
    expect('S9', m.canModerate && runs === 2, `повторный вход: ${runs}`);
    await go({ kind: 'needs_login' });
    expect('S9', !m.canModerate && store.modeStore.state === 'unknown', 'выход не забыл режим');

    // Первый администратор включил режим и ушёл не с начального экрана.
    await go(connected());
    await until(() => store.modeStore.state === 'on');
    const dirty = () => {
      lk.openModeration();
      m.tab = 'journal';
      m.filters.journal.q = 'Иванов';
    };
    dirty();
    const screen = () => JSON.stringify([m.open, m.tab, m.filters.journal]);
    const clean = JSON.stringify([false, 'deleted', {}]);
    forbidden.length = 0;
    was = cleared;
    let answer;
    globalThis.__modeGet = () => {
      asked += 1;
      return new Promise((r) => (answer = r));
    };
    before = asked;
    await go(connected({ id: 2 }));
    expect('S10', store.modeStore.state !== 'on', 'режим прежнего администратора остался');
    expect('S10', cleared > was, 'загруженное чужое не стёрто');
    expect('S10', m.canModerate && screen() === clean, `экран прежнего: ${screen()}`);
    expect('S10', asked === before + 1, `режим следующего спрошен ${asked - before} раз`);
    answer?.({ active: false });
    await settle();
    expect('S10', store.modeStore.state === 'off', `режим следующего: ${store.modeStore.state}`);

    dirty();
    before = asked;
    await go(connected({ id: 3, can_moderate: false }));
    expect('S10', !m.canModerate && screen() === clean, `без прав: ${screen()}`);
    expect('S10', asked === before, 'режим спрошен за пользователя без прав');
    expect('S10', forbidden.length === 0, 'тост «нет прав» новому пользователю');
    await go({ kind: 'needs_login' });
  } catch (e) {
    bad.push(`[S7] эффект зациклился: ${e && e.message}`);
  }
  try {
    destroy?.();
  } catch {
    // после зацикливания корень эффектов может быть уже разрушен
  }
  unregister();
  return bad;
}

async function runCases(overrides) {
  installHarness({
    stubs: {
      svelte: `export { untrack } from '${CLIENT}';`,
      '@trackly/transport/ws': 'export const onWsResync = () => () => {};',
      './modApi': 'export const modApi = { modeGet: () => globalThis.__modeGet() };',
      '@trackly/chat/toast.svelte':
        'export const showChatToast = (k, t) => globalThis.__chatToast(k, t);',
    },
    overrides,
    roots: [path.resolve(UI, '..', 'link-ui', 'src')],
  });
  const bad = [];
  const expect = (code, cond, msg) => {
    if (!cond) bad.push(`[${code}] ${msg}`);
  };
  const $ = await import(CLIENT);
  const store = await import(srcUrl(STORE));
  // Кейсы Link идут первыми: у них свои заглушки ответа сервера.
  const scoped = await import(pkgUrl('kit', 'stores/userScoped.svelte.ts'));
  bad.push(...(await runLinkCases($, store, scoped)));
  let reply = { active: true, expiresAtUtc: Math.floor(Date.now() / 1000) + 3600, via: 'browser' };
  globalThis.__modeGet = async () => reply;
  const toasts = [];
  store.setModToast((kind, text) => toasts.push([kind, text]));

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
    return [...bad, `[S1] эффект зациклился: ${e && e.message}`];
  }
  expect('S1', runs === 1, `эффект выполнен ${runs} раз вместо одного`);

  expect('S2', await until(() => store.modeStore.state === 'on'), 'ответ «включён» не применён');
  await settle();
  reply = { active: false };
  await store.refresh();
  await settle();
  expect('S2', store.modeStore.state === 'off', `после «выключен»: ${store.modeStore.state}`);
  expect('S2', runs === 1, `смена режима перезапустила эффект (${runs})`);
  expect(
    'S5',
    JSON.stringify(toasts) === JSON.stringify([['info', store.MODE_OFF_TOAST]]),
    `тост выключения режима: ${JSON.stringify(toasts)}`,
  );

  // Trackly: эффект Layout при смене одного администратора другим не перезапускается.
  reply = { active: true, expiresAtUtc: Math.floor(Date.now() / 1000) + 3600, via: 'browser' };
  await store.refresh();
  reply = { active: false };
  scoped.resetUserScoped();
  expect('S10', store.modeStore.state === 'unknown', `Layout: ${store.modeStore.state}`);
  expect(
    'S10',
    await until(() => store.modeStore.state === 'off'),
    `Layout: режим следующего не спрошен: ${store.modeStore.state}`,
  );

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
    name: 'смена пользователя не забывает режим',
    file: STORE,
    from: 'registerUserScopedReset(() => {\n  resetMode();',
    to: 'registerUserScopedReset(() => {',
    expect: 'S10',
  },
  {
    name: 'режим следующего администратора не спрошен',
    file: STORE,
    from: "if (syncs > 0 && modeStore.state === 'unknown') void refresh();",
    to: '',
    expect: 'S10',
  },
  {
    name: 'режим спрошен до остановки сверки',
    file: STORE,
    from: 'queueMicrotask(() => {',
    to: '((f) => f())(() => {',
    expect: 'S10',
  },
  {
    name: 'Link: экран модерации прежнего пользователя',
    file: LINK,
    from: 'registerUserScopedReset(forgetScreen);',
    to: '',
    expect: 'S10',
  },
  {
    name: 'сверка на старте без untrack',
    file: STORE,
    from: 'untrack(() => void refresh());',
    to: 'void refresh();',
    expect: 'S1',
  },
  {
    name: 'Link: запуск сверки без untrack (оба слоя)',
    file: LINK,
    from: 'untrack(() => startModeSync())',
    to: 'startModeSync()',
    also: [[STORE, [['untrack(() => void refresh());', 'void refresh();']]]],
    expect: 'S7',
  },
  {
    name: 'Link: внешний untrack держит эффект без внутреннего',
    file: STORE,
    from: 'untrack(() => void refresh());',
    to: 'void refresh();',
    expect: 'S1',
    notExpect: 'S7',
  },
  {
    name: 'Link: canModerate из состояния напрямую (offline гасит сверку)',
    file: LINK,
    from: 'moderation.offline = true;',
    to: 'moderation.offline = true;\n        moderation.canModerate = false;',
    expect: 'S8',
  },
  {
    name: 'Link: уход в трей не стирает чужое',
    file: LINK,
    from: 'moderation.hidden = true;\n  clearLoaded();',
    to: 'moderation.hidden = true;',
    expect: 'S9',
  },
  {
    name: 'Link: показ окна не перечитывает вкладку',
    file: LINK,
    from: 'void refresh();\n  moderation.reload += 1;\n}',
    to: 'void refresh();\n}',
    expect: 'S9',
  },
  {
    name: 'setModToast не запоминает функцию клиента',
    file: STORE,
    from: 'toast = fn;',
    to: 'void fn;',
    expect: 'S5',
  },
  {
    name: 'выключение режима не показывает тост',
    file: STORE,
    from: "toast('info', reason",
    to: "void ('info', reason",
    expect: 'S5',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
