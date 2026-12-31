#!/usr/bin/env node
// [check-request-access] Гейт реакции клиента на изменение доступа к заявкам
// (фаза 55, план 13; D-02, D-03, D-05).
//
// Исполняет настоящие requestsAccess.ts и sessionAccess.ts через _rune-harness
// (транспорт, ws и window подменены) и держит реестр обработчиков: забытый
// подписчик молча показывал бы то, к чему доступа уже нет. Рантайм рун самой
// RequestsPage.svelte гейт не исполняет: там проверяется только наличие вызовов.
//
// Кейсы: [E] отказы чтения выбранной заявки; [R] request_removed; [A] access_changed;
// [S] перечитывание роли и уход с недоступного маршрута; [G] реестр обработчиков.
//
// Usage: node scripts/check-request-access.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { SRC, gateMain, installHarness, srcUrl } from './_rune-harness.mjs';
import { stripComments } from './_strip.mjs';

const TAG = '[check-request-access]';
const ACCESS = '../../packages/requests/src/requestsAccess.ts';
const SESSION = 'lib/stores/sessionAccess.ts';
const UNREAD = '../../packages/requests/src/chat/unreadStore.svelte.ts';
const DEVICES = 'features/employee/EmployeeDevicesPage.svelte';
const PAGE = 'features/requests/RequestsPage.svelte';
const APP = 'App.svelte';
const MAIN = 'main.ts';

/** событие -> файлы, где его обработчик обязателен. */
const EVENT_REGISTRY = {
  access_changed: [SESSION, ACCESS, UNREAD, DEVICES],
  request_removed: [ACCESS, UNREAD, DEVICES],
};
/** файл -> вызовы, без которых решения не подключены. */
const CALL_REGISTRY = {
  [PAGE]: ['handleAccessEvent', 'selectedErrorAction'],
  [APP]: ['startSessionAccessWatch'],
};

const STUBS = {
  '@trackly/transport/client': `
export const apiCall = (name) => {
  globalThis.__h.calls.push(name);
  return globalThis.__h.respond();
};
`,
  '@trackly/transport/transport.svelte': `
export let isTauri = false;
globalThis.__setTauri = (v) => { isTauri = v; };
`,
  '@trackly/transport/ws': `
const sub = (list) => (cb) => {
  list().push(cb);
  return () => { const l = list(); l.splice(l.indexOf(cb), 1); };
};
export const onWsEvent = sub(() => globalThis.__h.ev);
export const onWsResync = sub(() => globalThis.__h.rs);
`,
};

