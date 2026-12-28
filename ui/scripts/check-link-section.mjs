#!/usr/bin/env node
// [check-link-section] Гейт раздела «Link» в Trackly (фаза 44, план 18; D-05, D-12).
//
// Что рушится молча (svelte-check/eslint/build зелёные): пункт «Link» показан не
// админу, маршрут /link попал в карту сотрудника, нативный <select> вместо Dropdown,
// Modal внутри ячейки таблицы (наследует white-space/text-align td), литеральные цвета.
//
// Правила (по тексту без комментариев):
//   [S1] sidebar-config: запись '/link' с roles ['admin'], стоит ПОСЛЕ '/users' и ДО
//        ближайшего разделителя;
//   [S2] '/link' есть в routes и НЕТ в employeeRoutes;
//   [S3] в ui/src/features/link нет нативного <select и импорта Select.svelte;
//        InviteModal использует Dropdown с variant="select";
//   [S4] <Modal нет в LoginsTab/InvitesTab и нет внутри незакрытых <td / <TableRow;
//        подтверждение отзыва входа и попап кода рендерятся в LinkPage;
//   [S6] UserFormModal: секция «Отозвать входы Link» + вызов users_revoke_link/userRevoke,
//        без вложенного <Modal (подтверждение только инлайн);
//   [S7] ComputersTab: принимает и вызывает onBan, без Modal и <select; LinkPage держит
//        Modal «Запретить компьютер» и вызывает devicesBan;
//   [S7b] InvitesTab: used_by_device_id (usedByDeviceId) и кнопка «Запретить компьютер»;
//   [S8] удаление сборки: кнопка только открывает окно, buildsDelete зовёт один confirmDeleteBuild
//        из его подтверждения; BuildsTab: принимает/вызывает onAssign и onDownload; TestMembers: два Dropdown
//        variant="combobox"; ComputersTab: onPin и оба действия закрепления (D-24);
//   [S5] нет литеральных цветов (#hex, rgb(, hsl() в разметке и <style>.
// --selftest: мутанты РЕАЛЬНЫХ файлов обязаны краснеть, чистые — зеленеть.
//
// Usage: node scripts/check-link-section.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { stripComments } from './_strip.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const UI_ROOT = path.resolve(__dirname, '..');
const TAG = '[check-link-section]';
const SIDEBAR = 'src/features/layout/sidebar-config.ts';
const ROUTES = 'src/routes.ts';
const LINK_DIR = 'src/features/link';
const LINK_FILES = [
  'LinkPage.svelte',
  'LoginsTab.svelte',
  'InvitesTab.svelte',
  'ComputersTab.svelte',
  'InviteModal.svelte',
  'BuildsTab.svelte',
  'TestMembers.svelte',
  'UploadBuildModal.svelte',
  'AssignBuildModal.svelte',
  'linkApi.ts',
  'computersView.ts',
].map((f) => `${LINK_DIR}/${f}`);
const USER_FORM = 'src/features/users/UserFormModal.svelte';
const TAB_FILES = new Set([
  `${LINK_DIR}/LoginsTab.svelte`,
  `${LINK_DIR}/InvitesTab.svelte`,
  `${LINK_DIR}/ComputersTab.svelte`,
  `${LINK_DIR}/BuildsTab.svelte`,
  `${LINK_DIR}/TestMembers.svelte`,
]);

function balanced(src, openIdx, open, close) {
  let depth = 0;
  for (let i = openIdx; i < src.length; i++) {
    if (src[i] === open) depth++;
    else if (src[i] === close && --depth === 0) return src.slice(openIdx + 1, i);
  }
  return null;
}

function objectBody(code, name) {
  const m = new RegExp(`\\bconst\\s+${name}\\b\\s*(?::[^=]*)?=\\s*\\{`).exec(code);
  return m ? balanced(code, m.index + m[0].length - 1, '{', '}') : null;
}

