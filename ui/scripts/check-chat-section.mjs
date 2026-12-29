#!/usr/bin/env node
// [check-chat-section] Гейт раздела «Чат» (фаза 48, план 26, CHT-11) и охрана списка команд чата.
//
// Зачем отдельный гейт. check-employee-api слеп к чату: пакет packages/chat зовёт сеть через
// getChatHost().call(...), а резолвер того гейта не знает @trackly/chat/*. Без этого гейта
// новая команда im_* в пакете чата прошла бы мимо списка команд сотрудника.
//
// Правила (по тексту без комментариев):
//   [S1] '/chat' есть в обоих наборах routes.ts (routes и employeeRoutes) и ведёт на ChatScreen;
//   [S2] пункт «Чат» в SIDEBAR_ITEMS без roles;
//   [S3] getVisibleItems скрывает '/chat' при isTauri;
//   [S4] вкладка #/chat в EmployeeLayout под {#if !isTauri};
//   [S5] в packages/chat нет @tauri-apps;
//   [S6] threadSession (его зовёт ChatShell): reconcileAll( после loadDrafts(, awaitReconcile( раньше openDraft(,
//        await openConversation( раньше startTracking(); chatBadge.svelte.ts зовёт reconcileAll(;
//   [C1] каждый вызов host.call / getChatHost().call в packages/chat/src принимает первым
//        аргументом строковый литерал, получатель .call( известен (host / getChatHost());
//   [C2] литералы (и apiCall('...') в ui/src/features/chat) входят в фикстуру
//        employee-allowed-commands.json;
//   [C3] каждая команда фикстуры из семейства im_* / link_prefs_* есть в employee_ui_commands()
//        (role_endpoint_matrix.rs), а литералы из C1 — в нём же.
// --selftest: мутанты реальных исходников обязаны краснеть; якоря уникальны.
//
// Usage: node scripts/check-chat-section.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { stripComments } from './_strip.mjs';
import { walk } from './_roots.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const UI_ROOT = path.resolve(__dirname, '..');
const REPO = path.resolve(UI_ROOT, '..');
const TAG = '[check-chat-section]';

const F = {
  routes: path.join(UI_ROOT, 'src/routes.ts'),
  sidebar: path.join(UI_ROOT, 'src/features/layout/sidebar-config.ts'),
  layout: path.join(UI_ROOT, 'src/features/layout/EmployeeLayout.svelte'),
  shell: path.join(REPO, 'packages/chat/src/components/ChatShell.svelte'),
  session: path.join(REPO, 'packages/chat/src/threadSession.ts'),
  badge: path.join(UI_ROOT, 'src/features/chat/chatBadge.svelte.ts'),
  fixture: path.join(__dirname, 'fixtures/employee-allowed-commands.json'),
  rust: path.join(REPO, 'crates/trackly-app/tests/role_endpoint_matrix.rs'),
};
const CHAT_SRC = path.join(REPO, 'packages/chat/src');
const UI_CHAT = path.join(UI_ROOT, 'src/features/chat');
// Минимум найденных литералов: против «зелёного по пустоте» (на момент плана 26 их 10 в пакете + link_prefs_get).
const MIN_LITERALS = 10;
const CHAT_FAMILY = /^(im_|link_prefs_)/;

function scanChat(roots) {
  // Обход через общий _roots.mjs (гейт покрытия [C6]); тесты исключены.
  return walk({ exts: ['.ts', '.svelte'], roots }).filter((p) => !/\.(test|spec)\./.test(p));
}

function loadWorld() {
  const w = {};
  for (const [k, p] of Object.entries(F)) w[k] = fs.readFileSync(p, 'utf8');
  w.chatFiles = {};
  w.uiChatFiles = {};
  const all = scanChat([CHAT_SRC, UI_CHAT]);
  for (const p of all) {
    const bucket = p.startsWith(CHAT_SRC + path.sep) ? w.chatFiles : w.uiChatFiles;
    bucket[path.relative(REPO, p)] = fs.readFileSync(p, 'utf8');
  }
  return w;
}

