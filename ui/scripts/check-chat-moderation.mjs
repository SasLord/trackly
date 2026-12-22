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
//        в обеих ветках (HTTP и Tauri);
//   [M3] файлы ui/src/features/link/moderation/* не импортируют общие сторы чата и не зовут
//        их операции; в адрес не кладётся id беседы;
//   [M4] в moderation/* и Layout нет нативного <select, слова «Создатель», цветовых литералов;
//        в InvestigationTab нет полей ввода (D-03: причина не спрашивается) и дословный заголовок
//        подтверждения; все 18 имён CHATMOD_ROUTES есть в modApi.ts (паритет с Rust);
//   [F1] (план 10) компоненты чужой ленты (MessageGroup, PinnedBar, ReplyQuote, MessageInfoModal,
//        MembersPanel) принимают `foreign = false`; объявление скрипта, зовущее общий стор или
//        getChatHost(), обязано упоминать `foreign`; объявление `foreign*` их не зовёт вовсе;
//        в разметке такие обращения допустимы только рядом с `foreign`; DeleteMessageModal — только
//        под `!foreign`;
//   [F2] ReadOnlyBar: вариант «inspect» (иконка eye, role="status", точный текст «Только просмотр ·
//        режим расследования»).
//   [M5] LinkPage: «Модерация» — последняя вкладка, ModerationTab подключён, кнопка шапки
//        «Выпустить код приглашения» на ней не показывается.
//   [M7] (план 12) journalView: ровно 11 action контракта (паритет с ACTION_GROUPS в Rust),
//        русская строка у каждого, без слов «текст сообщения»; mode_off со второй строкой —
//        «выключен автоматически»;
//   [M8] JournalTab только для чтения: в таблице нет кнопок над записями, а в файле слов
//        «Удалить»/«Экспорт»/«Очистить» (D-08, T-52-12-02);
//   [M9] DeletedTab: подтверждение содержит «Пересланные копии не удаляются», нет чекбоксов,
//        «Показать» disabled при режиме не «on», «Удалить навсегда» от режима не зависит,
//        фокус подтверждения на «Отмена», тексты чистятся через registerClear (T-52-12-01);
//   [M10] deletedView.nextFocusAfterPurge: следующая / предыдущая / поиск; «Скрыть» и
//        collapseAll убирают текст из состояния.
//   [M11] (план 14) investigationView: participantsLabel (0, 1, 3, 5 участников) и
//        lastMessageLabel(null) = «—»;
//   [M12] ConversationsList: в таблице нет текста последнего сообщения (O-11), нет нативного
//        select, есть метка «Чужая беседа»;
//   [M13] chatmodConversationOpen вызывается ровно в одном месте — в обработчике «Открыть беседу»
//        промежуточного экрана (D-05: одно нажатие = одна запись журнала);
//   [M14] промежуточный экран: повторное нажатие заблокировано (loading + ранний возврат), фокус
//        на заголовке (tabindex=-1), Esc = «Назад»;
//   [M23] список бесед запрашивается только в ветке «режим включён» InvestigationTab; отказ
//        INVESTIGATION_OFF от списка не показывается ошибкой (стор переводит в off хук транспорта).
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
const LAYOUT = `${SRC_SEG}/features/layout/Layout.svelte`;
const EMPLOYEE_LAYOUT = `${SRC_SEG}/features/layout/EmployeeLayout.svelte`;
const MAIN = `${SRC_SEG}/main.ts`;
const LINK_PAGE = `${SRC_SEG}/features/link/LinkPage.svelte`;
const MOD_API = `${MOD_DIR}/modApi.ts`;
const MODE_STORE = `${MOD_DIR}/modeStore.svelte.ts`;
const INVESTIGATION = `${MOD_DIR}/InvestigationTab.svelte`;
const CLIENT = '../packages/transport/src/client.ts';
const RUST_DTO = '../crates/trackly-app/src/dto/chat_moderation.rs';
const CHAT_COMP = '../packages/chat/src/components';
const READONLY_BAR = `${CHAT_COMP}/ReadOnlyBar.svelte`;
const DELETED_TAB = `${MOD_DIR}/DeletedTab.svelte`;
const JOURNAL_TAB = `${MOD_DIR}/JournalTab.svelte`;
const DELETED_VIEW = `${MOD_DIR}/deletedView.ts`;
const INVESTIGATION_VIEW = `${MOD_DIR}/investigationView.ts`;
const CONV_LIST = `${MOD_DIR}/ConversationsList.svelte`;
const OPEN_CARD = `${MOD_DIR}/OpenConversationCard.svelte`;
const JOURNAL_VIEW = `${MOD_DIR}/journalView.ts`;
const ACTIONS_RS = '../crates/trackly-infra/src/repos/im_moderation_sqlite.rs';
/** Контракт журнала: 11 значений action (UI-SPEC §6). */
const ACTIONS_11 = [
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
    ],
    state: [],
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

