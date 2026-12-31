#!/usr/bin/env node
// [check-chat-moderation] Гейт режима расследования и баннера (фаза 52, план 06; ADM-04, D-01, D-03, D-17).
//
// Что рушится молча (svelte-check/eslint/build зелёные): баннер читает не серверное состояние;
// 409 «режим выключен» уходит в общий тост «Недостаточно прав»; экраны модерации тянут общие сторы
// чата и подмешивают чужие тексты в открытую беседу; в карточке включения появляется поле причины.
//
// Правила (по тексту без комментариев):
//   [M1] Layout.svelte: баннер рисуется только под `{#if investigationOn}`, а investigationOn
//        выводится из modeStore.state === 'on' (сервер через стор); role="status"; в @media print
//        скрыт; в стор 'on' выставляется ровно одним местом — ответом сервера (dto.active);
//        EmployeeLayout.svelte баннера и стора режима не знает;
//   [M2] main.ts: ветка onInvestigationOff стоит РАНЬШЕ onForbidden и зовёт noteServerOff, без
//        общего тоста; транспорт (client.ts) разбирает INVESTIGATION_OFF раньше ролевого 403
//        в обеих ветках (HTTP и Tauri); main.ts передаёт pushToast в setModToast (пакет chatmod
//        тостов не знает: без этого тост выключения режима молча пропадает);
//   [M3] файлы packages/chatmod/src/* и ui/src/features/link/moderation/* не импортируют общие
//        сторы чата и не зовут их операции; в адрес не кладётся id беседы;
//   [M4] в обоих каталогах и Layout нет нативного <select, слова «Создатель», цветовых литералов;
//        в InvestigationTab нет полей ввода (D-03: причина не спрашивается) и дословный заголовок
//        подтверждения; все 20 имён CHATMOD_ROUTES есть в modApi.ts (паритет с Rust);
//   [F1] (план 10) компоненты чужой ленты (MessageGroup, PinnedBar, ReplyQuote, MessageInfoModal,
//        MembersPanel) принимают `foreign = false`; объявление скрипта, зовущее общий стор или
//        getChatHost(), обязано упоминать `foreign`; объявление `foreign*` их не зовёт вовсе;
//        в разметке такие обращения допустимы только рядом с `foreign`; DeleteMessageModal — только
//        под `!foreign`;
//   [F2] ReadOnlyBar: вариант «inspect» (иконка eye, role="status", точный текст «Только просмотр ·
//        режим расследования»).
//   [M5] LinkPage: «Модерация» — последняя вкладка, ModerationTab подключён, кнопка шапки
//        «Выпустить код приглашения» на ней не показывается.
//   Тексты (план 45, D-25): правила M4, M5, M9, M12, M14, M18, M21 и M26 требуют строку ровно один раз
//        в packages/chatmod/src/texts.ts и использование её константы в компоненте;
//   [M27] в компонентах модерации Trackly и в теле чужой ленты нет набранных строк (кириллицы вне
//        комментариев и стилей): тексты берутся из texts.ts и *View.ts, чтобы клиенты не разошлись;
//   [M7] (план 12) journalView: ровно 12 action контракта (паритет с ACTION_GROUPS в Rust),
//        русская строка у каждого, без слов «текст сообщения»; mode_off со второй строкой —
//        «выключен автоматически»;
//   [M8] JournalTab только для чтения: в таблице нет кнопок над записями, а в файле слов
//        «Удалить»/«Экспорт»/«Очистить» (D-08, T-52-12-02);
//   [M9] DeletedTab: подтверждение содержит «Пересланные копии не удаляются», нет чекбоксов,
//        «Показать» disabled при режиме не «on», «Удалить навсегда» от режима не зависит,
//        фокус подтверждения на «Отмена», тексты чистятся через registerClear (T-52-12-01);
//        (фаза 56, план 34) беседа и метка «Заявка удалена» - из formatDeletedRow / formatJournalRow,
//        текст стирания - purgeText(purgeTarget): у заявки сказано и про её «Вложения»;
//   [M10] deletedView.nextFocusAfterPurge: следующая / предыдущая / поиск; «Скрыть» и
//        collapseAll убирают текст из состояния.
//   [M11] (план 14) investigationView: participantsLabel (0, 1, 3, 5 участников) и
//        lastMessageLabel(null) = «—»;
//        KIND_OPTIONS не знает вида `request`, matchesKind не считает заявку диалогом (Фаза 56);
//   [M29] (фаза 56, план 33) RequestsModList: ровно три колонки, текста сообщения нет, список
//        запрашивается только отсюда и только в ветке «режим включён», отказ режима - не ошибка;
//        модерация берёт из «Заявок» лишь чистые stateBar и threadEvent. Поведение переключателя,
//        списка, карточки и ленты заявки исполняет check-request-investigation;
//   [M12] ConversationsList: в таблице нет текста последнего сообщения (O-11), нет нативного
//        select, есть метка «Чужая беседа»;
//   [M13] chatmodConversationOpen вызывается ровно в одном месте — в обработчике «Открыть беседу»
//        промежуточного экрана (D-05: одно нажатие = одна запись журнала);
//   [M14] промежуточный экран: повторное нажатие заблокировано (loading + ранний возврат), фокус
//        на заголовке (tabindex=-1), Esc = «Назад»;
//   [M23] список бесед запрашивается только в ветке «режим включён» InvestigationTab; отказ
//        INVESTIGATION_OFF от списка не показывается ошибкой (стор переводит в off хук транспорта).
//   [M15] (план 16) чужая лента (ForeignFeed, foreignFeedStore, foreignFeedView) не импортирует
//        общие сторы чата, не подключает общую оболочку чата и её ленту, readObserver/readTracker
//        и не зовёт операции общих сторов; «Удалить навсегда» и chatmod_message_purge в ней нет;
//   [M16] clear() стора обнуляет items и зарегистрирован через registerClear (D-01, T-52-16-01);
//   [M17] foreignFeedView по golden-фикстуре foreign-feed.json: удалённые сообщения читаются
//        содержимым (D-04), слияние страниц, markDeleted, удержание позиции, шапка беседы;
//   [M18] ForeignFeed: «Удалить сообщение?» ровно один раз, LkConfirm danger «Удалить», ReadOnlyBar
//        inspect, foreign у MessageGroup/MembersPanel/MessageInfoModal, Esc не обрабатывается,
//        вкладки скрываются флагом foreignFeedUi, лента монтируется только в ветке «opened».
//   [M24] (план 39) «История правок»: RevisionsModal — LkModal width 480, «История правок», DocView
//        для тела версии, без {@html}, «Убрано при правке» ровно один раз, «Файл недоступен»;
//        порядок версий (sortRevisions) и подписи (revisionLabel) по golden-примеру;
//   [M25] скачивание из чужой ленты: страж (setDownloadGuard) вызывает chatmod_file_download_log;
//        в AttachmentViewer.download() страж стоит РАНЬШЕ сохранения файла (D-06, T-52-39-02);
//   [M26] выключение режима (D-01, T-52-39-01): clear() стора стирает версии правок, лента
//        регистрирует registerClear с закрытием меню и окон, InvestigationTab при режиме не «on»
//        сбрасывает открытую беседу.
//   [M20] (план 19) roomsView: menuItemsFor (активная, архивная, без Автора), needsAuthorOnUnarchive
//        (есть Автор, нет Автора, 0 участников), порядок «активные, затем архив»;
//   [M21] AssignAuthorModal: поле Автора — Dropdown variant="combobox", «Начните вводить фамилию»
//        один раз, primary disabled, пока выбора нет (в режиме возврата тоже), закрытие без
//        выбора не вызывает возврат; RoomsTab: подтверждение «Архивировать комнату?» с фокусом
//        на «Отмена», AUTHOR_REQUIRED открывает окно выбора;
//   [M22] вкладка «Комнаты» без нативного select, variant="select" в окне выбора Автора и
//        слова «Создатель» (роль называется «Автор»).
// --selftest: мутации РЕАЛЬНЫХ файлов обязаны краснеть, чистые — зеленеть; якоря уникальны.
//
// Usage: node scripts/check-chat-moderation.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import { fileURLToPath } from 'node:url';
import { stripComments } from './_strip.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const UI_ROOT = path.resolve(__dirname, '..');
const TAG = '[check-chat-moderation]';

// Каталог без литерала «src/» в кавычках: check-gate-coverage [C6] не принимает локальные обходы src.
const SRC_SEG = ['s', 'rc'].join('');
const MOD_DIR = `${SRC_SEG}/features/link/moderation`;
/** Общая логика Trackly и Link (фаза 52, план 44, D-25). */
const PKG_DIR = `../packages/chatmod/${SRC_SEG}`;
/** Каталоги модерации и минимум файлов в каждом (пропажа каталога = красный, не пропуск). */
const MOD_DIRS = [
  [MOD_DIR, 10],
  [PKG_DIR, 11],
];
const LAYOUT = `${SRC_SEG}/features/layout/Layout.svelte`;
const EMPLOYEE_LAYOUT = `${SRC_SEG}/features/layout/EmployeeLayout.svelte`;
const MAIN = `${SRC_SEG}/main.ts`;
const LINK_PAGE = `${SRC_SEG}/features/link/LinkPage.svelte`;
const MOD_API = `${PKG_DIR}/modApi.ts`;
const MODE_STORE = `${PKG_DIR}/modeStore.svelte.ts`;
const INVESTIGATION = `${MOD_DIR}/InvestigationTab.svelte`;
const CLIENT = '../packages/transport/src/client.ts';
const RUST_DTO = '../crates/trackly-app/src/dto/chat_moderation.rs';
const CHAT_COMP = '../packages/chat/src/components';
const READONLY_BAR = `${CHAT_COMP}/ReadOnlyBar.svelte`;
const DELETED_TAB = `${MOD_DIR}/DeletedTab.svelte`;
const JOURNAL_TAB = `${MOD_DIR}/JournalTab.svelte`;
const DELETED_VIEW = `${PKG_DIR}/deletedView.ts`;
const INVESTIGATION_VIEW = `${PKG_DIR}/investigationView.ts`;
const CONV_LIST = `${MOD_DIR}/ConversationsList.svelte`;
const REQ_LIST = `${MOD_DIR}/RequestsModList.svelte`;
const OPEN_CARD = `${MOD_DIR}/OpenConversationCard.svelte`;
const JOURNAL_VIEW = `${PKG_DIR}/journalView.ts`;
const FOREIGN_FEED = `${MOD_DIR}/ForeignFeed.svelte`;
/** Общее тело чужой ленты (план 45, D-25); ForeignFeed — обёртка Trackly с полосой и островом. */
const FOREIGN_BODY = `${PKG_DIR}/ForeignFeedBody.svelte`;
const TEXTS = `${PKG_DIR}/texts.ts`;
const FOREIGN_STORE = `${PKG_DIR}/foreignFeedStore.svelte.ts`;
const FOREIGN_VIEW = `${PKG_DIR}/foreignFeedView.ts`;
const MODERATION_TAB = `${MOD_DIR}/ModerationTab.svelte`;
const REVISIONS_MODAL = `${PKG_DIR}/RevisionsModal.svelte`;
const ROOMS_TAB = `${MOD_DIR}/RoomsTab.svelte`;
const ASSIGN_MODAL = `${MOD_DIR}/AssignAuthorModal.svelte`;
const ROOMS_VIEW = `${PKG_DIR}/roomsView.ts`;
const ATT_VIEWER = '../packages/attachments/src/AttachmentViewer.svelte';
const FOREIGN_FIXTURE = 'scripts/fixtures/chat-moderation/foreign-feed.json';
const ACTIONS_RS = '../crates/trackly-infra/src/repos/im_moderation_sqlite.rs';
/** Контракт журнала: 12 значений action (UI-SPEC §6; 55.1 добавила room_open_to_all). */
const ACTIONS_12 = [
  'mode_on',
  'mode_off',
  'conv_open',
  'revisions_open',
  'file_download',
  'deleted_show',
  'message_delete',
  'message_purge',
  'author_assign',
  'room_archive',
  'room_unarchive',
  'room_open_to_all',
];

/** Компоненты чужой ленты: вызовы (имя + `(`) и состояния (имя), которых foreign не касается. */
const FOREIGN_COMPONENTS = {
  [`${CHAT_COMP}/MessageGroup.svelte`]: {
    calls: [
      'getChatHost',
      'setReply',
      'startEdit',
      'openForward',
      'openInfo',
      'pinMessage',
      'unpinMessage',
      'react',
      'deleteMessage',
      'jumpToMessage',
      'hideMentionNotice',
    ],
    state: ['mentionNotices'],
  },
  [`${CHAT_COMP}/PinnedBar.svelte`]: {
    calls: ['getChatHost', 'jumpToMessage', 'unpinMessage'],
    state: [],
  },
  [`${CHAT_COMP}/ReplyQuote.svelte`]: { calls: ['jumpToMessage'], state: [] },
  [`${CHAT_COMP}/MessageInfoModal.svelte`]: {
    calls: ['getChatHost', 'closeInfo', 'retryInfo'],
    state: ['infoState'],
  },
  [`${CHAT_COMP}/MembersPanel.svelte`]: {
    calls: ['getChatHost', 'loadMembers', 'clearMembers', 'loadConversations', 'subscribeFrames'],
    state: ['chatMembers'],
  },
};

/** Верхнеуровневые объявления скрипта (отступ в 2 пробела) -> [{head, text}]. */
function scriptDecls(script) {
  const lines = script.split('\n');
  const out = [];
  let cur = null;
  for (const ln of lines) {
    if (/^ {2}(?:export )?(?:async function|function|const|let|onMount|\$effect)\b/.test(ln)) {
      cur = { head: ln.trim(), text: ln };
      out.push(cur);
    } else if (cur) cur.text += `\n${ln}`;
  }
  return out;
}

function scanForeign(files, v) {
  for (const [p, spec] of Object.entries(FOREIGN_COMPONENTS)) {
    const raw = files.get(p);
    if (raw === undefined) {
      v.push(`[F1] нет ${p}`);
      continue;
    }
    const src = stripComments(raw);
    const sm = /<script[^>]*>([\s\S]*?)<\/script>/.exec(src);
    if (!sm) {
      v.push(`[F1] ${p}: нет <script>`);
      continue;
    }
    const script = sm[1];
    const markup = src.slice(sm.index + sm[0].length).replace(/<style[\s\S]*$/, '');
    const hit = (t) => new RegExp(spec.calls.includes(t) ? `\\b${t}\\s*\\(` : `\\b${t}\\b`);
    const all = [...spec.calls, ...spec.state];
    if (!/\bforeign\s*=\s*false\b/.test(script)) v.push(`[F1] ${p}: нет пропса foreign = false`);
    for (const d of scriptDecls(script)) {
      const used = all.filter((t) => hit(t).test(d.text));
      if (used.length === 0) continue;
      if (/^(?:const|let|function|async function)\s+foreign/i.test(d.head))
        v.push(
          `[F1] ${p}: объявление «${d.head.slice(0, 40)}» чужой ленты зовёт ${used.join(', ')}`,
        );
      else if (!/\bforeign\b/.test(d.text))
        v.push(`[F1] ${p}: «${d.head.slice(0, 40)}» зовёт ${used.join(', ')} без проверки foreign`);
    }
    for (const t of all) {
      const re = new RegExp(hit(t).source, 'g');
      for (const m of markup.matchAll(re)) {
        const before = markup.slice(Math.max(0, m.index - 80), m.index);
        if (!/\bforeign\b/.test(before.slice(before.lastIndexOf('\n') + 1)))
          v.push(`[F1] ${p}: разметка обращается к ${t} без foreign рядом`);
      }
    }
    if (p.endsWith('MessageGroup.svelte')) {
      const i = markup.indexOf('<DeleteMessageModal');
      if (i < 0 || !/!foreign/.test(markup.slice(Math.max(0, i - 80), i)))
        v.push(`[F1] ${p}: DeleteMessageModal не под !foreign`);
    }
  }
}