function block(src, startRe) {
  const m = startRe.exec(src);
  if (!m) return null;
  const end = src.indexOf('\n} as const', m.index);
  return end < 0 ? null : src.slice(m.index, end);
}

function rustCommands(rustSrc) {
  const i = rustSrc.indexOf('fn employee_ui_commands()');
  if (i < 0) return null;
  const j = rustSrc.indexOf('\n    ]\n}', i);
  if (j < 0) return null;
  return new Set([...rustSrc.slice(i, j).matchAll(/\(\s*"([a-z0-9_]+)"\s*,/g)].map((m) => m[1]));
}

/** Собирает литералы вызовов и нарушения по правилу C1. */
function scanCalls(files, v) {
  const literals = new Set();
  for (const [rel, raw] of Object.entries(files)) {
    const src = stripComments(raw);
    // Все `.call(`: получатель обязан быть host или getChatHost().
    for (const m of src.matchAll(/(\bgetChatHost\(\)|[\w$.]+)\s*\.call\(\s*([^\s,)]?)/g)) {
      const recv = m[1];
      const first = m[2];
      if (recv !== 'getChatHost()' && recv !== 'host') {
        v.push(`[C1] ${rel}: .call( с неизвестным получателем «${recv}»`);
        continue;
      }
      if (first !== "'" && first !== '"') {
        v.push(`[C1] ${rel}: первый аргумент ${recv}.call( не строковый литерал`);
      }
    }
    for (const m of src.matchAll(/(?:getChatHost\(\)|\bhost)\s*\.call\(\s*(['"])([a-z0-9_]+)\1/g))
      literals.add(m[2]);
  }
  return literals;
}

function check(w) {
  const v = [];
  const routes = stripComments(w.routes);
  const sidebar = stripComments(w.sidebar);
  const layout = stripComments(w.layout);
  const shell = stripComments(w.shell);
  const session = stripComments(w.session);
  const badge = stripComments(w.badge);

  // S1
  const rb = block(routes, /export const routes = \{/);
  const eb = block(routes, /export const employeeRoutes = \{/);
  if (!rb || !eb) v.push('[S1] не найдены routes / employeeRoutes в routes.ts');
  else {
    for (const [name, b] of [
      ['routes', rb],
      ['employeeRoutes', eb],
    ]) {
      if (!/'\/chat':[^\n]*ChatScreen/.test(b))
        v.push(`[S1] '/chat' не ведёт на ChatScreen в ${name}`);
      // CHT-11: в наборе персонала (его получает десктоп) безусловной регистрации '/chat' нет.
      // employeeRoutes выбирается по роли employee и в десктопе недостижим (комментарий в routes.ts).
      if (name === 'routes' && !/'\/chat':\s*isTauri\s*\?/.test(b))
        v.push(`[S6] '/chat' в ${name} без гарда isTauri (раздел скрыт в десктопе)`);
    }
  }
  // S2
  const item = sidebar.split('\n').find((l) => /route:\s*'\/chat'/.test(l));
  if (!item) v.push("[S2] нет пункта сайдбара с route '/chat'");
  else if (/\broles\s*:/.test(item))
    v.push('[S2] у пункта «Чат» задан roles — он должен быть виден всем');
  // S3
  if (!/isTauri\s*&&\s*entry\.route\s*===\s*'\/chat'/.test(sidebar))
    v.push("[S3] getVisibleItems не скрывает '/chat' при isTauri");
  // S4
  if (!/\{#if\s+!isTauri\s*\}[\s\S]{0,400}href="#\/chat"/.test(layout))
    v.push('[S4] вкладка #/chat в EmployeeLayout не под {#if !isTauri}');
  // S5 + C1
  for (const [rel, src] of Object.entries(w.chatFiles)) {
    if (/@tauri-apps/.test(stripComments(src)))
      v.push(`[S5] ${rel}: импорт @tauri-apps в packages/chat`);
  }
  // S6
  const iLoad = session.search(/\bloadDrafts\(/);
  const iRec = session.search(/\breconcileAll\(/);
  if (iLoad < 0 || iRec < 0 || iRec < iLoad)
    v.push('[S6] threadSession: reconcileAll( должен идти после loadDrafts(');
  const iWait = session.search(/\bawaitReconcile\(/);
  const iDraft = session.search(/\bopenDraft\(/);
  if (iWait < 0 || iDraft < 0 || iWait > iDraft)
    v.push('[S6] threadSession: awaitReconcile( должен идти раньше openDraft(');
  const iOpen = session.search(/\bawait\s+openConversation\(/);
  const iTrack = session.search(/\bstartTracking\(/);
  if (iOpen < 0 || iTrack < 0 || iOpen > iTrack)
    v.push('[S6] threadSession: await openConversation( должен идти раньше startTracking(');
  if (!/\bcreateThreadSession\(/.test(shell) || !/\bstartThreadRuntime\(/.test(shell))
    v.push('[S6] ChatShell не пользуется общей последовательностью threadSession');
  if (!/\breconcileAll\(/.test(badge)) v.push('[S6] chatBadge.svelte.ts не вызывает reconcileAll(');

  // C
  const literals = scanCalls(w.chatFiles, v);
  for (const [rel, raw] of Object.entries(w.uiChatFiles)) {
    if (/chatHost\.ts$/.test(rel)) continue;
    const src = stripComments(raw);
    for (const m of src.matchAll(/\bapiCall(?:<[^>(]*>)?\(\s*([^\s,)]?)/g)) {
      if (m[1] !== "'" && m[1] !== '"')
        v.push(`[C1] ${rel}: первый аргумент apiCall( не строковый литерал`);
    }
    for (const m of src.matchAll(/\bapiCall(?:<[^>(]*>)?\(\s*(['"])([a-z0-9_]+)\1/g))
      literals.add(m[2]);
  }
  if (literals.size < MIN_LITERALS)
    v.push(
      `[C1] найдено ${literals.size} команд чата, нужно не меньше ${MIN_LITERALS} (скан не пуст?)`,
    );
  let fixture;
  try {
    fixture = new Set(JSON.parse(w.fixture));
  } catch {
    v.push('[C2] фикстура employee-allowed-commands.json не разбирается');
    return v;
  }
  const rust = rustCommands(w.rust);
  if (!rust) {
    v.push('[C3] не найден employee_ui_commands() в role_endpoint_matrix.rs');
    return v;
  }
  for (const c of [...literals].sort()) {
    if (!fixture.has(c)) v.push(`[C2] команда «${c}» из кода чата отсутствует в фикстуре`);
    if (!rust.has(c))
      v.push(`[C3] команда «${c}» из кода чата отсутствует в employee_ui_commands()`);
  }
  for (const c of fixture) {
    if (CHAT_FAMILY.test(c) && !rust.has(c))
      v.push(`[C3] «${c}» есть в фикстуре, но не в employee_ui_commands()`);
  }
  return v;
}

function clone(w) {
  return { ...w, chatFiles: { ...w.chatFiles }, uiChatFiles: { ...w.uiChatFiles } };
}

function mutate(source, from, to, label) {
  const n = source.split(from).length - 1;
  if (n !== 1) {
    console.error(
      `${TAG} SELFTEST FAIL - якорь мутанта «${label}» встречается ${n} раз, нужен ровно 1`,
    );
    process.exit(1);
  }
  return source.replace(from, () => to);
}

function selftest() {
  const w = loadWorld();
  const clean = check(w);
  if (clean.length) {
    console.error(`${TAG} SELFTEST FAIL - чистый исходник красный:\n${clean.join('\n')}`);
    process.exit(1);
  }
  const conv = 'packages/chat/src/stores/conversations.svelte.ts';
  const sessionMut = (from, to, label) => (x) => (x.session = mutate(x.session, from, to, label));
  const mutants = [
    [
      'нелитеральный host.call',
      (x) =>
        (x.chatFiles[conv] = mutate(
          x.chatFiles[conv],
          "call('im_list', {})",
          'call(cmd, {})',
          'nonlit',
        )),
    ],
    [
      'команда вне фикстуры',
      (x) =>
        (x.chatFiles[conv] = mutate(
          x.chatFiles[conv],
          "call('im_list', {})",
          "call('im_x', {})",
          'extra',
        )),
    ],
    [
      'команда убрана из фикстуры',
      (x) => (x.fixture = mutate(x.fixture, '  "im_list",\n', '', 'fx')),
    ],
    [
      'команда убрана из employee_ui_commands()',
      (x) => (x.rust = mutate(x.rust, '("im_list", json!({})),', '', 'rs')),
    ],
    [
      'убрана вкладка',
      (x) => (x.layout = mutate(x.layout, 'href="#/chat"', 'href="#/other"', 'tab')),
    ],
    [
      'вкладка без isTauri',
      (x) => (x.layout = mutate(x.layout, '{#if !isTauri}', '{#if true}', 'tabif')),
    ],
    [
      'убран фильтр isTauri',
      (x) =>
        (x.sidebar = mutate(x.sidebar, "isTauri && entry.route === '/chat'", 'false', 'filter')),
    ],
    [
      'убран маршрут сотрудника',
      (x) => (x.routes = mutate(x.routes, "'/chat': ChatScreen,", '', 'route-emp')),
    ],
    [
      'маршрут персонала без гарда isTauri (CHT-11)',
      (x) =>
        (x.routes = mutate(
          x.routes,
          "'/chat': isTauri ? NotFound : ChatScreen,",
          "'/chat': ChatScreen,",
          'route-staff-guard',
        )),
    ],
    [
      'убран маршрут персонала',
      (x) =>
        (x.routes = mutate(
          x.routes,
          "'/chat': isTauri ? NotFound : ChatScreen,",
          "'/chat': NotFound,",
          'route-staff',
        )),
    ],
    [
      'пункт с roles',
      (x) =>
        (x.sidebar = mutate(
          x.sidebar,
          "phase: 48, counter: 'chatUnread'",
          "phase: 48, roles: ['admin'], counter: 'chatUnread'",
          'roles',
        )),
    ],
    [
      '@tauri-apps в пакете чата',
      (x) =>
        (x.chatFiles[conv] =
          "import { invoke } from '@tauri-apps/api/core';\n" + x.chatFiles[conv]),
    ],
    ['убран reconcileAll', sessionMut('if (!stopped) void reconcileAll();', '', 'recon')],
    [
      'ChatShell без общей последовательности',
      (x) => (x.shell = mutate(x.shell, 'createThreadSession({', 'ownSession({', 'own-session')),
    ],
    [
      'openDraft без awaitReconcile',
      sessionMut('await awaitReconcile(RECONCILE_WAIT_MS, id);', '', 'await-rec'),
    ],
    [
      'startTracking без await openConversation',
      sessionMut(
        'const ok = await openConversation(',
        'const ok = openConversation(',
        'await-open',
      ),
    ],
    [
      'убран reconcileAll в chatBadge',
      (x) => (x.badge = mutate(x.badge, 'void reconcileAll();', '', 'badge')),
    ],
  ];
  let bad = 0;
  for (const [name, fn] of mutants) {
    const x = clone(w);
    fn(x);
    if (check(x).length) console.log(`${TAG} ПОЙМАН: ${name}`);
    else {
      console.error(`${TAG} SELFTEST FAIL - мутант «${name}» прошёл зелёным`);
      bad++;
    }
  }
  if (bad) process.exit(1);
  console.log(`${TAG} SELFTEST PASS`);
}

function main() {
  if (process.argv.includes('--selftest')) return selftest();
  const w = loadWorld();
  const v = check(w);
  if (v.length) {
    console.error(`${TAG} FAIL\n${v.join('\n')}`);
    process.exit(1);
  }
  console.log(`${TAG} PASS`);
}

main();
