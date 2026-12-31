#!/usr/bin/env node
// [check-avatar-ui] Экраны фото в Trackly и Link (Фаза 55.3; AVA-01, AVA-02, D-01..D-05, UI-SPEC
// §3, §4, §6, §7). Исполняет настоящие компоненты, стор avatars, avatar/api.ts и profileState;
// вложенные компоненты, сервер, ws и поток кадрирования подставные (_component-harness.mjs).
//
//   [E1] «Профиль» открывается из боковой панели (открытая выезжающая закрывается) и из обеих
//        кнопок шапки Сотрудника;
//   [E2] App.svelte следит за связью, пока кто-то вошёл; в «Профиле» есть действия со своим фото;
//   [E3] запрет D-05 прячет действия только со своим фото;
//   [E4] кадрирование и удаление получают id открытой карточки, своё фото - null; «Изменить кадр»
//        открывает правку, а не новое фото;
//   [E5] удаление спрашивает подтверждение, до него запроса нет;
//   [E6] окна кадрирования: файл и кадр доходят до потока, ошибка видна, закрытие спрашивает поток;
//   [E7] переключатель D-05: уходит новое значение, отказ возвращает прежнее, чужая смена видна;
//   [E8] перенос базы предупреждает о папке avatars;
//   [E9] Link: щелчок по учётной записи ведёт в «Профиль», раздел «Профиль» показывает панель.
// Ограничение: вид, фокус и настоящие окна проверяются в приложении.
//
// Usage: node scripts/check-avatar-ui.mjs [--selftest]

import path from 'node:path';
import { installComponents } from './_component-harness.mjs';
import { gateMain, pkgUrl, SRC, srcUrl, UI } from './_rune-harness.mjs';

const TAG = '[check-avatar-ui]';
const LINK = '../../link-ui/src/components/';
const APP = 'App.svelte';
const SIDEBAR = 'features/layout/Sidebar.svelte';
const EMPLOYEE = 'features/layout/EmployeeLayout.svelte';
const PROFILE = 'features/profile/ProfileModal.svelte';
const ACTIONS = 'features/profile/AvatarActions.svelte';
const CROP = 'features/profile/AvatarCropModal.svelte';
const SETTINGS = 'features/profile/AvatarSettings.svelte';
const STORAGE = 'features/settings/StorageSettings.svelte';
const PANEL = `${LINK}ProfilePanel.svelte`;
const LINK_CROP = `${LINK}AvatarCropDialog.svelte`;
const MENU = `${LINK}AccountMenu.svelte`;
const LINK_SETTINGS = `${LINK}SettingsModal.svelte`;
const REAL = [
  APP,
  SIDEBAR,
  EMPLOYEE,
  PROFILE,
  ACTIONS,
  CROP,
  SETTINGS,
  STORAGE,
  PANEL,
  LINK_CROP,
  MENU,
  LINK_SETTINGS,
];
const abs = (rel) => path.join(SRC, rel);

const STUBS = {
  'svelte-spa-router': `export default function Router() {}
  export const link = () => {};`,
  'svelte-spa-router/active': `export default () => {};`,
  './routes': `export const routes = {}; export const employeeRoutes = {};`,
  '$lib/api/adSso': `export const trySilentAdSso = async () => false;`,
  '$lib/stores/sessionAccess': `export const startSessionAccessWatch = () => () => {};`,
  '$lib/platform/systemNotify': `export const appHasFocus = () => true;
  export const showSystemNotification = async () => true;`,
  './features/profile/avatarNotice': `export const startBrowserAvatarNotice = () => () => {};`,
  '@trackly/transport/ws': `const h = globalThis.__h;
  export const connectWs = async () => () => {};
  export const onWsEvent = (f) => { h.ws.add(f); return () => h.ws.delete(f); };
  export const onWsResync = (f) => { h.resync.add(f); return () => h.resync.delete(f); };`,
  '@trackly/transport/client': `export const apiCall = (name, args) => globalThis.__h.api(name, args);`,
  '@trackly/transport/transport.svelte': `export const isTauri = false;`,
  '../chat/chatBadge.svelte': `export const chatUnreadTotal = () => 0;
  export const startChatBadge = () => {};
  export const stopChatBadge = () => {};`,
  '@trackly/requests/chat/unreadStore.svelte': `export const unreadStore = { requestsWithUnread: 0 };
  export const refreshUnread = async () => {};`,
  '../requests/chat/chatNotifications.svelte': `export const startChatRealtime = () => () => {};`,
  '../requests/requestToastPrefs.svelte': `export const requestToastAllowed = async () => true;`,
  '../requests/requestTarget': `export const openRequestTarget = () => {};`,
  '@trackly/requests/requestTarget': `export const requestTargetHref = () => '#/requests';`,
  '@trackly/chat/storage': `export const forgetLocalUser = () => {};`,
  '@trackly/kit/stores/theme.svelte': `export const themeStore = { preference: 'light', resolved: 'light' };
  export const setTheme = () => {};`,
  '@trackly/kit/stores/toast.svelte': `export const pushToast = (kind, text) => { globalThis.__h.toasts.push([kind, text]); };
  export const clearToasts = () => {};`,
  '@trackly/chat/toast.svelte': `export const showChatToast = (kind, text) => { globalThis.__h.toasts.push([kind, text]); };`,
  '@trackly/chat/avatar/flow.svelte': `export const createAvatarFlow = () => ({
    open: false,
    confirmClose: false,
    start: (target) => { globalThis.__h.starts.push(target); },
    dispose() {},
  });`,
  '@trackly/chat/soundPlayer': `export const previewSound = async () => {};`,
  '../lib/linkPrefs': `export const linkPrefs = { subscribeState: () => () => {}, set: async () => {} };`,
  '../lib/linkApi': `export const logout = async () => {}; export const quit = async () => {};`,
};