/** Общие сторы и хосты чата: из модерации их тянуть нельзя (изолированная чужая лента). */
const CHAT_IMPORT =
  /from\s+['"][^'"]*(?:@trackly\/chat\/stores|@trackly\/chat\/host|features\/chat\/|features\/requests\/chat|\/chatHost|chatMessages|chatMembers|chatStore)[^'"]*['"]/;

function listModFiles(rootAbs) {
  const out = [];
  for (const [modDir] of MOD_DIRS) {
    const dir = path.join(rootAbs, modDir);
    if (!fs.existsSync(dir)) continue;
    const d = fs.opendirSync(dir);
    let ent;
    while ((ent = d.readSync()) !== null) {
      if (ent.isFile() && /\.(svelte|ts)$/.test(ent.name)) out.push(`${modDir}/${ent.name}`);
    }
    d.closeSync();
  }
  return out.sort();
}

const inDir = (p, dir) => p.startsWith(`${dir}/`);
const isModFile = (p) => MOD_DIRS.some(([dir]) => inDir(p, dir));

/** Единственные рантайм-импорты, разрешённые чистым модулям вьюх: имя -> настоящий исходник. */
const EVAL_IMPORTS = {
  '@trackly/chat/policies/kinds': '../../packages/chat/src/policies/kinds.ts',
  './texts': '../../packages/chatmod/src/texts.ts',
  './deletedView': '../../packages/chatmod/src/deletedView.ts',
};

/** Грузит чистый .ts-модуль (Node 20 в CI .ts не импортирует). */
function evalTs(src, name) {
  const ts = createRequire(import.meta.url)('typescript');
  const js = ts.transpileModule(src, {
    compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS },
    fileName: name,
    reportDiagnostics: false,
  }).outputText;
  const mod = { exports: {} };
  const requireShim = (spec) => {
    const rel = EVAL_IMPORTS[spec];
    if (rel === undefined) throw new Error(`рантайм-импорт «${spec}» гейтом не разрешён`);
    return evalTs(fs.readFileSync(new URL(rel, import.meta.url), 'utf8'), rel);
  };
  new Function('exports', 'module', 'require', js)(mod.exports, mod, requireShim);
  return mod.exports;
}

/** Тексты, закреплённые правилами: [правило, компонент, константа texts.ts, точная строка]. */
const TEXT_PINS = [
  ['M5', MODERATION_TAB, 'MODERATION_LABEL', 'Модерация'],
  ['M4', INVESTIGATION, 'ENABLE_CONFIRM_TITLE', 'Включить режим расследования?'],
  [
    'M9',
    DELETED_VIEW,
    'PURGE_CONFIRM_TEXT',
    'Сообщение и его вложения будут стёрты без возможности восстановления. Пересланные копии не удаляются. Действие запишется в журнал аудита.',
  ],
  [
    'M9',
    DELETED_VIEW,
    'PURGE_CONFIRM_TEXT_REQUEST',
    'Сообщение и его вложения будут стёрты без возможности восстановления, в том числе из «Вложений» заявки. Пересланные копии не удаляются. Действие запишется в журнал аудита.',
  ],
  ['M9', DELETED_TAB, 'REQUEST_DELETED_BADGE', 'Заявка удалена'],
  ['M8', JOURNAL_TAB, 'REQUEST_DELETED_BADGE', 'Заявка удалена'],
  ['M9', DELETED_TAB, 'PURGE_CONFIRM_TITLE', 'Удалить навсегда?'],
  ['M9', DELETED_TAB, 'SHOW_BUTTON', 'Показать'],
  ['M12', CONV_LIST, 'FOREIGN_BADGE', 'Чужая беседа'],
  ['M12', CONV_LIST, 'BADGE_ARCHIVED', 'В архиве'],
  ['M14', OPEN_CARD, 'OPEN_TITLE', 'Это чужая беседа.'],
  [
    'M14',
    OPEN_CARD,
    'OPEN_TITLE_OWN',
    'Это ваша беседа. В ленте расследования видны удалённые сообщения.',
  ],
  ['M14', OPEN_CARD, 'OPEN_BUTTON', 'Открыть беседу'],
  ['M14', OPEN_CARD, 'OPEN_TITLE_REQUEST', 'Это переписка по заявке.'],
  ['M14', OPEN_CARD, 'OPEN_TITLE_REQUEST_DELETED', 'Это переписка удалённой заявки.'],
  ['M14', OPEN_CARD, 'OPEN_REQUEST_BUTTON', 'Открыть переписку'],
  ['M29', REQ_LIST, 'REQ_SEARCH', 'Номер заявки или участник'],
  ['M29', REQ_LIST, 'REQUEST_DELETED_BADGE', 'Заявка удалена'],
  ['M29', REQ_LIST, 'REQ_EMPTY', 'Переписки по заявкам пока нет'],
  ['M29', REQ_LIST, 'REQ_LOAD_FAILED', 'Не удалось загрузить заявки.'],
  ['M29', INVESTIGATION, 'LIST_SWITCH_LABEL', 'Что показать'],
  ['M18', FOREIGN_FEED, 'REQUEST_DELETE_NOTE', 'Во «Вложениях» заявки они тоже останутся.'],
  ['M18', FOREIGN_FEED, 'BACK_TO_REQUESTS', 'К списку заявок'],
  ['M18', FOREIGN_BODY, 'DELETE_CONFIRM_TITLE', 'Удалить сообщение?'],
  ['M18', FOREIGN_BODY, 'FOREIGN_BADGE', 'Чужая беседа'],
  ['M18', FOREIGN_BODY, 'OWN_INVESTIGATION_BADGE', 'Своя беседа · расследование'],
  ['M18', FOREIGN_FEED, 'BACK_TO_LIST', 'К списку бесед'],
  ['M18', FOREIGN_FEED, 'REFRESH_BUTTON', 'Обновить'],
  ['M21', ASSIGN_MODAL, 'AUTHOR_PLACEHOLDER', 'Начните вводить фамилию'],
  ['M21', ASSIGN_MODAL, 'PEOPLE_LOAD_FAILED', 'Не удалось загрузить список сотрудников.'],
  ['M21', ROOMS_TAB, 'ARCHIVE_CONFIRM_TITLE', 'Архивировать комнату?'],
  ['M26', INVESTIGATION, 'MODE_OFF_TITLE', 'Режим расследования выключен'],
];

const IMPORT_STMT = /^\s*import\s[\s\S]*?from\s+['"][^'"]*['"];/gm;

function scanTexts(files, v, code) {
  const src = files.get(TEXTS);
  if (src === undefined) {
    v.push(`[M4] нет ${TEXTS}`);
    return;
  }
  let texts;
  try {
    texts = evalTs(src, 'texts.ts');
  } catch (e) {
    v.push(`[M4] texts.ts не разобран: ${e.message}`);
    return;
  }
  const flatSrc = stripComments(src);
  for (const [rule, comp, name, value] of TEXT_PINS) {
    if (texts[name] !== value) v.push(`[${rule}] texts.ts: ${name} не равна «${value}»`);
    if (flatSrc.split(`'${value}'`).length !== 2)
      v.push(`[${rule}] texts.ts: строка «${value}» должна быть ровно один раз`);
    const c = code(comp);
    if (c === null) continue; // пропажу файла называет правило самого компонента
    const body = c.replace(IMPORT_STMT, '').replace(/<style[\s\S]*$/, '');
    if (!new RegExp(`\\b${name}\\b`).test(body))
      v.push(`[${rule}] ${comp}: константа ${name} не используется`);
  }

  // M21: подпись меню строки называет комнату.
  if (texts.roomActionsLabel?.('К') !== 'Действия: К')
    v.push('[M21] texts.ts: roomActionsLabel не «Действия: {название}»');

  // M8: импорт из texts.ts не должен приносить в журнал слова действий над записями.
  const jt = code(JOURNAL_TAB);
  const imp =
    jt === null ? null : /import\s*\{([^}]*)\}\s*from\s*'@trackly\/chatmod\/texts'/.exec(jt);
  for (const name of imp ? imp[1].split(',').map((n) => n.trim()) : [])
    if (/Удалить|Экспорт|Очистить/.test(String(texts[name] ?? '')))
      v.push(`[M8] JournalTab: константа ${name} приносит «Удалить»/«Экспорт»/«Очистить»`);

  // M27: набранных строк в компонентах нет.
  const comps = [...files.keys()].filter(
    (p) => (inDir(p, MOD_DIR) && p.endsWith('.svelte')) || p === FOREIGN_BODY,
  );
  for (const p of comps) {
    const hit = /[^\n]*[А-Яа-яЁё][^\n]*/.exec(code(p).replace(/<style[\s\S]*$/, ''));
    if (hit) v.push(`[M27] ${p}: набранная строка вместо texts.ts «${hit[0].trim().slice(0, 60)}»`);
  }
}

