#!/usr/bin/env node
// [check-link-layout] Структурный гейт каркаса Link (фаза 42, план 16; LNK-10, D-14, D-15, D-20).
//
// Зачем: раскладка окна (логотип, вкладка «Чат», область содержимого, экран чата,
// служебная строка), конфигурация окна и права webview не должны тихо деградировать.
//
// Правила (комментарии вырезаются):
//   [L0] ни одного .svelte в link-ui/src — гейт вакуумный, нарушение;
//   [L1] App.svelte: LkRoot, вкладка «Чат», <main / ChatView, <AboutModal и
//        подписка link-open-about, onabout у AccountMenu; нет StatusLine / LinkLogo / Tabs kit;
//        в файлах каркаса нет --tr-* и компонентов kit; в link-ui нет файлов и упоминаний
//        StatusLine / LinkLogo / formatStatusLine; AboutModal с полями §11.2 и атрибуцией;
//        [L7] formatDiagnostics выдаёт ожидаемый текст (выполняется транспилированным);
//   [L2] tauri.conf.json: размеры 1000x700, минимум 720x500, visible:false, имя и бинарник;
//   [L3] capabilities/main.json: ровно core:default, window-state:default и
//        core:window:allow-set-background-color (фон окна под тему, quick 261126-rbg);
//   [L10] шапка по прототипу «Рубеж 2»: тема, учётная запись, 48px на --lk-side (55.4); кнопка
//        учётной записи без способа входа и сервера, они в меню; пункты меню со значками;
//   [L5] App.svelte не использует screenFor / <AccountMenu / <OfflineBanner (план 44-13);
//   [L8] во ВСЕХ .svelte link-ui/src нет var(--tr-*, компонентов kit, hex/rgba в <style>;
//        ключевые строки служебных экранов из fixtures/screen-texts.json на месте (план 48-29);
//   [L9] фото (фаза 55.3): setAvatarSource(avatarOf) на верхнем уровне App.svelte, startAvatars()
//        один раз, после installLinkChatHost() и с перезапуском по id пользователя; onprofile
//        открывает «Настройки» на разделе «Профиль»; разделы идут «Профиль», «Уведомления»,
//        «Оформление», ветки панели явные; закрытие окна кадрирования - через requestClose;
//   [L6] в link-ui/src есть «Доверять» (кнопки принятия сертификата нет нигде, D-07);
//   [L4] в link-ui/src есть {@html, fetch(, XMLHttpRequest, WebSocket (сети в webview нет, ADR 0002).
// Отсутствие файла — нарушение, не SKIP.
//
// Чего гейт не видит: визуальный результат и поведение WebView2 (проверяется вручную).
//
// Usage:
//   node scripts/check-link-layout.mjs [--root=<копия репозитория>]
//   node scripts/check-link-layout.mjs --selftest

import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import vm from 'node:vm';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const REPO = path.resolve(path.dirname(__filename), '..', '..');

/** Вырезает HTML-, блочные и строчные комментарии (строки с `://` не трогаем). */
export function stripComments(text) {
  return text
    .replace(/<!--[\s\S]*?-->/g, '')
    .replace(/\/\*[\s\S]*?\*\//g, '')
    .replace(/(^|[^:])\/\/[^\n]*/g, '$1');
}

function walk(dir, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) walk(p, out);
    else out.push(p);
  }
  return out;
}

function read(root, rel, violations, code) {
  const p = path.join(root, rel);
  if (!fs.existsSync(p)) {
    violations.push(`[${code}] нет файла ${rel}`);
    return null;
  }
  return fs.readFileSync(p, 'utf8');
}