async function runCases(overrides) {
  const bad = [];
  const same = (code, text, got, want) => {
    const [a, b] = [JSON.stringify(got), JSON.stringify(want)];
    if (a !== b) bad.push(`[${code}] ${text}: ${a} != ${b}`);
  };
  const group = async (code, run) => {
    try {
      await run();
    } catch (e) {
      bad.push(`[${code}] ${e.message}`);
    }
  };

  const H = { ws: new Set(), resync: new Set(), toasts: [], starts: [], api: async () => null };
  globalThis.__h = H;
  const ui = await installComponents({
    real: REAL.map(abs),
    stubs: STUBS,
    overrides,
    roots: [path.resolve(UI, '..', 'link-ui', 'src')],
  });
  const { open, closeAll, seen, one, settle } = ui;
  const { setChatHost } = await import(pkgUrl('chat', 'host.ts'));
  const { setAvatarHost } = await import(pkgUrl('chat', 'avatar/host.ts'));
  const store = await import(pkgUrl('chat', 'stores/avatars.svelte.ts'));
  const { AVATAR_TEXTS: T } = await import(pkgUrl('chat', 'avatar/texts.ts'));
  const { authStore } = await import(srcUrl('lib/stores/auth.svelte.ts'));
  const state = await import(srcUrl('features/profile/profileState.svelte.ts'));
  const nav = await import(srcUrl('features/layout/layout-state.svelte.ts'));

  const send = async (e) => {
    for (const f of [...H.ws]) f(e);
    await settle();
  };
  let canChange = true;
  let deleted = [];
  setAvatarHost({ url: (id, v, kind) => `/a/${id}/${v}/${kind}`, send: async () => null });
  setChatHost({
    userId: () => 7,
    now: () => 0,
    call: async (name, args) => {
      if (name === 'avatar_delete') {
        deleted.push(args);
        return { rejectCode: null, version: null, rev: 100 };
      }
      const items = [5, 7].map((userId) => ({ userId, version: 'v1', rev: 1 }));
      return { items, canChange, heicSupported: true, maxBytes: 2097152 };
    },
  });
  /** У 5 и 7 есть фото; право менять своё задано. */
  const photos = async (allowed) => {
    canChange = allowed;
    deleted = [];
    H.starts.length = 0;
    await store.reloadAvatars();
    await settle();
  };
  const ME = { id: 7, login: 'ivanov', fullName: 'Иванов И.И.', role: 'manager' };
  const signIn = (role) => (authStore.user = { ...ME, role });
  const OPEN = `Профиль: ${ME.fullName}`;

  /** Группа целиком на своём экране; карточки E4 и E5 делят один, поэтому идут через group. */
  const screen = async (code, run) => {
    await group(code, run);
    await closeAll();
  };

  await screen('E1', async () => {
    signIn('manager');
    const side = await open(abs(SIDEBAR));
    await side.click(OPEN);
    const { profileModal } = state;
    same('E1', 'боковая панель', [profileModal.open, state.takeReturnFocus()], [true, null]);
    state.closeProfile();
    nav.sidebarNav.open = true;
    await side.click(OPEN);
    same(
      'E1',
      'выезжающая панель',
      [profileModal.open, nav.sidebarNav.open, state.takeReturnFocus()],
      [true, false, '[aria-controls="app-sidebar"]'],
    );
    state.closeProfile();
    await side.close();

    signIn('employee');
    const head = await open(abs(EMPLOYEE));
    same('E1', 'кнопок профиля в шапке', head.labels().filter((l) => l === OPEN).length, 2);
    for (const n of [0, 1]) {
      await head.click(OPEN, n);
      same('E1', `шапка Сотрудника, кнопка ${n + 1}`, profileModal.open, true);
      state.closeProfile();
    }
    await head.close();
  });

  await screen('E2', async () => {
    authStore.user = null;
    H.api = async () => ({ needs_bootstrap: false, user: null, desktop_lock_enabled: true });
    const app = await open(abs(APP));
    const { serverLink } = state;
    await send({ type: 'ws_lost' });
    same('E2', 'никто не вошёл', serverLink.lost, false);
    signIn('manager');
    await settle();
    await send({ type: 'ws_lost' });
    same('E2', 'обрыв связи', serverLink.lost, true);
    for (const f of [...H.resync]) f();
    same('E2', 'связь вернулась', serverLink.lost, false);
    await send({ type: 'ws_lost' });
    authStore.user = null;
    await settle();
    same('E2', 'после выхода', serverLink.lost, false);
    signIn('manager');
    await settle();
    same('E2', 'закрытый «Профиль»', seen('AvatarActions').length, 0);
    await app.close();
  });

  await screen('E2', async () => {
    signIn('employee');
    await photos(true);
    const profile = await open(abs(PROFILE));
    state.openProfile();
    await settle();
    // AvatarActions внутри настоящий: виден по кнопкам, а своё фото - по запросу кадра.
    await profile.click(T.buttons.editFrame);
    same('E2', 'действия в «Профиле»', H.starts, [{ userId: null, mode: 'edit' }]);
    await photos(false);
    same('E2', 'в «Профиле» действует запрет', profile.labels(), [T.buttons.close]);
    state.closeProfile();
    await profile.close();
  });

  const EDIT = [T.buttons.editFrame, T.buttons.uploadOther, T.buttons.delete];
  const card = (userId, own) =>
    open(abs(ACTIONS), { userId, own, name: 'Петров П.П.', size: 'sm' });
  const panel = () => open(abs(PANEL), { account: { id: 7, name: ME.fullName }, offline: false });

  await screen('E3', async () => {
    signIn('admin');
    for (const [text, make, allowed, want] of [
      ['Trackly: своё, можно', () => card(null, true), true, EDIT],
      ['Trackly: своё, запрет', () => card(null, true), false, []],
      ['Trackly: чужое, запрет', () => card(5, false), false, EDIT],
      ['Link: можно', panel, true, EDIT],
      ['Link: запрет', panel, false, []],
    ]) {
      await photos(allowed);
      const c = await make();
      same('E3', text, c.labels(), want);
      same('E3', `${text}: пояснение`, c.text().includes(T.profile.bannedPresent), want !== EDIT);
      await c.close();
    }
  });

  for (const [text, make, userId, modal, ask] of [
    ['карточка', () => card(5, false), 5, 'Modal', T.confirmDeleteOther],
    ['«Профиль»', () => card(null, true), null, 'Modal', T.confirmDeleteOwn],
    ['Link', panel, null, 'LkConfirm', T.confirmDeleteOwn],
  ]) {
    const asking = () => seen(modal).find((p) => p.title === ask.title)?.open;
    await photos(true);
    const c = await make();
    await group('E4', async () => {
      await c.click(T.buttons.editFrame);
      await c.click(T.buttons.uploadOther);
      const want = ['edit', 'new'].map((mode) => ({ userId, mode }));
      same('E4', `${text}: цель кадрирования`, H.starts, want);
    });
    await group('E5', async () => {
      same('E5', `${text}: вопроса ещё нет`, asking(), false);
      await c.click(T.buttons.delete);
      same('E5', `${text}: вопрос`, [asking(), deleted.length], [true, 0]);
      if (modal === 'LkConfirm')
        await seen(modal)
          .find((p) => p.open)
          .onconfirm();
      // Подпись может совпасть с кнопкой блока: подтверждение стоит последним.
      else await c.click(ask.confirm, c.labels().filter((l) => l === ask.confirm).length - 1);
      await settle();
      same('E4', `${text}: удаляется фото`, deleted, [{ userId }]);
      same('E5', `${text}: вопрос закрыт`, asking(), false);
      const left = [store.avatarVersionOf(5), store.avatarVersionOf(7)];
      same('E4', `${text}: стор`, left, userId === 5 ? [null, 'v1'] : ['v1', null]);
    });
    await c.close();
  }

  for (const [rel, modal] of [
    [CROP, 'Modal'],
    [LINK_CROP, 'LkModal'],
  ])
    await screen('E6', async () => {
      const name = path.basename(rel);
      const log = [];
      const flow = { open: true, mode: 'new', phase: 'ready', canSave: true, confirmClose: true };
      Object.assign(flow, { photo: null, frame: null, error: 'Отказ', notice: 'Подсказка' });
      for (const m of ['pick', 'setFrame', 'requestClose', 'save', 'keep', 'discard'])
        flow[m] = (...args) => log.push([m, ...args]);
      const c = await open(abs(rel), { flow });
      const took = (text, want) => same('E6', `${name}: ${text}`, log.splice(0), want);
      const cropper = one('AvatarCropper');
      same(
        'E6',
        `${name}: ошибка и подсказка`,
        [cropper.error, cropper.notice],
        ['Отказ', 'Подсказка'],
      );
      cropper.onfile('файл', 2);
      took('файл', [['pick', 'файл', 2]]);
      cropper.onframe('кадр');
      took('кадр', [['setFrame', 'кадр']]);
      seen(modal)[0].onClose();
      took('крестик и Esc', [['requestClose']]);
      await c.click(T.buttons.cancel);
      took('«Отмена»', [['requestClose']]);
      await c.click(T.buttons.save);
      took('«Сохранить фото»', [['save']]);
      // Вопрос о несохранённом: у Trackly это второй Modal, у Link - LkConfirm.
      if (modal === 'Modal') {
        seen(modal)[1].onClose();
        await c.click(T.confirmDiscard.confirm);
      } else {
        one('LkConfirm').oncancel();
        one('LkConfirm').onconfirm();
      }
      took('вопрос о закрытии', [['keep'], ['discard']]);
      await c.close();
    });

  await screen('E7', async () => {
    let server = true;
    let refuse = false;
    const sets = [];
    H.api = async (name, args) => {
      if (name === 'settings_get_avatars') return { userChangeAllowed: server };
      sets.push([name, args]);
      if (refuse) throw new Error('отказ');
      return null;
    };
    const c = await open(abs(SETTINGS));
    const box = one('Checkbox');
    same('E7', 'прочитано', [box.checked, box.disabled], [true, false]);
    box.onchange(false);
    await settle();
    same('E7', 'запрос', sets, [['settings_set_avatars', { allowed: false }]]);
    same('E7', 'после сохранения', [box.checked, box.disabled], [false, false]);
    refuse = true;
    H.toasts.length = 0;
    box.onchange(true);
    await settle();
    same('E7', 'после отказа', [box.checked, box.disabled], [false, false]);
    same('E7', 'сообщение об отказе', H.toasts, [['error', T.settings.saveError]]);
    await send({ type: 'avatar_changed' });
    same('E7', 'другое событие не перечитывает', box.checked, false);
    await send({ type: 'avatar_policy_changed' });
    same('E7', 'сменил другой Администратор', box.checked, true);
    server = false;
    for (const f of [...H.resync]) f();
    await settle();
    same('E7', 'после обрыва связи', box.checked, false);
    await c.close();
  });

  await screen('E8', async () => {
    H.api = async () => '/srv/trackly.db';
    const c = await open(abs(STORAGE));
    await c.click('Сменить расположение');
    const warned = /avatars с фото пользователей копируется вместе с базой/.test(c.text());
    same(
      'E8',
      'вопрос о переносе называет папку avatars',
      [one('Modal').open, warned],
      [true, true],
    );
    await c.close();
  });

  await screen('E9', async () => {
    const log = [];
    const on = (name) => () => log.push(name);
    const menu = await open(abs(MENU), {
      userId: 7,
      displayName: ME.fullName,
      server: 'trackly.local',
      connection: 'connected',
      onprofile: on('профиль'),
      onsettings: on('настройки'),
      onabout: on('о программе'),
    });
    await menu.click(`Учётная запись: ${ME.fullName}, в сети`);
    const account = menu.labels().find((l) => l.startsWith(ME.fullName));
    await menu.click(account ?? 'учётная запись в меню');
    same('E9', 'щелчок по учётной записи', log, ['профиль']);
    same('E9', 'меню закрылось', menu.labels().length, 1);
    await menu.close();
  });

  await screen('E9', async () => {
    await photos(true);
    const account = { id: 7, name: ME.fullName };
    const props = { open: true, offline: false, account, onClose() {} };
    const direct = await open(abs(LINK_SETTINGS), { ...props, initialSection: 'profile' });
    const shown = (c) => EDIT.every((l) => c.labels().includes(l));
    same('E9', 'открыто на «Профиле»', shown(direct), true);
    same('E9', 'имя в панели', direct.text().includes(ME.fullName), true);
    await direct.close();
    const last = await open(abs(LINK_SETTINGS), props);
    same('E9', 'без раздела - «Уведомления»', shown(last), false);
    await last.click('Профиль');
    same('E9', 'раздел «Профиль»', shown(last), true);
    await last.close();
    const off = await open(abs(LINK_SETTINGS), {
      ...props,
      offline: true,
      initialSection: 'profile',
    });
    same('E9', 'без связи есть пояснение', off.text().includes(T.profile.offline), true);
    await off.close();
  });

  return bad;
}