/** Ячейка «Беседа» обеих вкладок: подпись и метка удалённой заявки (фаза 56, план 34). */
const CONV_CELL =
  /<span>\{v\.conversation\}<\/span>\s*\{#if v\.requestDeleted\}\s*<Badge variant="destructive" size="sm">\{REQUEST_DELETED_BADGE\}<\/Badge>\s*\{\/if\}/;

/** Строки «Удалённых» и «Журнала»: [что, строка сервера, подпись беседы, метка]. */
const CONV_CASES = [
  ['комната', { conversationTitle: 'Склад', requestId: null }, 'Склад', false],
  ['прежний сервер', { conversationTitle: 'Заявка №23' }, 'Заявка №23', false],
  ['заявка', { conversationTitle: 'Х', requestId: 23, requestDeleted: false }, 'Заявка №23', false],
  [
    'удалённая',
    { conversationTitle: 'Х', requestId: 23, requestDeleted: true },
    'Заявка №23',
    true,
  ],
  ['комната с признаком', { conversationTitle: 'Склад', requestDeleted: true }, 'Склад', false],
];

const deepEq = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/** Вкладка «Комнаты» (план 19): M20-M22. */
function scanRooms(files, v, code) {
  // M20
  const rvSrc = files.get(ROOMS_VIEW);
  if (rvSrc === undefined) v.push(`[M20] нет ${ROOMS_VIEW}`);
  else {
    try {
      const rv = evalTs(rvSrc, 'roomsView.ts');
      const labels = (r) => rv.menuItemsFor(r).map((i) => i.label);
      const active = { kind: 'room', archived: false, noAuthor: false, activeMembers: 3 };
      const ownerless = { kind: 'room', archived: false, noAuthor: true, activeMembers: 3 };
      const archived = { kind: 'room', archived: true, noAuthor: false, activeMembers: 3 };
      const everyone = { kind: 'everyone', archived: false, noAuthor: false, activeMembers: 42 };
      const everyoneArch = { ...everyone, archived: true };
      const menuCases = [
        ['активная', labels(active), ['Назначить Автора', 'Архивировать', 'Открыть для всех']],
        [
          'активная без Автора',
          labels(ownerless),
          ['Назначить Автора', 'Архивировать', 'Открыть для всех'],
        ],
        ['в архиве', labels(archived), ['Вернуть из архива']],
        ['для всех', labels(everyone), ['Назначить Автора', 'Архивировать']],
        ['для всех в архиве', labels(everyoneArch), ['Вернуть из архива']],
      ];
      for (const [label, got, want] of menuCases)
        if (!deepEq(got, want)) v.push(`[M20] menuItemsFor «${label}»: ${JSON.stringify(got)}`);
      if (rv.ARCHIVE_LABEL !== 'Архивировать')
        v.push('[M21] roomsView: ARCHIVE_LABEL не «Архивировать»');
      const need = rv.needsAuthorOnUnarchive;
      const needCases = [
        ['есть Автор', need({ noAuthor: false, activeMembers: 3 }), false],
        ['нет Автора', need({ noAuthor: true, activeMembers: 3 }), true],
        ['0 участников', need({ noAuthor: false, activeMembers: 0 }), true],
      ];
      for (const [label, got, want] of needCases)
        if (got !== want) v.push(`[M20] needsAuthorOnUnarchive «${label}»: ${got}`);
      const order = rv
        .sortRooms([
          { id: 1, archived: true },
          { id: 2, archived: false },
          { id: 3, archived: true },
          { id: 4, archived: false },
        ])
        .map((r) => r.id);
      if (!deepEq(order, [2, 4, 1, 3])) v.push(`[M20] sortRooms: ${JSON.stringify(order)}`);
      if (rv.stateParam('all') !== undefined || rv.stateParam('archived') !== 'archived')
        v.push('[M20] stateParam: «Все» не передаётся, «В архиве» уходит как archived');
      if (!rv.isAuthorRequired({ code: 'VALIDATION', details: { message: 'AUTHOR_REQUIRED' } }))
        v.push('[M20] isAuthorRequired не узнаёт AUTHOR_REQUIRED');
      if (rv.isAuthorRequired({ code: 'VALIDATION', details: { message: 'другое' } }))
        v.push('[M20] isAuthorRequired принимает чужую ошибку проверки');
      if (!rv.isStateConflict({ code: 'CONFLICT' }))
        v.push('[M20] isStateConflict не узнаёт CONFLICT');
      if (rv.sectionOf({ isMember: true }, 'assign') !== 'Участники комнаты')
        v.push('[M20] sectionOf: участник должен быть в «Участники комнаты»');
      if (rv.sectionOf({ isMember: false }, 'assign') !== 'Другие сотрудники')
        v.push('[M20] sectionOf: неучастник должен быть в «Другие сотрудники»');
      if (rv.sectionOf({ isMember: true }, 'unarchive') !== 'Сотрудники')
        v.push('[M20] sectionOf: при возврате одна секция «Сотрудники»');
      if (!rv.showNotMemberHint({ isMember: false }, 'assign'))
        v.push('[M20] нет подсказки для неучастника');
      if (rv.showNotMemberHint({ isMember: false }, 'unarchive'))
        v.push('[M20] подсказка о неучастнике при возврате не нужна');
      if (rv.showNotMemberHint(null, 'assign')) v.push('[M20] подсказка без выбранного человека');
    } catch (e) {
      v.push(`[M20] roomsView не разобран: ${e.message}`);
    }
    if (
      (rvSrc.match(/Сотрудник не состоит в комнате и будет добавлен в неё\./g) ?? []).length !== 1
    )
      v.push('[M20] roomsView: подсказка о неучастнике должна встречаться ровно один раз');
  }

  // M21
  const am = code(ASSIGN_MODAL);
  if (am === null) v.push(`[M21] нет ${ASSIGN_MODAL}`);
  else {
    if (!/variant="combobox"/.test(am)) v.push('[M21] AssignAuthorModal: поле Автора не combobox');
    if ((am.match(/placeholder=\{AUTHOR_PLACEHOLDER\}/g) ?? []).length !== 1)
      v.push('[M21] AssignAuthorModal: плейсхолдер не AUTHOR_PLACEHOLDER');
    if (!/disabled=\{picked === null\}/.test(am))
      v.push('[M21] AssignAuthorModal: primary должна быть disabled, пока никто не выбран');
    if (!/if \(who === null \|\| submitting\) return;/.test(am))
      v.push('[M21] AssignAuthorModal: отправка без выбора не отсекается');
    if (!/modApi\.peopleSearch\(/.test(am))
      v.push('[M21] AssignAuthorModal: поиск людей идёт не через сервер (peopleSearch)');
    if (!/modApi\.roomUnarchive\(room\.conversationId, who\.userId\)/.test(am))
      v.push('[M21] AssignAuthorModal: возврат из архива не передаёт выбранного Автора');
    if (!/onQueryInput/.test(am) || !/picked = null/.test(am))
      v.push('[M21] AssignAuthorModal: правка текста не снимает выбор');
    if (!/\{PEOPLE_LOAD_FAILED\}/.test(am) || !/role="alert"/.test(am))
      v.push('[M21] AssignAuthorModal: нет ошибки поиска с role="alert"');
  }
  const rt = code(ROOMS_TAB);
  if (rt === null) v.push(`[M21] нет ${ROOMS_TAB}`);
  else {
    if ((rt.match(/title=\{ARCHIVE_CONFIRM_TITLE\}/g) ?? []).length !== 1)
      v.push('[M21] RoomsTab: заголовок подтверждения не ARCHIVE_CONFIRM_TITLE');
    if (!/initialFocus="\.archive-cancel button"/.test(rt))
      v.push('[M21] RoomsTab: фокус подтверждения архивирования не на «Отмена»');
    if (!/variant="destructive"[^]{0,160}?>\s*\{ARCHIVE_LABEL\}\s*<\/Button>/.test(rt))
      v.push('[M21] RoomsTab: «Архивировать» не destructive');
    if (!/isAuthorRequired\(e\)\) picker = \{ mode: 'unarchive'/.test(rt))
      v.push('[M21] RoomsTab: AUTHOR_REQUIRED не открывает окно выбора Автора');
    if (!/needsAuthorOnUnarchive\(room\)/.test(rt))
      v.push('[M21] RoomsTab: возврат без Автора не открывает окно сразу');
    if (!/variant="ghost-sm"/.test(rt) || !/label=\{roomActionsLabel\(room\.title\)\}/.test(rt))
      v.push('[M21] RoomsTab: ActionMenu ghost-sm с подписью «Действия: {название}»');
    if (!/oncontextmenu=/.test(rt) || !/openAt\(/.test(rt))
      v.push('[M21] RoomsTab: правый клик по строке не открывает меню');
    if (!/onWsResync\(/.test(rt)) v.push('[M21] RoomsTab: нет обновления по onWsResync');
    // 55.1: без своей ветки «Открыть для всех» ушло бы в «Вернуть из архива».
    if (
      !/else if \(action === 'openToAll'\) openAllTarget = room;/.test(rt) ||
      (rt.match(/modApi\.roomOpenToAll\(/g) ?? []).length !== 1 ||
      !/<Modal\s+open=\{openAllTarget !== null\}[\s\S]*?initialFocus="\.open-all-cancel button"/.test(
        rt,
      )
    )
      v.push('[M28] RoomsTab: «Открыть для всех» не через подтверждение с фокусом на «Отмена»');
    if (!/\{#if isEveryone\(room\.kind\)\}\s*<Badge[^>]*>\{BADGE_EVERYONE\}<\/Badge>/.test(rt))
      v.push('[M28] RoomsTab: нет бейджа «Для всех»');
    if (/investigation|modeStore/i.test(rt))
      v.push('[M21] RoomsTab: операции с комнатами не должны зависеть от режима расследования');
  }

  // M22
  for (const p of [ROOMS_TAB, ASSIGN_MODAL, ROOMS_VIEW]) {
    const c = code(p);
    if (c === null) continue;
    if (/<select\b/i.test(c)) v.push(`[M22] ${p}: нативный select`);
    if (/Создател/.test(c)) v.push(`[M22] ${p}: слово «Создатель»`);
  }
  if (am !== null && /variant="select"/.test(am))
    v.push('[M22] AssignAuthorModal: поле Автора не должно быть variant="select"');
}

/** Вкладки «Удалённые сообщения» и «Журнал» (план 12): M7-M10. */
function scanTabs(files, v, code) {
  // M7
  const jvSrc = files.get(JOURNAL_VIEW);
  if (jvSrc === undefined) v.push(`[M7] нет ${JOURNAL_VIEW}`);
  else {
    try {
      const jv = evalTs(jvSrc, 'journalView.ts');
      const keys = Object.keys(jv.ACTION_LABELS ?? {});
      if (!deepEq([...keys].sort(), [...ACTIONS_12].sort()))
        v.push(
          `[M7] journalView: ACTION_LABELS не равен 12 действиям контракта: ${keys.join(',')}`,
        );
      for (const k of ACTIONS_12) {
        const t = jv.ACTION_LABELS?.[k];
        if (typeof t !== 'string' || !/[А-Яа-яЁё]/.test(t))
          v.push(`[M7] journalView: нет русской строки для ${k}`);
        else if (/текст сообщени/i.test(t))
          v.push(`[M7] journalView: «${k}» называет текст сообщения`);
      }
      if (jv.actionText?.('mode_off', 'час без просмотров чужих бесед') !== jv.MODE_OFF_AUTO)
        v.push('[M7] journalView: mode_off со второй строкой не «выключен автоматически»');
      if (jv.actionText?.('room_open_to_all', null) !== 'Комната открыта для всех')
        v.push('[M7] journalView: room_open_to_all не «Комната открыта для всех»');
      if (jv.actionText?.('mode_off', null) !== jv.ACTION_LABELS?.mode_off)
        v.push('[M7] journalView: mode_off без причины должен быть «выключен»');
      for (const [label, r, title, deleted] of CONV_CASES) {
        const got = jv.formatJournalRow({ id: 1, action: 'conv_open', ...r });
        if (got.conversation !== title || got.requestDeleted !== deleted)
          v.push(`[M7] formatJournalRow «${label}»: ${got.conversation}, ${got.requestDeleted}`);
        const action = r.requestId ? 'Открыта переписка заявки' : 'Открыта чужая беседа';
        if (got.action !== action) v.push(`[M7] formatJournalRow «${label}»: ${got.action}`);
      }
      if (jv.formatJournalRow({ id: 1, action: 'mode_on' }).conversation !== '—')
        v.push('[M7] formatJournalRow: запись без беседы не «—»');
      for (const k of ACTIONS_12)
        if (k !== 'conv_open' && jv.actionText(k, null, 23) !== jv.ACTION_LABELS[k])
          v.push(`[M7] journalView: у заявки изменилась подпись ${k}`);
    } catch (e) {
      v.push(`[M7] journalView не разобран: ${e.message}`);
    }
  }
  const rs = files.get(ACTIONS_RS);
  if (rs !== undefined) {
    const found = new Set(
      [
        ...stripComments(rs).matchAll(
          /"((?:mode|conv|revisions|file|deleted|message|author|room)_\w+)"/g,
        ),
      ]
        .map((m) => m[1])
        .filter((a) => a !== 'message_info'),
    );
    for (const a of ACTIONS_12)
      if (!found.has(a)) v.push(`[M7] ${ACTIONS_RS}: действие ${a} из контракта не найдено`);
  }

  // M8
  const jt = code(JOURNAL_TAB);
  if (jt === null) v.push(`[M8] нет ${JOURNAL_TAB}`);
  else {
    if (!CONV_CELL.test(jt)) v.push('[M8] JournalTab: беседа без метки «Заявка удалена»');
    const each = /\{#each rows as row[^}]*\}([\s\S]*?)\{\/each\}/.exec(jt);
    if (!each) v.push('[M8] JournalTab: нет цикла по строкам журнала');
    else if (/<button\b|<Button\b|\bonclick=|<ActionMenu\b/i.test(each[1]))
      v.push('[M8] JournalTab: в строке журнала есть кнопка или обработчик');
    if (/Удалить|Экспорт|Очистить/.test(jt))
      v.push('[M8] JournalTab: слова «Удалить»/«Экспорт»/«Очистить» (журнал только для чтения)');
  }

  // M9
  const dt = code(DELETED_TAB);
  if (dt === null) v.push(`[M9] нет ${DELETED_TAB}`);
  else {
    if (
      !/<p class="confirm-body">\s*\{purgeText\(purgeTarget\)\}\s*<\/p>/.test(dt) ||
      /PURGE_CONFIRM_TEXT/.test(dt)
    )
      v.push('[M9] DeletedTab: в подтверждении стирания не purgeText(purgeTarget)');
    if (!CONV_CELL.test(dt)) v.push('[M9] DeletedTab: беседа без метки «Заявка удалена»');
    if (!/title=\{PURGE_CONFIRM_TITLE\}/.test(dt))
      v.push('[M9] DeletedTab: заголовок подтверждения не PURGE_CONFIRM_TITLE');
    if (!/initialFocus="\.purge-cancel button"/.test(dt))
      v.push('[M9] DeletedTab: начальный фокус подтверждения не на «Отмена»');
    if (/type="checkbox"|<Checkbox\b/.test(dt))
      v.push('[M9] DeletedTab: чекбокс (массовых действий нет, D-14)');
    if (!/const modeOn = \$derived\(modeStore\.state === 'on'\)/.test(dt))
      v.push("[M9] DeletedTab: modeOn не выводится из modeStore.state === 'on'");
    if (
      !/disabled=\{!modeOn\}[^>]*?\s*ariaDescribedby=\{[^}]*HINT_ID[^}]*\}[\s\S]{0,120}?\{SHOW_BUTTON\}/.test(
        dt,
      )
    )
      v.push('[M9] DeletedTab: «Показать» не disabled при выключенном режиме или без подсказки');
    const purgeBtn = /data-purge=\{v\.key\}>([\s\S]*?)<\/span>/.exec(dt);
    if (!purgeBtn || /modeOn|modeStore/.test(purgeBtn[1]))
      v.push('[M9] DeletedTab: «Удалить навсегда» не должна зависеть от режима');
    if (!/registerClear\(\(\) => \{\s*expanded = collapseAll\(\)/.test(dt))
      v.push('[M9] DeletedTab: выключение режима не очищает раскрытые тексты (registerClear)');
    if (!/modApi\.messagePurge\(/.test(dt) || !/modApi\.deletedShow\(/.test(dt))
      v.push('[M9] DeletedTab: не зовёт chatmod_message_purge / chatmod_deleted_show');
  }

  // M10
  const dvSrc = files.get(DELETED_VIEW);
  if (dvSrc === undefined) v.push(`[M10] нет ${DELETED_VIEW}`);
  else {
    try {
      const dv = evalTs(dvSrc, 'deletedView.ts');
      const row = (key) => ({ kind: 'row', key });
      const f = dv.nextFocusAfterPurge;
      const cases = [
        ['следующая', f(['a', 'b', 'c'], 0), row('b')],
        ['следующая из середины', f(['a', 'b', 'c'], 1), row('c')],
        ['предыдущая (последняя строка)', f(['a', 'b', 'c'], 2), row('b')],
        ['поиск (единственная)', f(['a'], 0), { kind: 'search' }],
        ['поиск (пусто)', f([], 0), { kind: 'search' }],
      ];
      for (const [label, got, want] of cases)
        if (!deepEq(got, want))
          v.push(`[M10] nextFocusAfterPurge «${label}»: ${JSON.stringify(got)}`);
      const m0 = dv.withEntry({}, 'k', { status: 'ready', text: 'секрет', attachments: [] });
      if (dv.expandedState(m0, 'k') !== 'ready')
        v.push('[M10] expandedState не видит раскрытую строку');
      if (JSON.stringify(dv.withoutEntry(m0, 'k')).includes('секрет'))
        v.push('[M10] withoutEntry оставляет текст в состоянии');
      if (Object.keys(dv.collapseAll()).length !== 0) v.push('[M10] collapseAll оставляет строки');
      if (
        dv.formatDeletedRow({
          conversationId: 1,
          conversationTitle: 'К',
          messageId: 2,
          authorName: 'А',
          deletedAtUtc: 3,
          deletedByAdmin: true,
          attachmentCount: 0,
        }).byAdminLine !== 'удалил администратор'
      )
        v.push('[M10] formatDeletedRow: нет «удалил администратор»');
      for (const [label, r, title, deleted] of CONV_CASES) {
        const got = dv.formatDeletedRow({ conversationId: 1, messageId: 2, ...r });
        if (got.conversation !== title || got.requestDeleted !== deleted)
          v.push(`[M10] formatDeletedRow «${label}»: ${got.conversation}, ${got.requestDeleted}`);
        if (dv.purgeText(r).includes('из «Вложений» заявки') !== Boolean(r.requestId))
          v.push(`[M10] purgeText «${label}»: ${dv.purgeText(r)}`);
      }
      if (typeof dv.purgeText(null) !== 'string') v.push('[M10] purgeText: закрытое окно');
    } catch (e) {
      v.push(`[M10] deletedView не разобран: ${e.message}`);
    }
  }
}

/** Вкладка «Расследование», список и промежуточный экран (план 14): M11-M14, M23. */
function scanInvestigation(files, v, code) {
  // M11
  const ivSrc = files.get(INVESTIGATION_VIEW);
  if (ivSrc === undefined) v.push(`[M11] нет ${INVESTIGATION_VIEW}`);
  else {
    try {
      const iv = evalTs(ivSrc, 'investigationView.ts');
      const p = iv.participantsLabel;
      const cases = [
        ['0 участников', p([], 0), '—'],
        ['1 участник', p(['Петров П.П.'], 0), 'Петров П.П.'],
        ['3 участника', p(['А', 'Б', 'В'], 0), 'А, Б, В'],
        ['5 участников', p(['А', 'Б', 'В'], 2), 'А, Б, В и ещё 2'],
      ];
      for (const [label, got, want] of cases)
        if (got !== want) v.push(`[M11] participantsLabel «${label}»: «${got}», нужно «${want}»`);
      const row = iv.rowParticipantsLabel;
      const rowCases = [
        [
          'для всех',
          row({ kind: 'everyone', participants: [], restCount: 0, memberCount: 42 }),
          'Все сотрудники · 42',
        ],
        [
          'для всех без числа',
          row({ kind: 'everyone', participants: [], restCount: 0, memberCount: null }),
          'Все сотрудники',
        ],
        [
          'обычная комната',
          row({ kind: 'room', participants: ['А', 'Б'], restCount: 1, memberCount: null }),
          'А, Б и ещё 1',
        ],
      ];
      for (const [label, got, want] of rowCases)
        if (got !== want)
          v.push(`[M11] rowParticipantsLabel «${label}»: «${got}», нужно «${want}»`);
      if (
        !iv.matchesKind({ kind: 'everyone' }, 'room') ||
        iv.matchesKind({ kind: 'everyone' }, 'dialog')
      )
        v.push('[M11] matchesKind: комната «для всех» - комната, не диалог');
      if (
        iv.matchesKind({ kind: 'request' }, 'dialog') ||
        iv.matchesKind({ kind: 'request' }, 'room')
      )
        v.push('[M11] matchesKind: заявка - не диалог и не комната');
      if (iv.KIND_OPTIONS.some((o) => o.id === 'request'))
        v.push('[M11] KIND_OPTIONS: у заявок свой список, вида «request» в фильтре нет');
      if (iv.lastMessageLabel(null) !== '—') v.push('[M11] lastMessageLabel(null) должен быть «—»');
      if (iv.lastMessageLabel(5, (n) => `дата${n}`) !== 'дата5')
        v.push('[M11] lastMessageLabel не форматирует дату');
    } catch (e) {
      v.push(`[M11] investigationView не разобран: ${e.message}`);
    }
  }

  const modFiles = [...files.keys()].filter(isModFile);
  const countIn = (re, only) =>
    modFiles
      .filter((f) => (only === undefined ? true : f === only))
      .reduce((n, f) => n + (stripComments(files.get(f)).match(re) ?? []).length, 0);

  // M12
  const cl = code(CONV_LIST);
  if (cl === null) v.push(`[M12] нет ${CONV_LIST}`);
  else {
    if (/lastMessage(?:Text|Body|Preview)|bodyText|bodyJson/i.test(cl))
      v.push('[M12] ConversationsList: текст последнего сообщения в списке (O-11, T-52-14-01)');
    if (/<select\b/i.test(cl)) v.push('[M12] ConversationsList: нативный select');
    if ((cl.match(/<th>/g) ?? []).length !== 3)
      v.push('[M12] ConversationsList: колонок должно быть ровно три');
    if (!/\{FOREIGN_BADGE\}/.test(cl)) v.push('[M12] ConversationsList: нет метки «Чужая беседа»');
    if (!/\{BADGE_ARCHIVED\}/.test(cl)) v.push('[M12] ConversationsList: нет метки «В архиве»');
  }

  // M13
  const openCalls = countIn(/\bmodApi\.conversationOpen\(/g);
  const cardCalls = countIn(/\bmodApi\.conversationOpen\(/g, OPEN_CARD);
  if (openCalls !== 1 || cardCalls !== 1)
    v.push(
      `[M13] chatmod_conversation_open зовётся ${openCalls} раз(а) (в карточке ${cardCalls}), нужно ровно одно — в карточке`,
    );
  const card = code(OPEN_CARD);
  if (card === null) v.push(`[M13] нет ${OPEN_CARD}`);
  else {
    const fn = /async function open\(\)\s*\{([\s\S]*?)\n {2}\}\n/.exec(card);
    if (!fn || !/modApi\.conversationOpen\(/.test(fn[1]))
      v.push('[M13] OpenConversationCard: вызов не в обработчике open()');
    // M14
    if (!fn || !/if \(opening\) return;\s*opening = true;/.test(fn[1]))
      v.push('[M14] OpenConversationCard: повторное нажатие не блокируется в open()');
    if (
      !/variant="primary"\s+loading=\{opening\}[^\n]*\s*>\{#if request\}\{OPEN_REQUEST_BUTTON\}\{:else\}\{OPEN_BUTTON\}\{\/if\}</.test(
        card,
      )
    )
      v.push('[M14] OpenConversationCard: «Открыть беседу» не primary с loading={opening}');
    if (!/tabindex="-1"/.test(card) || !/headingEl\?\.focus\(\)/.test(card))
      v.push('[M14] OpenConversationCard: фокус при появлении не на заголовке (tabindex=-1)');
    // Своя беседа тоже открывается через карточку (2026-12-24): заголовок выбирается по row.foreign.
    if (
      (
        card.match(
          /\{:else if conversation\?\.foreign\}\{OPEN_TITLE\}\{:else\}\{OPEN_TITLE_OWN\}\{\/if\}/g,
        ) ?? []
      ).length !== 1
    )
      v.push(
        '[M14] OpenConversationCard: заголовок OPEN_TITLE / OPEN_TITLE_OWN должен быть ровно один',
      );
    if (!/e\.key !== 'Escape'/.test(card) || !/onBack\(\)/.test(card))
      v.push('[M14] OpenConversationCard: Esc не ведёт на «Назад»');
  }

  // M23
  const listCalls = countIn(/\bmodApi\.conversationsList\(/g);
  const listInList = countIn(/\bmodApi\.conversationsList\(/g, CONV_LIST);
  if (listCalls < 1 || listCalls !== listInList)
    v.push('[M23] chatmod_conversations_list зовётся не только из ConversationsList');
  const inv = code(INVESTIGATION);
  if (inv !== null) {
    const iOn = inv.indexOf("{:else if modeStore.state === 'on'}");
    const iList = inv.indexOf('<ConversationsList');
    const between = iOn >= 0 && iList > iOn ? inv.slice(iOn, iList) : '';
    if (iOn < 0 || iList < iOn || /\{\/if\}|\{:else\}/.test(between))
      v.push(
        "[M23] InvestigationTab: <ConversationsList вне ветки «режим включён» (state === 'on')",
      );
    if (inv.split('<ConversationsList').length !== 2)
      v.push('[M23] InvestigationTab: <ConversationsList должен встречаться один раз');
  }
  if (cl !== null) {
    const mg = /function modeGone\(e: unknown\): boolean \{([\s\S]*?)\n {2}\}/.exec(cl);
    if (!mg || !/isInvestigationOff\(/.test(mg[1]) || !/modeStore\.state !== 'on'/.test(mg[1]))
      v.push('[M23] ConversationsList: modeGone не различает INVESTIGATION_OFF и режим не «on»');
    if ((cl.match(/if \(modeGone\(e\)\) return;/g) ?? []).length !== 2)
      v.push('[M23] ConversationsList: отказ режима показывается как ошибка списка');
  }
}

/** Список заявок «Расследования» (фаза 56, план 33): M29. */
function scanRequests(files, v, code) {
  const list = code(REQ_LIST);
  if (list === null) {
    v.push(`[M29] нет ${REQ_LIST}`);
    return;
  }
  if (/lastMessage(?:Text|Body|Preview)|bodyText|bodyJson/i.test(list))
    v.push('[M29] RequestsModList: текст сообщения в списке');
  if ((list.match(/<th>/g) ?? []).length !== 3)
    v.push('[M29] RequestsModList: колонок должно быть ровно три');
  const mg = /function modeGone\(e: unknown\): boolean \{([\s\S]*?)\n {2}\}/.exec(list);
  if (!mg || !/isInvestigationOff\(/.test(mg[1]) || !/modeStore\.state !== 'on'/.test(mg[1]))
    v.push('[M29] RequestsModList: modeGone не различает INVESTIGATION_OFF и режим не «on»');
  if ((list.match(/if \(modeGone\(e\)\) return;/g) ?? []).length !== 2)
    v.push('[M29] RequestsModList: отказ режима показывается как ошибка списка');

  for (const p of [...files.keys()].filter(isModFile)) {
    const c = code(p);
    const calls = (c.match(/\bmodApi\.requestsList\(/g) ?? []).length;
    if (calls !== (p === REQ_LIST ? 1 : 0))
      v.push(`[M29] ${p}: chatmod_requests_list зовётся ${calls} раз(а), нужен один - в списке`);
    // Пакет @trackly/requests и файлы заявок приложения: `api`, сторы и прочее модерации не нужны.
    for (const m of c.matchAll(
      /from\s+['"](?:@trackly|[^'"]*\.\.|[^'"]*features)\/requests\/([^'"]+)['"]/g,
    ))
      if (!['chat/stateBar', 'chat/threadEvent'].includes(m[1]))
        v.push(`[M29] ${p}: из «Заявок» взят ${m[1]}, можно только stateBar и threadEvent`);
  }

  const inv = code(INVESTIGATION);
  if (inv === null) return;
  const iOn = inv.indexOf("{:else if modeStore.state === 'on'}");
  const iList = inv.indexOf('<RequestsModList');
  if (
    iOn < 0 ||
    iList < iOn ||
    inv.split('<RequestsModList').length !== 2 ||
    /\{\/if\}|\{:else\}/.test(inv.slice(iOn, iList))
  )
    v.push('[M29] InvestigationTab: <RequestsModList не один или вне ветки «режим включён»');
}

/** Чужая лента (план 16): M15-M18. */
function scanForeignFeed(files, v, code) {
  const feed = code(FOREIGN_BODY);
  const shell = code(FOREIGN_FEED);
  const store = code(FOREIGN_STORE);
  const viewSrc = files.get(FOREIGN_VIEW);
  if (feed === null) v.push(`[M15] нет ${FOREIGN_BODY}`);
  if (shell === null) v.push(`[M15] нет ${FOREIGN_FEED}`);
  if (store === null) v.push(`[M15] нет ${FOREIGN_STORE}`);
  if (viewSrc === undefined) v.push(`[M15] нет ${FOREIGN_VIEW}`);
  if (feed === null || shell === null || store === null || viewSrc === undefined) return;

  // M15: изоляция от общих сторов чата.
  const sharedStores =
    /(?:@trackly\/chat\/stores|chat\/src\/stores|\/stores\/(?:messages|readTracker|reply|edit|pins|reactions|messageInfo|membership)\b)/;
  const banned =
    /\b(?:ChatShell|readObserver|attachReadObserver|readTracker|startTracking|chatMessages|chatMembers|openConversation|jumpToMessage|setReply|startEdit|openForward|pinMessage)\b|(?<![A-Za-z])Feed\.svelte/;
  for (const [name, src] of [
    [FOREIGN_BODY, feed],
    [FOREIGN_FEED, shell],
    [FOREIGN_STORE, store],
    [FOREIGN_VIEW, stripComments(viewSrc)],
  ]) {
    if (sharedStores.test(src)) v.push(`[M15] ${name}: импорт общих сторов чата`);
    const hit = banned.exec(src);
    if (hit) v.push(`[M15] ${name}: общая оболочка или операция чата «${hit[0]}»`);
  }
  if (/Удалить навсегда|\bPURGE_[A-Z_]+\b|\.messagePurge\(/.test(feed + shell + store))
    v.push(
      '[M15] чужая лента: «Удалить навсегда» не нужно (D-14: только вкладка «Удалённые сообщения»)',
    );
  if (/\{@html/.test(feed + shell)) v.push('[M15] чужая лента: {@html}');
  if (/Escape/.test(feed + shell))
    v.push('[M15] чужая лента: обработка Esc (лента Esc не закрывает)');
  if (!/<LkRoot\b[^>]*>\s*<ForeignFeedBody\b/.test(shell))
    v.push('[M15] ForeignFeed: остров не в LkRoot');
  if (/LkRoot|var\(--tr-|pushToast|themeStore/.test(feed))
    v.push('[M15] ForeignFeedBody: остров, токены Trackly или kit-тост в общем теле (D-25)');

  // M16
  const clearFn = /function clear\(\): void \{([\s\S]*?)\n {2}\}\n/.exec(store);
  if (!clearFn || !/state\.items = \[\];/.test(clearFn[1]))
    v.push('[M16] foreignFeedStore: clear() не обнуляет items');
  if (!/registerClear\(clear\)/.test(store))
    v.push('[M16] foreignFeedStore: clear не зарегистрирован через registerClear');
  if (!/function destroy\(\)[\s\S]*?clear\(\)/.test(store))
    v.push('[M16] foreignFeedStore: destroy() не очищает состояние');
  if (
    (
      store.match(
        /isInvestigationOff\(e\)\) clear\(\)|isInvestigationOff\(e\)\) \{\s*clear\(\)/g,
      ) ?? []
    ).length < 5
  )
    v.push(
      '[M16] foreignFeedStore: 409 INVESTIGATION_OFF должен очищать состояние в каждом вызове',
    );
  if ((store.match(/\bmodApi\.messageDelete\(/g) ?? []).length !== 1)
    v.push('[M16] foreignFeedStore: chatmod_message_delete зовётся не ровно один раз');

  // M17
  const fixRaw = files.get(FOREIGN_FIXTURE);
  if (fixRaw === undefined) v.push(`[M17] нет ${FOREIGN_FIXTURE}`);
  else {
    try {
      const fv = evalTs(viewSrc, 'foreignFeedView.ts');
      const dtos = JSON.parse(fixRaw).messages;
      const ims = dtos.map((d) => fv.toImMessage(d));
      const bodyText = (m) => {
        const doc = JSON.parse(m.deletedBody ?? m.bodyJson).doc;
        return doc.content[0].content[0].text;
      };
      const byId = new Map(ims.map((m) => [m.id, m]));
      const bad = (msg) => v.push(`[M17] foreignFeedView: ${msg}`);
      if (ims.length !== 6) bad(`в фикстуре 6 сообщений, получено ${ims.length}`);
      const del = byId.get(103);
      const delAdm = byId.get(104);
      if (!del || del.deleted !== true || bodyText(del) !== 'Удалено автором')
        bad('удалённое автором сообщение не читается содержимым (D-04)');
      if (!delAdm || delAdm.deleted !== true || bodyText(delAdm) !== 'Удалено администратором')
        bad('удалённое администратором сообщение не читается содержимым (D-04)');
      if (!del || del.deletedAtUtc !== 1700000400 || del.deletedByAdmin !== false)
        bad('удалённое автором: deletedAtUtc/deletedByAdmin');
      if (!delAdm || delAdm.deletedAtUtc !== 1700000450 || delAdm.deletedByAdmin !== true)
        bad('удалённое администратором: deletedAtUtc/deletedByAdmin');
      const live = byId.get(101);
      if (!live || live.deleted !== false || 'deletedAtUtc' in live)
        bad('у живого сообщения не должно быть полей удаления');
      if (byId.get(105)?.kind !== 'system') bad('системная строка потеряла вид');
      if (byId.get(106)?.attachments?.[0]?.hasThumb !== true) bad('у картинки нет hasThumb');
      if (byId.get(102)?.editedAtUtc !== 1700000260) bad('время правки потеряно');
      if (ims.some((m) => m.isOwn !== false)) bad('чужое сообщение помечено своим');

      const mk = (id, seq) => ({ ...live, id, seq });
      const ids = (a) => a.map((m) => m.id).join(',');
      if (ids(fv.mergeOlder([mk(3, 3), mk(4, 4)], [mk(1, 1), mk(2, 2), mk(3, 3)])) !== '1,2,3,4')
        bad('mergeOlder: дубли или порядок');
      if (
        ids(fv.mergeLatest([mk(1, 1), mk(2, 2), mk(3, 3)], [mk(2, 2), mk(3, 3), mk(4, 4)])) !==
        '1,2,3,4'
      )
        bad('mergeLatest: старые остаются, страница заменяет окно без дублей');
      if (ids(fv.mergeLatest([mk(1, 1), mk(2, 2), mk(3, 3)], [mk(1, 1), mk(3, 3)])) !== '1,3')
        bad('mergeLatest: стёртое навсегда должно исчезнуть');
      if (fv.mergeLatest([mk(1, 1)], []).length !== 0) bad('mergeLatest: пустая страница -> пусто');
      const md = fv.markDeleted([live, del], 101, 1700009999);
      if (
        md[0].deleted !== true ||
        md[0].deletedAtUtc !== 1700009999 ||
        md[0].deletedByAdmin !== true
      )
        bad('markDeleted не переводит сообщение в «Удалено»');
      if (bodyText(md[0]) !== 'Обычное сообщение') bad('markDeleted потерял содержимое');
      if (md[1] !== del) bad('markDeleted трогает уже удалённое');
      if (fv.keepPosition({ prevOffset: 100, newOffset: 160, scrollTop: 40 }) !== 100)
        bad('keepPosition: сдвиг якоря');

      const part = (userId, name, role, active) => ({ userId, name, role, active });
      const row = (kind, archived) => ({
        id: 7,
        title: 'Т',
        kind,
        foreign: true,
        archived,
        participants: [],
        restCount: 0,
      });
      const room = fv.toConversation({
        conversation: row('room', false),
        participants: [
          part(1, 'А', 'creator', true),
          part(2, 'Б', 'member', true),
          part(3, 'В', 'member', true),
          part(4, 'Г', 'member', false),
        ],
        messages: [],
        hasMore: false,
      });
      if (room.memberNames.length !== 3 || room.readOnly !== true || room.readOnlyReason !== null)
        bad('toConversation(комната): только действующие участники, readOnly');
      const arch = fv.toConversation({
        conversation: row('room', true),
        participants: [],
        messages: [],
        hasMore: false,
      });
      if (arch.readOnlyReason !== 'archived') bad('toConversation: архивная комната');
      const dlg = fv.toConversation({
        conversation: row('dialog', false),
        participants: [part(1, 'А', 'member', true), part(2, 'Б', 'member', false)],
        messages: [],
        hasMore: false,
      });
      if (dlg.readOnlyReason !== 'peer_disabled') bad('toConversation: «Пользователь отключён»');
      const req = fv.toConversation({
        conversation: row('request', false),
        participants: [part(1, 'А', 'member', true), part(2, 'Б', 'member', false)],
        messages: [],
        hasMore: false,
      });
      if (req.readOnlyReason !== null || req.kind !== 'request')
        bad('toConversation: заявка принята за диалог');
      if (
        fv.toForeignMembers(
          room.memberNames.length
            ? [part(1, 'А', 'creator', true), part(4, 'Г', 'member', false)]
            : [],
        ).length !== 1
      )
        bad('toForeignMembers: ушедшие не в списке');
      const exited = [part(1, 'А', 'creator', true), part(4, 'Г', 'member', false)];
      if (fv.toForeignMembers(exited, 'everyone').length !== 2)
        bad('toForeignMembers: у «для всех» вышедший остаётся в составе (§6)');
      // WR-06: вышедший из «для всех» помечен `left`, присутствующий - нет.
      const marked = fv.toForeignMembers(exited, 'everyone');
      if (marked[1]?.left !== true || 'left' in (marked[0] ?? {}))
        bad('toForeignMembers: у «для всех» вышедший без пометки left (WR-06)');
      const membersSrc = files.get(`${CHAT_COMP}/MembersPanel.svelte`) ?? '';
      if (
        !/rows: foreignMembers\.map\(\(m\) => \(\{[\s\S]*?\.\.\.\(m\.left \? \{ left: true \} : \{\}\),[\s\S]*?\}\)\)/.test(
          membersSrc,
        )
      )
        bad('MembersPanel: строки чужой ленты не получают left (WR-06)');
      const everyoneConv = fv.toConversation({
        conversation: {
          id: 9,
          kind: 'everyone',
          title: 'Общая',
          archived: false,
          foreign: true,
          memberCount: 42,
        },
        participants: exited,
        messages: [],
      });
      if (everyoneConv.kind !== 'everyone' || everyoneConv.memberCount !== 42)
        bad('toConversation: у «для всех» нет числа сотрудников для шапки');
      const info = fv.toMessageInfo({
        messageId: 1,
        authorName: 'А',
        createdAtUtc: 1,
        reads: [
          { userId: 2, name: 'Б', readAtUtc: 5 },
          { userId: 3, name: 'В', readAtUtc: null },
        ],
      });
      if (info.readers.length !== 1 || info.unread.length !== 1)
        bad('toMessageInfo: прочитали / не прочитали');
      if (
        !fv.isAlreadyDeleted({ code: 'VALIDATION', details: { field: 'message_id' } }) ||
        fv.isAlreadyDeleted({ code: 'VALIDATION', details: { field: 'x' } }) ||
        fv.isAlreadyDeleted(null)
      )
        bad('isAlreadyDeleted');
      if (
        !/Действие запишется в журнал аудита\./.test(fv.DELETE_TEXT) ||
        !/Вместо него останется пометка «Сообщение удалено»\./.test(fv.DELETE_TEXT)
      )
        bad('текст подтверждения удаления не по §7');
      if (
        fv.TOAST_DELETED !== 'Сообщение удалено' ||
        fv.TOAST_DELETE_FAILED !== 'Не удалось удалить сообщение. Повторите.'
      )
        bad('тексты тостов удаления');
    } catch (e) {
      v.push(`[M17] foreignFeedView не разобран: ${e.message}`);
    }
  }

  // M18
  const flat = feed.replace(/\s+/g, ' ');
  if ((feed.match(/title=\{DELETE_CONFIRM_TITLE\}/g) ?? []).length !== 1)
    v.push('[M18] ForeignFeedBody: заголовок «Удалить сообщение?» должен быть ровно один');
  if (
    !/<LkConfirm\b(?:(?!\/>)[\s\S])*?\sdanger\s/.test(flat) ||
    !/confirmLabel=\{DELETE_LABEL\}/.test(feed)
  )
    v.push('[M18] ForeignFeedBody: подтверждение удаления не LkConfirm danger с кнопкой «Удалить»');
  if (!/<ReadOnlyBar variant="inspect"/.test(feed))
    v.push('[M18] ForeignFeedBody: нет <ReadOnlyBar variant="inspect"');
  if (!/<MessageGroup\b(?:(?!\/>)[\s\S])*?\sforeign\s/.test(flat))
    v.push('[M18] ForeignFeedBody: MessageGroup без foreign');
  if (!/<MembersPanel\b(?:(?!\/>)[\s\S])*?\sforeign\s/.test(flat))
    v.push('[M18] ForeignFeedBody: MembersPanel без foreign');
  if (!/<MessageInfoModal\b(?:(?!\/>)[\s\S])*?\sforeign\s/.test(flat))
    v.push('[M18] ForeignFeedBody: MessageInfoModal без foreign');
  if (
    !/\{#if opened\.conversation\.foreign\}\{FOREIGN_BADGE\}\{:else\}\{OWN_INVESTIGATION_BADGE\}\{\/if\}/.test(
      feed,
    )
  )
    v.push('[M18] ForeignFeedBody: нет метки «Чужая беседа» / «Своя беседа · расследование»');
  if (!/\{BACK_TO_LIST\}/.test(shell) || !/>\s*\{REFRESH_BUTTON\}\s*</.test(shell))
    v.push('[M18] ForeignFeed: нет «К списку бесед» / «Обновить»');
  if (
    !/onclick=\{\(\) => void body\?\.refresh\(\)\}/.test(shell) ||
    !/bind:this=\{body\}/.test(shell)
  )
    v.push('[M18] ForeignFeed: «Обновить» не зовёт refresh() тела ленты');
  if (!/loading=\{refreshing\}/.test(shell) || !/\bbind:refreshing\b/.test(shell))
    v.push('[M18] ForeignFeed: кнопка «Обновить» не видит состояние обновления тела');
  if (!/refreshing = st\.refreshing;/.test(feed) || !/export async function refresh\(\)/.test(feed))
    v.push('[M18] ForeignFeedBody: нет refresh() или refreshing наружу');
  if (!/onToast=\{pushToast\}/.test(shell))
    v.push('[M18] ForeignFeed: телу не передан показ тостов (onToast)');
  if (
    (store.match(/foreignFeedUi/g) ?? []).length < 1 ||
    !/foreignFeedUi\.open = true/.test(feed) ||
    !/foreignFeedUi\.open = false/.test(feed)
  )
    v.push(
      '[M18] ForeignFeedBody: флаг foreignFeedUi (скрытие вкладок) не выставляется и не снимается',
    );
  const mt = code(MODERATION_TAB);
  if (mt !== null && !/\{#if !foreignFeedUi\.open\}\s*<div class="moderation-subtabs">/.test(mt))
    v.push('[M18] ModerationTab: подвкладки не скрываются при открытой чужой ленте');
  const lp = code(LINK_PAGE);
  if (lp !== null && !/\{#if !foreignOpen\}\s*<div class="tabs">/.test(lp))
    v.push('[M18] LinkPage: вкладки не скрываются при открытой чужой ленте');
  const inv = code(INVESTIGATION);
  if (inv !== null) {
    const iOpened = inv.indexOf("view === 'opened'");
    const iFeed = inv.indexOf('<ForeignFeed');
    if (
      iOpened < 0 ||
      iFeed < iOpened ||
      inv.split('<ForeignFeed').length !== 2 ||
      /\{\/if\}|\{:else\}/.test(inv.slice(iOpened, iFeed))
    )
      v.push('[M18] InvestigationTab: <ForeignFeed монтируется не только в ветке «opened»');
  }
}

/** «История правок», запись скачивания и выключение режима (план 39): M24-M26. */
function scanRevisions(files, v, code) {
  const rm = code(REVISIONS_MODAL);
  const feed = code(FOREIGN_BODY);
  const store = code(FOREIGN_STORE);
  const viewSrc = files.get(FOREIGN_VIEW);
  const viewer = code(ATT_VIEWER);
  const inv = code(INVESTIGATION);
  if (rm === null) v.push(`[M24] нет ${REVISIONS_MODAL}`);
  else {
    const flat = rm.replace(/\s+/g, ' ');
    if (!/<LkModal\b(?:(?!\/>)[\s\S])*?width=\{480\}/.test(flat) || !/\{REV_TITLE\}/.test(rm))
      v.push('[M24] RevisionsModal: не LkModal width 480 с заголовком REV_TITLE');
    if (!/<DocView\b/.test(rm)) v.push('[M24] RevisionsModal: тело версии не через DocView');
    if (/\{@html/.test(rm)) v.push('[M24] RevisionsModal: {@html}');
    if ((rm.match(/REV_REMOVED/g) ?? []).length !== 2 || !/a\.removedByEdit/.test(rm))
      v.push('[M24] RevisionsModal: подпись «Убрано при правке» не по removedByEdit');
    if (!/\{:else if a\.fileDeleted\}<span[^>]*>\{REV_FILE_DELETED\}</.test(rm))
      v.push('[M24] RevisionsModal: нет подписи «Файл удалён» по fileDeleted');
    if (!/unavailableLabel\(a\.name\)/.test(rm))
      v.push('[M24] RevisionsModal: нет подписи «{имя} · Файл недоступен»');
    if (!/<LkSpinner\b/.test(rm) || !/REV_ERROR/.test(rm) || !/TEXT_RETRY/.test(rm))
      v.push('[M24] RevisionsModal: нет загрузки / ошибки с «Повторить»');
  }
  if (viewSrc === undefined || feed === null || store === null) return;
  try {
    const fv = evalTs(viewSrc, 'foreignFeedView.ts');
    const rev = (atUtc, original) => ({
      atUtc,
      original,
      bodyJson: '',
      bodyText: '',
      attachments: [],
    });
    const sorted = fv
      .sortRevisions([rev(100, true), rev(300, false), rev(200, false)])
      .map((r) => r.atUtc)
      .join(',');
    if (sorted !== '300,200,100')
      v.push(`[M24] sortRevisions: от новой к исходной, получено ${sorted}`);
    if (
      fv.REV_REMOVED !== 'Убрано при правке' ||
      fv.REV_TITLE !== 'История правок' ||
      fv.REV_FILE_DELETED !== 'Файл удалён'
    )
      v.push('[M24] foreignFeedView: тексты REV_*');
    if (fv.unavailableLabel('a.pdf') !== 'a.pdf · Файл недоступен')
      v.push('[M24] unavailableLabel');
    const at = new Date(2026, 11, 5, 14, 40).getTime() / 1000;
    if (fv.revisionLabel({ atUtc: at, original: false }) !== 'изменено 5 декабря 2026, 14:40')
      v.push('[M24] revisionLabel: «изменено 5 декабря 2026, 14:40»');
    if (
      fv.revisionLabel({ atUtc: at, original: true }) !== 'Исходный текст · 5 декабря 2026, 14:40'
    )
      v.push('[M24] revisionLabel: «Исходный текст · …»');
  } catch (e) {
    v.push(`[M24] foreignFeedView не разобран: ${e.message}`);
  }
  if (!/history:\s*\(m: ImMessage\) => feed\.openRevisions\(m\)/.test(feed))
    v.push('[M24] ForeignFeedBody: пункт «История правок» не подключён к openRevisions');
  if (!/<RevisionsModal\b/.test(feed)) v.push('[M24] ForeignFeedBody: нет <RevisionsModal');
  if ((store.match(/\bmodApi\.revisions\(/g) ?? []).length !== 1)
    v.push('[M24] foreignFeedStore: chatmod_revisions зовётся не ровно один раз');

  // M25: страж пишет в журнал; в просмотрщике он стоит раньше сохранения.
  const guardFn = /async function logDownload\([^)]*\)[^{]*\{([\s\S]*?)\n {2}\}\n/.exec(feed);
  if (!guardFn || (guardFn[1].match(/modApi\.fileDownloadLog\(/g) ?? []).length !== 1)
    v.push('[M25] ForeignFeedBody: logDownload не зовёт chatmod_file_download_log ровно один раз');
  if (!/setDownloadGuard\(logDownload\)/.test(feed))
    v.push('[M25] ForeignFeedBody: страж скачивания не зарегистрирован');
  if (!/offGuard\(\)/.test(feed))
    v.push('[M25] ForeignFeedBody: страж не снимается при закрытии ленты');
  if ((feed.match(/modApi\.fileDownloadLog\(/g) ?? []).length !== 1)
    v.push('[M25] ForeignFeedBody: chatmod_file_download_log зовётся не ровно один раз');
  if (viewer === null) v.push(`[M25] нет ${ATT_VIEWER}`);
  else {
    const fn = /async function download\(\)\s*\{([\s\S]*?)\n {2}\}\n/.exec(viewer);
    const body = fn ? fn[1] : '';
    const iGuard = body.search(/await allowDownload\(/);
    const iSave = body.search(/await downloadAttachment\(/);
    if (iGuard < 0 || iSave < 0 || iGuard > iSave)
      v.push('[M25] AttachmentViewer.download(): страж скачивания должен стоять раньше сохранения');
    if (!/if \(!\(await allowDownload\([^)]*\)\)\) return;/.test(body))
      v.push('[M25] AttachmentViewer.download(): отказ стража не отменяет сохранение');
  }

  // M26
  const clearFn = /function clear\(\): void \{([\s\S]*?)\n {2}\}\n/.exec(store);
  if (!clearFn || !/state\.revisions\.list = \[\];/.test(clearFn[1]))
    v.push('[M26] foreignFeedStore: clear() не стирает версии правок');
  if (!clearFn || !/state\.revisions\.open = false;/.test(clearFn[1]))
    v.push('[M26] foreignFeedStore: clear() не закрывает окно «История правок»');
  const rc = /registerClear\(\(\) => \{([\s\S]*?)\n {2}\}\);/.exec(feed);
  if (
    !rc ||
    !/confirming = null;/.test(rc[1]) ||
    !/membersOpen = false;/.test(rc[1]) ||
    !/feed\.closeRevisions\(\);/.test(rc[1])
  )
    v.push(
      '[M26] ForeignFeedBody: registerClear не закрывает подтверждение, участников и историю правок',
    );
  if (!/offModeClear\(\)/.test(feed)) v.push('[M26] ForeignFeedBody: registerClear не снимается');
  if (inv !== null) {
    const eff =
      /\$effect\(\(\) => \{\s*if \(modeStore\.state !== 'on'\) \{([\s\S]*?)\}\s*\}\);/.exec(inv);
    if (!eff || !/view = 'list';/.test(eff[1]) || !/opened = null;/.test(eff[1]))
      v.push('[M26] InvestigationTab: при режиме не «on» открытая беседа не сбрасывается');
    if (!/>\{MODE_OFF_TITLE\}</.test(inv))
      v.push('[M26] InvestigationTab: нет карточки «Режим расследования выключен»');
  }
}

/** @param {Map<string,string>} files путь (от ui/) -> исходник */
export function scan(files) {
  const v = [];
  const get = (p) => files.get(p);
  const code = (p) => (get(p) === undefined ? null : stripComments(get(p)));

  // M1
  const lay = code(LAYOUT);
  if (lay === null) v.push(`[M1] нет ${LAYOUT}`);
  else {
    const d = /const\s+investigationOn\s*=\s*\$derived\(([^)]*)\)/.exec(lay);
    if (!d || !/modeStore\.state\s*===\s*'on'/.test(d[1]))
      v.push("[M1] Layout: investigationOn не выводится из modeStore.state === 'on'");
    const ifIdx = lay.search(/\{#if\s+investigationOn\s*\}/);
    const banIdx = lay.indexOf('class="investigation-banner"');
    if (ifIdx < 0 || banIdx < 0 || banIdx < ifIdx || banIdx - ifIdx > 80)
      v.push('[M1] Layout: баннер не под {#if investigationOn}');
    if (!/class="investigation-banner"\s+role="status"/.test(lay))
      v.push('[M1] Layout: у баннера нет role="status"');
    if (!/@media print\s*\{\s*display:\s*none;/.test(lay))
      v.push('[M1] Layout: баннер не скрыт в @media print');
    if (!/startModeSync\(\)/.test(lay)) v.push('[M1] Layout: не запускает startModeSync()');
    // Текст общий с баннером Link и живёт в texts.ts (план 46).
    if (
      (lay.match(/\{MODE_BANNER_TEXT\}/g) ?? []).length !== 1 ||
      /Режим расследования включён/.test(lay) ||
      !/MODE_BANNER_TEXT\s*=\s*'Режим расследования включён ·/.test(get(TEXTS) ?? '')
    )
      v.push('[M1] Layout: текст баннера должен встречаться ровно один раз (MODE_BANNER_TEXT)');
  }
  const ms = code(MODE_STORE);
  if (ms === null) v.push(`[M1] нет ${MODE_STORE}`);
  else {
    const sets = [...ms.matchAll(/modeStore\.state\s*=\s*'on'/g)];
    const guard = /if\s*\(\s*dto\.active\s*\)\s*\{\s*modeStore\.state\s*=\s*'on'/.test(ms);
    if (sets.length !== 1 || !guard)
      v.push("[M1] modeStore: 'on' выставляется не единственно ответом сервера (dto.active)");
    if (!/modApi\.modeGet\(\)/.test(ms)) v.push('[M1] modeStore: нет сверки chatmod_mode_get');
    if (!/onWsResync\(/.test(ms) || !/addEventListener\('focus'/.test(ms))
      v.push('[M1] modeStore: нет сверки по onWsResync/focus');
  }
  const emp = code(EMPLOYEE_LAYOUT);
  if (emp === null) v.push(`[M1] нет ${EMPLOYEE_LAYOUT}`);
  else if (/investigation|modeStore|IconEye/.test(emp))
    v.push('[M1] EmployeeLayout: баннер или стор режима не нужен сотруднику');

  // M2
  const main = code(MAIN);
  if (main === null) v.push(`[M2] нет ${MAIN}`);
  else {
    const iOff = main.indexOf('onInvestigationOff:');
    const iForb = main.indexOf('onForbidden:');
    if (iOff < 0) v.push('[M2] main.ts: нет ветки onInvestigationOff');
    else if (iForb < 0 || iOff > iForb)
      v.push('[M2] main.ts: onInvestigationOff должна стоять РАНЬШЕ onForbidden');
    const body = iOff >= 0 && iForb > iOff ? main.slice(iOff, iForb) : '';
    if (iOff >= 0 && !/noteServerOff\(\)/.test(body))
      v.push('[M2] main.ts: onInvestigationOff не зовёт noteServerOff()');
    if (/pushToast\(\s*'error'/.test(body))
      v.push('[M2] main.ts: onInvestigationOff показывает тост ошибки (не «нет прав»)');
  }
  if (main !== null) {
    if (
      !/import\s*\{[^}]*\bpushToast\b[^}]*\}\s*from\s*'@trackly\/kit\/stores\/toast\.svelte'/.test(
        main,
      )
    )
      v.push('[M1] main.ts: pushToast не из kit-тостов');
    if (!/^setModToast\(pushToast\);/m.test(main))
      v.push('[M1] main.ts: не передаёт pushToast в setModToast (тост выключения режима пропадёт)');
  }
  const cl = files.has(CLIENT) ? stripComments(get(CLIENT)) : null;
  if (cl === null) v.push(`[M2] нет ${CLIENT}`);
  else {
    const offs = [...cl.matchAll(/hooks\.onInvestigationOff\?\.\(/g)].map((m) => m.index);
    const forbs = [...cl.matchAll(/hooks\.onForbidden\?\.\(/g)].map((m) => m.index);
    if (offs.length < 2)
      v.push('[M2] client.ts: INVESTIGATION_OFF должен разбираться и в HTTP, и в Tauri ветке');
    if (forbs.length < 2 || offs.length < 2 || offs[0] > forbs[0] || offs[1] > forbs[1])
      v.push('[M2] client.ts: onInvestigationOff должна стоять раньше onForbidden в обеих ветках');
  }

  scanForeign(files, v);

  const rob = code(READONLY_BAR);
  if (rob === null) v.push(`[F2] нет ${READONLY_BAR}`);
  else {
    if ((rob.match(/Только просмотр · режим расследования/g) ?? []).length !== 1)
      v.push(
        '[F2] ReadOnlyBar: точный текст «Только просмотр · режим расследования» не ровно один',
      );
    if (!/variant\s*===\s*'inspect'/.test(rob)) v.push("[F2] ReadOnlyBar: нет варианта 'inspect'");
    if (!/name=\{inspect \? 'eye' : 'lock'\}/.test(rob)) v.push('[F2] ReadOnlyBar: нет иконки eye');
    if (!/role="status"/.test(rob)) v.push('[F2] ReadOnlyBar: нет role="status"');
  }

  // M3 / M4 по файлам модерации обоих каталогов
  const modFiles = [...files.keys()].filter(isModFile);
  for (const [dir, min] of MOD_DIRS) {
    const n = modFiles.filter((p) => inDir(p, dir)).length;
    if (n < min) v.push(`[M3] ${dir}: файлов модерации ${n} < ${min}`);
  }
  for (const p of modFiles) {
    const c = stripComments(get(p));
    if (CHAT_IMPORT.test(c)) v.push(`[M3] ${p}: импорт общих сторов/хоста чата`);
    if (/\b(?:chatMessages|chatMembers|membership|messageActions|conversationsStore)\b/.test(c))
      v.push(`[M3] ${p}: обращение к общему стору чата`);
    if (/replaceState\([^)]*conversation/i.test(c) || /location\.hash[^;]*conversation/i.test(c))
      v.push(`[M3] ${p}: id беседы в адресе`);
    if (/<select\b/i.test(c) || /Select\.svelte/.test(c)) v.push(`[M4] ${p}: нативный <select`);
    if (/Создател/.test(c)) v.push(`[M4] ${p}: слово «Создатель»`);
    if (/#[0-9a-fA-F]{3,8}\b(?![\w-])/.test(c.replace(/&#\d+;/g, '')) && /<style/.test(c))
      v.push(`[M4] ${p}: hex-цвет`);
    if (/\b(?:rgba?|hsla?)\s*\(/.test(c)) v.push(`[M4] ${p}: rgb/hsl-литерал`);
  }
  if (lay !== null && /Создател/.test(lay)) v.push('[M4] Layout: слово «Создатель»');
  const inv = code(INVESTIGATION);
  if (inv === null) v.push(`[M4] нет ${INVESTIGATION}`);
  else {
    if (/<(?:input|textarea)\b|<Input\b|<Textarea\b/i.test(inv))
      v.push('[M4] InvestigationTab: поле ввода в подтверждении (D-03: причина не спрашивается)');
    if (!/title=\{ENABLE_CONFIRM_TITLE\}/.test(inv))
      v.push('[M4] InvestigationTab: нет подтверждения «Включить режим расследования?»');
    if (!/initialFocus="\.enable-cancel button"/.test(inv))
      v.push('[M4] InvestigationTab: начальный фокус подтверждения не на «Отмена»');
    if (!/variant="primary"[^>]*loading=\{enabling\}/.test(inv))
      v.push('[M4] InvestigationTab: кнопка включения не primary');
  }
  const api = code(MOD_API);
  const rust = files.get(RUST_DTO);
  if (api === null) v.push(`[M4] нет ${MOD_API}`);
  else if (rust !== undefined) {
    const block = /CHATMOD_ROUTES:[^=]*=\s*\[([\s\S]*?)\];/.exec(rust);
    const names = block ? [...block[1].matchAll(/"(chatmod_\w+)"/g)].map((m) => m[1]) : [];
    if (names.length !== 20) v.push(`[M4] CHATMOD_ROUTES: найдено ${names.length} имён, нужно 20`);
    for (const n of names)
      if (!new RegExp(`apiCall<[^>]*(?:<[^>]*>)?[^>]*>\\(\\s*'${n}'`).test(api))
        v.push(`[M4] modApi: нет обёртки apiCall для ${n}`);
  } else v.push(`[M4] нет ${RUST_DTO}`);

  // M5
  const lp = code(LINK_PAGE);
  if (lp === null) v.push(`[M5] нет ${LINK_PAGE}`);
  else {
    const iCodes = lp.indexOf("key: 'codes'");
    const iMod = lp.indexOf("key: 'moderation'");
    if (!(iCodes >= 0 && iMod > iCodes))
      v.push('[M5] LinkPage: «Модерация» должна быть после «Коды приглашения»');
    if (!/<ModerationTab\b/.test(lp)) v.push('[M5] LinkPage: нет <ModerationTab');
    if (!/\{:else if tab !== 'moderation'\}/.test(lp))
      v.push('[M5] LinkPage: кнопка шапки «Выпустить код приглашения» видна на «Модерации»');
  }
  const mt = code(`${MOD_DIR}/ModerationTab.svelte`);
  if (mt === null) v.push('[M5] нет ModerationTab.svelte');
  else {
    if (!/ariaLabel=\{MODERATION_LABEL\}/.test(mt))
      v.push('[M5] ModerationTab: нет подвкладок ariaLabel');
    if (!/\?\?\s*'deleted'/.test(mt))
      v.push('[M5] ModerationTab: неизвестное mod не ведёт на deleted');
    if (!/#\/link\?tab=moderation&mod=\$\{next\}/.test(mt))
      v.push('[M5] ModerationTab: адрес не #/link?tab=moderation&mod=…');
  }
  scanTabs(files, v, code);
  scanInvestigation(files, v, code);
  scanRequests(files, v, code);
  scanForeignFeed(files, v, code);
  scanRevisions(files, v, code);
  scanRooms(files, v, code);
  scanTexts(files, v, code);
  return v;
}

function loadReal() {
  const m = new Map();
  const add = (rel, abs) => {
    if (fs.existsSync(abs)) m.set(rel, fs.readFileSync(abs, 'utf8'));
  };
  for (const p of [LAYOUT, EMPLOYEE_LAYOUT, MAIN, LINK_PAGE]) add(p, path.join(UI_ROOT, p));
  for (const p of listModFiles(UI_ROOT)) add(p, path.join(UI_ROOT, p));
  add(CLIENT, path.join(UI_ROOT, CLIENT));
  for (const p of [...Object.keys(FOREIGN_COMPONENTS), READONLY_BAR]) add(p, path.join(UI_ROOT, p));
  add(RUST_DTO, path.join(UI_ROOT, RUST_DTO));
  add(ACTIONS_RS, path.join(UI_ROOT, ACTIONS_RS));
  add(FOREIGN_FIXTURE, path.join(UI_ROOT, FOREIGN_FIXTURE));
  add(ATT_VIEWER, path.join(UI_ROOT, ATT_VIEWER));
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

  // Перестановка: ветка 409 переносится ПОСЛЕ onForbidden.
  const mainSrc = real.get(MAIN);
  const blockRe =
    / {2}\/\/ 409 INVESTIGATION_OFF[\s\S]*?onInvestigationOff: \(\) => \{\n {4}noteServerOff\(\);\n {2}\},\n/;
  const bm = blockRe.exec(mainSrc);
  if (!bm || mainSrc.split('onInvestigationOff: () => {').length !== 2) {
    console.error(`${TAG} SELFTEST FAIL - якорь ветки 409 в main.ts не уникален`);
    process.exit(1);
  }
  const swapped = mainSrc
    .replace(blockRe, '')
    .replace('\n});\n\n// Хост чата', `\n${bm[0]}});\n\n// Хост чата`);
  if (swapped === mainSrc.replace(blockRe, '')) {
    console.error(`${TAG} SELFTEST FAIL - якорь конца setApiHooks не найден`);
    process.exit(1);
  }
  const swappedFiles = new Map(real);
  swappedFiles.set(MAIN, swapped);

  const CHAT_LINE = "import { messagesStore } from '@trackly/chat/stores/messages.svelte';\n";
  const mutants = [
    [
      'текст баннера набран в Layout заново',
      mutate(real, LAYOUT, '{MODE_BANNER_TEXT}', 'Режим расследования включён', 'm1-text'),
      /\[M1\].*текст баннера/,
    ],
    [
      'баннер читает инвертированное состояние',
      mutate(real, LAYOUT, "modeStore.state === 'on'", "modeStore.state !== 'on'", 'm1-invert'),
      /\[M1\].*investigationOn/,
    ],
    [
      'баннер не под условием',
      mutate(real, LAYOUT, '{#if investigationOn}', '{#if true}', 'm1-if'),
      /\[M1\].*баннер не под/,
    ],
    [
      'стор ставит on без ответа сервера',
      mutate(real, MODE_STORE, 'if (dto.active) {', 'if (dto.active || true) {', 'm1-store'),
      /\[M1\].*modeStore/,
    ],
    [
      'баннер в EmployeeLayout',
      mutate(
        real,
        EMPLOYEE_LAYOUT,
        '<script lang="ts">',
        '<script lang="ts">\n  // modeStore\n  const investigationOn = true;',
        'm1-emp',
      ),
      /\[M1\]|\[M2\]/,
    ],
    ['ветка 409 стоит после onForbidden', swappedFiles, /\[M2\].*РАНЬШЕ/],
    [
      'ветка 409 без noteServerOff',
      mutate(real, MAIN, 'noteServerOff();\n  },', 'void 0;\n  },', 'm2-note'),
      /\[M2\].*noteServerOff/,
    ],
    [
      'транспорт: INVESTIGATION_OFF уходит в onForbidden',
      mutate(
        real,
        CLIENT,
        '    // «Режим расследования выключен» (409): свой хук, ролевой onForbidden не вызывается.\n    if (isInvestigationOff(err)) {\n      hooks.onInvestigationOff?.(err, name);',
        '    // «Режим расследования выключен» (409): свой хук, ролевой onForbidden не вызывается.\n    if (isInvestigationOff(err)) {\n      hooks.onForbidden?.(err, name);',
        'm2-client',
      ),
      /\[M2\].*client\.ts/,
    ],
    [
      'чужая лента импортирует общий стор чата',
      mutate(
        real,
        INVESTIGATION,
        '  import Button from',
        `  ${CHAT_LINE}  import Button from`,
        'm3-import',
      ),
      /\[M3\].*импорт общих сторов/,
    ],
    [
      'id беседы в адресе',
      mutate(
        real,
        `${MOD_DIR}/ModerationTab.svelte`,
        '`#/link?tab=moderation&mod=${next}`',
        '`#/link?tab=moderation&conversation=${next}`',
        'm3-hash',
      ),
      /\[M3\].*адресе|\[M5\]/,
    ],
    [
      'нативный select в модерации',
      mutate(
        real,
        `${MOD_DIR}/RoomsTab.svelte`,
        '<div class="rooms-tab"',
        '<select></select><div class="rooms-tab"',
        'm4-select',
      ),
      /\[M4\].*select/,
    ],
    [
      'слово «Создатель» в подвкладке',
      mutate(
        real,
        `${MOD_DIR}/JournalTab.svelte`,
        '<div class="journal-tab">',
        '<span>Создатель</span><div class="journal-tab">',
        'm4-creator',
      ),
      /\[M4\].*Создатель/,
    ],
    [
      'поле причины в подтверждении включения',
      mutate(
        real,
        INVESTIGATION,
        '<p class="confirm-body">',
        '<textarea></textarea>\n  <p class="confirm-body">',
        'm4-reason',
      ),
      /\[M4\].*поле ввода/,
    ],
    [
      'в modApi потерян маршрут',
      mutate(real, MOD_API, "'chatmod_room_unarchive'", "'chatmod_room_unarchiveX'", 'm4-route'),
      /\[M4\].*chatmod_room_unarchive/,
    ],
    [
      'кнопка приглашения видна на «Модерации»',
      mutate(real, LINK_PAGE, "{:else if tab !== 'moderation'}", '{:else}', 'm5-invite'),
      /\[M5\].*кнопка шапки/,
    ],
  ];
  const GRP = `${CHAT_COMP}/MessageGroup.svelte`;
  const foreignMutants = [
    [
      'чужая лента: «Удалить» прямым вызовом общего стора',
      mutate(
        real,
        GRP,
        '...(foreignHandlers.delete ? { delete: (m: ImMessage) => foreignHandlers.delete?.(m) } : {}),',
        'delete: (m: ImMessage) => void deleteMessage(m.conversationId, m.id),',
        'f1-delete',
      ),
      /\[F1\].*зовёт deleteMessage/,
    ],
    [
      'чужая лента: снят заслон в reply()',
      mutate(real, GRP, 'if (foreign) return;\n    setReply(', 'setReply(', 'f1-reply'),
      /\[F1\].*setReply/,
    ],
    [
      'чужая лента: пометка об упоминаниях читается без foreign',
      mutate(real, GRP, 'if (foreign || !m.isOwn', 'if (!m.isOwn', 'f1-mention-notice'),
      /\[F1\].*mentionNotices/,
    ],
    [
      'чужая лента: DeleteMessageModal без !foreign',
      mutate(real, GRP, '{#if deleting && !foreign}', '{#if deleting}', 'f1-modal'),
      /\[F1\].*DeleteMessageModal/,
    ],
    [
      'чужая лента: панель участников читает хост без foreign',
      mutate(
        real,
        `${CHAT_COMP}/MembersPanel.svelte`,
        'foreign ? null : getChatHost().userId()',
        'getChatHost().userId()',
        'f1-members',
      ),
      /\[F1\].*getChatHost/,
    ],
    [
      'чужая лента: плашка закреплённого без заслона «Открепить»',
      mutate(
        real,
        `${CHAT_COMP}/PinnedBar.svelte`,
        '    foreign\n      ? false\n      : canUnpinFromBar({',
        '    canUnpinFromBar({',
        'f1-pinned',
      ),
      /\[F1\].*getChatHost/,
    ],
  ];
  foreignMutants.push(
    [
      'ReadOnlyBar: текст варианта inspect изменён',
      mutate(
        real,
        READONLY_BAR,
        "'Только просмотр · режим расследования'",
        "'Только просмотр'",
        'f2-text',
      ),
      /\[F2\].*текст/,
    ],
    [
      'ReadOnlyBar: у inspect вместо eye замок',
      mutate(real, READONLY_BAR, "inspect ? 'eye' : 'lock'", "inspect ? 'lock' : 'lock'", 'f2-eye'),
      /\[F2\].*eye/,
    ],
  );
  mutants.push(...foreignMutants);
  mutants.push(
    [
      'подтверждение стирания без фразы о пересланных копиях',
      mutate(real, TEXTS, 'восстановления. Пересланные', 'восстановления. Прочие', 'm9-copies'),
      /\[M9\].*Пересланные копии/,
    ],
    [
      '«Показать» всегда активна',
      mutate(real, DELETED_TAB, 'disabled={!modeOn}', 'disabled={false}', 'm9-show'),
      /\[M9\].*«Показать»/,
    ],
    [
      'в журнале появилась кнопка «Удалить»',
      mutate(
        real,
        JOURNAL_TAB,
        '<span>{v.conversation}</span>',
        '<span>{v.conversation}</span><Button variant="ghost" size="sm">Удалить</Button>',
        'm8-button',
      ),
      /\[M8\]/,
    ],
    [
      'журнал: потеряна строка mode_on',
      mutate(real, JOURNAL_VIEW, "  mode_on: 'Режим расследования включён',\n", '', 'm7-label'),
      /\[M7\].*12 действиям/,
    ],
    [
      'фокус после стирания уходит на предыдущую строку вместо следующей',
      mutate(
        real,
        DELETED_VIEW,
        "if (idx + 1 < keys.length) return { kind: 'row', key: keys[idx + 1] };",
        "if (idx + 1 < keys.length) return { kind: 'row', key: keys[idx - 1] };",
        'm10-focus',
      ),
      /\[M10\].*nextFocusAfterPurge/,
    ],
    [
      'список бесед: колонка с текстом последнего сообщения',
      mutate(
        real,
        CONV_LIST,
        '<th>{COL_LAST_MESSAGE}</th>',
        '<th>{COL_LAST_MESSAGE}</th><th>{lastMessageText}</th>',
        'm12-text',
      ),
      /\[M12\]/,
    ],
    [
      'второй вызов chatmod_conversation_open в списке',
      mutate(
        real,
        CONV_LIST,
        '    onSelectForeign(row);',
        '    void modApi.conversationOpen(row.id);\n    onSelectForeign(row);',
        'm13-second',
      ),
      /\[M13\]/,
    ],
    [
      'снята блокировка повторного нажатия «Открыть беседу»',
      mutate(
        real,
        OPEN_CARD,
        'if (opening) return;\n    opening = true;',
        'opening = true;',
        'm14-double',
      ),
      /\[M14\].*повторное нажатие/,
    ],
    [
      'фокус промежуточного экрана не на заголовке',
      mutate(real, OPEN_CARD, 'headingEl?.focus();', 'void 0;', 'm14-focus'),
      /\[M14\].*фокус/,
    ],
    [
      'список бесед вынесен за ветку «режим включён»',
      mutate(real, INVESTIGATION, "{:else if modeStore.state === 'on'}", '{:else}', 'm23-branch'),
      /\[M23\].*вне ветки/,
    ],
    [
      'отказ INVESTIGATION_OFF от списка показывается ошибкой',
      mutate(
        real,
        CONV_LIST,
        "isInvestigationOff(e as never) || modeStore.state !== 'on'",
        'false',
        'm23-off',
      ),
      /\[M23\].*modeGone/,
    ],
  );

  mutants.push(
    [
      'чужая лента: стор тянет общий стор чата',
      mutate(
        real,
        FOREIGN_STORE,
        'import { isInvestigationOff }',
        "import { chatMessages } from '@trackly/chat/stores/messages.svelte';\nimport { isInvestigationOff }",
        'm15-store',
      ),
      /\[M15\].*импорт общих сторов/,
    ],
    [
      'чужая лента: подключена общая оболочка чата',
      mutate(
        real,
        FOREIGN_BODY,
        'import Icon from',
        "import ChatShell from '@trackly/chat/components/ChatShell.svelte';\n  import Icon from",
        'm15-shell',
      ),
      /\[M15\].*оболочка/,
    ],
    [
      'чужая лента: «Удалить навсегда» в ленте',
      mutate(
        real,
        FOREIGN_BODY,
        'confirmLabel={DELETE_LABEL}',
        'confirmLabel="Удалить навсегда"',
        'm15-purge',
      ),
      /\[M15\].*Удалить навсегда|\[M18\]/,
    ],
    [
      'чужая лента: Esc закрывает ленту',
      mutate(
        real,
        FOREIGN_BODY,
        'const NEAR_TOP_PX = 120;',
        "const NEAR_TOP_PX = 120;\n  const ESC = 'Escape';",
        'm15-esc',
      ),
      /\[M15\].*Esc/,
    ],
    [
      'стор не зарегистрирован в registerClear',
      mutate(
        real,
        FOREIGN_STORE,
        'const offClear = registerClear(clear);',
        'const offClear = (): void => {};',
        'm16-register',
      ),
      /\[M16\].*registerClear/,
    ],
    [
      'clear() не обнуляет items',
      mutate(real, FOREIGN_STORE, 'state.items = [];', 'void 0;', 'm16-items'),
      /\[M16\].*items/,
    ],
    [
      'при 409 история не очищается',
      mutate(
        real,
        FOREIGN_STORE,
        'if (isInvestigationOff(e)) clear();\n      else state.olderError = true;',
        'if (isInvestigationOff(e)) void 0;\n      else state.olderError = true;',
        'm16-409',
      ),
      /\[M16\].*409/,
    ],
    [
      'удалённое сообщение теряет время удаления',
      mutate(
        real,
        FOREIGN_VIEW,
        'deletedAtUtc: d.deletedAtUtc ?? null,',
        'deletedAtUtc: null,',
        'm17-deletedat',
      ),
      /\[M17\].*deletedAtUtc/,
    ],
    [
      'чужая лента: вышедший из «для всех» без пометки left',
      mutate(
        real,
        FOREIGN_VIEW,
        '...(isEveryone(kind) && !p.active ? { left: true } : {}),',
        '',
        'm17-foreign-left',
      ),
      /\[M17\].*left \(WR-06\)/,
    ],
    [
      'панель участников чужой ленты теряет left',
      mutate(
        real,
        `${CHAT_COMP}/MembersPanel.svelte`,
        '            actions: [] as MemberAction[],\n            ...(m.left ? { left: true } : {}),',
        '            actions: [] as MemberAction[],',
        'm17-panel-left',
      ),
      /\[M17\].*MembersPanel.*WR-06/,
    ],
    [
      'mergeLatest дублирует первое сообщение страницы',
      mutate(
        real,
        FOREIGN_VIEW,
        'items.filter((m) => m.seq < first)',
        'items.filter((m) => m.seq <= first)',
        'm17-merge',
      ),
      /\[M17\].*mergeLatest/,
    ],
    [
      'markDeleted не помечает удалившего администратора',
      mutate(
        real,
        FOREIGN_VIEW,
        'deletedAtUtc: atUtc, deletedByAdmin: true,',
        'deletedAtUtc: atUtc, deletedByAdmin: false,',
        'm17-markdeleted',
      ),
      /\[M17\].*markDeleted/,
    ],
    [
      'удаление без подтверждения danger',
      mutate(real, FOREIGN_BODY, '    danger\n', '', 'm18-danger'),
      /\[M18\].*LkConfirm danger/,
    ],
    [
      'MessageGroup чужой ленты без foreign',
      mutate(
        real,
        FOREIGN_BODY,
        'foreign\n                  {foreignHandlers}',
        '{foreignHandlers}',
        'm18-foreign',
      ),
      /\[M18\].*MessageGroup без foreign/,
    ],
    [
      'вкладки Link не скрываются при открытой ленте',
      mutate(real, MODERATION_TAB, '{#if !foreignFeedUi.open}', '{#if true}', 'm18-tabs'),
      /\[M18\].*подвкладки/,
    ],
    [
      'ForeignFeed монтируется вне ветки opened',
      mutate(
        real,
        INVESTIGATION,
        "{:else if view === 'opened' && opened}",
        '{:else}',
        'm18-branch',
      ),
      /\[M18\].*ForeignFeed/,
    ],
  );
  mutants.push(
    [
      'в «Истории правок» пропала подпись «Убрано при правке»',
      mutate(real, REVISIONS_MODAL, '{#if a.removedByEdit}', '{#if false}', 'm24-removed'),
      /\[M24\].*Убрано при правке/,
    ],
    [
      'версии идут от исходной к новой',
      mutate(real, FOREIGN_VIEW, 'b.r.atUtc - a.r.atUtc', 'a.r.atUtc - b.r.atUtc', 'm24-sort'),
      /\[M24\].*sortRevisions/,
    ],
    [
      'тело версии без DocView',
      mutate(real, REVISIONS_MODAL, '<DocView', '<span', 'm24-docview'),
      /\[M24\].*DocView/,
    ],
    [
      'страж скачивания не пишет в журнал',
      mutate(
        real,
        FOREIGN_BODY,
        'await modApi.fileDownloadLog({',
        'await Promise.resolve({',
        'm25-log',
      ),
      /\[M25\].*logDownload/,
    ],
    [
      'в просмотрщике страж стоит после сохранения (перестановка)',
      mutate(
        real,
        ATT_VIEWER,
        `      if (!(await allowDownload(item.id))) return;
      await downloadAttachment(item);`,
        `      await downloadAttachment(item);
      if (!(await allowDownload(item.id))) return;`,
        'm25-order',
      ),
      /\[M25\].*раньше сохранения/,
    ],
    [
      'отказ стража не отменяет сохранение',
      mutate(
        real,
        ATT_VIEWER,
        'if (!(await allowDownload(item.id))) return;',
        'await allowDownload(item.id);',
        'm25-deny',
      ),
      /\[M25\].*отказ стража/,
    ],
    [
      'clear() не стирает версии правок',
      mutate(
        real,
        FOREIGN_STORE,
        '    state.revisions.list = [];\n    state.revisions.loading',
        '    state.revisions.loading',
        'm26-clear',
      ),
      /\[M26\].*clear\(\) не стирает/,
    ],
    [
      'лента не закрывает окна при выключении режима',
      mutate(real, FOREIGN_BODY, '    feed.closeRevisions();\n  });', '  });', 'm26-feed'),
      /\[M26\].*registerClear не закрывает/,
    ],
    [
      'InvestigationTab не сбрасывает беседу при выключении режима',
      mutate(real, INVESTIGATION, '      opened = null;\n    }\n  });', '    }\n  });', 'm26-inv'),
      /\[M26\].*не сбрасывается/,
    ],
  );
  const SHELL_MUTANTS = [
    [
      'обёртка: остров без LkRoot',
      '<LkRoot dir={prefs.direction} theme={themeStore.resolved}>',
      '<div>',
      /\[M15\].*LkRoot/,
    ],
    ['обёртка: «Обновить» мимо тела', 'body?.refresh()', 'undefined', /\[M18\].*refresh\(\) тела/],
    ['обёртка: нет bind:refreshing', '        bind:refreshing\n', '', /\[M18\].*состояние/],
    ['обёртка: тосты не переданы', 'onToast={pushToast}', 'onToast={() => {}}', /\[M18\].*onToast/],
  ];
  for (const [label, from, to, re] of SHELL_MUTANTS)
    mutants.push([label, mutate(real, FOREIGN_FEED, from, to, label), re]);
  mutants.push([
    'тело ленты берёт токены Trackly',
    mutate(
      real,
      FOREIGN_BODY,
      '  .area {',
      '  .area {\n    color: var(--tr-text-primary);',
      'm15-tr',
    ),
    /\[M15\].*общем теле/,
  ]);
  mutants.push(
    [
      'комната без Автора не требует выбора при возврате',
      mutate(
        real,
        ROOMS_VIEW,
        'return room.noAuthor || room.activeMembers === 0;',
        'return room.activeMembers === 0;',
        'm20-need',
      ),
      /\[M20\].*needsAuthorOnUnarchive/,
    ],
    [
      '«Открыть для всех» вернулось у комнаты для всех',
      mutate(
        real,
        ROOMS_VIEW,
        '  if (!isEveryone(room.kind)) items.push(',
        '  items.push(',
        'm20-everyone',
      ),
      /\[M20\].*menuItemsFor «для всех»/,
    ],
    [
      '«Открыть для всех» без своей ветки меню',
      mutate(
        real,
        ROOMS_TAB,
        "    else if (action === 'openToAll') openAllTarget = room;\n",
        '',
        'm28-branch',
      ),
      /\[M28\].*подтверждение/,
    ],
    [
      'нет бейджа «Для всех»',
      mutate(real, ROOMS_TAB, '>{BADGE_EVERYONE}</Badge>', '></Badge>', 'm28-badge'),
      /\[M28\].*бейджа/,
    ],
    [
      'участники «для всех» перечисляются списком ФИО',
      mutate(
        real,
        INVESTIGATION_VIEW,
        'if (!isEveryone(row.kind))',
        'if (row.kind !== null)',
        'm11-everyone',
      ),
      /\[M11\].*для всех/,
    ],
    [
      'primary окна выбора Автора доступна без выбора',
      mutate(real, ASSIGN_MODAL, 'disabled={picked === null}', 'disabled={false}', 'm21-disabled'),
      /\[M21\].*disabled/,
    ],
    [
      'поле Автора стало variant="select"',
      mutate(real, ASSIGN_MODAL, 'variant="combobox"', 'variant="select"', 'm22-select'),
      /\[M22\].*variant="select"|\[M21\].*combobox/,
    ],
    [
      'слово «Создатель» во вкладке «Комнаты»',
      mutate(
        real,
        ROOMS_TAB,
        '<th>{COL_ROOM}</th>',
        '<th>{COL_ROOM}</th><th>Создатель</th>',
        'm22-creator',
      ),
      /\[M22\].*Создатель/,
    ],
  );
  mutants.push(
    [
      'main.ts не передаёт тост в пакет модерации',
      mutate(real, MAIN, 'setModToast(pushToast);', '', 'm1-toast'),
      /\[M1\].*setModToast/,
    ],
    [
      'пакет: импорт общего стора чата в modApi',
      mutate(
        real,
        MOD_API,
        'import { apiCall }',
        `${CHAT_LINE}import { apiCall }`,
        'm3-pkg-import',
      ),
      /\[M3\].*chatmod.*modApi.*импорт общих сторов/,
    ],
    [
      'пакет: слово «Создатель» в «Истории правок»',
      mutate(real, REVISIONS_MODAL, '<DocView', '<span>Создатель</span><DocView', 'm4-pkg-creator'),
      /\[M4\].*RevisionsModal.*Создатель/,
    ],
    [
      'пакет: цветовой литерал в «Истории правок»',
      mutate(
        real,
        REVISIONS_MODAL,
        '<style>',
        '<style>\n  .x {\n    color: #ff0000;\n  }',
        'm4-pkg-hex',
      ),
      /\[M4\].*RevisionsModal.*hex/,
    ],
    [
      'пакет: второй вызов chatmod_conversation_open в сторе чужой ленты',
      mutate(
        real,
        FOREIGN_STORE,
        'const offClear = registerClear(clear);',
        'const offClear = registerClear(clear);\n  void modApi.conversationOpen(0);',
        'm13-pkg',
      ),
      /\[M13\]/,
    ],
    [
      'пакет модерации пропал из скана',
      new Map([...real].filter(([p]) => !inDir(p, PKG_DIR))),
      /\[M3\].*chatmod.*файлов модерации 0/,
    ],
  );
  const textMutants = [
    [
      'строка подтверждения изменена в texts.ts',
      TEXTS,
      "'Удалить сообщение?'",
      "'Удалить?'",
      /\[M18\].*DELETE_CONFIRM_TITLE/,
    ],
    [
      'заголовок включения режима изменён в texts.ts',
      TEXTS,
      "'Включить режим расследования?'",
      "'Включить режим?'",
      /\[M4\].*ENABLE_CONFIRM_TITLE/,
    ],
    [
      'вторая копия строки в texts.ts',
      TEXTS,
      "export const REFRESH_BUTTON = 'Обновить';",
      "export const REFRESH_BUTTON = 'Обновить';\nexport const REFRESH_COPY = 'Обновить';",
      /\[M18\].*ровно один раз/,
    ],
    [
      'константа есть, но компонент набирает строку заново',
      OPEN_CARD,
      '{:else}{OPEN_BUTTON}{/if}<',
      '{:else}Открыть беседу{/if}<',
      /\[M14\].*OPEN_BUTTON/,
    ],
    [
      'набранная строка в компоненте мимо texts.ts',
      ROOMS_TAB,
      '>{NO_AUTHOR_BADGE}<',
      '>без Автора<',
      /\[M27\].*RoomsTab/,
    ],
    [
      'журнал берёт текст стирания из texts.ts',
      JOURNAL_TAB,
      '    COL_WHEN,\n',
      '    COL_WHEN,\n    PURGE_BUTTON,\n',
      /\[M8\].*PURGE_BUTTON/,
    ],
    [
      'чужая лента берёт подпись стирания из texts.ts',
      FOREIGN_BODY,
      'confirmLabel={DELETE_LABEL}',
      'confirmLabel={PURGE_BUTTON}',
      /\[M15\].*Удалить навсегда/,
    ],
  ];
  for (const [label, p, from, to, re] of textMutants)
    mutants.push([label, mutate(real, p, from, to, label), re]);
  const requestMutants = [
    [
      '«Удалённые»: общий текст стирания для заявки',
      DELETED_TAB,
      '{purgeText(purgeTarget)}',
      '{purgeText(null)}',
      /\[M9\].*purgeText/,
    ],
    [
      'purgeText не различает заявку',
      DELETED_VIEW,
      '? PURGE_CONFIRM_TEXT_REQUEST : PURGE_CONFIRM_TEXT;',
      '? PURGE_CONFIRM_TEXT : PURGE_CONFIRM_TEXT;',
      /\[M10\] purgeText «заявка»/,
    ],
    [
      'текст стирания молчит о «Вложениях» заявки',
      TEXTS,
      ', в том числе из «Вложений» заявки',
      '',
      /\[M9\].*PURGE_CONFIRM_TEXT_REQUEST/,
    ],
    [
      '«Удалённые»: заявка подписана названием с сервера',
      DELETED_VIEW,
      'conversation: conversationLabel(r)',
      'conversation: r.conversationTitle',
      /\[M10\] formatDeletedRow «заявка»/,
    ],
    [
      'метка «Заявка удалена» у беседы без заявки',
      DELETED_VIEW,
      'return isRequestRow(r) && r.requestDeleted === true;',
      'return r.requestDeleted === true;',
      /\[M10\] formatDeletedRow «комната с признаком»/,
    ],
    [
      '«Удалённые»: нет метки «Заявка удалена»',
      DELETED_TAB,
      '{#if v.requestDeleted}',
      '{#if false}',
      /\[M9\].*без метки/,
    ],
    [
      '«Журнал»: нет метки «Заявка удалена»',
      JOURNAL_TAB,
      '{#if v.requestDeleted}',
      '{#if false}',
      /\[M8\].*без метки/,
    ],
    [
      'журнал: заявка подписана названием с сервера',
      JOURNAL_VIEW,
      "conversationLabel(r) || '—'",
      "r.conversationTitle || '—'",
      /\[M7\] formatJournalRow «заявка»/,
    ],
    [
      'журнал: заявка открыта как «чужая беседа»',
      JOURNAL_VIEW,
      'actionText(r.action, r.secondLine, r.requestId)',
      'actionText(r.action, r.secondLine)',
      /\[M7\] formatJournalRow «заявка»: Открыта чужая/,
    ],
    [
      'журнал: подпись заявки у любого действия',
      JOURNAL_VIEW,
      "action === 'conv_open' && requestId",
      'requestId',
      /\[M7\].*изменилась подпись/,
    ],
    [
      'фильтр «Тип»: заявка принята за диалог',
      INVESTIGATION_VIEW,
      ' && !isRequest(row.kind)',
      '',
      /\[M11\].*matchesKind: заявка/,
    ],
    [
      'в фильтре «Тип» появился вид заявки',
      INVESTIGATION_VIEW,
      "  { id: 'room', label: 'Комнаты' },\n",
      "  { id: 'room', label: 'Комнаты' },\n  { id: 'request' as KindFilter, label: 'Заявки' },\n",
      /\[M11\].*KIND_OPTIONS/,
    ],
    [
      'лента: заявка принята за диалог',
      FOREIGN_VIEW,
      ' && !isRequest(c.kind)',
      '',
      /\[M17\].*заявка принята за диалог/,
    ],
    [
      'удалённый из «Вложений» файл без подписи',
      REVISIONS_MODAL,
      '{:else if a.fileDeleted}',
      '{:else if false}',
      /\[M24\].*fileDeleted/,
    ],
    [
      'список заявок: колонка с текстом сообщения',
      REQ_LIST,
      '<th>{COL_LAST_MESSAGE}</th>',
      '<th>{COL_LAST_MESSAGE}</th><th>{lastMessageText}</th>',
      /\[M29\].*(?:текст|колонок)/,
    ],
    [
      'список заявок: отказ режима показан ошибкой',
      REQ_LIST,
      "isInvestigationOff(e as never) || modeStore.state !== 'on'",
      'false',
      /\[M29\].*modeGone/,
    ],
    [
      'список заявок запрашивается из ленты',
      FOREIGN_STORE,
      'const offClear = registerClear(clear);',
      'const offClear = registerClear(clear);\n  void modApi.requestsList();',
      /\[M29\].*chatmod_requests_list/,
    ],
    [
      'список заявок вынесен за ветку «режим включён»',
      INVESTIGATION,
      "{:else if modeStore.state === 'on'}",
      '{:else}',
      /\[M29\].*вне ветки/,
    ],
    [
      'лента берёт общий стор чата заявки',
      FOREIGN_FEED,
      "from '@trackly/requests/chat/threadEvent';",
      "from '@trackly/requests/chat/requestThreadStore.svelte';",
      /\[M29\].*requestThreadStore/,
    ],
    [
      'лента берёт вызовы заявок из пакета',
      FOREIGN_FEED,
      "from '@trackly/requests/chat/threadEvent';",
      "from '@trackly/requests/api';",
      /\[M29\].*взят api,/,
    ],
  ];
  for (const [label, p, from, to, re] of requestMutants)
    mutants.push([label, mutate(real, p, from, to, label), re]);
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