/** [L7] Транспилирует linkInfo.ts и проверяет formatDiagnostics на образцах (синхронно, vm). */
function checkDiagnostics(root, violations, need) {
  const rel = 'link-ui/src/lib/linkInfo.ts';
  const src = read(root, rel, violations, 'L7');
  if (src === null) return;
  let ts;
  try {
    ts = createRequire(path.join(REPO, 'link-ui', 'package.json'))('typescript');
  } catch {
    violations.push('[L7] не найден typescript в link-ui (pnpm install)');
    return;
  }
  const js = ts.transpileModule(src, {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 },
  }).outputText;
  const mod = { exports: {} };
  try {
    vm.runInNewContext(js, {
      module: mod,
      exports: mod.exports,
      require: () => ({ invoke: async () => null }),
    });
  } catch (e) {
    violations.push(`[L7] linkInfo.ts не выполнился: ${e.message}`);
    return;
  }
  const fd = mod.exports.formatDiagnostics;
  if (typeof fd !== 'function') {
    violations.push('[L7] linkInfo.ts не экспортирует formatDiagnostics');
    return;
  }
  try {
    const info = {
      version: '1.2.3',
      webview: '120.0',
      install_path: '/opt/link',
      computer: 'PC-01',
    };
    const full = fd(info, 'srv.example');
    need(
      full ===
        'Версия: 1.2.3\nWebView2: 120.0\nПапка программы: /opt/link\nСервер: srv.example\nКомпьютер: PC-01',
      `[L7] formatDiagnostics: неожиданный текст «${full}»`,
    );
    const noWv = fd({ ...info, webview: null }, null);
    need(
      !noWv.includes('WebView2') && noWv.includes('Сервер: —'),
      '[L7] formatDiagnostics: без WebView2 строки нет, пустой сервер — тире',
    );
    const none = fd(null, null);
    need(
      none === 'Версия: —\nПапка программы: —\nСервер: —\nКомпьютер: —',
      `[L7] formatDiagnostics(null): «${none}»`,
    );
  } catch (e) {
    violations.push(`[L7] formatDiagnostics бросил исключение: ${e.message}`);
  }
}