function registry(overrides) {
  const bad = [];
  const read = (rel) => {
    const abs = path.join(SRC, rel);
    let src = fs.readFileSync(abs, 'utf8');
    for (const [from, to] of overrides[abs] ?? []) {
      const n = src.split(from).length - 1;
      if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в ${rel}: ${from}`);
      src = src.replace(from, to);
    }
    return stripComments(src);
  };
  for (const [event, files] of Object.entries(EVENT_REGISTRY)) {
    for (const f of files) {
      if (!read(f).includes(`'${event}'`)) bad.push(`[G] ${f}: нет обработчика '${event}'`);
    }
  }
  for (const [file, calls] of Object.entries(CALL_REGISTRY)) {
    const src = read(file);
    for (const c of calls) {
      if (!new RegExp(`\\b${c}\\s*\\(`).test(src)) bad.push(`[G] ${file}: не вызывает ${c}`);
    }
  }
  return bad;
}

async function runCases(overrides) {
  const bad = registry(overrides);
  // Отказ requests_get показывает карточка: общий тост «Недостаточно прав» поверх не нужен.
  const main = path.join(SRC, MAIN);
  let mainSrc = fs.readFileSync(main, 'utf8');
  for (const [from, to] of overrides[main] ?? []) mainSrc = mainSrc.replace(from, to);
  if (!stripComments(mainSrc).includes("name === 'requests_get'")) {
    bad.push(`[G] ${MAIN}: общий тост 403 не пропускает requests_get`);
  }
  const expect = (code, cond, msg) => {
    if (!cond) bad.push(`[${code}] ${msg}`);
  };

  installHarness({ stubs: STUBS, overrides });
  const h = { calls: [], ev: [], rs: [], respond: null };
  globalThis.__h = h;
  globalThis.window = { location: { hash: '' } };

  const access = await import(srcUrl(ACCESS));
  const session = await import(srcUrl(SESSION));
  const { authStore } = await import(srcUrl('lib/stores/auth.svelte.ts'));

  // ---------- [E] отказы чтения выбранной заявки ----------
  const toasts = {
    NOT_FOUND: 'Заявка не найдена: возможно, её удалили',
    FORBIDDEN: 'Заявка больше недоступна',
  };
  for (const [code, toast] of Object.entries(toasts)) {
    for (const mode of ['load', 'transition', 'ws']) {
      const a = access.selectedErrorAction(code, mode);
      expect('E', a.close && a.refresh, `${code}/${mode}: карточка не закрывается`);
      expect(
        'E',
        a.toast === (mode === 'ws' ? null : toast),
        `${code}/${mode}: тост ${JSON.stringify(a.toast)}`,
      );
    }
  }
  for (const mode of ['load', 'transition', 'ws']) {
    const a = access.selectedErrorAction('NETWORK_ERROR', mode);
    expect('E', !a.close && !a.refresh && a.toast === null, `прочий код/${mode} закрывает`);
  }

  // ---------- [R] / [A] события ----------
  const run = async (event, { id = 7, role = 'manager', next } = {}) => {
    const log = [];
    let current = role;
    await access.handleAccessEvent(event, {
      selectedId: () => id,
      role: () => current,
      refreshSession: async () => {
        log.push('session:start');
        await new Promise((r) => setTimeout(r, 5));
        if (next !== undefined) current = next;
        log.push('session');
      },
      refreshAll: () => log.push('all'),
      reloadSelected: (i) => log.push(`get:${i}`),
      close: () => log.push('close'),
    });
    return log.join(',');
  };
  const removed = (requestId) => ({
    type: 'request_removed',
    requestId,
    requestedByUserId: 1,
    participantUserIds: [],
  });
  const changed = { type: 'access_changed', userId: 1 };

  let out = await run(removed(7));
  expect('R', out === 'close,all', `удалена выбранная: ${out}`);
  out = await run(removed(8));
  expect('R', out === 'all', `удалена чужая: ${out}`);
  out = await run(changed);
  expect('A', out === 'session:start,session,all,get:7', `доступ изменился: ${out}`);
  out = await run(changed, { id: null });
  expect('A', out === 'session:start,session,all', `без выбора: ${out}`);
  // Закрывать ли карточку после понижения, решает ответ сервера (кейсы [E]).
  out = await run(changed, { role: 'admin', next: 'manager' });
  expect('A', out === 'session:start,session,all,get:7', `после понижения: ${out}`);
  out = await run(changed, { next: null });
  expect('A', out === 'session:start,session', `после выхода из системы: ${out}`);
  out = await run({ type: 'request_chat_state', scope: 'read', userId: 1 });
  expect('A', out === '', `прочее событие обработано: ${out}`);

  // ---------- [S] роль сессии ----------
  const dto = (role, extra = {}) => ({
    needs_bootstrap: false,
    desktop_lock_enabled: false,
    user: role === null ? null : { id: 1, login: 'u', full_name: 'Иванов И.И.', role, ...extra },
  });
  const setup = (role, hash, answer) => {
    authStore.user = role === null ? null : { id: 1, login: 'u', fullName: 'Иванов И.И.', role };
    window.location.hash = hash;
    h.calls.length = 0;
    h.respond = async () => dto(answer);
  };

  const moves = [
    ['employee', 'manager', '#/requests?id=1', '#/requests?id=1'],
    ['manager', 'employee', '#/places', '#/'],
    ['admin', 'manager', '#/users', '#/'],
    ['admin', 'employee', '#/devices', '#/devices'],
    ['manager', 'employee', '#/requests?id=1', '#/requests?id=1'],
    ['admin', 'manager', '#/places?id=3', '#/places?id=3'],
  ];
  for (const [from, to, hash, want] of moves) {
    setup(from, hash, to);
    await session.refreshSessionAccess();
    expect('S', h.calls.join() === 'auth_status', `вызовы: ${h.calls.join()}`);
    expect('S', authStore.user?.role === to, `${from}->${to}: роль ${authStore.user?.role}`);
    expect(
      'S',
      window.location.hash === want,
      `${from}->${to} на ${hash}: hash ${window.location.hash}, нужен ${want}`,
    );
  }

  setup('manager', '#/places', 'manager');
  const same = authStore.user;
  await session.refreshSessionAccess();
  expect('S', authStore.user === same, 'без изменений user переприсвоен');

  setup('employee', '#/requests?id=1', null);
  await session.refreshSessionAccess();
  expect('S', authStore.user === null, 'отключённый остался в authStore');
  expect('S', window.location.hash === '#/login', `нет перехода на вход: ${window.location.hash}`);

  setup('manager', '#/places', 'employee');
  h.respond = async () => {
    throw { code: 'NETWORK_ERROR', message: 'x' };
  };
  await session.refreshSessionAccess();
  expect('S', authStore.user?.role === 'manager', 'сбой сети изменил пользователя');
  expect('S', window.location.hash === '#/places', 'сбой сети изменил маршрут');

  setup('admin', '#/users', null);
  globalThis.__setTauri(true);
  await session.refreshSessionAccess();
  expect('S', h.calls.length === 0 && authStore.user !== null, 'десктоп перечитал auth_status');
  globalThis.__setTauri(false);

  setup('manager', '#/', 'manager');
  await Promise.all([session.refreshSessionAccess(), session.refreshSessionAccess()]);
  expect('S', h.calls.length === 1, `одновременные вызовы: запросов ${h.calls.length}`);

  // Событие, пришедшее после отправки запроса, не теряется: читаем ещё раз.
  setup('admin', '#/', 'manager');
  let release;
  const answers = ['manager', 'employee'];
  h.respond = () => {
    const role = answers.shift() ?? 'employee';
    if (h.calls.length > 1) return Promise.resolve(dto(role));
    return new Promise((r) => (release = () => r(dto(role))));
  };
  const first = session.refreshSessionAccess();
  await new Promise((r) => setTimeout(r, 5));
  const second = session.refreshSessionAccess();
  release?.();
  await Promise.all([first, second]);
  expect(
    'S',
    authStore.user?.role === 'employee',
    `позднее событие потеряно: ${authStore.user?.role}`,
  );

  // Ответ о прежнем пользователе следующего не меняет и не выводит (Фаза 57, план 33).
  for (const late of ['manager', null]) {
    setup('admin', '#/devices', late);
    let answerLate;
    h.respond = () => new Promise((r) => (answerLate = () => r(dto(late))));
    const reading = session.refreshSessionAccess();
    await new Promise((r) => setTimeout(r, 5));
    const next = { id: 2, login: 'p', fullName: 'Петров П.П.', role: 'employee' };
    authStore.user = next;
    answerLate();
    await reading;
    expect(
      'S',
      authStore.user?.id === 2 && authStore.user.role === 'employee',
      `поздний ответ (${late}) подменил вошедшего: ${JSON.stringify(authStore.user)}`,
    );
    expect(
      'S',
      window.location.hash === '#/devices',
      `поздний ответ увёл: ${window.location.hash}`,
    );
  }

  // Подписки: одна на событие и одна на ресинк.
  setup('manager', '#/', 'manager');
  const stop = session.startSessionAccessWatch();
  expect('S', h.ev.length === 1 && h.rs.length === 1, `подписок ${h.ev.length}/${h.rs.length}`);
  h.ev.forEach((cb) => cb({ type: 'request_chat_state', scope: 'read', userId: 1 }));
  await new Promise((r) => setTimeout(r, 5));
  expect('S', h.calls.length === 0, 'чужое событие перечитало сессию');
  h.ev.forEach((cb) => cb(changed));
  await new Promise((r) => setTimeout(r, 5));
  expect('S', h.calls.length === 1, `access_changed: запросов ${h.calls.length}`);
  h.rs.forEach((cb) => cb());
  await new Promise((r) => setTimeout(r, 5));
  expect('S', h.calls.length === 2, `ресинк: запросов ${h.calls.length}`);
  stop();
  expect('S', h.ev.length === 0 && h.rs.length === 0, 'отписка не сняла подписчиков');

  return bad;
}

await gateMain({
  tag: TAG,
  scriptUrl: import.meta.url,
  runCases,
  mutants: [
    {
      name: 'удалён case request_removed в EmployeeDevicesPage',
      file: DEVICES,
      from: "event.type === 'request_removed'",
      to: 'false',
      expect: 'G',
    },
    {
      name: 'закомментирован case access_changed в unreadStore',
      file: UNREAD,
      from: "case 'access_changed':",
      to: "// case 'access_changed':",
      expect: 'G',
    },
    {
      name: 'страница не вызывает handleAccessEvent',
      file: PAGE,
      from: 'void handleAccessEvent(',
      to: 'void ignoreAccessEvent(',
      expect: 'G',
    },
    {
      name: 'App не запускает слежение за сессией',
      file: APP,
      from: 'startSessionAccessWatch()',
      to: 'undefined',
      expect: 'G',
    },
    {
      name: 'общий тост 403 снова срабатывает на requests_get',
      file: MAIN,
      from: "if (name === 'requests_get') return;",
      to: '',
      expect: 'G',
    },
    {
      name: 'FORBIDDEN не закрывает карточку',
      file: ACCESS,
      from: "forbidden: 'FORBIDDEN'",
      to: "forbidden: 'NOPE'",
      expect: 'E',
    },
    {
      name: 'удалённая выбранная перечитывается вместо закрытия',
      file: ACCESS,
      from: 'if (deps.selectedId() === event.requestId) deps.close();',
      to: 'if (deps.selectedId() === event.requestId) deps.reloadSelected(event.requestId);',
      expect: 'R',
    },
    {
      name: 'роль не дожидаются',
      file: ACCESS,
      from: 'await deps.refreshSession();',
      to: 'void deps.refreshSession();',
      expect: 'A',
    },
    {
      name: 'после access_changed выбранная не перечитывается',
      file: ACCESS,
      from: 'deps.reloadSelected(id)',
      to: 'undefined',
      expect: 'A',
    },
    {
      name: 'после понижения маршрут не меняется',
      file: SESSION,
      from: "if (!isRouteAllowed(next.role)) window.location.hash = '#/';",
      to: '',
      expect: 'S',
    },
    {
      name: 'позднее событие делит старый запрос',
      file: SESSION,
      from: 'if (sent) stale = true;',
      to: '',
      expect: 'S',
    },
    {
      name: 'поздний ответ о прежнем пользователе принят',
      file: SESSION,
      from: ' || current.id !== asked',
      to: '',
      expect: 'S',
    },
    {
      name: 'десктоп перечитывает auth_status',
      file: SESSION,
      // Импорт isTauri должен остаться, иначе транспиляция выбросит заглушку целиком.
      from: 'if (isTauri) return Promise.resolve();',
      to: 'if (isTauri && false) return Promise.resolve();',
      expect: 'S',
    },
  ],
});