const mu = (expect, file, name, from, to) => ({ name, file, from, to, expect });

const MUTANTS = [
  mu('E1', SIDEBAR, 'боковая панель без щелчка', 'onclick={showProfile}', 'onclick={() => {}}'),
  mu('E1', SIDEBAR, 'только из выезжающей панели', '} else openProfile();', '}'),
  mu('E1', SIDEBAR, 'выезжающая панель не закрыта', '      closeNav();\n', ''),
  mu(
    'E1',
    EMPLOYEE,
    'меню Сотрудника без щелчка',
    'onclick={() => openProfile()}',
    'onclick={() => {}}',
  ),
  mu('E1', EMPLOYEE, 'шапка Сотрудника без щелчка', '            openProfile();\n', ''),
  mu('E2', APP, 'связь не отслеживается', 'return untrack(() => watchServerLink());', 'return;'),
  mu(
    'E2',
    PROFILE,
    '«Профиль» без действий',
    '<AvatarActions userId={null} name={user.fullName} own size="md" />',
    '',
  ),
  mu(
    'E3',
    ACTIONS,
    'запрет не действует',
    'own && avatarPolicy.status',
    'false && avatarPolicy.status',
  ),
  mu('E3', ACTIONS, 'запрет на чужое фото', 'own && avatarPolicy.status', 'avatarPolicy.status'),
  mu('E3', PANEL, 'Link: запрет не действует', 'known && avatarPolicy.canChange', 'known'),
  mu(
    'E4',
    ACTIONS,
    'кадрируется своё фото',
    'flow.start({ userId, mode })',
    'flow.start({ userId: null, mode })',
  ),
  mu(
    'E4',
    ACTIONS,
    'удаляется своё фото',
    'await deleteAvatar(userId)',
    'await deleteAvatar(null)',
  ),
  ...[ACTIONS, PANEL].flatMap((file) => {
    const base = path.basename(file);
    return [
      mu(
        'E4',
        file,
        `правка открывает новое фото: ${base}`,
        "onclick={() => start('edit')}",
        "onclick={() => start('new')}",
      ),
      mu(
        'E5',
        file,
        `удаление без вопроса: ${base}`,
        'onclick={() => (confirming = true)}',
        'onclick={() => void confirmDelete()}',
      ),
    ];
  }),
  ...[CROP, LINK_CROP].flatMap((file) => {
    const base = path.basename(file);
    return [
      mu('E6', file, `файл не доходит: ${base}`, 'flow.pick(file, extra)', 'void [file, extra]'),
      mu(
        'E6',
        file,
        `крестик без вопроса: ${base}`,
        '  onClose={() => flow.requestClose()}',
        '  onClose={() => flow.discard()}',
      ),
      mu('E6', file, `ошибка не видна: ${base}`, 'error={flow.error}', 'error={null}'),
    ];
  }),
  mu('E7', SETTINGS, 'уходит обратное значение', '{ allowed: next }', '{ allowed: !next }'),
  mu('E7', SETTINGS, 'отказ не возвращает', 'if (mine === turn) allowed = before;', ''),
  mu(
    'E7',
    SETTINGS,
    'чужая смена не видна',
    "if (e.type === 'avatar_policy_changed') void load();",
    '',
  ),
  mu('E8', STORAGE, 'папка avatars не названа', 'Папка avatars с фото пользователей', 'Папка'),
  mu(
    'E9',
    MENU,
    'учётная запись ведёт в «Настройки»',
    'onclick={doProfile}',
    'onclick={doSettings}',
  ),
  mu('E9', LINK_SETTINGS, 'раздел без панели', '<ProfilePanel {account} {offline} />', ''),
  mu(
    'E9',
    LINK_SETTINGS,
    'начальный раздел не действует',
    'if (open && initialSection) section = initialSection;',
    '',
  ),
];

await gateMain({ tag: TAG, scriptUrl: import.meta.url, mutants: MUTANTS, runCases });
