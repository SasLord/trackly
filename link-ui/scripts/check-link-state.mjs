#!/usr/bin/env node
// [check-link-state] Гейт зеркала контракта Link (фаза 44, план 10).
//
// Зачем: svelte-check и vite build не видят расхождения TS-типов с Rust-контрактом
// (crates/link-app/src/state.rs). Источник истины — golden-фикстуры Rust-тестов.
//
// Правила (комментарии вырезаются):
//   [S1] каждый kind из link_state.json есть в union LinkState (linkState.ts) и в
//        switch screenFor (case 'kind');
//   [S2] каждое поле каждого состояния и поля события есть в linkState.ts;
//   [S14] поля connected.user в фикстуре и interface LinkUserView совпадают в обе стороны
//        (в том числе can_moderate, D-25);
//   [S3] каждая команда из link_commands.json (кроме link_info) вызывается в linkApi.ts
//        строкой 'имя_команды';
//   [S4] в link-ui/src/lib нет fetch( / XMLHttpRequest / WebSocket;
//   [S6] App.svelte красит LkRoot и LinkMark из linkPrefs, обновляет их при connected,
//        нет выбора направления (он живёт только в SettingsModal.svelte);
//        linkPrefs.ts ведёт настройки через createPrefsSync, а тот нормализует ответы белым
//        списком (поведение очереди — check-link-prefs-mirror [M4]);
//   [S10] SettingsModal без «Сохранить», пишет через linkPrefs.set;
//   [S11] SettingsModal содержит дословные подписи контракта (группы поводов - check-link-requests LR46);
//   [S12] тема из шапки App.svelte пишется через linkPrefs.set({ theme });
//   [S7] App.svelte без заглушки «Здесь скоро будет чат», с ChatView;
//   [S13] ChatView.svelte ставит хост чата (installLinkChatHost()) на верхнем уровне скрипта,
//        до onMount: дочерний ChatShell монтируется раньше $effect родителя (живой UAT 51);
//   [S8] chatHost.ts: setApiTransport, setChatHost, setAttachmentsHost, link_upload,
//        «Открыть в Проводнике»; userId из реактивного linkUserId ($state в linkUser.svelte.ts,
//        offline пользователя не сбрасывает — U-WR-11);
//   [S9] в link-ui/src нет {@html (пустой список исключений);
//   [S5] LoginScreen.svelte: кнопка «Проверить сейчас» и вызов retryNow().
// Отсутствие файла — нарушение, не SKIP.
//
// Usage:
//   node scripts/check-link-state.mjs [--root=<копия>]
//   node scripts/check-link-state.mjs --selftest

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const REPO = path.resolve(path.dirname(__filename), '..', '..');

export function stripComments(text) {
  return text
    .replace(/<!--[\s\S]*?-->/g, '')
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/(^|[^:])\/\/[^\n]*/g, '$1');
}

const FILES = {
  state: 'link-ui/src/lib/linkState.ts',
  api: 'link-ui/src/lib/linkApi.ts',
  login: 'link-ui/src/components/LoginScreen.svelte',
  app: 'link-ui/src/App.svelte',
  prefs: 'link-ui/src/lib/linkPrefs.ts',
  prefsSync: 'packages/link-design/src/prefsSync.ts',
  settings: 'link-ui/src/components/SettingsModal.svelte',
  chatHost: 'link-ui/src/lib/chatHost.ts',
  chatView: 'link-ui/src/components/ChatView.svelte',
  linkUser: 'link-ui/src/lib/linkUser.svelte.ts',
  states: 'crates/link-app/tests/fixtures/link_state.json',
  commands: 'crates/link-app/tests/fixtures/link_commands.json',
};