/** @param {Map<string,string>} files путь (от ui/) -> исходник */
export function scan(files) {
  const v = [];
  const get = (p) => files.get(p);

  // S1
  const sb = get(SIDEBAR);
  if (sb === undefined) v.push(`[S1] нет ${SIDEBAR}`);
  else {
    const code = stripComments(sb);
    const lines = code.split('\n').filter((l) => /\bkind:\s*'(item|divider)'/.test(l));
    const iUsers = lines.findIndex((l) => /route:\s*'\/users'/.test(l));
    const iLink = lines.findIndex((l) => /route:\s*'\/link'/.test(l));
    if (iLink < 0) v.push("[S1] нет пункта сайдбара '/link'");
    else {
      if (!/roles:\s*\['admin'\]/.test(lines[iLink]))
        v.push("[S1] пункт '/link' виден не только администратору");
      if (iUsers < 0 || iLink !== iUsers + 1)
        v.push("[S1] пункт '/link' должен стоять сразу после '/users'");
    }
  }

  // S2
  const rt = get(ROUTES);
  if (rt === undefined) v.push(`[S2] нет ${ROUTES}`);
  else {
    const code = stripComments(rt);
    const admin = objectBody(code, 'routes');
    const emp = objectBody(code, 'employeeRoutes');
    if (admin === null || emp === null) v.push('[S2] не найден routes/employeeRoutes');
    else {
      if (!/['"]\/link['"]\s*:\s*LinkPage\b/.test(admin))
        v.push("[S2] '/link' → LinkPage нет в routes");
      if (/\/link\b/.test(emp)) v.push("[S2] '/link' попал в employeeRoutes");
    }
  }

  // S3-S5 по файлам раздела
  let seenFiles = 0;
  for (const p of LINK_FILES) {
    const raw = get(p);
    if (raw === undefined) {
      v.push(`[S3] нет файла ${p}`);
      continue;
    }
    seenFiles++;
    const code = stripComments(raw);
    if (/<select\b/i.test(code) || /Select\.svelte/.test(code))
      v.push(`[S3] ${p}: нативный <select> или Select.svelte`);
    if (/#[0-9a-fA-F]{3,8}\b(?![\w-])/.test(code.replace(/&#\d+;/g, '')) && /<style/.test(code))
      v.push(`[S5] ${p}: hex-цвет`);
    if (/\b(?:rgba?|hsla?)\s*\(/.test(code)) v.push(`[S5] ${p}: rgb/hsl-литерал`);
    if (p.endsWith('.svelte')) {
      const modals = [...code.matchAll(/<Modal\b/g)];
      if (modals.length > 0 && TAB_FILES.has(p))
        v.push(`[S4] ${p}: <Modal во вкладке — рендерить в LinkPage`);
      for (const m of modals) {
        const before = code.slice(0, m.index);
        const open = (before.match(/<(?:td|TableRow)\b/g) ?? []).length;
        const close = (before.match(/<\/(?:td|TableRow)>/g) ?? []).length;
        if (open > close) v.push(`[S4] ${p}: <Modal внутри <td/<TableRow`);
      }
    }
  }
  if (seenFiles === 0) v.push('[S3] ни одного файла раздела — вакуумный проход запрещён');
  const im = get(`${LINK_DIR}/InviteModal.svelte`);
  if (im !== undefined) {
    const code = stripComments(im);
    if (!/<Dropdown\b[^>]*variant="select"/.test(code))
      v.push('[S3] InviteModal: срок действия не на Dropdown variant="select"');
  }
  const lp = get(`${LINK_DIR}/LinkPage.svelte`);
  if (lp !== undefined && !/<Modal\b|<InviteModal\b/.test(stripComments(lp)))
    v.push('[S4] LinkPage: нет Modal/InviteModal на уровне страницы');

  // S7
  const ct = get(`${LINK_DIR}/ComputersTab.svelte`);
  if (ct !== undefined) {
    const code = stripComments(ct);
    if (!/\bonBan\s*:\s*\(/.test(code) || !/\bonBan\(/.test(code))
      v.push('[S7] ComputersTab: не принимает/не вызывает колбэк onBan');
    if (/\bModal\b/.test(code)) v.push('[S7] ComputersTab: Modal во вкладке — только в LinkPage');
    if (/<select\b/i.test(code)) v.push('[S7] ComputersTab: нативный <select');
    if (!/<ActionMenu\b/.test(code)) v.push('[S7] ComputersTab: нет меню действий ActionMenu');
  }
  if (lp !== undefined) {
    const code = stripComments(lp);
    if (!/title="Запретить компьютер\?"/.test(code))
      v.push('[S7] LinkPage: нет Modal «Запретить компьютер»');
    if (!/\bdevicesBan\(/.test(code)) v.push('[S7] LinkPage: нет вызова devicesBan');
    for (const t of [
      'Удалить компьютер?',
      'Удалить устаревшие записи?',
      'Обновить отстающие компьютеры?',
    ])
      if (!code.includes(`title="${t}"`)) v.push(`[S7] LinkPage: нет Modal «${t}»`);
    for (const fn of ['devicesDelete', 'devicesUpdateLagging', 'devicesUpdateNow', 'devicesHide'])
      if (!new RegExp(`\\b${fn}\\(`).test(code)) v.push(`[S7] LinkPage: нет вызова ${fn}`);
    // Два пути удаления (одна запись и устаревшие) — оба обязаны дойти до devicesDelete.
    if ((code.match(/\bdevicesDelete\(/g) ?? []).length < 2)
      v.push(
        '[S7] LinkPage: devicesDelete должен вызываться из confirmDelete и confirmDeleteStale',
      );
  }
  const it = get(`${LINK_DIR}/InvitesTab.svelte`);
  if (it !== undefined) {
    const code = stripComments(it);
    if (!/usedByDeviceId/.test(code) || !/Запретить компьютер/.test(code))
      v.push('[S7b] InvitesTab: нет usedByDeviceId/кнопки «Запретить компьютер»');
  }

  // S8 (фаза 45-15)
  const bt = get(`${LINK_DIR}/BuildsTab.svelte`);
  if (bt !== undefined) {
    const code = stripComments(bt);
    for (const cb of ['onAssign', 'onDownload', 'onDelete']) {
      if (!new RegExp(`\\b${cb}\\s*:\\s*\\(`).test(code) || !new RegExp(`\\b${cb}\\(`).test(code))
        v.push(`[S8] BuildsTab: не принимает/не вызывает колбэк ${cb}`);
    }
  }
  if (bt !== undefined && !/disabled=\{b\.isStable \|\| b\.isTest\}/.test(stripComments(bt)))
    v.push('[S8] BuildsTab: удаление назначенной каналу сборки не заблокировано');
  // Удаление сборки: кнопка только открывает окно, а запрос уходит из его подтверждения.
  if (lp !== undefined) {
    const code = stripComments(lp);
    const at = code.indexOf('async function confirmDeleteBuild()');
    const body = at < 0 ? null : balanced(code, code.indexOf('{', at), '{', '}');
    const win =
      [...code.matchAll(/<Modal\b[\s\S]*?<\/Modal>/g)]
        .map((m) => m[0])
        .find((m) => m.includes('title="Удалить сборку?"')) ?? '';
    const asks =
      /<BuildsTab\b[\s\S]*?onDelete=\{\(build\) => \(deleteBuildTarget = build\)\}/.test(code) &&
      (code.match(/\bbuildsDelete\b/g) ?? []).length === 1 &&
      /\bbuildsDelete\(/.test(body ?? '') &&
      (code.match(/\bconfirmDeleteBuild\b/g) ?? []).length === 2 &&
      /open=\{deleteBuildTarget !== null\}/.test(win) &&
      /onclick=\{confirmDeleteBuild\}/.test(win);
    if (!asks) v.push('[S8] LinkPage: сборка удаляется без подтверждения');
  }
  for (const p of LINK_FILES)
    if (
      p !== `${LINK_DIR}/LinkPage.svelte` &&
      p !== `${LINK_DIR}/linkApi.ts` &&
      /\bbuildsDelete\b/.test(stripComments(get(p) ?? ''))
    )
      v.push(`[S8] ${p}: сборка удаляется без подтверждения (buildsDelete вне LinkPage)`);
  const tm = get(`${LINK_DIR}/TestMembers.svelte`);
  if (tm !== undefined) {
    const n = (stripComments(tm).match(/<Dropdown\b[^>]*variant="combobox"/g) ?? []).length;
    if (n !== 2) v.push(`[S8] TestMembers: ожидалось 2 Dropdown variant="combobox", найдено ${n}`);
  }
  if (ct !== undefined) {
    const code = stripComments(ct);
    if (
      !/\bonPin\?\.\([^)]*true\)/.test(code) ||
      !/\bonPin\?\.\([^)]*false\)/.test(code) ||
      !/\bmenuModel\(/.test(code)
    )
      v.push('[S8] ComputersTab: нет вызова onPin или использования menuModel');
  }
  // Тексты действий закрепления (D-24) живут в computersView.ts (план 45.1-11).
  const cv = get(`${LINK_DIR}/computersView.ts`);
  if (cv !== undefined) {
    const code = stripComments(cv);
    if (!/Закрепить за стабильным/.test(code) || !/Снять закрепление/.test(code))
      v.push('[S8] computersView: нет действий «Закрепить за стабильным»/«Снять закрепление»');
  }

  // S9 (фаза 45-16): модалки сборок на уровне LinkPage, порядок вкладок, без нативного select
  const lp9 = get(`${LINK_DIR}/LinkPage.svelte`);
  if (lp9 !== undefined) {
    const code = stripComments(lp9);
    if (!/<UploadBuildModal\b/.test(code) || !/<AssignBuildModal\b/.test(code))
      v.push('[S9] LinkPage: нет <UploadBuildModal/<AssignBuildModal на уровне страницы');
    const iC = code.indexOf("key: 'computers'");
    const iB = code.indexOf("key: 'builds'");
    const iI = code.indexOf("key: 'codes'");
    if (!(iC >= 0 && iB > iC && iI > iB))
      v.push('[S9] LinkPage: порядок вкладок должен быть Компьютеры < Сборки < Коды приглашения');
  }
  const bt9 = get(`${LINK_DIR}/BuildsTab.svelte`);
  if (bt9 !== undefined && /UploadBuildModal|AssignBuildModal/.test(stripComments(bt9)))
    v.push('[S9] BuildsTab: импортирует модалку сборки (рендерить в LinkPage)');

  // S6
  const uf = get(USER_FORM);
  if (uf === undefined) v.push(`[S6] нет ${USER_FORM}`);
  else {
    const code = stripComments(uf);
    if (!/Отозвать входы Link/.test(code))
      v.push('[S6] UserFormModal: нет кнопки «Отозвать входы Link»');
    if (!/users_revoke_link|userRevoke\b/.test(code))
      v.push('[S6] UserFormModal: нет вызова users_revoke_link');
    if ((code.match(/<Modal\b/g) ?? []).length > 1)
      v.push('[S6] UserFormModal: вложенный <Modal (подтверждение только инлайн)');
  }
  return v;
}

function loadReal() {
  const m = new Map();
  for (const p of [SIDEBAR, ROUTES, USER_FORM, ...LINK_FILES]) {
    const abs = path.join(UI_ROOT, p);
    if (fs.existsSync(abs)) m.set(p, fs.readFileSync(abs, 'utf8'));
  }
  return m;
}

function mutate(files, p, from, to, label) {
  const src = files.get(p);
  const n = src === undefined ? 0 : src.split(from).length - 1;
  if (n !== 1) {
    console.error(`${TAG} SELFTEST FAIL - якорь «${label}» встречается ${n} раз, нужен ровно 1`);
    process.exit(1);
  }
  const out = new Map(files);
  out.set(
    p,
    src.replace(from, () => to),
  );
  return out;
}

function selftest() {
  const real = loadReal();
  const clean = scan(real);
  if (clean.length) {
    console.error(`${TAG} SELFTEST FAIL - чистое состояние красное:\n${clean.join('\n')}`);
    process.exit(1);
  }
  console.log(`${TAG} чистое состояние: PASS`);
  const LINK_ITEM = "{ kind: 'item', route: '/link', label: 'Link', phase: 44, roles: ['admin'] }";
  const mutants = [
    [
      'пункт Link виден всем',
      mutate(
        real,
        SIDEBAR,
        LINK_ITEM,
        "{ kind: 'item', route: '/link', label: 'Link' }",
        'sb-roles',
      ),
      /\[S1\].*не только администратору/,
    ],
    [
      'пункт Link удалён',
      mutate(real, SIDEBAR, `  ${LINK_ITEM},\n`, '', 'sb-rm'),
      /\[S1\] нет пункта/,
    ],
    [
      'пункт Link в строчном комментарии',
      mutate(real, SIDEBAR, `  ${LINK_ITEM},`, `  // ${LINK_ITEM},`, 'sb-comment'),
      /\[S1\] нет пункта/,
    ],
    [
      '/link в employeeRoutes',
      mutate(
        real,
        ROUTES,
        "  '/devices': EmployeeDevicesPage,\n",
        "  '/devices': EmployeeDevicesPage,\n  '/link': LinkPage,\n",
        'emp-link',
      ),
      /\[S2\].*employeeRoutes/,
    ],
    [
      '/link убран из routes',
      mutate(real, ROUTES, "  '/link': LinkPage,\n", '', 'routes-rm'),
      /\[S2\].*нет в routes/,
    ],
    [
      'нативный select в InviteModal',
      mutate(
        real,
        `${LINK_DIR}/InviteModal.svelte`,
        '<Dropdown',
        '<select></select><Dropdown',
        'native-select',
      ),
      /\[S3\].*нативный/,
    ],
    [
      'Modal во вкладке «Входы»',
      mutate(
        real,
        `${LINK_DIR}/LoginsTab.svelte`,
        '<script lang="ts">',
        '<Modal open={false} title="x" onClose={() => {}} />\n<script lang="ts">',
        'modal-tab',
      ),
      /\[S4\].*во вкладке/,
    ],
    [
      'hex-цвет в стиле',
      mutate(
        real,
        `${LINK_DIR}/LinkPage.svelte`,
        '<style lang="scss">',
        '<style lang="scss">\n  .zz { color: #ff0000; }',
        'hex',
      ),
      /\[S5\].*hex/,
    ],
    [
      'UserFormModal без отзыва входов',
      mutate(real, USER_FORM, 'userRevoke', 'userRevokeX', 'uf-revoke'),
      /\[S6\].*users_revoke_link/,
    ],
    [
      'вложенный Modal в UserFormModal',
      mutate(
        real,
        USER_FORM,
        '{#snippet footer()}',
        '<Modal open={false} title="x" onClose={() => {}} />\n  {#snippet footer()}',
        'uf-modal',
      ),
      /\[S6\].*вложенный/,
    ],
    [
      'LinkPage без devicesBan',
      mutate(
        real,
        `${LINK_DIR}/LinkPage.svelte`,
        'await linkApi.devicesBan(',
        'await linkApi.devicesBanX(',
        'lp-ban',
      ),
      /\[S7\].*devicesBan/,
    ],
    [
      'LinkPage без devicesDelete в confirmDelete',
      mutate(
        real,
        `${LINK_DIR}/LinkPage.svelte`,
        'await linkApi.devicesDelete([deviceId]);',
        'await Promise.resolve([deviceId]);',
        'lp-del',
      ),
      /\[S7\].*devicesDelete/,
    ],
    [
      'LinkPage без модалки отстающих',
      mutate(
        real,
        `${LINK_DIR}/LinkPage.svelte`,
        'title="Обновить отстающие компьютеры?"',
        'title="x"',
        'lp-lag',
      ),
      /\[S7\].*Обновить отстающие/,
    ],
    [
      'ComputersTab без onBan',
      mutate(real, `${LINK_DIR}/ComputersTab.svelte`, 'onBan: (', 'onBanX: (', 'ct-onban'),
      /\[S7\].*onBan/,
    ],
    [
      'Modal в ComputersTab',
      mutate(
        real,
        `${LINK_DIR}/ComputersTab.svelte`,
        '<script lang="ts">',
        '<Modal open={false} title="x" onClose={() => {}} />\n<script lang="ts">',
        'ct-modal',
      ),
      /\[S7\].*Modal/,
    ],
    [
      'Modal в ComputersTab краснит и S4',
      mutate(
        real,
        `${LINK_DIR}/ComputersTab.svelte`,
        '<script lang="ts">',
        '<Modal open={false} title="x" onClose={() => {}} />\n<script lang="ts">',
        'ct-modal4',
      ),
      /\[S4\].*во вкладке/,
    ],
    [
      'нативный select в ComputersTab',
      mutate(
        real,
        `${LINK_DIR}/ComputersTab.svelte`,
        '<script lang="ts">',
        '<select></select>\n<script lang="ts">',
        'ct-select',
      ),
      /\[S7\].*select/,
    ],
    [
      'InvitesTab без «Запретить компьютер»',
      mutate(
        real,
        `${LINK_DIR}/InvitesTab.svelte`,
        '                Запретить компьютер\n',
        '                Запретить\n',
        'it-ban',
      ),
      /\[S7b\]/,
    ],
    [
      'Modal в BuildsTab',
      mutate(
        real,
        `${LINK_DIR}/BuildsTab.svelte`,
        '<script lang="ts">',
        '<Modal open={false} title="x" onClose={() => {}} />\n<script lang="ts">',
        'bt-modal',
      ),
      /\[S4\].*во вкладке/,
    ],
    [
      'удаление назначенной каналу сборки доступно',
      mutate(
        real,
        `${LINK_DIR}/BuildsTab.svelte`,
        'disabled={b.isStable || b.isTest}',
        '',
        'bt-del',
      ),
      /\[S8\].*не заблокировано/,
    ],
    [
      'сборка удаляется без подтверждения',
      mutate(
        real,
        `${LINK_DIR}/LinkPage.svelte`,
        'title="Удалить сборку?"',
        'title="Сборка"',
        'lp-del',
      ),
      /\[S8\].*без подтверждения/,
    ],
    [
      'кнопка удаляет сборку сразу, окно осталось в разметке',
      mutate(
        real,
        `${LINK_DIR}/LinkPage.svelte`,
        'onDelete={(build) => (deleteBuildTarget = build)}',
        'onDelete={(build) => linkApi.buildsDelete(build.id)}',
        'lp-del-direct',
      ),
      /\[S8\].*без подтверждения/,
    ],
    [
      'кнопка открывает окно и сразу зовёт подтверждение',
      mutate(
        real,
        `${LINK_DIR}/LinkPage.svelte`,
        'onDelete={(build) => (deleteBuildTarget = build)}',
        'onDelete={(build) => ((deleteBuildTarget = build), confirmDeleteBuild())}',
        'lp-del-confirm',
      ),
      /\[S8\].*без подтверждения/,
    ],
    [
      'вкладка сборок удаляет сборку сама',
      mutate(
        real,
        `${LINK_DIR}/BuildsTab.svelte`,
        'onclick={() => onDelete(b)}',
        'onclick={() => (onDelete(b), linkApi.buildsDelete(b.id))}',
        'bt-del-direct',
      ),
      /\[S8\].*buildsDelete вне LinkPage/,
    ],
    [
      'BuildsTab без onDownload',
      mutate(real, `${LINK_DIR}/BuildsTab.svelte`, 'onDownload: (', 'onDownloadX: (', 'bt-dl'),
      /\[S8\].*onDownload/,
    ],
    [
      'нативный select в TestMembers',
      mutate(
        real,
        `${LINK_DIR}/TestMembers.svelte`,
        '<script lang="ts">',
        '<select></select>\n<script lang="ts">',
        'tm-select',
      ),
      /\[S3\].*нативный/,
    ],
    [
      'TestMembers: поле компьютеров не combobox',
      mutate(
        real,
        `${LINK_DIR}/TestMembers.svelte`,
        'variant="combobox"\n        flat={true}\n        value={deviceQuery}',
        'variant="select"\n        flat={true}\n        value={deviceQuery}',
        'tm-combo-noop',
      ),
      /\[S8\].*combobox/,
    ],
    [
      'hex-цвет в BuildsTab',
      mutate(
        real,
        `${LINK_DIR}/BuildsTab.svelte`,
        '<style lang="scss">',
        '<style lang="scss">\n  .zz { color: #ff0000; }',
        'bt-hex',
      ),
      /\[S5\].*hex/,
    ],
    [
      'BuildsTab импортирует модалку',
      mutate(
        real,
        `${LINK_DIR}/BuildsTab.svelte`,
        "import TestMembers from './TestMembers.svelte';",
        "import TestMembers from './TestMembers.svelte';\n  import AssignBuildModal from './AssignBuildModal.svelte';",
        'bt-modal-import',
      ),
      /\[S9\].*BuildsTab/,
    ],
    [
      'нативный select в AssignBuildModal',
      mutate(
        real,
        `${LINK_DIR}/AssignBuildModal.svelte`,
        '<div class="body">',
        '<div class="body"><select></select>',
        'am-select',
      ),
      /\[S3\].*AssignBuildModal/,
    ],
    [
      'порядок вкладок нарушен',
      mutate(
        real,
        `${LINK_DIR}/LinkPage.svelte`,
        "{ key: 'builds', label: 'Сборки' },\n    { key: 'codes', label: 'Коды приглашения' },",
        "{ key: 'codes', label: 'Коды приглашения' },\n    { key: 'builds', label: 'Сборки' },",
        'lp-tab-order',
      ),
      /\[S9\].*порядок вкладок/,
    ],
    [
      'ComputersTab без вызова onBan',
      mutate(
        real,
        `${LINK_DIR}/ComputersTab.svelte`,
        'onBan(id, name);',
        'void 0;',
        'ct-onban-call',
      ),
      /\[S7\].*onBan/,
    ],
    [
      'ComputersTab без вызова onPin',
      mutate(
        real,
        `${LINK_DIR}/ComputersTab.svelte`,
        'void onPin?.(id, name, true);',
        'void 0;',
        'ct-pin',
      ),
      /\[S8\].*onPin/,
    ],
    [
      'ComputersTab без ActionMenu',
      mutate(real, `${LINK_DIR}/ComputersTab.svelte`, '<ActionMenu\n', '<span\n', 'ct-menu'),
      /\[S7\].*ActionMenu/,
    ],
    [
      'computersView без «Закрепить за стабильным»',
      mutate(
        real,
        `${LINK_DIR}/computersView.ts`,
        "else item(2, 'pin_stable', 'Закрепить за стабильным');",
        "else item(2, 'pin_stable', 'Закрепить');",
        'cv-pin',
      ),
      /\[S8\].*computersView/,
    ],
  ];
  let bad = 0;
  for (const [label, files, re] of mutants) {
    const out = scan(files);
    if (out.some((l) => re.test(l))) console.log(`${TAG} мутант «${label}»: краснеет (OK)`);
    else {
      console.error(
        `${TAG} SELFTEST FAIL - мутант «${label}» не пойман; вывод: ${out.join(' | ') || 'пусто'}`,
      );
      bad++;
    }
  }
  if (bad) process.exit(1);
  console.log(`${TAG} SELFTEST PASS (${mutants.length} мутантов)`);
}

if (process.argv.includes('--selftest')) selftest();
else {
  const v = scan(loadReal());
  if (v.length) {
    console.error(`${TAG} FAIL\n${v.join('\n')}`);
    process.exit(1);
  }
  console.log(`${TAG} PASS`);
}
