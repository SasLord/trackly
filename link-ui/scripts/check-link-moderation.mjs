#!/usr/bin/env node
// [check-link-moderation] Структурный гейт каркаса «Модерации» в Link (фаза 52, план 46; D-25).
//
// Правила (комментарии вырезаются; отсутствие файла — нарушение, не SKIP):
//   [LM1]  пункт меню «Модерация» только внутри {#if canModerate}; App передаёт признак сервера;
//   [LM2]  App держит обе вкладки смонтированными и скрытыми (hidden + CSS, не {#if}), сверка режима
//          запускается только через startModeration(); App слушает уход окна в трей и возврат;
//   [LM3]  в link-ui/src нет собственных имён вызовов chatmod_* мимо @trackly/chatmod/modApi;
//   [LM4]  баннер: LkCallout warning с иконкой eye, общий текст и «Выключить», крестика нет;
//   [LM5]  накрывающие слои в components/moderation не на --lk-sunken и --lk-side (R-2);
//   [LM6]  в components/moderation нет нативного select, слова «Создатель», цветовых литералов;
//   [LM18] строка «нет связи» ровно одна и только в ModerationScreen; «Выключить» в баннере
//          неактивна без связи;
//   [LM7]  «Показать» зависит от режима и связи, «Удалить навсегда» — только от связи, стирание
//          подтверждается LkConfirm danger;
//   [LM8]  DeletedTab стирает раскрытые тексты хуком registerClear;
//   [LM9]  JournalTab только читает: один вызов logList, ни кнопок, ни подтверждений;
//   [LM10] выбор Автора — только явный: кнопка действия неактивна без выбранной строки, правка
//          текста снимает выбор;
//   [LM11] ответ поиска людей клиент не отсеивает (правило «ё = е» на сервере);
//   [LM12] AUTHOR_REQUIRED и возврат без Автора открывают окно выбора; меню комнаты берётся из
//          roomsView.menuItemsFor;
//   [LM13] чужая лента изолирована: ForeignFeedScreen без своего LkRoot, на общей ForeignFeedBody;
//          в файлах «Расследования» нет импортов сторов, хоста и оболочки чата;
//   [LM14] «Открыть беседу» имеет loading и ранний возврат ДО вызова, conversationOpen в link-ui
//          вызывается ровно в одном месте;
//   [LM15] подложка промежуточного экрана — var(--lk-bg) (R-2);
//   [LM16] тосты и уведомления видны на «Модерации»: App монтирует ChatToastHost и NotifyToastHost
//          один раз вне скрытого контейнера, ChatView отключает встроенный хост ChatShell;
//   [LM17] скрытая беседа не открыта на экране: ChatView передаёт chatHidden, syncOpenId и
//          прочтение его учитывают, нажатие на уведомление уводит в чат;
//   [LM19] лента скрытого чата не замеряется и после показа возвращается на место;
//   [LM22] заявки (фаза 56, план 34): в «Удалённых» и «Журнале» подпись беседы и метка «Заявка
//          удалена» из общих formatDeletedRow / formatJournalRow, без нажатий; текст стирания -
//          purgeText(purgeTarget), а сам он у заявки говорит о её «Вложениях»;
//   [LM23] в «Модерации» Link списка заявок нет (DSN-16): ни переключателя «Беседы / Заявки», ни
//          запроса requestsList, ни полей заявки у ленты расследования. Свой экран заявок у Link есть
//          с фазы 57, поэтому правило смотрит только на «Модерацию»;
//   [LM20] в packages/chat нет слушателей клавиш на window/document (скрытый чат не берёт Esc).
//
// Поведение (эффекты, offline, трей) держит ui/scripts/check-mode-sync-effect.mjs.
// Чего гейт не видит: визуальный результат и WebView2 (проверяется вручную).
//
// Usage:
//   node scripts/check-link-moderation.mjs [--root=<копия репозитория>]
//   node scripts/check-link-moderation.mjs --selftest

import fs from 'node:fs';
import os from 'node:os';
import { createRequire } from 'node:module';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { stripComments } from './check-link-layout.mjs';

const TAG = '[check-link-moderation]';
const __filename = fileURLToPath(import.meta.url);
const REPO = path.resolve(path.dirname(__filename), '..', '..');

