#!/usr/bin/env node
// [check-avatar-bridge] Гейт фото вне острова чата (Фаза 55.3, план 13; DSN-06, D-16).
//
// Avatar и AvatarCropper читают --lk-*, а вне .lk-root их задаёт только класс .lk-bridge.
// Пропущенная строка моста не ломает сборку: цвет или отступ молча пропадает.
//   [B1] каждый --lk-*, который читают эти компоненты и вложенные в них, задан мостом; список
//        вложенных полон; исключения (UNUSED) названы по файлам и действительно не используются;
//   [B2] в мосте один селектор, справа только существующие --tr-*, main.ts его подключает;
//   [B3] App.svelte: setAvatarSource на верхнем уровне скрипта, startAvatars - только пока кто-то
//        вошёл, ProfileModal стоит в корне;
//   [B4] features/profile не берёт LkRoot (красит фон, тянется на всю высоту), LkModal и LkConfirm
//        (другой стек Esc);
//   [B5] карточка пользователя: блок фото только при правке, действия получают id её пользователя;
//   [B6] лента чата (она же переписка заявки): аватарка одна, у начала группы и только у автора с
//        учётной записью; «Пользователь удалён» - по отсутствию id, а не имени (Фаза 56, D-28). Как это
//        нарисовано, исполняет check-chat-menu [Q2];
//   [B7] список «Пользователей» показывает фото своей строки; переключатель D-05 стоит на
//        странице настроек.
// Ограничение: сверяются исходники, цвета на экране гейт не видит.
//
// Usage: node scripts/check-avatar-bridge.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { gateMain, SRC } from './_rune-harness.mjs';
import { stripComments } from './_strip.mjs';

const TAG = '[check-avatar-bridge]';
const DS = '../../packages/link-design/src';
const BRIDGE = 'features/profile/lkBridge.scss';
const APP = 'App.svelte';
const MAIN = 'main.ts';
const TOKENS = '../../packages/design/src/styles/_tokens.scss';
const USER_AVATAR = 'features/profile/UserAvatar.svelte';
const CROPPER = `${DS}/AvatarCropper.svelte`;
const USER_FORM = 'features/users/UserFormModal.svelte';
const MESSAGE = '../../packages/chat/src/components/MessageGroup.svelte';
const AUTHOR = '../../packages/chat/src/policies/author.ts';
const USER_ROW = 'features/users/UserListRow.svelte';
const SETTINGS = 'pages/SettingsPage.svelte';
const PROFILE = [
  USER_AVATAR,
  'features/profile/AvatarActions.svelte',
  'features/profile/AvatarCropModal.svelte',
  'features/profile/ProfileModal.svelte',
];

/** Файл ДС -> токены неиспользуемых в Trackly вариантов. */
const READERS = {
  // Комната и кружок присутствия: UserAvatar показывает только человека без кружка.
  Avatar: [
    '--lk-avatar-radius',
    '--lk-presence-online',
    '--lk-presence-away',
    '--lk-presence-offline',
  ],
  AvatarCropper: [],
  // variant="danger".
  LkButton: ['--lk-danger', '--lk-on-danger'],
  // tone="warning".
  LkCallout: ['--lk-warning-soft', '--lk-warning-text'],
  LkSpinner: [],
  Icon: [],
};
/** Переменные самих компонентов: задаются в их разметке. */
const INTERNAL = /^--lk-(av|sp)-/;
const AVATAR_COLORS = 8;

function read(rel, overrides) {
  const abs = path.join(SRC, rel);
  let src = fs.readFileSync(abs, 'utf8');
  for (const [from, to] of overrides[abs] ?? []) {
    const n = src.split(from).length - 1;
    if (n !== 1) throw new Error(`якорь мутации встречается ${n} раз в ${rel}: ${from}`);
    src = src.replace(from, () => to);
  }
  return stripComments(src);
}

function tokensRead(src) {
  const out = new Set();
  for (const [name] of src.matchAll(/--lk-[a-z0-9-]+/g)) {
    // `--lk-avatar-${idx}`: цвет инициалов по номеру.
    if (name === '--lk-avatar-')
      for (let i = 1; i <= AVATAR_COLORS; i++) out.add(`--lk-avatar-${i}`);
    else if (!INTERNAL.test(name)) out.add(name);
  }
  return out;
}