export function check(root) {
  const violations = [];
  let checks = 0;
  const need = (ok, msg) => {
    checks++;
    if (!ok) violations.push(msg);
  };
  const read = (rel, code) => {
    const p = path.join(root, rel);
    if (!fs.existsSync(p)) {
      violations.push(`[${code}] нет файла ${rel}`);
      return null;
    }
    return fs.readFileSync(p, 'utf8');
  };

  const stateRaw = read(FILES.state, 'S1');
  const apiRaw = read(FILES.api, 'S3');
  const statesRaw = read(FILES.states, 'S1');
  const cmdsRaw = read(FILES.commands, 'S3');

  if (stateRaw !== null && statesRaw !== null) {
    const ts = stripComments(stateRaw);
    let fx = null;
    try {
      fx = JSON.parse(statesRaw);
    } catch {
      violations.push('[S1] link_state.json не разобрался как JSON');
    }
    if (fx) {
      const unionStart = ts.indexOf('export type LinkState =');
      const unionEnd = ts.indexOf('export type LinkStateKind');
      const union = unionStart >= 0 && unionEnd > unionStart ? ts.slice(unionStart, unionEnd) : '';
      need(union !== '', '[S1] в linkState.ts не найден union LinkState');
      const sw = ts.slice(ts.indexOf('function screenFor'));
      for (const [name, st] of Object.entries(fx.states ?? {})) {
        const kind = st.kind;
        need(
          new RegExp(`kind:\\s*'${kind}'`).test(union),
          `[S1] kind '${kind}' (состояние ${name}) отсутствует в union LinkState`,
        );
        need(
          new RegExp(`case\\s*'${kind}'`).test(sw),
          `[S1] kind '${kind}' отсутствует в switch screenFor`,
        );
        for (const field of Object.keys(st)) {
          if (field === 'kind') continue;
          need(
            new RegExp(`\\b${field}\\s*:`).test(union),
            `[S2] поле '${field}' состояния '${kind}' отсутствует в union LinkState`,
          );
        }
      }
      // [S14] зеркало учётной записи: сверка множеств полей, а не только наличие
      const userStart = ts.indexOf('export interface LinkUserView');
      const userIface = userStart >= 0 ? ts.slice(userStart, ts.indexOf('\n}', userStart)) : '';
      const tsFields = [...userIface.matchAll(/^\s+(\w+)\??\s*:/gm)].map((m) => m[1]);
      const fxFields = Object.keys(fx.states?.connected?.user ?? {});
      need(tsFields.length > 0, '[S14] в linkState.ts не найден interface LinkUserView');
      need(fxFields.length > 0, '[S14] в link_state.json нет connected.user');
      for (const f of fxFields) {
        need(tsFields.includes(f), `[S14] поле '${f}' из фикстуры отсутствует в LinkUserView`);
      }
      for (const f of tsFields) {
        need(fxFields.includes(f), `[S14] поле '${f}' из LinkUserView отсутствует в фикстуре`);
      }
      const ifaceStart = ts.indexOf('export interface LinkEvent');
      // только тело интерфейса: INITIAL_EVENT ниже по файлу тоже содержит эти поля
      const iface = ts.slice(ifaceStart, ts.indexOf('\n}', ifaceStart));
      for (const field of Object.keys(fx.event ?? {})) {
        need(
          new RegExp(`\\b${field}\\s*:`).test(iface),
          `[S2] поле события '${field}' отсутствует в LinkEvent`,
        );
      }
    }
  }

  if (apiRaw !== null && cmdsRaw !== null) {
    const api = stripComments(apiRaw);
    let cmds = [];
    try {
      cmds = JSON.parse(cmdsRaw);
    } catch {
      violations.push('[S3] link_commands.json не разобрался как JSON');
    }
    need(cmds.length > 0, '[S3] список команд пуст');
    for (const c of cmds) {
      if (c === 'link_info') continue;
      need(api.includes(`'${c}'`), `[S3] команда '${c}' не обёрнута в linkApi.ts`);
    }
  }

  // [S5] «Проверить сейчас» в revoked-ветке LoginScreen вызывает retryNow (G-2)
  const loginRaw = read(FILES.login, 'S5');
  if (loginRaw !== null) {
    const lt = stripComments(loginRaw);
    need(
      lt.includes('Проверить сейчас'),
      '[S5] в LoginScreen.svelte нет кнопки «Проверить сейчас»',
    );
    need(/\bretryNow\s*\(/.test(lt), '[S5] LoginScreen.svelte не вызывает retryNow()');
  }

  // [S6] серверная настройка оформления подключена (D-09)
  const appRaw = read(FILES.app, 'S6');
  if (appRaw !== null) {
    const at = stripComments(appRaw);
    need(
      /<LkRoot[^>]*\bdir=\{\$linkPrefs\.direction\}/.test(at),
      '[S6] LkRoot в App.svelte не получает dir из linkPrefs',
    );
    need(
      /<LinkMark[^>]*\bvariant=\{\$linkPrefs\.icon\}/.test(at),
      '[S6] LinkMark в App.svelte не получает variant из linkPrefs',
    );
    need(
      /kind\s*===\s*'connected'\)\s*void linkPrefs\.refresh\(\)/.test(at),
      '[S6] App.svelte не перечитывает настройку при connected',
    );
    need(
      /kind === 'revoked'\)\s*linkPrefs\.reset\(\)/.test(at),
      '[S6] App.svelte не сбрасывает настройку до умолчаний',
    );
    need(
      !/<select\b|data-dir=|name="direction"|bind:value=\{\$linkPrefs/.test(at),
      '[S6] в App.svelte появился выбор направления (он допустим только в SettingsModal.svelte)',
    );
    // [S12] шапка и «Настройки» пишут одно серверное значение темы
    need(
      /linkPrefs\.set\(\{\s*theme\b/.test(at),
      '[S12] тема из шапки App.svelte не пишется через linkPrefs.set({ theme })',
    );
  }
  const prefsRaw = read(FILES.prefs, 'S6');
  if (prefsRaw !== null) {
    const pt = stripComments(prefsRaw);
    need(
      /createPrefsSync\(/.test(pt),
      '[S6] linkPrefs.ts не ведёт настройки через createPrefsSync (U-CR-02)',
    );
    need(
      pt.includes("'link_prefs_get'") && pt.includes("'link_prefs_set'"),
      '[S6] linkPrefs.ts не читает/пишет через link_prefs_get/link_prefs_set (план 51-18)',
    );
    need(pt.includes('bindSignals'), '[S6] linkPrefs.ts не подписывается на сигнал prefs');
  }
  const syncRaw = read(FILES.prefsSync, 'S6');
  if (syncRaw !== null) {
    const ps = stripComments(syncRaw);
    need(
      /normalizePrefs\(raw\)/.test(ps) && /normalizePrefs\(reply\)/.test(ps),
      '[S6] prefsSync.ts не нормализует ответы чтения и записи через normalizePrefs',
    );
  }

  // [S10], [S11] «Настройки»: без кнопки сохранения, дословные подписи
  const setRaw = read(FILES.settings, 'S10');
  if (setRaw !== null) {
    const st = stripComments(setRaw);
    need(!st.includes('Сохранить'), '[S10] в SettingsModal.svelte появилась «Сохранить»');
    need(/linkPrefs\.set\(/.test(st), '[S10] SettingsModal.svelte не пишет через linkPrefs.set');
    for (const label of [
      'Показывать уведомления',
      'Вид уведомлений',
      'Сколько показывать',
      'Звук',
      'Прослушать',
      'Прослушать сигнал упоминания',
      'Нет связи с сервером — настройки изменить нельзя.',
      'Не удалось сохранить настройку. Проверьте связь с сервером и повторите.',
    ]) {
      need(st.includes(label), `[S11] в SettingsModal.svelte нет подписи «${label}»`);
    }
  }

  // [S13] хост чата до монтирования ChatShell
  const cvRaw = read(FILES.chatView, 'S13');
  if (cvRaw !== null) {
    const cv = stripComments(cvRaw);
    const call = cv.search(/^\s{2}installLinkChatHost\(\);/m);
    const mount = cv.indexOf('onMount(');
    need(
      call !== -1 && (mount === -1 || call < mount),
      '[S13] ChatView.svelte не ставит хост чата на верхнем уровне скрипта до onMount',
    );
  }
  // [S7] чат вместо заглушки
  const appS7 = read(FILES.app, 'S7');
  if (appS7 !== null) {
    const at = stripComments(appS7);
    need(!at.includes('Здесь скоро будет чат'), '[S7] в App.svelte вернулась заглушка чата');
    need(/<ChatView[\s/>]/.test(at), '[S7] App.svelte не подключает ChatView');
  }

  // [S8] хост чата Link
  const hostRaw = read(FILES.chatHost, 'S8');
  if (hostRaw !== null) {
    const ht = stripComments(hostRaw);
    for (const needle of [
      'setApiTransport',
      'setChatHost',
      'setAttachmentsHost',
      'link_upload',
      'Открыть в Проводнике',
    ]) {
      need(
        needle.startsWith('set') ? ht.includes(`${needle}(`) : ht.includes(needle),
        `[S8] chatHost.ts: нет «${needle}»`,
      );
    }
    need(
      /userId:\s*currentUserId/.test(ht) && /return linkUserId\(\);/.test(ht),
      '[S8] chatHost.ts: userId не из реактивного linkUserId (U-WR-11)',
    );
  }
  // Без openExternal клик по ссылке в чате Link теряется молча.
  if (hostRaw !== null) {
    need(
      /openExternal: \(url: string\) => \{\s*void openUrl\(url\)\.catch\(/.test(
        stripComments(hostRaw),
      ),
      '[S8] chatHost.ts: openExternal не открывает ссылку через openUrl с показом ошибки',
    );
  }
  const userRaw = read(FILES.linkUser, 'S8');
  if (userRaw !== null) {
    const ut = stripComments(userRaw);
    need(/\$state\(/.test(ut), '[S8] linkUser.svelte.ts: пользователь не в $state (U-WR-11)');
    need(
      /st\.kind !== 'offline'/.test(ut),
      '[S8] linkUser.svelte.ts: offline сбрасывает пользователя (U-WR-11)',
    );
  }

  // [S9] никакого {@html в link-ui/src (список исключений пуст)
  const walk = (dir) =>
    fs.existsSync(dir)
      ? fs.readdirSync(dir, { withFileTypes: true }).flatMap((d) => {
          const p = path.join(dir, d.name);
          return d.isDirectory() ? walk(p) : [p];
        })
      : [];
  for (const f of walk(path.join(root, 'link-ui', 'src'))) {
    if (!/\.(svelte|ts)$/.test(f)) continue;
    checks++;
    if (stripComments(fs.readFileSync(f, 'utf8')).includes('{@html')) {
      violations.push(`[S9] ${path.relative(root, f)}: {@html запрещён`);
    }
  }

  const libDir = path.join(root, 'link-ui', 'src', 'lib');
  for (const f of fs.existsSync(libDir) ? fs.readdirSync(libDir) : []) {
    if (!/\.ts$/.test(f)) continue;
    const t = stripComments(fs.readFileSync(path.join(libDir, f), 'utf8'));
    for (const re of [/\bfetch\s*\(/, /XMLHttpRequest/, /\bWebSocket\b/]) {
      checks++;
      if (re.test(t)) violations.push(`[S4] lib/${f}: запрещённая конструкция ${re.source}`);
    }
  }
  return { violations, checks };
}

function copyTree(root) {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'link-state-'));
  for (const rel of [
    'link-ui/src/lib',
    'link-ui/src/components',
    'link-ui/src/main.ts',
    'link-ui/src/App.svelte',
    'packages/link-design/src/prefsSync.ts',
    'crates/link-app/tests/fixtures/link_state.json',
    'crates/link-app/tests/fixtures/link_commands.json',
  ]) {
    const to = path.join(tmp, rel);
    fs.mkdirSync(path.dirname(to), { recursive: true });
    fs.cpSync(path.join(root, rel), to, { recursive: true });
  }
  return tmp;
}

function selftest() {
  const base = check(REPO);
  if (base.violations.length) {
    console.error(
      '[check-link-state] selftest: чистое дерево красное:\n' + base.violations.join('\n'),
    );
    process.exit(1);
  }
  const mutants = [
    // [код, файл, что заменить, на что]; якорь обязан быть уникальным
    ['S1', FILES.states, '"kind": "revoked"', '"kind": "brand_new_kind"'],
    ['S1', FILES.state, "case 'revoked':\n", "case 'revoked_x':\n"],
    ['S2', FILES.states, '"after_logout": false', '"after_logout_new": false'],
    ['S2', FILES.states, '"secrets_persistent": false', '"secrets_persistent_new": false'],
    ['S14', FILES.state, 'can_moderate: boolean;', ''],
    ['S14', FILES.states, ', "can_moderate": true', ''],
    ['S14', FILES.state, 'login: string;', 'login: string;\n  extra_field: string;'],
    ['S3', FILES.commands, '"link_quit"', '"link_quit_new"'],
    ['S3', FILES.api, "'link_retry_now'", "'link_retry_later'"],
    ['S2', FILES.state, 'reset_available: boolean;', 'reset_available_x: boolean;'],
    ['S3', FILES.api, "'link_reset_enrollment'", "'link_reset_other'"],
    ['S3', FILES.api, "'link_get_prefs'", "'link_get_other'"],
    ['S3', FILES.commands, '"link_get_prefs"', '"link_get_prefs_new"'],
    ['S6', FILES.app, 'dir={$linkPrefs.direction}', 'dir="A"'],
    ['S6', FILES.app, 'variant={$linkPrefs.icon}', 'variant={3}'],
    [
      'S6',
      FILES.app,
      "if (kind === 'connected') void linkPrefs.refresh();",
      "if (kind === 'connected') void 0;",
    ],
    [
      'S6',
      FILES.app,
      "=== 'revoked')\n        linkPrefs.reset();",
      "=== 'revoked')\n        void 0;",
    ],
    ['S6', FILES.app, '<LkRoot ', '<select></select><LkRoot '],
    ['S6', FILES.prefsSync, 'normalizePrefs(raw)', 'raw as never'],
    ['S6', FILES.prefs, 'createPrefsSync(', 'createOther('],
    [
      'S10',
      FILES.settings,
      '<LkButton variant="secondary" onclick={onClose}>Закрыть</LkButton>',
      '<LkButton variant="primary" onclick={onClose}>Сохранить</LkButton>',
    ],
    ['S11', FILES.settings, 'Прослушать сигнал упоминания', 'Прослушать упоминание'],
    ['S12', FILES.app, 'void linkPrefs.set({ theme: key });', 'void 0;'],
    ['S8', FILES.chatHost, 'setApiTransport((name', 'void ((name'],
    ['S8', FILES.chatHost, 'return linkUserId();', 'return null;'],
    ['S8', FILES.chatHost, 'openExternal: (url: string)', 'openLater: (url: string)'],
    ['S8', FILES.chatHost, 'void openUrl(url)', 'void Promise.resolve(url)'],
    ['S8', FILES.linkUser, "st.kind !== 'offline' && ", ''],
    ['S8', FILES.linkUser, 'const me = $state({', 'const me = ({'],
    ['S7', FILES.app, '<ChatView onprofile={openProfile} />', '<p>Здесь скоро будет чат</p>'],
    ['S13', FILES.chatView, '  installLinkChatHost();\n', ''],
    [
      'S9',
      FILES.app,
      '<ChatView onprofile={openProfile} />',
      '{@html x}<ChatView onprofile={openProfile} />',
    ],
    ['S5', FILES.login, 'Проверить сейчас', 'Проверить позже'],
    ['S5', FILES.login, 'await retryNow();', 'await Promise.resolve();'],
    ['S4', FILES.api, 'export const quit', "const leak = () => fetch('/x');\nexport const quit"],
  ];
  let bad = 0;
  for (const [code, rel, from, to] of mutants) {
    const tmp = copyTree(REPO);
    const p = path.join(tmp, rel);
    const src = fs.readFileSync(p, 'utf8');
    const n = src.split(from).length - 1;
    if (n !== 1) {
      console.error(`  ANCHOR ${rel}: «${from}» встречается ${n} раз (нужно ровно 1)`);
      bad++;
      continue;
    }
    fs.writeFileSync(
      p,
      src.replace(from, () => to),
    );
    const hit = check(tmp).violations.some((v) => v.startsWith(`[${code}]`));
    console.log(
      `  ${hit ? 'ok  ' : 'FAIL'} мутант [${code}] ${path.basename(rel)}: «${from.trim()}»`,
    );
    if (!hit) bad++;
    fs.rmSync(tmp, { recursive: true, force: true });
  }
  if (bad) {
    console.error(`[check-link-state] selftest: провалов ${bad}`);
    process.exit(1);
  }
  console.log('[check-link-state] selftest: все мутанты пойманы');
}

if (process.argv[1] === __filename) {
  if (process.argv.includes('--selftest')) selftest();
  else {
    const arg = process.argv.find((a) => a.startsWith('--root='));
    const { violations, checks } = check(arg ? path.resolve(arg.slice(7)) : REPO);
    if (violations.length) {
      console.error('[check-link-state] FAIL\n' + violations.join('\n'));
      process.exit(1);
    }
    console.log(`[check-link-state] PASS (проверено признаков: ${checks})`);
  }
}
