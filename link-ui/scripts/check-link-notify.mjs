#!/usr/bin/env node
// [check-link-notify] Статический гейт окна уведомления Link (фаза 51, план 20).
//
// Зачем: svelte-check и vite build не видят, что окно уведомления осталось без доступа к
// серверу, что в мосте нет таймеров (скрытая страница их троттлит) и что запасной нативный
// звук подключён. Комментарии вырезаются перед проверкой.
//
// Правила:
//   [N1] notify.html существует и подключён в vite.config.ts как вход сборки;
//   [N2] в link-ui/src/notify нет link_api, fetch(, {@html, innerHTML;
//   [N3] notifyBridge.svelte.ts не содержит setInterval и setTimeout;
//   [N4] capabilities/notify.json: разрешения ровно ["core:default"];
//   [N5] tauri.conf.json: у окна main additionalBrowserArgs содержит autoplay-policy;
//   [N6] ChatView.svelte запускает startNotifyBridge(;
//   [N7] notifyBridge содержит setNativeFallback(playSoundNative) (запасной звук подключён);
//   [N8] NotifyApp вызывает notifyReady( после подписки listen( (рукопожатие R-CR-01: Rust не
//        шлёт события и не показывает окно, пока страница не подписалась);
//   [N9] NotifyStack рисует полосу «Ещё N» кнопкой только под {#if onMore}; без обработчика —
//        подпись (U-WR-12: в тостах окна Link и браузера кнопка ничего не делала);
//   [N11] NotifyApp делает прозрачным фон острова (:global(body .lk-root) { background: transparent }):
//        иначе вокруг карточки на Windows тёмный прямоугольник (живой UAT 51, раунд 2);
//   [N10] фокус Link от Rust (U-WR-06): main.rs на WindowEvent::Focused зовёт emit_main_focus,
//        имя события FOCUS_EVENT в runtime.rs совпадает с подпиской notifyBridge, DOM-события
//        берут nativeFocus ?? readFocus() (Rust главнее, DOM — запасной путь).
//   [N12] фото в окне уведомления (фаза 55.3): мост шлёт версии только авторов показанных карточек и
//        повторяет при смене; NotifyApp строит адреса тем же url, проверяет ключ и 32 hex, стор
//        фото не подключает;
//   [N13] источник заявок startRequestNotify( запускается в ChatView или мосте ровно раз; цель щелчка у
//        тоста, окна и системного уведомления одна: clickTarget, а App зовёт openNotify.
// Отсутствие файла — нарушение, не SKIP.
//
// Usage:
//   node scripts/check-link-notify.mjs [--root=<копия>]
//   node scripts/check-link-notify.mjs --selftest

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
  html: 'link-ui/notify.html',
  vite: 'link-ui/vite.config.ts',
  notifyDir: 'link-ui/src/notify',
  app: 'link-ui/src/notify/NotifyApp.svelte',
  bridge: 'link-ui/src/lib/notifyBridge.svelte.ts',
  capability: 'crates/link-app/capabilities/notify.json',
  conf: 'crates/link-app/tauri.conf.json',
  chatView: 'link-ui/src/components/ChatView.svelte',
  linkApp: 'link-ui/src/App.svelte',
  stack: 'packages/chat/src/components/NotifyStack.svelte',
  runtime: 'crates/link-app/src/runtime.rs',
  main: 'crates/link-app/src/main.rs',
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

  // N1
  const html = read(FILES.html, 'N1');
  const vite = read(FILES.vite, 'N1');
  if (html !== null && vite !== null) {
    const v = stripComments(vite);
    need(
      /notify\s*:[^\n]*notify\.html/.test(v),
      '[N1] notify.html не подключён входом в vite.config.ts',
    );
    need(
      /\/src\/notify\/main\.ts/.test(html),
      '[N1] notify.html не подключает /src/notify/main.ts',
    );
  }

  // N2
  const dir = path.join(root, FILES.notifyDir);
  if (!fs.existsSync(dir)) violations.push(`[N2] нет каталога ${FILES.notifyDir}`);
  else {
    const walk = (d) =>
      fs.readdirSync(d, { withFileTypes: true }).flatMap((e) => {
        const p = path.join(d, e.name);
        return e.isDirectory() ? walk(p) : [p];
      });
    for (const f of walk(dir)) {
      if (!/\.(svelte|ts)$/.test(f)) continue;
      const t = stripComments(fs.readFileSync(f, 'utf8'));
      for (const re of [/link_api/, /\bfetch\s*\(/, /\{@html/, /innerHTML/]) {
        need(!re.test(t), `[N2] ${path.relative(root, f)}: запрещённая конструкция ${re.source}`);
      }
      need(
        !/stores\/avatars/.test(t),
        `[N12] ${path.relative(root, f)}: окно уведомления берёт стор фото`,
      );
    }
  }
  const app = read(FILES.app, 'N2');
  if (app !== null) {
    const a = stripComments(app);
    const iListen = a.search(/\blisten\s*(<[^>]*>)?\s*\(\s*'link-notify-state'/);
    const iReady = a.search(/\bnotifyReady\s*\(/);
    need(
      iListen >= 0 && iReady > iListen,
      "[N8] NotifyApp не вызывает notifyReady( после listen('link-notify-state')",
    );
    need(
      /:global\(body \.lk-root\)\s*\{\s*background:\s*transparent;/.test(app),
      '[N11] NotifyApp не делает фон острова прозрачным (тёмный прямоугольник вокруг карточки)',
    );
  }

  // N12
  if (app !== null) {
    const a = stripComments(app);
    // Два пробела - верхний уровень <script>: setContext действует только при инициализации.
    need(
      /\n {2}setAvatarSource\(\(id\) => photos\.get\(id\) \?\? null\);/.test(a) &&
        /linkAvatarHost\.url\(id, version, 'small'\)/.test(a) &&
        /linkAvatarHost\.url\(id, version, 'large'\)/.test(a),
      '[N12] NotifyApp: нет источника фото с адресами из avatarHost',
    );
    need(
      a.includes('avatars: photoVersions(o.avatars),') &&
        a.includes('Number.isSafeInteger(Number(id))') &&
        a.includes('/^[a-f0-9]{32}$/.test(version)'),
      '[N12] NotifyApp: версии фото из события не проверяются',
    );
  }

  // N3, N7
  const bridgeRaw = read(FILES.bridge, 'N3');
  if (bridgeRaw !== null) {
    const b = stripComments(bridgeRaw);
    need(!/\bsetInterval\b/.test(b), '[N3] notifyBridge содержит setInterval');
    need(!/\bsetTimeout\b/.test(b), '[N3] notifyBridge содержит setTimeout');
    need(
      /setNativeFallback\(\s*playSoundNative\s*\)/.test(b),
      '[N7] notifyBridge не подключает setNativeFallback(playSoundNative)',
    );
    need(
      b.split('photoVersions(v.visible)').length === 3 &&
        !/photoVersions\((?!v\.visible\)|items: readonly)/.test(b) &&
        /\n {8}avatars,\n/.test(b),
      '[N12] notifyBridge: версии фото не только показанных карточек или не посылаются',
    );
    need(
      /\$effect\(\(\) => \{\s*const v = popupView;[\s\S]{0,200}if \(now !== sentPhotos\) showPopup\(v\);/.test(
        b,
      ),
      '[N12] notifyBridge: новая версия фото не доходит до показанной карточки',
    );
  }

  // N4
  const capRaw = read(FILES.capability, 'N4');
  if (capRaw !== null) {
    try {
      const cap = JSON.parse(capRaw);
      const perms = cap.permissions;
      need(
        Array.isArray(perms) && perms.length === 1 && perms[0] === 'core:default',
        '[N4] capabilities/notify.json: разрешения должны быть ровно ["core:default"]',
      );
    } catch {
      violations.push('[N4] capabilities/notify.json не разобрался как JSON');
    }
  }

  // N5
  const confRaw = read(FILES.conf, 'N5');
  if (confRaw !== null) {
    try {
      const conf = JSON.parse(confRaw);
      const wins = conf?.app?.windows ?? [];
      const main = wins.find((w) => w.label === 'main');
      need(
        !!main && /autoplay-policy/.test(main.additionalBrowserArgs ?? ''),
        '[N5] tauri.conf.json: у окна main нет autoplay-policy в additionalBrowserArgs',
      );
    } catch {
      violations.push('[N5] tauri.conf.json не разобрался как JSON');
    }
  }

  // N6
  const cv = read(FILES.chatView, 'N6');
  if (cv !== null) {
    need(
      /startNotifyBridge\s*\(/.test(stripComments(cv)),
      '[N6] ChatView не запускает startNotifyBridge(',
    );
  }

  // N13
  const root13 = read(FILES.linkApp, 'N13');
  if (cv !== null && bridgeRaw !== null && root13 !== null) {
    const b = stripComments(bridgeRaw);
    const starts = (stripComments(cv) + b).split('startRequestNotify(').length - 1;
    need(starts === 1, `[N13] startRequestNotify запускается ${starts} раз (нужно ровно 1)`);
    need(
      /<NotifyToastHost\s[^>]*onOpen=\{openNotify\}/.test(stripComments(root13)) &&
        b.includes('openItem = open;') &&
        b.includes('openTarget(clickTarget(item));') &&
        b.includes('systemKeys.set(item.key, clickTarget(item));') &&
        b.split('clickTarget(').length === 4,
      '[N13] цель щелчка у тоста, окна и системного уведомления не одна',
    );
  }

  // N9
  const st = read(FILES.stack, 'N9');
  if (st !== null) {
    const t = stripComments(st);
    const iIf = t.search(/\{#if onMore\}/);
    const iBtn = t.search(/<button[^>]*class="more"/);
    const iElse = t.indexOf('{:else}', iIf);
    need(
      iIf >= 0 && iBtn > iIf && (iElse < 0 || iBtn < iElse),
      '[N9] NotifyStack: кнопка «Ещё N» не под {#if onMore}',
    );
  }

  // N10
  const rt = read(FILES.runtime, 'N10');
  const mn = read(FILES.main, 'N10');
  if (rt !== null && mn !== null && bridgeRaw !== null) {
    const ev = stripComments(rt).match(/pub const FOCUS_EVENT: &str = "([^"]+)";/);
    const b = stripComments(bridgeRaw);
    const bv = b.match(/const FOCUS_EVENT = '([^']+)';/);
    need(
      !!ev && !!bv && ev[1] === bv[1] && /subscribe\(FOCUS_EVENT,/.test(b),
      '[N10] notifyBridge не подписан на FOCUS_EVENT из runtime.rs (имена расходятся)',
    );
    need(
      /WindowEvent::Focused\(focused\)[\s\S]{0,200}emit_main_focus\(/.test(stripComments(mn)),
      '[N10] main.rs не шлёт фокус главного окна (WindowEvent::Focused -> emit_main_focus)',
    );
    need(
      /onFocusState\(nativeFocus \?\? readFocus\(\)\)/.test(b),
      '[N10] DOM-события фокуса не уступают фокусу от Rust',
    );
  }
  return { violations, checks };
}

function copyTree(root) {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'link-notify-'));
  for (const rel of [
    FILES.html,
    FILES.vite,
    FILES.notifyDir,
    FILES.bridge,
    FILES.capability,
    FILES.conf,
    FILES.chatView,
    FILES.linkApp,
    FILES.stack,
    FILES.runtime,
    FILES.main,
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
      '[check-link-notify] selftest: чистое дерево красное:\n' + base.violations.join('\n'),
    );
    process.exit(1);
  }
  const mutants = [
    // [код, файл, что заменить, на что]; якорь обязан быть уникальным
    [
      'N1',
      FILES.vite,
      "notify: fileURLToPath(new URL('./notify.html'",
      "notifyX: fileURLToPath(new URL('./notify.html'",
    ],
    ['N2', FILES.app, '<div class="field">', '{@html x}<div class="field">'],
    ['N2', FILES.app, '<div class="field">', '<div class="field" data-x={fetch("/a")}>'],
    [
      'N3',
      FILES.bridge,
      'const SYSTEM_KEYS_MAX = 50;',
      'const SYSTEM_KEYS_MAX = 50;\nsetInterval(() => {}, 1);',
    ],
    [
      'N3',
      FILES.bridge,
      'const SYSTEM_KEYS_MAX = 50;',
      'const SYSTEM_KEYS_MAX = 50;\nsetTimeout(() => {}, 1);',
    ],
    ['N4', FILES.capability, '"core:default"', '"core:default", "core:window:default"'],
    ['N5', FILES.conf, '--autoplay-policy=no-user-gesture-required', '--no-autoplay'],
    ['N6', FILES.chatView, 'stopBridge = startNotifyBridge(', 'stopBridge = noop('],
    ['N13', FILES.bridge, 'offs.push(startRequestNotify({', 'offs.push(noop({'],
    [
      'N13',
      FILES.chatView,
      '    void connectWs()',
      '    startRequestNotify({ open: openedRequest });\n    void connectWs()',
    ],
    ['N13', FILES.linkApp, 'onOpen={openNotify}', "onOpen={() => showTab('chat')}"],
    [
      'N13',
      FILES.bridge,
      'systemKeys.set(item.key, clickTarget(item));',
      'systemKeys.set(item.key, item.convId);',
    ],
    ['N7', FILES.bridge, 'setNativeFallback(playSoundNative);', 'void 0;'],
    ['N8', FILES.app, 'const initial = await notifyReady();', 'const initial = null;'],
    [
      'N11',
      FILES.app,
      ':global(body .lk-root) {\n    background: transparent;',
      ':global(body .lk-root) {\n    background: var(--lk-bg);',
    ],
    ['N12', FILES.app, '  setAvatarSource((id)', '  void ((id)'],
    ['N12', FILES.app, 'avatars: photoVersions(o.avatars),', 'avatars: o.avatars ?? {},'],
    ['N12', FILES.app, '/^[a-f0-9]{32}$/', '/./'],
    [
      'N12',
      FILES.app,
      "import { linkAvatarHost } from '../lib/avatarHost';",
      "import { linkAvatarHost } from '../lib/avatarHost';\n  import '@trackly/chat/stores/avatars.svelte';",
    ],
    ['N12', FILES.bridge, '        avatars,\n', ''],
    [
      'N12',
      FILES.bridge,
      'const avatars = photoVersions(v.visible);',
      'const avatars = photoVersions(getNotifyStack());',
    ],
    ['N12', FILES.bridge, 'if (now !== sentPhotos) showPopup(v);', 'void now;'],
    ['N9', FILES.stack, '    {#if onMore}\n', '    {#if true}\n'],
    [
      'N10',
      FILES.runtime,
      'pub const FOCUS_EVENT: &str = "link-window-focus";',
      'pub const FOCUS_EVENT: &str = "x";',
    ],
    [
      'N10',
      FILES.main,
      'link_app::runtime::emit_main_focus(window.app_handle(), *focused);',
      'let _ = focused;',
    ],
    ['N10', FILES.bridge, 'onFocusState(nativeFocus ?? readFocus())', 'onFocusState(readFocus())'],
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
      fs.rmSync(tmp, { recursive: true, force: true });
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
    console.error(`[check-link-notify] selftest: провалов ${bad}`);
    process.exit(1);
  }
  console.log('[check-link-notify] selftest: все мутанты пойманы');
}

if (process.argv[1] === __filename) {
  if (process.argv.includes('--selftest')) selftest();
  else {
    const arg = process.argv.find((a) => a.startsWith('--root='));
    const { violations, checks } = check(arg ? path.resolve(arg.slice(7)) : REPO);
    if (violations.length) {
      console.error('[check-link-notify] FAIL\n' + violations.join('\n'));
      process.exit(1);
    }
    console.log(`[check-link-notify] PASS (проверено признаков: ${checks})`);
  }
}