/** Возвращает { violations, checks }. */
export function check(root) {
  const violations = [];
  let checks = 0;
  const need = (ok, msg) => {
    checks++;
    if (!ok) violations.push(msg);
  };

  const srcDir = path.join(root, 'link-ui', 'src');
  const files = walk(srcDir);
  const svelte = files.filter((f) => f.endsWith('.svelte'));
  need(svelte.length > 0, '[L0] в link-ui/src нет ни одного .svelte');

  const app = read(root, 'link-ui/src/App.svelte', violations, 'L1');
  if (app !== null) {
    const a = stripComments(app);
    need(/<LkRoot[\s>]/.test(a), '[L1] App.svelte: нет корня LkRoot');
    need(
      /<button[^>]*role="tab"[^>]*aria-label=\{[^}]*Чат, бесед с непрочитанным[\s\S]*?<\/button>/.test(
        a,
      ),
      '[L1] App.svelte: нет вкладки «Чат»',
    );
    need(/<main[\s>]/.test(a), '[L1] App.svelte: нет <main');
    need(/<ChatView[\s/>]/.test(a), '[L1] App.svelte: нет <ChatView (экран чата)');
    need(
      !/<StatusLine[\s/>]|<LinkLogo[\s/>]/.test(a),
      '[L1] App.svelte: служебная строка или LinkLogo вернулись',
    );
    need(!/<Tabs[\s/>]/.test(a), '[L1] App.svelte: Tabs из kit вместо примитивов link-design');
    need(/<AboutModal[\s/>]/.test(a), '[L1] App.svelte: нет <AboutModal');
    need(
      /listen\s*(<[^>]*>)?\s*\(\s*'link-open-about'/.test(a),
      '[L1] App.svelte: нет подписки на событие link-open-about',
    );
    need(/<AccountMenu[\s\S]*?\bonabout=/.test(a), '[L1] App.svelte: AccountMenu без onabout');
    need(/\bscreenFor\s*\(/.test(a), '[L5] App.svelte: экран выбирается не через screenFor');
    need(/<AccountMenu[\s/>]/.test(a), '[L5] App.svelte: нет AccountMenu');
    need(/<OfflineBanner[\s/>]/.test(a), '[L5] App.svelte: нет OfflineBanner');

    // [L10] шапка по прототипу «Рубеж 2» (55.4 D-16..D-19): тема раньше учётной записи, 48px,
    // цвета боковой панели, слово «Link» у знака.
    const head = /<header class="topbar">[\s\S]*?<\/header>/.exec(a)?.[0] ?? '';
    const theme = head.indexOf('<ThemeSwitch');
    need(
      theme !== -1 && theme < head.indexOf('<AccountMenu'),
      '[L10] App.svelte: переключатель темы не перед учётной записью',
    );
    need(/<span class="word">Link<\/span>/.test(head), '[L10] App.svelte: у знака нет «Link»');
    const bar = /\.topbar \{[^}]*\}/.exec(a)?.[0] ?? '';
    need(
      /height: 48px;/.test(bar) && /background: var\(--lk-side\);/.test(bar),
      '[L10] App.svelte: шапка не 48px на --lk-side',
    );
  }

  // [L9] фото: до installLinkChatHost() хостов нет, и стор бросил бы исключение.
  if (app !== null) {
    const a = stripComments(app);
    const bridge = stripComments(
      read(root, 'link-ui/src/lib/notifyBridge.svelte.ts', violations, 'L9') ?? '',
    );
    // Два пробела - верхний уровень <script>: setContext действует только при инициализации.
    need(/\n {2}setAvatarSource\(avatarOf\);/.test(a), '[L9] App.svelte: нет setAvatarSource');
    const host = a.indexOf('installLinkChatHost();');
    const start = a.indexOf('startAvatars()');
    need(
      host !== -1 && start > host && a.split('startAvatars()').length === 2,
      '[L9] App.svelte: startAvatars() не один раз или раньше installLinkChatHost()',
    );
    need(
      /\$effect\(\(\) => \{\s*if \(!inShell \|\| accountId === null\) return;\s*return untrack\(\(\) => \{\s*const stopNotice = startAvatarNotice\(raiseAvatarNotice\);\s*const stopStore = startAvatars\(\);\s*return \(\) => \{\s*stopStore\(\);\s*stopNotice\(\);\s*dismissNotify\(AVATAR_NOTICE_KEY\);\s*\};\s*\}\);\s*\}\);/.test(
        a,
      ),
      '[L9] App.svelte: стор фото или уведомление о своём фото не останавливаются при выходе и смене пользователя, или подписка позже стора',
    );
    need(
      /<AccountMenu(?:(?!\/>)[\s\S])*?onprofile=\{openProfile\}/.test(a) &&
        /async function openProfile\(\) \{[\s\S]*?settingsSection = 'profile';\s*settingsOpen = true;\s*\}/.test(
          a,
        ) &&
        /<SettingsModal[\s\S]*?initialSection=\{settingsSection\}/.test(a),
      '[L9] App.svelte: щелчок по аватарке не открывает «Профиль»',
    );
    need(
      a.includes('<ChatView onprofile={openProfile} />') &&
        a.includes('onOpen={openNotify}') &&
        bridge.includes("if (kind === 'avatar') return 'profile';") &&
        bridge.includes("if (target === 'profile') openProfile();"),
      '[L9] App.svelte: щелчок по уведомлению о своём фото не открывает «Профиль»',
    );
  }
  // Прежний пользователь забыт до обновления экранов: эффект обязан быть $effect.pre.
  if (app !== null)
    need(
      /\$effect\.pre\(\(\) => \{\s*const id = accountId;\s*untrack\(\(\) => \{\s*if \(lastUserId !== null && lastUserId !== id\) \{\s*linkPrefs\.reset\(\);\s*resetUserData\(\);\s*\}\s*lastUserId = id;/.test(
        stripComments(app),
      ),
      '[L9] App.svelte: смена пользователя не сбрасывает его данные из $effect.pre',
    );
  const settings = read(root, 'link-ui/src/components/SettingsModal.svelte', violations, 'L9');
  if (settings !== null) {
    const m = stripComments(settings);
    const nav = /<nav class="sections"[\s\S]*?<\/nav>/.exec(m)?.[0] ?? '';
    const names = [...nav.matchAll(/>([^<>{}]+)<\/button/g)].map((x) => x[1].trim());
    need(
      names.join() === 'Профиль,Уведомления,Оформление',
      `[L9] SettingsModal: разделы «${names.join(', ')}»`,
    );
    const branches = [...m.matchAll(/\{(?:#|:else )if section === '(\w+)'\}/g)].map((x) => x[1]);
    need(
      branches.join() === 'profile,notify,look' && !m.includes('{:else}'),
      `[L9] SettingsModal: ветки панели «${branches.join(', ')}» или есть {:else}`,
    );
  }
  const crop = read(root, 'link-ui/src/components/AvatarCropDialog.svelte', violations, 'L9');
  if (crop !== null)
    need(
      stripComments(crop).includes('onClose={() => flow.requestClose()}'),
      '[L9] AvatarCropDialog: окно закрывается мимо requestClose',
    );

  // Файлы каркаса целиком на --lk-*: ни --tr-*, ни компонентов kit (D-09).
  for (const rel of [
    'link-ui/src/App.svelte',
    'link-ui/src/components/AccountMenu.svelte',
    'link-ui/src/components/OfflineBanner.svelte',
    'link-ui/src/components/AboutModal.svelte',
  ]) {
    const t = read(root, rel, violations, 'L1');
    if (t === null) continue;
    const c = stripComments(t);
    need(!/var\(--tr-/.test(c), `[L1] ${rel}: токены --tr-* в каркасе`);
    need(!/@trackly\/kit\/components\//.test(c), `[L1] ${rel}: компонент kit в каркасе`);
  }

  const menu = read(root, 'link-ui/src/components/AccountMenu.svelte', violations, 'L1');
  if (menu !== null) {
    const m = stripComments(menu);
    need(
      /\/>О программе<\/button\s*>/.test(m) && /\bonabout\b/.test(m),
      '[L1] AccountMenu: нет пункта «О программе» с onabout',
    );
    // D-17: на кнопке аватар, точка связи, имя и стрелка; способ входа и сервер - только в меню.
    const trigger =
      /<button(?:(?!<\/button)[\s\S])*?class="trigger"[\s\S]*?<\/button>/.exec(m)?.[0] ?? '';
    const parts = ['size={28}', 'class="dot"', '<span class="name">{line1}</span>', 'chevron-down'];
    const places = parts.map((p) => trigger.indexOf(p));
    need(
      places.every((at, i) => at > (places[i - 1] ?? -1)),
      '[L10] AccountMenu: на кнопке не «аватар 28, точка связи, имя, стрелка»',
    );
    const label = /const ariaLabel = \$derived\([\s\S]*?\);\n/.exec(m)?.[0] ?? '';
    const face = `${trigger}${label}${/const line1 = [^;]*;/.exec(m)?.[0] ?? ''}`;
    need(
      label !== '' && !/line2|method|server|accountLines/i.test(face),
      '[L10] AccountMenu: способ входа или сервер на кнопке, а не только в меню',
    );
    const list = /<div class="menu" role="menu">[\s\S]*?\n {2}\{\/if\}/.exec(m)?.[0] ?? '';
    need(
      /const line2 = \$derived\(methodWord \? `\$\{methodWord\} · \$\{server\}` : server\);/.test(
        m,
      ) &&
        /\{#snippet accountLines\(\)\}[\s\S]*?\{line1\}[\s\S]*?\{line2\}[\s\S]*?\{\/snippet\}/.test(
          m,
        ) &&
        list.split('{@render accountLines()}').length === 3,
      '[L10] AccountMenu: в меню нет имени, способа входа и сервера',
    );
    // D-18: порядок пунктов и их значки; «Модерация» по праву, «Закрыть Link» только без трея.
    const items = [...list.matchAll(/<Icon name="([\w-]+)" size=\{16\} \/>([^<]+)<\/button/g)];
    need(
      items.map((x) => `${x[1]}:${x[2].trim()}`).join() ===
        'eye:Модерация,gear:Настройки,info:О программе,leave:Выйти из учётной записи,close:Закрыть Link',
      '[L10] AccountMenu: пункты меню, их порядок или значки',
    );
    need(
      /\{#if canModerate\}\s*<button[^>]*doModeration/.test(list) &&
        /\{#if showQuit\}\s*<hr \/>(?:(?!\{\/if\})[\s\S])*Закрыть Link/.test(list) &&
        /class="menu-account" onclick=\{doProfile\}/.test(list),
      '[L10] AccountMenu: условия «Модерации» и «Закрыть Link» или переход в «Профиль»',
    );
    const css = (sel) => new RegExp(`\\n {2}\\.${sel} \\{[^}]*\\}`).exec(m)?.[0] ?? '';
    need(
      /height: 36px;/.test(css('trigger')) &&
        /max-width: 200px;/.test(css('name')) &&
        /text-overflow: ellipsis;/.test(css('name')),
      '[L10] AccountMenu: кнопка не 36px или имя не обрезается на 200px',
    );
  }

  const seg = read(root, 'link-ui/src/components/ThemeSwitch.svelte', violations, 'L10');
  if (seg !== null) {
    const m = stripComments(seg);
    const keys = [...m.matchAll(/key: '(\w+)', icon: '([\w-]+)', label: '([^']+)'/g)];
    need(
      keys.map((k) => `${k[1]}:${k[2]}:${k[3]}`).join() ===
        'system:theme-system:Как в системе,light:sun:Светлая,dark:moon:Тёмная',
      '[L10] ThemeSwitch: не три значка в порядке «система, светлая, тёмная»',
    );
    need(
      /aria-label=\{o\.label\}/.test(m) &&
        /title=\{o\.label\}/.test(m) &&
        /aria-pressed=\{value === o\.key\}/.test(m),
      '[L10] ThemeSwitch: у значка нет названия, подсказки или признака выбора',
    );
    need(
      /onclick=\{\(\) => onpick\(o\.key\)\}/.test(m) &&
        /\n {2}button \{[^}]*width: 32px;\s*height: 30px;/.test(m),
      '[L10] ThemeSwitch: нажатие не меняет тему или кнопка не 32x30',
    );
  }

  const about = read(root, 'link-ui/src/components/AboutModal.svelte', violations, 'L1');
  if (about !== null) {
    const m = stripComments(about);
    for (const need_ of [
      'Скопировать диагностику',
      'Скопировано',
      'Эмодзи: Twemoji (CC-BY 4.0',
      'creativecommons.org/licenses/by/4.0',
      'Папка программы',
      'Компьютер',
      'LkModal',
      'setTimeout(() => (copied = false), 2000)',
    ])
      need(m.includes(need_), `[L1] AboutModal: нет «${need_}»`);
  }

  for (const gone of ['StatusLine', 'LinkLogo']) {
    need(
      !fs.existsSync(path.join(srcDir, 'components', `${gone}.svelte`)),
      `[L1] вернулся файл ${gone}.svelte`,
    );
  }
  for (const f of files.filter((x) => /\.(svelte|ts)$/.test(x))) {
    need(
      !/StatusLine|LinkLogo|formatStatusLine/.test(stripComments(fs.readFileSync(f, 'utf8'))),
      `[L1] ${path.relative(root, f)}: упоминание StatusLine / LinkLogo / formatStatusLine`,
    );
  }

  checkDiagnostics(root, violations, need);

  // [L8] вся link-ui/src на --lk-*, без kit; тексты служебных экранов сохранены.
  for (const f of svelte) {
    const rel = path.relative(root, f);
    const c = stripComments(fs.readFileSync(f, 'utf8'));
    need(!/var\(--tr-/.test(c), `[L8] ${rel}: токены --tr-*`);
    need(!/@trackly\/kit\/components\//.test(c), `[L8] ${rel}: компонент kit`);
    const style = [...c.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map((m) => m[1]).join('\n');
    need(
      !/#[0-9a-fA-F]{3,8}\b|rgba?\(/.test(style),
      `[L8] ${rel}: hex или rgba в <style> (только var(--lk-*))`,
    );
  }
  const textsRel = 'link-ui/scripts/fixtures/screen-texts.json';
  const textsRaw = read(root, textsRel, violations, 'L8');
  if (textsRaw !== null) {
    const norm = (s) => s.replace(/\s+/g, ' ').trim();
    try {
      const fx = JSON.parse(textsRaw);
      let n = 0;
      for (const [name, strings] of Object.entries(fx)) {
        if (name.startsWith('_')) continue;
        const src = read(root, `link-ui/src/components/${name}`, violations, 'L8');
        if (src === null) continue;
        const body = norm(stripComments(src));
        for (const s of strings) {
          n++;
          need(body.includes(norm(s)), `[L8] ${name}: нет строки «${s}»`);
        }
      }
      need(n >= 40, `[L8] фикстура screen-texts.json почти пуста (${n} строк)`);
    } catch {
      violations.push('[L8] screen-texts.json не разобрался как JSON');
    }
  }

  const confText = read(root, 'crates/link-app/tauri.conf.json', violations, 'L2');
  if (confText !== null) {
    try {
      const conf = JSON.parse(confText);
      const w = conf.app?.windows?.[0] ?? {};
      need(w.width === 1000 && w.height === 700, '[L2] размер окна не 1000x700');
      need(w.minWidth === 720 && w.minHeight === 500, '[L2] минимум окна не 720x500');
      need(w.visible === false, '[L2] окно должно создаваться visible:false (window-state)');
      // фон окна ставит только стор темы (не на macOS): backgroundColor в конфиге
      // перекрашивает шапку окна macOS при системном цвете заголовка
      need(
        w.backgroundColor === undefined,
        '[L2] backgroundColor в конфиге окна ломает шапку на macOS (фон ставит стор темы)',
      );
      need(conf.productName === 'Trackly Link', '[L2] productName не «Trackly Link»');
      need(conf.mainBinaryName === 'trackly-link', '[L2] mainBinaryName не trackly-link');
    } catch {
      violations.push('[L2] tauri.conf.json не разобрался как JSON');
    }
  }

  const capText = read(root, 'crates/link-app/capabilities/main.json', violations, 'L3');
  if (capText !== null) {
    try {
      const perms = JSON.parse(capText).permissions ?? [];
      const ok =
        perms.length === 3 &&
        perms.includes('core:default') &&
        perms.includes('window-state:default') &&
        perms.includes('core:window:allow-set-background-color');
      need(
        ok,
        `[L3] capabilities: ожидалось ровно core:default + window-state:default + core:window:allow-set-background-color, есть ${JSON.stringify(perms)}`,
      );
    } catch {
      violations.push('[L3] capabilities/main.json не разобрался как JSON');
    }
  }

  for (const f of svelte) {
    checks++;
    if (stripComments(fs.readFileSync(f, 'utf8')).includes('Доверять'))
      violations.push(
        `[L6] ${path.relative(root, f)}: «Доверять» (принятие сертификата запрещено)`,
      );
  }

  for (const f of files.filter((x) => /\.(svelte|ts)$/.test(x))) {
    const t = stripComments(fs.readFileSync(f, 'utf8'));
    const rel = path.relative(root, f);
    for (const re of [/\{@html/, /\bfetch\s*\(/, /XMLHttpRequest/, /\bWebSocket\b/]) {
      checks++;
      if (re.test(t)) violations.push(`[L4] ${rel}: запрещённая конструкция ${re.source}`);
    }
  }
  return { violations, checks };
}

function copyTree(root) {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'link-layout-'));
  for (const rel of [
    'link-ui/src',
    'link-ui/scripts/fixtures/screen-texts.json',
    'crates/link-app/tauri.conf.json',
    'crates/link-app/capabilities/main.json',
  ]) {
    const from = path.join(root, rel);
    const to = path.join(tmp, rel);
    fs.mkdirSync(path.dirname(to), { recursive: true });
    fs.cpSync(from, to, { recursive: true });
  }
  return tmp;
}

function selftest() {
  const mutants = [
    ['L1', 'link-ui/src/App.svelte', 'Чат, бесед с непрочитанным', 'Беседы, непрочитано'],
    ['L1', 'link-ui/src/App.svelte', '<ChatView onprofile={openProfile} />', '<div></div>'],
    [
      'L1',
      'link-ui/src/App.svelte',
      '<LkRoot dir={$linkPrefs.direction}',
      '<div data-dir={$linkPrefs.direction}',
    ],
    [
      'L1',
      'link-ui/src/App.svelte',
      '<main class="content">',
      '<main class="content"><StatusLine />',
    ],
    [
      'L1',
      'link-ui/src/App.svelte',
      "import AccountMenu from './components/AccountMenu.svelte';",
      "import AccountMenu from './components/AccountMenu.svelte';\n  import Tabs from '@trackly/kit/components/Tabs.svelte';",
    ],
    ['L1', 'link-ui/src/App.svelte', "'link-open-about'", "'link-open-abou'"],
    ['L1', 'link-ui/src/App.svelte', '<AboutModal open', '<div data-open'],
    ['L1', 'link-ui/src/App.svelte', 'onabout={() => (aboutOpen = true)}', ''],
    [
      'L1',
      'link-ui/src/App.svelte',
      'border-bottom-color: var(--lk-accent-on-side);',
      'border-bottom-color: var(--tr-accent);',
    ],
    [
      'L1',
      'link-ui/src/components/AccountMenu.svelte',
      '/>О программе</button',
      '/>Сведения</button',
    ],
    ['L1', 'link-ui/src/components/AboutModal.svelte', 'Эмодзи: Twemoji', 'Эмодзи: Emoji'],
    ['L1', 'link-ui/src/components/AboutModal.svelte', "'Скопировано'", "'Готово'"],
    [
      'L1',
      'link-ui/src/lib/linkInfo.ts',
      'export function formatDiagnostics',
      'export function formatStatusLine',
    ],
    [
      'L7',
      'link-ui/src/lib/linkInfo.ts',
      '`Сервер: ${orDash(server)}`',
      '`Адрес: ${orDash(server)}`',
    ],
    ['L7', 'link-ui/src/lib/linkInfo.ts', 'if (info?.webview)', 'if (true)'],
    ['L7', 'link-ui/src/lib/linkInfo.ts', "return v && v.trim() ? v : '—'", "return v ?? ''"],
    ['L5', 'link-ui/src/App.svelte', 'screenFor(st)', 'String(st)'],
    [
      'L10',
      'link-ui/src/App.svelte',
      '        <ThemeSwitch value={themeStore.preference} onpick={pickTheme} />\n',
      '',
    ],
    ['L10', 'link-ui/src/App.svelte', '    height: 48px;\n    min-width: 0;', '    height: 56px;'],
    ['L10', 'link-ui/src/App.svelte', '<span class="word">Link</span>', ''],
    ['L10', 'link-ui/src/components/ThemeSwitch.svelte', "icon: 'moon'", "icon: 'sun'"],
    ['L10', 'link-ui/src/components/ThemeSwitch.svelte', "'Светлая'", "'Светлая тема'"],
    [
      'L10',
      'link-ui/src/components/AccountMenu.svelte',
      '{#if showQuit}\n        <hr />',
      '{#if showQuit}',
    ],
    ['L10', 'link-ui/src/components/ThemeSwitch.svelte', 'aria-label={o.label}', ''],
    // Учётная запись раньше темы (D-17).
    [
      'L10',
      'link-ui/src/App.svelte',
      '      <header class="topbar">\n',
      '      <header class="topbar">\n<AccountMenu />',
    ],
    ['L10', 'link-ui/src/components/ThemeSwitch.svelte', 'title={o.label}', ''],
    ['L10', 'link-ui/src/components/ThemeSwitch.svelte', 'onpick(o.key)', 'onpick(value)'],
    ['L10', 'link-ui/src/components/ThemeSwitch.svelte', 'width: 32px;', 'width: 44px;'],
    [
      'L10',
      'link-ui/src/components/AccountMenu.svelte',
      '<span class="name">{line1}</span>',
      '<span class="name">{line1}</span><span>{line2}</span>',
    ],
    [
      'L10',
      'link-ui/src/components/AccountMenu.svelte',
      '<span class="name">{line1}</span>',
      '<span class="name">{line1}</span><span>{methodWord}</span>',
    ],
    [
      'L10',
      'link-ui/src/components/AccountMenu.svelte',
      '? `Учётная запись: ${displayName}, ',
      '? `Учётная запись: ${displayName}, ${server}, ',
    ],
    [
      'L10',
      'link-ui/src/components/AccountMenu.svelte',
      "displayName ?? 'Ожидание сервера'",
      'displayName ?? server',
    ],
    [
      'L10',
      'link-ui/src/components/AccountMenu.svelte',
      'methodWord ? `${methodWord} · ${server}` : server',
      'server',
    ],
    ['L10', 'link-ui/src/components/AccountMenu.svelte', 'size={28}', 'size={24}'],
    [
      'L10',
      'link-ui/src/components/AccountMenu.svelte',
      '<Icon name="chevron-down" size={16} />',
      '',
    ],
    ['L10', 'link-ui/src/components/AccountMenu.svelte', '<Icon name="gear" size={16} />', ''],
    ['L10', 'link-ui/src/components/AccountMenu.svelte', '{#if canModerate}', '{#if true}'],
    ['L10', 'link-ui/src/components/AccountMenu.svelte', '{#if showQuit}', '{#if true}'],
    [
      'L10',
      'link-ui/src/components/AccountMenu.svelte',
      'class="menu-account" onclick={doProfile}',
      'class="menu-account"',
    ],
    ['L10', 'link-ui/src/components/AccountMenu.svelte', 'height: 36px;', 'height: 44px;'],
    ['L10', 'link-ui/src/components/AccountMenu.svelte', 'max-width: 200px;', ''],
    ['L5', 'link-ui/src/App.svelte', '<AccountMenu', '<div'],
    ['L5', 'link-ui/src/App.svelte', '<OfflineBanner />', ''],
    [
      'L9',
      'link-ui/src/App.svelte',
      '      installLinkChatHost();\n',
      '      startAvatars();\n      installLinkChatHost();\n',
    ],
    [
      'L9',
      'link-ui/src/App.svelte',
      '  setAvatarSource(avatarOf);\n',
      '  onMount(() => setAvatarSource(avatarOf));\n',
    ],
    ['L9', 'link-ui/src/App.svelte', '!inShell || accountId === null', '!inShell'],
    ['L9', 'link-ui/src/App.svelte', '          onprofile={openProfile}\n', ''],
    ['L9', 'link-ui/src/App.svelte', 'onOpen={openNotify}', 'onOpen={() => {}}'],
    [
      'L9',
      'link-ui/src/lib/notifyBridge.svelte.ts',
      "  if (kind === 'avatar') return 'profile';\n",
      '',
    ],
    [
      'L9',
      'link-ui/src/App.svelte',
      '      const stopNotice = startAvatarNotice(raiseAvatarNotice);\n      const stopStore = startAvatars();\n',
      '      const stopStore = startAvatars();\n      const stopNotice = startAvatarNotice(raiseAvatarNotice);\n',
    ],
    ['L9', 'link-ui/src/App.svelte', '        dismissNotify(AVATAR_NOTICE_KEY);\n', ''],
    ['L9', 'link-ui/src/App.svelte', '  $effect.pre(() => {', '  $effect(() => {'],
    ['L9', 'link-ui/src/App.svelte', '        resetUserData();\n', ''],
    ['L9', 'link-ui/src/App.svelte', '    initialSection={settingsSection}\n', ''],
    ['L9', 'link-ui/src/components/SettingsModal.svelte', '>Профиль</button', '>Фото</button'],
    [
      'L9',
      'link-ui/src/components/SettingsModal.svelte',
      "{:else if section === 'look'}",
      '{:else}',
    ],
    [
      'L9',
      'link-ui/src/components/AvatarCropDialog.svelte',
      'onClose={() => flow.requestClose()}',
      'onClose={() => flow.dispose()}',
    ],
    ['L6', 'link-ui/src/App.svelte', '<ChatView onprofile={openProfile} />', 'Доверять'],
    ['L2', 'crates/link-app/tauri.conf.json', '"minWidth": 720', '"minWidth": 400'],
    ['L2', 'crates/link-app/tauri.conf.json', '"visible": false', '"visible": true'],
    [
      'L2',
      'crates/link-app/tauri.conf.json',
      '"visible": false',
      '"backgroundColor": "#eef1f6", "visible": false',
    ],
    ['L3', 'crates/link-app/capabilities/main.json', '"window-state:default"', '"shell:default"'],
    [
      'L3',
      'crates/link-app/capabilities/main.json',
      ', "core:window:allow-set-background-color"',
      '',
    ],
    [
      'L3',
      'crates/link-app/capabilities/main.json',
      '"core:default",',
      '"core:default","fs:default",',
    ],
    ['L8', 'link-ui/src/components/SetupScreen.svelte', 'Подключение к Trackly', 'Подключение'],
    [
      'L8',
      'link-ui/src/components/LoginScreen.svelte',
      'Вход отозван администратором',
      'Вход отозван',
    ],
    [
      'L8',
      'link-ui/src/components/ConnectingScreen.svelte',
      'Подключение к серверу…',
      'Подключаемся…',
    ],
    ['L8', 'link-ui/src/components/PinMismatchScreen.svelte', 'Скопировать сведения', 'Копировать'],
    ['L8', 'link-ui/src/components/ResetEnrollmentModal.svelte', '>Отмена<', '>Назад<'],
    [
      'L8',
      'link-ui/src/components/AdminPinBlock.svelte',
      '>Для администратора</p>',
      '>Служебное</p>',
    ],
    [
      'L8',
      'link-ui/src/components/AdminPinBlock.svelte',
      'color: var(--lk-text-2);\n  }\n\n  .value {',
      'color: var(--tr-text-secondary);\n  }\n\n  .value {',
    ],
    [
      'L8',
      'link-ui/src/components/SetupScreen.svelte',
      "import Field from './Field.svelte';",
      "import Field from './Field.svelte';\n  import Input from '@trackly/kit/components/Input.svelte';",
    ],
    ['L8', 'link-ui/src/components/Field.svelte', 'color: var(--lk-text-3);', 'color: #888888;'],
    [
      'L8',
      'link-ui/src/components/ServiceCard.svelte',
      'background: var(--lk-surface);',
      'background: rgba(0, 0, 0, 0.5);',
    ],
    [
      'L4',
      'link-ui/src/App.svelte',
      '<ChatView onprofile={openProfile} />',
      '{@html x}<ChatView onprofile={openProfile} />',
    ],
  ];
  const base = check(REPO);
  if (base.violations.length) {
    console.error(
      '[check-link-layout] selftest: чистое дерево уже красное:\n' + base.violations.join('\n'),
    );
    process.exit(1);
  }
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
    const { violations } = check(tmp);
    const hit = violations.some((v) => v.startsWith(`[${code}]`));
    console.log(`  ${hit ? 'ok  ' : 'FAIL'} мутант [${code}] ${rel}: «${from}»`);
    if (!hit) bad++;
    fs.rmSync(tmp, { recursive: true, force: true });
  }
  // [L0]: пустой src
  const tmp0 = copyTree(REPO);
  for (const f of walk(path.join(tmp0, 'link-ui', 'src'))) if (f.endsWith('.svelte')) fs.rmSync(f);
  const l0 = check(tmp0).violations.some((v) => v.startsWith('[L0]'));
  console.log(`  ${l0 ? 'ok  ' : 'FAIL'} мутант [L0] без .svelte`);
  if (!l0) bad++;
  fs.rmSync(tmp0, { recursive: true, force: true });
  if (bad) {
    console.error(`[check-link-layout] selftest: провалов ${bad}`);
    process.exit(1);
  }
  console.log('[check-link-layout] selftest: все мутанты пойманы');
}

if (process.argv[1] === __filename) {
  if (process.argv.includes('--selftest')) selftest();
  else {
    const arg = process.argv.find((a) => a.startsWith('--root='));
    const { violations, checks } = check(arg ? path.resolve(arg.slice(7)) : REPO);
    if (violations.length) {
      console.error('[check-link-layout] FAIL\n' + violations.join('\n'));
      process.exit(1);
    }
    console.log(`[check-link-layout] PASS (проверено признаков: ${checks})`);
  }
}