const SRC = 'link-ui/src';
const APP = `${SRC}/App.svelte`;
const MENU = `${SRC}/components/AccountMenu.svelte`;
const DIR = `${SRC}/components/moderation`;
const SCREEN = `${DIR}/ModerationScreen.svelte`;
const BANNER = `${DIR}/ModBanner.svelte`;
const DELETED = `${DIR}/DeletedTab.svelte`;
const JOURNAL = `${DIR}/JournalTab.svelte`;
const ROOMS = `${DIR}/RoomsTab.svelte`;
const PICKER = `${DIR}/AssignAuthorModal.svelte`;
const INVESTIGATION = `${DIR}/InvestigationTab.svelte`;
const CONV_LIST = `${DIR}/ConversationsList.svelte`;
const OPEN_CARD = `${DIR}/OpenConversationCard.svelte`;
const FOREIGN = `${DIR}/ForeignFeedScreen.svelte`;
/** Импорты, через которые чужое могло бы попасть в чат Link (или чат — в чужую ленту). */
const CHAT_STATE =
  /from\s+['"][^'"]*(?:@trackly\/chat\/(?:stores|host|components\/Chat)|\/chatHost|\/chatBoot|\/ChatView|\/notifyBridge)[^'"]*['"]/;
const TEXTS = 'packages/chatmod/src/texts.ts';
const DELETED_VIEW = 'packages/chatmod/src/deletedView.ts';
const JOURNAL_VIEW = 'packages/chatmod/src/journalView.ts';
const CHAT = 'packages/chat/src';
/** Ячейка «Беседа»: подпись и метка удалённой заявки, без кнопок и ссылок. */
const CONV_CELL =
  /<td class="wrap">\s*<span class="title-line">\s*<span>\{v\.conversation\}<\/span>\s*\{#if v\.requestDeleted\}\s*<ModBadge danger>\{REQUEST_DELETED_BADGE\}<\/ModBadge>\s*\{\/if\}\s*<\/span>\s*<\/td>/;
/** Имена, без которых список заявок и лента заявки в «Модерации» невозможны. */
const REQUEST_LIST_NAMES =
  /\b(requestsList|LIST_SWITCH_LABEL|LIST_REQUESTS|RequestsModList|requestHeader|stateBar)\b/;
const SHELL = `${CHAT}/components/ChatShell.svelte`;
const FEED = `${CHAT}/components/Feed.svelte`;
const VIEW = `${SRC}/components/ChatView.svelte`;
const OFFLINE_LINE = 'Нет связи с сервером — действия модерации недоступны.';

function walk(dir, out = []) {
  if (!fs.existsSync(dir)) return out;
  for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
    const p = path.join(dir, e.name);
    if (e.isDirectory()) walk(p, out);
    else out.push(p);
  }
  return out;
}

/** Общие модули подписей из копии дерева (Node 20 в CI .ts не импортирует). */
function loadShared(root, rel) {
  const ts = createRequire(import.meta.url)('typescript');
  const js = ts.transpileModule(fs.readFileSync(path.join(root, rel), 'utf8'), {
    compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS },
  }).outputText;
  const mod = { exports: {} };
  const load = (spec) => loadShared(root, path.posix.join(path.posix.dirname(rel), `${spec}.ts`));
  new Function('exports', 'module', 'require', js)(mod.exports, mod, load);
  return mod.exports;
}