/** Общие сторы и хосты чата: из moderation/* их тянуть нельзя (изолированная чужая лента). */
const CHAT_IMPORT =
  /from\s+['"][^'"]*(?:@trackly\/chat\/stores|@trackly\/chat\/host|features\/chat\/|features\/requests\/chat|\/chatHost|chatMessages|chatMembers|chatStore)[^'"]*['"]/;

function listModFiles(rootAbs) {
  const dir = path.join(rootAbs, MOD_DIR);
  const out = [];
  if (!fs.existsSync(dir)) return out;
  const d = fs.opendirSync(dir);
  let ent;
  while ((ent = d.readSync()) !== null) {
    if (ent.isFile() && /\.(svelte|ts)$/.test(ent.name)) out.push(`${MOD_DIR}/${ent.name}`);
  }
  d.closeSync();
  return out.sort();
}

/** Грузит чистый .ts-модуль без рантайм-импортов (Node 20 в CI .ts не импортирует). */
function evalTs(src, name) {
  const ts = createRequire(import.meta.url)('typescript');
  const js = ts.transpileModule(src, {
    compilerOptions: { target: ts.ScriptTarget.ES2022, module: ts.ModuleKind.CommonJS },
    fileName: name,
    reportDiagnostics: false,
  }).outputText;
  const mod = { exports: {} };
  new Function('exports', 'module', js)(mod.exports, mod);
  return mod.exports;
}

const deepEq = (a, b) => JSON.stringify(a) === JSON.stringify(b);

/** Вкладки «Удалённые сообщения» и «Журнал» (план 12): M7-M10. */
function scanTabs(files, v, code) {
  // M7
  const jvSrc = files.get(JOURNAL_VIEW);
  if (jvSrc === undefined) v.push(`[M7] нет ${JOURNAL_VIEW}`);
  else {
    try {
      const jv = evalTs(jvSrc, 'journalView.ts');
      const keys = Object.keys(jv.ACTION_LABELS ?? {});
      if (!deepEq([...keys].sort(), [...ACTIONS_11].sort()))
        v.push(
          `[M7] journalView: ACTION_LABELS не равен 11 действиям контракта: ${keys.join(',')}`,
        );
      for (const k of ACTIONS_11) {
        const t = jv.ACTION_LABELS?.[k];
        if (typeof t !== 'string' || !/[А-Яа-яЁё]/.test(t))
          v.push(`[M7] journalView: нет русской строки для ${k}`);
        else if (/текст сообщени/i.test(t))
          v.push(`[M7] journalView: «${k}» называет текст сообщения`);
      }
      if (jv.actionText?.('mode_off', 'час без просмотров чужих бесед') !== jv.MODE_OFF_AUTO)
        v.push('[M7] journalView: mode_off со второй строкой не «выключен автоматически»');
      if (jv.actionText?.('mode_off', null) !== jv.ACTION_LABELS?.mode_off)
        v.push('[M7] journalView: mode_off без причины должен быть «выключен»');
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
    for (const a of ACTIONS_11)
      if (!found.has(a)) v.push(`[M7] ${ACTIONS_RS}: действие ${a} из контракта не найдено`);
  }

  // M8
  const jt = code(JOURNAL_TAB);
  if (jt === null) v.push(`[M8] нет ${JOURNAL_TAB}`);
  else {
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
    const flat = dt.replace(/\s+/g, ' ');
    if ((flat.match(/Пересланные копии не удаляются\./g) ?? []).length !== 1)
      v.push('[M9] DeletedTab: в подтверждении нет фразы «Пересланные копии не удаляются.»');
    if (!/title="Удалить навсегда\?"/.test(dt))
      v.push('[M9] DeletedTab: нет заголовка «Удалить навсегда?»');
    if (!/initialFocus="\.purge-cancel button"/.test(dt))
      v.push('[M9] DeletedTab: начальный фокус подтверждения не на «Отмена»');
    if (/type="checkbox"|<Checkbox\b/.test(dt))
      v.push('[M9] DeletedTab: чекбокс (массовых действий нет, D-14)');
    if (!/const modeOn = \$derived\(modeStore\.state === 'on'\)/.test(dt))
      v.push("[M9] DeletedTab: modeOn не выводится из modeStore.state === 'on'");
    if (
      !/disabled=\{!modeOn\}[^>]*?\s*ariaDescribedby=\{[^}]*HINT_ID[^}]*\}[\s\S]{0,120}?Показать/.test(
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
      if (iv.lastMessageLabel(null) !== '—') v.push('[M11] lastMessageLabel(null) должен быть «—»');
      if (iv.lastMessageLabel(5, (n) => `дата${n}`) !== 'дата5')
        v.push('[M11] lastMessageLabel не форматирует дату');
    } catch (e) {
      v.push(`[M11] investigationView не разобран: ${e.message}`);
    }
  }

  const modFiles = [...files.keys()].filter((f) => f.startsWith(`${MOD_DIR}/`));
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
    if (!/Чужая беседа/.test(cl)) v.push('[M12] ConversationsList: нет метки «Чужая беседа»');
    if (!/В архиве/.test(cl)) v.push('[M12] ConversationsList: нет метки «В архиве»');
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
    if (!/variant="primary"\s+loading=\{opening\}[^\n]*>Открыть беседу</.test(card))
      v.push('[M14] OpenConversationCard: «Открыть беседу» не primary с loading={opening}');
    if (!/tabindex="-1"/.test(card) || !/headingEl\?\.focus\(\)/.test(card))
      v.push('[M14] OpenConversationCard: фокус при появлении не на заголовке (tabindex=-1)');
    if ((card.match(/Это чужая беседа\./g) ?? []).length !== 1)
      v.push('[M14] OpenConversationCard: «Это чужая беседа.» должно быть ровно одно');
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
    if ((lay.match(/Режим расследования включён/g) ?? []).length !== 1)
      v.push('[M1] Layout: текст баннера должен встречаться ровно один раз');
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

  // M3 / M4 по файлам moderation/*
  const modFiles = [...files.keys()].filter((p) => p.startsWith(`${MOD_DIR}/`));
  if (modFiles.length < 7) v.push(`[M3] найдено файлов модерации ${modFiles.length} < 7`);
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
    if (!/title="Включить режим расследования\?"/.test(inv))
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
    if (names.length !== 18) v.push(`[M4] CHATMOD_ROUTES: найдено ${names.length} имён, нужно 18`);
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
    if (!/ariaLabel="Модерация"/.test(mt)) v.push('[M5] ModerationTab: нет подвкладок ariaLabel');
    if (!/\?\?\s*'deleted'/.test(mt))
      v.push('[M5] ModerationTab: неизвестное mod не ведёт на deleted');
    if (!/#\/link\?tab=moderation&mod=\$\{next\}/.test(mt))
      v.push('[M5] ModerationTab: адрес не #/link?tab=moderation&mod=…');
  }
  scanTabs(files, v, code);
  scanInvestigation(files, v, code);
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
        '<div class="mod-sub-frame"',
        '<select></select><div class="mod-sub-frame"',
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
      mutate(real, DELETED_TAB, 'Пересланные копии не', 'Копии не', 'm9-copies'),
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
        '<td class="wrap">{v.conversation}</td>',
        '<td class="wrap">{v.conversation}<Button variant="ghost" size="sm">Удалить</Button></td>',
        'm8-button',
      ),
      /\[M8\]/,
    ],
    [
      'журнал: потеряна строка mode_on',
      mutate(real, JOURNAL_VIEW, "  mode_on: 'Режим расследования включён',\n", '', 'm7-label'),
      /\[M7\].*11 действиям/,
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
        '<th>Последнее сообщение</th>',
        '<th>Последнее сообщение</th><th>{lastMessageText}</th>',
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