async function runCases(overrides) {
  const bad = [];
  const expect = (code, cond, text) => {
    if (!cond) bad.push(`[${code}] ${text}`);
  };

  const bridge = read(BRIDGE, overrides);
  const defined = new Map(
    [...bridge.matchAll(/(--[\w-]+)\s*:\s*([^;]+);/g)].map((m) => [m[1], m[2].trim()]),
  );

  let seen = 0;
  for (const [name, unused] of Object.entries(READERS)) {
    const src = read(`${DS}/${name}.svelte`, overrides);
    for (const token of tokensRead(src)) {
      seen++;
      if (!unused.includes(token))
        expect('B1', defined.has(token), `${name} читает ${token}, мост его не задаёт`);
    }
    for (const [, child] of src.matchAll(/from '\.\/(\w+)\.svelte'/g))
      expect('B1', child in READERS, `${name} вкладывает ${child}, гейт его не читает`);
  }
  expect('B1', seen >= 40, `найдено чтений ${seen} (< 40) - вакуум`);
  const sources = [CROPPER, ...PROFILE].map((rel) => [rel, read(rel, overrides)]);
  for (const [rel, src] of sources) {
    const file = path.basename(rel);
    expect('B1', !/<LkButton\b[^>]*variant="danger"/.test(src), `${file}: LkButton danger`);
    expect('B1', !/<LkCallout\b[^>]*tone="warning"/.test(src), `${file}: LkCallout warning`);
  }
  const avatar = /<Avatar\b[\s\S]*?\/>/.exec(read(USER_AVATAR, overrides))?.[0] ?? '';
  expect(
    'B1',
    avatar.includes('presence={false}') && !/\bkind\b/.test(avatar),
    'UserAvatar: кружок или комната, их токенов в мосте нет',
  );

  const selectors = [...bridge.matchAll(/([^{};]+)\{/g)].map((m) => m[1].trim());
  expect('B2', selectors.join() === '.lk-bridge', `селекторы моста: ${selectors.join(', ')}`);
  const known = new Set(
    [...read(TOKENS, overrides).matchAll(/(--tr-[\w-]+)\s*:/g)].map((m) => m[1]),
  );
  for (const [token, value] of defined) {
    const source = /^var\((--tr-[\w-]+)\)$/.exec(value)?.[1];
    expect('B2', source && known.has(source), `${token}: «${value}» не токен Trackly`);
  }
  expect(
    'B2',
    read(MAIN, overrides).includes("import './features/profile/lkBridge.scss';"),
    'main.ts не подключает мост',
  );

  const app = read(APP, overrides);
  // Два пробела - верхний уровень <script>: setContext действует только при инициализации.
  expect('B3', /\n {2}setAvatarSource\(avatarOf\);/.test(app), 'нет setAvatarSource(avatarOf)');
  expect(
    'B3',
    app.includes('const signedIn = $derived(authStore.user !== null);') &&
      /\$effect\(\(\) => \{\s*if \(!signedIn\) return;\s*return untrack\(\(\) => startAvatars\(\)\);\s*\}\);/.test(
        app,
      ) &&
      app.split('startAvatars()').length === 2,
    'startAvatars запускается не по signedIn',
  );
  expect('B3', /\n<ProfileModal \/>/.test(app), 'ProfileModal не в корне приложения');

  for (const [rel, src] of sources.slice(1))
    expect('B4', !/\bLk(Root|Modal|Confirm)\b/.test(src), `${path.basename(rel)}: оболочка Link`);

  const form = read(USER_FORM, overrides);
  const photo =
    /\{#if mode === 'edit' && user\}\s*<div class="photo">([\s\S]*?)\{\/if\}/.exec(form)?.[1] ?? '';
  const actions = /<AvatarActions\b[^>]*>/.exec(photo)?.[0] ?? '';
  expect(
    'B5',
    actions !== '' && form.split('<AvatarActions').length === 2,
    'фото не под условием правки',
  );
  expect('B5', actions.includes('userId={user.id}'), 'действия не с id открытой карточки');
  expect('B5', actions.includes('own={isSelf}'), 'не различаются своя и чужая карточка');

  const message = read(MESSAGE, overrides);
  const shown = /\{#if ([^}]+)\}\s*<AvatarButton\b/.exec(message)?.[1] ?? '';
  expect(
    'B6',
    message.split('<AvatarButton').length === 2,
    'аватарка автора не одна в MessageGroup.svelte',
  );
  expect(
    'B6',
    shown === 'i === 0 && !group.continued && group.authorUserId !== null',
    `аватарка при условии «${shown}»`,
  );
  expect(
    'B6',
    read(AUTHOR, overrides).includes('return m.authorUserId === null ? DELETED_AUTHOR_TEXT :'),
    'удалённый автор определяется не по id',
  );

  const rowAvatar = /<UserAvatar\b[^>]*>/.exec(read(USER_ROW, overrides))?.[0] ?? '';
  expect('B7', rowAvatar.includes('userId={user.id}'), 'список: фото не своей строки');
  expect('B7', /<AvatarSettings \/>/.test(read(SETTINGS, overrides)), 'нет переключателя D-05');
  return bad;
}

const line = (from) => ({ name: `мост без «${from}»`, file: BRIDGE, from, to: '', expect: 'B1' });

const MUTANTS = [
  line('  --lk-bg: var(--tr-surface);\n'),
  line('  --lk-avatar-7: var(--tr-avatar-7);\n'),
  line('  --lk-crop-ring-outer: var(--tr-crop-ring-outer);\n'),
  line('  --lk-danger-soft: var(--tr-danger-soft);\n'),
  {
    name: 'новый токен в AvatarCropper',
    file: CROPPER,
    from: 'gap: var(--lk-space-3);\n    container-type',
    to: 'gap: var(--lk-space-8);\n    container-type',
    expect: 'B1',
  },
  {
    name: 'кружок в UserAvatar',
    file: USER_AVATAR,
    from: ' presence={false}',
    to: '',
    expect: 'B1',
  },
  {
    name: 'несуществующий токен Trackly',
    file: BRIDGE,
    from: 'var(--tr-surface-sunken)',
    to: 'var(--tr-sunken)',
    expect: 'B2',
  },
  {
    name: 'значение вместо токена',
    file: BRIDGE,
    from: 'var(--tr-crop-dim)',
    to: 'rgba(0, 0, 0, 0.55)',
    expect: 'B2',
  },
  { name: 'мост на :root', file: BRIDGE, from: '.lk-bridge {', to: ':root {', expect: 'B2' },
  {
    name: 'мост не подключён',
    file: MAIN,
    from: "import './features/profile/lkBridge.scss';\n",
    to: '',
    expect: 'B2',
  },
  {
    name: 'источник не задан',
    file: APP,
    from: '  setAvatarSource(avatarOf);\n',
    to: '',
    expect: 'B3',
  },
  {
    name: 'источник внутри onMount',
    file: APP,
    from: '  setAvatarSource(avatarOf);\n',
    to: '  onMount(() => {\n    setAvatarSource(avatarOf);\n  });\n',
    expect: 'B3',
  },
  {
    name: 'стор без вошедшего пользователя',
    file: APP,
    from: 'if (!signedIn) return;\n    return untrack(() => startAvatars());',
    to: 'return untrack(() => startAvatars());',
    expect: 'B3',
  },
  {
    name: 'окно в LkRoot',
    file: 'features/profile/ProfileModal.svelte',
    from: "  import UserAvatar from './UserAvatar.svelte';\n",
    to: "  import UserAvatar from './UserAvatar.svelte';\n  import LkRoot from '@trackly/link-design/LkRoot.svelte';\n",
    expect: 'B4',
  },
  {
    name: 'карточка меняет своё фото',
    file: USER_FORM,
    from: '<AvatarActions userId={user.id}',
    to: '<AvatarActions userId={null}',
    expect: 'B5',
  },
  {
    name: 'фото при создании пользователя',
    file: USER_FORM,
    from: '{#if mode === \'edit\' && user}\n      <div class="photo">',
    to: '{#if user}\n      <div class="photo">',
    expect: 'B5',
  },
  {
    name: 'аватарка у удалённого автора',
    file: MESSAGE,
    from: '!group.continued && group.authorUserId !== null}',
    to: '!group.continued}',
    expect: 'B6',
  },
  {
    name: 'удалённый автор по имени',
    file: AUTHOR,
    from: 'return m.authorUserId === null ?',
    to: 'return m.authorFullName === null ?',
    expect: 'B6',
  },
  {
    name: 'список без id строки',
    file: USER_ROW,
    from: '<UserAvatar userId={user.id}',
    to: '<UserAvatar userId={null}',
    expect: 'B7',
  },
  {
    name: 'переключатель убран со страницы',
    file: SETTINGS,
    from: '<AvatarSettings />',
    to: '',
    expect: 'B7',
  },
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