export function check(root) {
  const violations = [];
  const need = (ok, msg) => {
    if (!ok) violations.push(msg);
  };
  const read = (rel, code) => {
    const p = path.join(root, rel);
    if (!fs.existsSync(p)) {
      violations.push(`[${code}] нет файла ${rel}`);
      return null;
    }
    return stripComments(fs.readFileSync(p, 'utf8'));
  };
  const files = walk(path.join(root, SRC))
    .filter((f) => /\.(svelte|ts)$/.test(f))
    .map((f) => [
      path.relative(root, f).split(path.sep).join('/'),
      stripComments(fs.readFileSync(f, 'utf8')),
    ]);

  const menu = read(MENU, 'LM1');
  const app = read(APP, 'LM2');
  if (menu !== null) {
    const items = menu.match(/>Модерация<\/button\s*>/g) ?? [];
    const guarded = /\{#if canModerate\}(?:(?!\{\/if\})[\s\S])*?>Модерация<\/button\s*>/.test(menu);
    need(items.length === 1 && guarded, '[LM1] AccountMenu: «Модерация» не под {#if canModerate}');
    need(
      /canModerate = false,/.test(menu),
      '[LM1] AccountMenu: по умолчанию пункт должен быть скрыт',
    );
  }
  if (app !== null) {
    need(
      /const canModerate = \$derived\(moderation\.canModerate\)/.test(app) &&
        /<AccountMenu[\s\S]*?\{canModerate\}/.test(app),
      '[LM1] App: признак меню не из moderation.canModerate',
    );
    need(
      /<div\s+class="pane"[^>]*hidden=\{tabNow !== 'chat'\}\s*>\s*(?:<!--[^>]*-->\s*)?\{#key accountId\}<ChatView onprofile=\{openProfile\} \/>\{\/key\}\s*<\/div>/.test(
        app,
      ) &&
        /<div\s+class="pane"[^>]*hidden=\{tabNow !== 'requests'\}\s*>\s*<RequestsView \/>\s*<\/div>/.test(
          app,
        ) &&
        /const tabNow = \$derived\(currentTab\(\)\)/.test(app),
      '[LM2] App: ChatView или RequestsView не в скрытом атрибутом hidden контейнере',
    );
    need(
      !/\{(#if|:else)[^}]*\}\s*(<div[^>]*>\s*)?<(ChatView|RequestsView)/.test(app),
      '[LM2] App: вкладка монтируется по условию — выгружается вместе с экраном',
    );
    need(
      /&\[hidden\]\s*\{\s*display:\s*none;/.test(app),
      '[LM2] App: нет правила [hidden] { display: none } — скрытая вкладка остаётся на экране',
    );
    need(
      /return startModeration\(\);/.test(app) && !/startModeSync/.test(app),
      '[LM2] App: сверка режима не через startModeration()',
    );
    need(
      /'link-window-hidden',[^;]*onWindowHidden\(\)/.test(app),
      '[LM2] App: уход окна в трей не стирает чужое',
    );
    need(
      /'link-window-focus',[\s\S]{0,80}?onWindowShown\(\)/.test(app),
      '[LM2] App: возврат окна не перечитывает вкладку',
    );
    need(
      /\{#if investigationOn\}<ModBanner \/>\{\/if\}/.test(app),
      '[LM4] App: нет баннера режима',
    );
    need(
      /const investigationOn = \$derived\(canModerate && modeStore\.state === 'on'\)/.test(app),
      '[LM4] App: баннер выводится не из права и modeStore.state',
    );
  }

  for (const [rel, src] of files) {
    need(!/chatmod_[a-z]/.test(src), `[LM3] ${rel}: имя вызова chatmod_* мимо modApi`);
    if (rel !== SCREEN)
      need(
        !src.includes('действия модерации недоступны'),
        `[LM18] ${rel}: вторая строка «нет связи»`,
      );
  }

  const banner = read(BANNER, 'LM4');
  if (banner !== null) {
    need(
      /<LkCallout tone="warning" align="center" icon="eye">/.test(banner),
      '[LM4] ModBanner: не LkCallout warning с иконкой eye',
    );
    need(/\{MODE_BANNER_TEXT\}/.test(banner), '[LM4] ModBanner: нет общего текста баннера');
    need(/>\{MODE_BANNER_OFF_BUTTON\}<\/LkButton/.test(banner), '[LM4] ModBanner: нет «Выключить»');
    need(/setEnabled\(false\)/.test(banner), '[LM4] ModBanner: кнопка не выключает режим');
    need(
      (banner.match(/<LkButton/g) ?? []).length === 1 &&
        !/<button|name="x"|name="close"|Закрыть|Скрыть/.test(banner),
      '[LM4] ModBanner: лишняя кнопка или крестик',
    );
    need(
      /disabled=\{moderation\.offline\}/.test(banner),
      '[LM18] ModBanner: «Выключить» активна без связи',
    );
  }
  const texts = read(TEXTS, 'LM4');
  if (texts !== null)
    need(
      /MODE_BANNER_OFF_BUTTON = 'Выключить'/.test(texts),
      '[LM4] texts.ts: подпись кнопки баннера не «Выключить»',
    );

  const screen = read(SCREEN, 'LM18');
  if (screen !== null)
    need(
      screen.split(OFFLINE_LINE).length === 2 &&
        /\{#if moderation\.offline\}\s*<p class="offline">Нет связи/.test(screen),
      '[LM18] ModerationScreen: строка «нет связи» должна быть ровно одна и только в offline',
    );

  const mod = files.filter(([rel]) => rel.startsWith(`${DIR}/`));
  need(mod.length >= 6, `[LM6] в ${DIR} меньше 6 файлов — гейт вакуумный`);
  for (const [rel, src] of mod) {
    const style = [...src.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map((m) => m[1]).join('\n');
    for (const block of style.match(/\{[^{}]*\}/g) ?? []) {
      const covering = /position:\s*(absolute|fixed)|\binset:/.test(block);
      need(
        !(covering && /background[^;]*var\(--lk-(sunken|side)\b/.test(block)),
        `[LM5] ${rel}: накрывающий слой на --lk-sunken / --lk-side`,
      );
    }
    need(!/<select\b/i.test(src), `[LM6] ${rel}: нативный select`);
    need(!/Создател/.test(src), `[LM6] ${rel}: слово «Создатель»`);
    need(
      !/#[0-9a-fA-F]{3,8}\b|rgba?\(|hsla?\(/.test(style),
      `[LM6] ${rel}: цветовой литерал в <style>`,
    );
  }
  const deleted = read(DELETED, 'LM7');
  if (deleted !== null) {
    need(
      /const modeOn = \$derived\(modeStore\.state === 'on'\)/.test(deleted) &&
        /const offline = \$derived\(moderation\.offline\)/.test(deleted),
      '[LM7] DeletedTab: режим и связь не из modeStore.state и moderation.offline',
    );
    need(
      /disabled=\{!modeOn \|\| offline\}(?:(?!<\/LkButton>)[\s\S])*?>\{SHOW_BUTTON\}<\/LkButton/.test(
        deleted,
      ),
      '[LM7] DeletedTab: «Показать» не зависит от режима и связи',
    );
    need(
      /<LkButton variant="ghost" disabled=\{offline\} onclick=\{\(\) => \(purgeTarget = row\)\}\s*>\{PURGE_BUTTON\}/.test(
        deleted,
      ),
      '[LM7] DeletedTab: «Удалить навсегда» должна зависеть только от связи',
    );
    need(
      /<LkConfirm(?:(?!\/>)[\s\S])*?confirmLabel=\{PURGE_BUTTON\}\s*danger\s/.test(deleted) &&
        deleted.split('modApi.messagePurge').length === 2,
      '[LM7] DeletedTab: стирание не через LkConfirm danger',
    );
    need(
      /registerClear\(\(\) => \{\s*expanded = collapseAll\(\);\s*viewer = null;/.test(deleted),
      '[LM8] DeletedTab: раскрытые тексты не стираются хуком registerClear',
    );
  }
  const journal = read(JOURNAL, 'LM9');
  if (journal !== null) {
    const calls = journal.match(/modApi\.\w+/g) ?? [];
    need(
      calls.length === 1 && calls[0] === 'modApi.logList',
      '[LM9] JournalTab: вызовы кроме logList',
    );
    need(
      !/<button\b|<LkButton\b|<LkConfirm\b|<LkModal\b|<LkMenu\b/.test(journal),
      '[LM9] JournalTab: кнопки или окна в журнале только для чтения',
    );
  }

  if (deleted !== null)
    need(
      /title=\{PURGE_CONFIRM_TITLE\}\s*text=\{purgeText\(purgeTarget\)\}/.test(deleted) &&
        !/PURGE_CONFIRM_TEXT/.test(deleted),
      '[LM22] DeletedTab: текст стирания не purgeText(purgeTarget)',
    );
  for (const [rel, src, format] of [
    [DELETED, deleted, 'formatDeletedRow'],
    [JOURNAL, journal, 'formatJournalRow'],
  ])
    if (src !== null)
      need(
        CONV_CELL.test(src) && src.includes(`{@const v = ${format}(row)}`),
        `[LM22] ${rel}: беседа не из ${format} или без метки «Заявка удалена»`,
      );
  try {
    const dv = loadShared(root, DELETED_VIEW);
    const jv = loadShared(root, JOURNAL_VIEW);
    const request = { conversationTitle: 'Х', requestId: 23, requestDeleted: true };
    const old = { conversationTitle: 'Заявка №23' };
    const inFiles = (r) => dv.purgeText(r).includes('из «Вложений» заявки');
    need(inFiles(request) && !inFiles(old), '[LM22] purgeText: заявка не отличается от беседы');
    for (const v of [dv.formatDeletedRow(request), jv.formatJournalRow(request)])
      need(
        v.conversation === 'Заявка №23' && v.requestDeleted === true,
        `[LM22] подпись заявки: ${v.conversation}, метка ${v.requestDeleted}`,
      );
    for (const v of [dv.formatDeletedRow(old), jv.formatJournalRow(old)])
      need(
        v.conversation === 'Заявка №23' && v.requestDeleted === false,
        `[LM22] прежний сервер: ${v.conversation}, метка ${v.requestDeleted}`,
      );
    need(
      jv.actionText('conv_open', null, 23) === 'Открыта переписка заявки' &&
        jv.actionText('conv_open', null) === 'Открыта чужая беседа' &&
        jv.formatJournalRow({ ...request, action: 'conv_open' }).action ===
          'Открыта переписка заявки',
      '[LM22] journalView: открытие заявки не «Открыта переписка заявки»',
    );
  } catch (e) {
    violations.push(`[LM22] общие подписи не разобраны: ${e.message}`);
  }
  for (const [rel, src] of files) {
    if (!rel.startsWith(`${DIR}/`) && rel !== `${SRC}/lib/moderation.svelte.ts`) continue;
    const hit = REQUEST_LIST_NAMES.exec(src);
    need(hit === null, `[LM23] ${rel}: ${hit?.[1]} - списка и ленты заявок в «Модерации» нет`);
  }

  const picker = read(PICKER, 'LM10');
  if (picker !== null) {
    need(
      /<LkButton variant="primary" disabled=\{picked === null\}/.test(picker),
      '[LM10] AssignAuthorModal: кнопка действия активна без выбранной строки',
    );
    need(
      /function setQuery\([^)]*\)[^{]*\{(?:(?!\n {2}\})[\s\S])*?picked = null;/.test(picker) &&
        /if \(who === null\b/.test(picker),
      '[LM10] AssignAuthorModal: правка текста не снимает выбор или действие идёт без выбора',
    );
    need(
      /people = res\.people;/.test(picker) &&
        !/\.(filter|includes|startsWith|indexOf\(query|match|search|localeCompare|toLowerCase|toLocaleLowerCase)\(/.test(
          picker.replace(/all\.indexOf\(/g, ''),
        ),
      '[LM11] AssignAuthorModal: ответ поиска отсеивается на клиенте',
    );
  }
  const rooms = read(ROOMS, 'LM12');
  if (rooms !== null) {
    need(
      /if \(isAuthorRequired\(e\)\) picker = \{ mode: 'unarchive', room \};/.test(rooms),
      '[LM12] RoomsTab: AUTHOR_REQUIRED не открывает окно выбора',
    );
    need(
      /if \(needsAuthorOnUnarchive\(room\)\) \{\s*picker = \{ mode: 'unarchive', room \};\s*return;/.test(
        rooms,
      ),
      '[LM12] RoomsTab: возврат без Автора не открывает окно выбора',
    );
    need(/\{#if picker\}\s*<AssignAuthorModal/.test(rooms), '[LM12] RoomsTab: окна выбора нет');
    need(/menuItemsFor\(menu\.room\)/.test(rooms), '[LM12] RoomsTab: пункты меню не из roomsView');
    // 55.1: вид «для всех». Без своей ветки пункт ушёл бы в «Вернуть из архива».
    need(
      /else if \(id === 'openToAll'\) openAllTarget = room;/.test(rooms) &&
        (rooms.match(/modApi\.roomOpenToAll\(/g) ?? []).length === 1 &&
        /<LkConfirm\s+open=\{openAllTarget !== null\}[\s\S]*?danger\s+onconfirm=\{confirmOpenToAll\}/.test(
          rooms,
        ),
      '[LM21] RoomsTab: «Открыть для всех» не через подтверждение',
    );
    need(
      /\{#if isEveryone\(room\.kind\)\}\s*<ModBadge>\{BADGE_EVERYONE\}<\/ModBadge>/.test(rooms),
      '[LM21] RoomsTab: нет бейджа «Для всех»',
    );
  }

  for (const rel of [CONV_LIST, OPEN_CARD]) {
    const src = read(rel, 'LM21');
    if (src !== null)
      need(
        /\{(?:openParticipantsLine\()?rowParticipantsLabel\(row\)/.test(src),
        `[LM21] ${rel}: участники «для всех» не через rowParticipantsLabel`,
      );
  }

  for (const rel of [FOREIGN, INVESTIGATION, CONV_LIST, OPEN_CARD]) {
    const src = read(rel, 'LM13');
    if (src !== null)
      need(!CHAT_STATE.test(src), `[LM13] ${rel}: импорт сторов, хоста или оболочки чата`);
  }
  const foreign = read(FOREIGN, 'LM13');
  if (foreign !== null) {
    need(!/LkRoot/.test(foreign), '[LM13] ForeignFeedScreen: второй LkRoot');
    need(
      /<ForeignFeedBody\s[\s\S]*?bind:this=\{body\}/.test(foreign),
      '[LM13] ForeignFeedScreen: лента не на общей ForeignFeedBody',
    );
  }
  const card = read(OPEN_CARD, 'LM14');
  if (card !== null) {
    need(
      /<LkButton\s+variant="primary"\s+loading=\{opening\}[\s\S]{0,120}?>\{OPEN_BUTTON\}<\/LkButton/.test(
        card,
      ),
      '[LM14] OpenConversationCard: у «Открыть беседу» нет loading',
    );
    need(
      /async function open\(\)[^{]*\{\s*if \(opening \|\| moderation\.offline\) return;\s*opening = true;[\s\S]*?modApi\.conversationOpen\(/.test(
        card,
      ),
      '[LM14] OpenConversationCard: нет раннего возврата до вызова открытия',
    );
  }
  const opens = files.reduce((n, [, src]) => n + src.split('conversationOpen(').length - 1, 0);
  need(opens === 1, `[LM14] conversationOpen вызывается ${opens} раз (нужно ровно 1)`);
  const tab = read(INVESTIGATION, 'LM15');
  if (tab !== null)
    need(
      /\n {2}\.overlay \{[^{}]*background: var\(--lk-bg\);[^{}]*\}/.test(tab) &&
        (tab.match(/<div class="overlay">/g) ?? []).length === 2,
      '[LM15] InvestigationTab: подложка промежуточного экрана не var(--lk-bg)',
    );

  const view = read(VIEW, 'LM16');
  const shell = read(SHELL, 'LM16');
  if (app !== null) {
    const after = app.indexOf('</main>');
    for (const host of ['<ChatToastHost', '<NotifyToastHost']) {
      const total = files.reduce((n, [, src]) => n + src.split(host).length - 1, 0);
      need(
        total === 1 && after >= 0 && app.indexOf(host) > after,
        `[LM16] ${host}>: нужен ровно один в App после </main>, вне скрытого чата`,
      );
    }
  }
  if (view !== null) {
    need(
      /<ChatShell[^>]*\sexternalToasts\s/.test(view),
      '[LM16] ChatView: встроенный хост тостов ChatShell не отключён',
    );
    need(
      /chatHidden=\{currentTab\(\) !== 'chat'\}/.test(view),
      '[LM17] ChatView: признак скрытого чата не передан',
    );
    need(
      /startNotifyBridge\(\s*\(id\) => \(id === null \? showTab\('chat'\) : openOwnConversation\(id\)\),/.test(
        view,
      ),
      '[LM17] ChatView: нажатие на уведомление не уводит с «Модерации» и «Заявок» в чат',
    );
  }
  if (shell !== null) {
    need(
      /\{#if !externalToasts\}\s*<ChatToastHost \/>\s*\{\/if\}/.test(shell) &&
        shell.split('<ChatToastHost').length === 2,
      '[LM16] ChatShell: встроенный ChatToastHost не под externalToasts',
    );
    need(
      /setOpenConversation\(selectedId !== null && !chatHidden && foreground\(\) \? selectedId : null\)/.test(
        shell,
      ) && (shell.match(/setOpenConversation\((?!null\))/g) ?? []).length === 1,
      '[LM17] ChatShell: syncOpenId не учитывает скрытый чат',
    );
    need(
      /const hidden = chatHidden;\s*untrack\(\(\) => \{\s*setReadHidden\('shell', hidden\);\s*syncOpenId\(\);/.test(
        shell,
      ),
      '[LM17] ChatShell: смена признака не пересинхронизирует прочтение и открытую беседу',
    );
  }

  const feed = read(FEED, 'LM19');
  if (feed !== null) {
    const body = (name) =>
      feed.match(new RegExp(`function ${name}\\([^)]*\\)[^{]*\\{([\\s\\S]*?)\\n {2}\\}`))?.[1] ??
      '';
    const ordered = (src, ...parts) => {
      let at = -1;
      return parts.every((p) => (at = src.indexOf(p, at + 1)) >= 0);
    };
    const settle = body('settleResize');
    need(
      settle.indexOf('listEl.clientHeight === lastClientHeight') >
        settle.indexOf('restoreAfterHidden()'),
      '[LM19] Feed: высоты сравниваются раньше распознавания скрытия',
    );
    need(
      ordered(
        body('settleResize'),
        'listEl.clientHeight === 0',
        'wasHidden = true',
        'if (wasHidden)',
        'restoreAfterHidden()',
        'listEl.clientHeight === lastClientHeight',
      ),
      '[LM19] Feed: скрытие не распознаётся раньше сравнения высот — позиция потеряется',
    );
    need(
      ordered(body('measure'), 'listEl.clientHeight === 0) return', 'lastTop = listEl.scrollTop'),
      '[LM19] Feed: замер скрытой ленты затирает позицию',
    );
    need(
      /listEl\.clientHeight === 0\) return/.test(body('pageOlder')),
      '[LM19] Feed: скрытая лента подгружает историю',
    );
    need(
      /listEl\.scrollTop = lastTop/.test(body('restoreAfterHidden')),
      '[LM19] Feed: позиция после показа не восстанавливается',
    );
  }

  const chat = walk(path.join(root, CHAT)).filter((f) => /\.(svelte|ts)$/.test(f));
  need(chat.length > 20, '[LM20] packages/chat почти пуст — гейт вакуумный');
  for (const f of chat) {
    const src = stripComments(fs.readFileSync(f, 'utf8'));
    need(
      !/<svelte:(window|document|body)\b[^>]*\sonkey|\b(window|document)\.addEventListener\(\s*['"]key/.test(
        src,
      ),
      `[LM20] ${path.basename(f)}: глобальный слушатель клавиш — скрытый чат поймает Esc`,
    );
  }
  return { violations };
}

function copyTree() {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'link-moderation-'));
  for (const rel of [SRC, TEXTS, DELETED_VIEW, JOURNAL_VIEW, CHAT]) {
    const to = path.join(tmp, rel);
    fs.mkdirSync(path.dirname(to), { recursive: true });
    fs.cpSync(path.join(REPO, rel), to, { recursive: true });
  }
  return tmp;
}

function selftest() {
  // [код, файл, якорь (ровно один раз), замена]
  const mutants = [
    ['LM1', MENU, '{#if canModerate}', '{#if true}'],
    // перестановка: пункт вынесен за условие
    [
      'LM1',
      MENU,
      '{#if canModerate}\n        <button type="button" role="menuitem" onclick={doModeration}\n          ><Icon name="eye" size={16} />Модерация</button\n        >',
      '<button type="button" role="menuitem" onclick={doModeration}\n          ><Icon name="eye" size={16} />Модерация</button\n        >\n      {#if canModerate}',
    ],
    ['LM2', APP, "          hidden={tabNow !== 'chat'}\n        >\n", '        >\n'],
    [
      'LM2',
      APP,
      '<ChatView onprofile={openProfile} />',
      '{#if !screenOpen}<ChatView onprofile={openProfile} />{/if}',
    ],
    ['LM2', APP, '<RequestsView />', '{#if !screenOpen}<RequestsView />{/if}'],
    ['LM2', APP, '$derived(currentTab())', '$derived(requestsNav.tab)'],
    ['LM2', APP, 'display: none;', 'display: flex;'],
    ['LM2', APP, 'return startModeration();', 'return startModeSync();'],
    ['LM2', APP, 'onWindowHidden();\n', ''],
    ['LM3', APP, 'followLinkState(st);', "followLinkState(st);\n    void api('chatmod_mode_get');"],
    ['LM4', BANNER, 'tone="warning"', 'tone="info"'],
    ['LM4', BANNER, '>{MODE_BANNER_OFF_BUTTON}</LkButton', '>×</LkButton'],
    ['LM4', BANNER, '</LkCallout>', '<button aria-label="Закрыть">×</button></LkCallout>'],
    [
      'LM5',
      SCREEN,
      '  .waiting {\n    flex: 1;',
      '  .waiting {\n    position: absolute;\n    background: var(--lk-sunken);\n    flex: 1;',
    ],
    ['LM6', SCREEN, '<h1>', '<select></select><h1>'],
    ['LM6', SCREEN, '<h1>', '<h1 title="Создатель">'],
    [
      'LM6',
      SCREEN,
      '    color: var(--lk-text-2);\n  }\n\n  .waiting',
      '    color: #777777;\n  }\n\n  .waiting',
    ],
    ['LM18', BANNER, 'disabled={moderation.offline}', ''],
    ['LM18', SCREEN, '{#if moderation.offline}', '{#if false}'],
    ['LM18', BANNER, '<div class="banner">', `<div class="banner" title="${OFFLINE_LINE}">`],
    ['LM7', DELETED, 'disabled={!modeOn || offline}', 'disabled={offline}'],
    ['LM7', DELETED, 'disabled={!modeOn || offline}', 'disabled={!modeOn}'],
    [
      'LM7',
      DELETED,
      'disabled={offline} onclick={() => (purgeTarget = row)}',
      'disabled={!modeOn || offline} onclick={() => (purgeTarget = row)}',
    ],
    ['LM7', DELETED, '  danger\n', ''],
    [
      'LM8',
      DELETED,
      'registerClear(() => {\n    expanded = collapseAll();',
      'registerClear(() => {',
    ],
    ['LM9', JOURNAL, 'modApi.logList({', 'modApi.messagePurge({'],
    ['LM9', JOURNAL, '<div class="panel">', '<div class="panel"><LkButton>x</LkButton>'],
    // общий текст стирания для заявки: во вкладке и в общей функции
    ['LM22', DELETED, 'text={purgeText(purgeTarget)}', 'text={purgeText(null)}'],
    [
      'LM22',
      DELETED_VIEW,
      '? PURGE_CONFIRM_TEXT_REQUEST : PURGE_CONFIRM_TEXT;',
      '? PURGE_CONFIRM_TEXT : PURGE_CONFIRM_TEXT;',
    ],
    ['LM22', DELETED, '{#if v.requestDeleted}', '{#if false}'],
    ['LM22', JOURNAL, '{#if v.requestDeleted}', '{#if false}'],
    [
      'LM22',
      DELETED,
      '<span>{v.conversation}</span>',
      '<LkButton variant="link">{v.conversation}</LkButton>',
    ],
    ['LM22', JOURNAL_VIEW, "conversationLabel(r) || '—'", "r.conversationTitle || '—'"],
    [
      'LM22',
      JOURNAL_VIEW,
      'actionText(r.action, r.secondLine, r.requestId)',
      'actionText(r.action, r.secondLine)',
    ],
    [
      'LM23',
      INVESTIGATION,
      '<div class="mod-tab"',
      '<span>{LIST_REQUESTS}</span><div class="mod-tab"',
    ],
    ['LM23', CONV_LIST, '    onSelectForeign(row);\n', '    void modApi.requestsList();\n'],
    ['LM10', PICKER, 'disabled={picked === null}', 'disabled={false}'],
    ['LM10', PICKER, '    picked = null;\n', ''],
    ['LM10', PICKER, 'if (who === null || ', 'if ('],
    [
      'LM11',
      PICKER,
      'people = res.people;',
      'people = res.people.filter((p) => p.name.includes(query));',
    ],
    [
      'LM11',
      PICKER,
      'orderPeople(people, mode)',
      'orderPeople(people, mode).filter((p) => p.name.toLowerCase())',
    ],
    [
      'LM12',
      ROOMS,
      "if (isAuthorRequired(e)) picker = { mode: 'unarchive', room };\n      else ",
      '',
    ],
    ['LM12', ROOMS, 'if (needsAuthorOnUnarchive(room)) {', 'if (false) {'],
    ['LM12', ROOMS, 'menuItemsFor(menu.room)', '[...ITEMS]'],
    ['LM12', ROOMS, '<AssignAuthorModal\n', '<div\n'],
    ['LM21', ROOMS, "    else if (id === 'openToAll') openAllTarget = room;\n", ''],
    ['LM21', ROOMS, 'onconfirm={confirmOpenToAll}', 'onconfirm={confirmArchive}'],
    ['LM21', ROOMS, '<ModBadge>{BADGE_EVERYONE}</ModBadge>', ''],
    ['LM21', CONV_LIST, '{rowParticipantsLabel(row)}', '{row.participants}'],
    ['LM13', FOREIGN, '<div class="feed">', '<div class="feed"><LkRoot></LkRoot>'],
    [
      'LM13',
      FOREIGN,
      "import { showChatToast } from '@trackly/chat/toast.svelte';",
      "import { showChatToast } from '@trackly/chat/toast.svelte';\n  import { chatMessages } from '@trackly/chat/stores/messages.svelte';",
    ],
    [
      'LM13',
      INVESTIGATION,
      "import { showChatToast } from '@trackly/chat/toast.svelte';",
      "import ChatShell from '@trackly/chat/components/ChatShell.svelte';",
    ],
    ['LM13', FOREIGN, '<ForeignFeedBody\n', '<div\n'],
    ['LM14', OPEN_CARD, 'loading={opening}\n', ''],
    ['LM14', OPEN_CARD, 'if (opening || moderation.offline) return;', ''],
    // перестановка: возврат стоит после вызова
    [
      'LM14',
      OPEN_CARD,
      'if (opening || moderation.offline) return;\n    opening = true;\n    try {\n      const res = await modApi.conversationOpen(row.id);',
      'opening = true;\n    try {\n      const res = await modApi.conversationOpen(row.id);\n      if (opening || moderation.offline) return;',
    ],
    [
      'LM14',
      CONV_LIST,
      '    onSelectForeign(row);\n',
      '    void modApi.conversationOpen(row.id);\n',
    ],
    [
      'LM15',
      INVESTIGATION,
      'min-height: 0;\n    background: var(--lk-bg);',
      'min-height: 0;\n    background: var(--lk-surface);',
    ],
    ['LM16', VIEW, 'externalToasts\n', ''],
    ['LM16', SHELL, '{#if !externalToasts}\n  <ChatToastHost />\n{/if}', '<ChatToastHost />'],
    // перестановка: стопка тостов перенесена внутрь скрываемого чата
    [
      'LM16',
      APP,
      '<ChatView onprofile={openProfile} />{/key}\n        </div>',
      '<ChatView onprofile={openProfile} />{/key}\n          <ChatToastHost />\n        </div>',
    ],
    ['LM17', VIEW, "chatHidden={currentTab() !== 'chat'}", ''],
    ['LM17', VIEW, "currentTab() !== 'chat'", 'currentTab() === null'],
    ['LM17', SHELL, '!chatHidden && ', ''],
    ['LM17', SHELL, "setReadHidden('shell', hidden);", ''],
    ['LM17', SHELL, "setReadHidden('shell', hidden);", "setReadHidden('request', hidden);"],
    ['LM17', VIEW, ': openOwnConversation(id)', ': shell?.openById(id)'],
    [
      'LM19',
      FEED,
      'if (!listEl || listEl.clientHeight === 0) return;\n    lastTop',
      'if (!listEl) return;\n    lastTop',
    ],
    // перестановка: сравнение высот раньше распознавания скрытия
    [
      'LM19',
      FEED,
      'if (!listEl) return false;\n    if (listEl.clientHeight === 0) {',
      'if (!listEl || listEl.clientHeight === lastClientHeight) return false;\n    if (listEl.clientHeight === 0) {',
    ],
    ['LM19', FEED, 'else listEl.scrollTop = lastTop;', ''],
    [
      'LM20',
      SHELL,
      '<div class="shell">',
      '<svelte:window onkeydown={closeSelected} />\n<div class="shell">',
    ],
  ];
  const base = check(REPO);
  if (base.violations.length) {
    console.error(`${TAG} selftest: чистое дерево уже красное:\n${base.violations.join('\n')}`);
    process.exit(1);
  }
  let bad = 0;
  const run = (label, code, mutate) => {
    const tmp = copyTree();
    const ok = mutate(tmp) && check(tmp).violations.some((v) => v.startsWith(`[${code}]`));
    console.log(`  ${ok ? 'ok  ' : 'FAIL'} мутант [${code}] ${label}`);
    if (!ok) bad++;
    fs.rmSync(tmp, { recursive: true, force: true });
  };
  for (const [code, rel, from, to] of mutants) {
    run(`${rel}: «${from.split('\n')[0]}»`, code, (tmp) => {
      const p = path.join(tmp, rel);
      const src = fs.readFileSync(p, 'utf8');
      const n = src.split(from).length - 1;
      if (n !== 1) {
        console.error(`  ANCHOR ${rel}: «${from}» встречается ${n} раз (нужно ровно 1)`);
        return false;
      }
      fs.writeFileSync(
        p,
        src.replace(from, () => to),
      );
      return true;
    });
  }
  run('нет ModBanner.svelte', 'LM4', (tmp) => {
    fs.rmSync(path.join(tmp, BANNER));
    return true;
  });
  if (bad) {
    console.error(`${TAG} selftest: провалов ${bad}`);
    process.exit(1);
  }
  console.log(`${TAG} selftest: все мутанты пойманы (${mutants.length + 1})`);
}

if (process.argv[1] === __filename) {
  if (process.argv.includes('--selftest')) selftest();
  else {
    const arg = process.argv.find((a) => a.startsWith('--root='));
    const { violations } = check(arg ? path.resolve(arg.slice(7)) : REPO);
    if (violations.length) {
      console.error(`${TAG} FAIL\n${violations.join('\n')}`);
      process.exit(1);
    }
    console.log(`${TAG} PASS`);
  }
}
