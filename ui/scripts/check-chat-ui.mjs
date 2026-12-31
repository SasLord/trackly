#!/usr/bin/env node
// [check-chat-ui] Структурный гейт чата заявки вне самой ленты: оповещения, счётчики, вкладка,
// полоса вкладок (Фаза 41.5, план 15; переведён на модель чата в Фазе 56, план 29).
//
// Компиляционные гейты не видят рантайм-дефектов, а счётный гейт слеп к порядку
// (охрана после preventDefault проходит по счёту). Поэтому порядок проверяется
// ПОЗИЦИОННО, а самотест включает мутации-перестановки, не только удаление.
//
// Правила C2, C3, C4, C9, C13, C15, C16, C17 держали прежние RequestChat, ChatComposer и ChatMessage
// и ушли вместе с ними. Лента и поле ввода теперь из packages/chat, их держат check-chat-send,
// check-chat-pending, check-chat-draft-files, check-chat-feed, check-chat-read-tracker,
// check-request-chat-frames. Соответствие по пунктам - .planning/phases/56-request-chat-im/56-29-SUMMARY.md.
//
// Правила (сообщение начинается с кода):
//   [C0] обязательные файлы присутствуют (отсутствие = красный, не «пропуск»);
//   [C1] в chat/*.svelte нет `{@html}` и `<select`;
//   [C5] chatNotifications: повод решает messageReason пакета заявок, своё сообщение отсеивается там первым; в show решение decideNotify
//        и выход по нему раньше pushToast и showSystemNotification, заглушение и фокус отданы решению;
//        без document.hidden, ветки роли и прямого new Notification;
//   [C6] unreadStore: registerUserScopedReset, источник requestChat.unread(, шесть WS-событий; счётчик requestsUnread в сайдбаре;
//   [C7] RequestDetail: <RequestThread ровно один раз внутри ветки вкладки «Чат»; showTabs исключает ad_register;
//   [C10] переключатель оповещений: <ChatMuteToggle ровно один раз, внутри сниппета tabsSubheader, который
//        подключается только под showTabs; в ChatMuteToggle: aria-pressed, обе подписи, toggleMute(, без $effect;
//   [C12] DetailPanel (UAT 41.5 R2-4, R3-3): в режиме subheader две линии: под .header-row
//        и под вкладками (border-bottom на .detail-header.with-subheader; не в .subheader), базовая линия цела;
//        на вкладке «Чат» лента вплотную (.fill .fill-body с отрицательным полем, margin-bottom: 0 у шапки);
//   [C11] путь клика по уведомлению (UAT 41.5 R2-1): обёртка systemNotify (onclick → focus/close/runOrOffer,
//        модалка раньше activate, notify_desktop раньше sendNotification, запасной механизм только не-Windows;
//        R3-1: AUMID по виду запуска (uninstall.exe, PORTABLE_AUMID), проба Setting до Toast::new, Disabled → suppressed
//        без плагина, тост как у плагина, логи без текста/путей
//        и только предлагает), цель в chatNotifications/EmployeeLayout (тост ВСЕГДА + уведомление, без else),
//        tab=info|chat в RequestsPage, уникальный n в ссылке, Rust-команда без AUMID/реестра/.lnk, паритет имени события;
//   [C14] (R3-5) dismissChatToast: get раньше delete, removeToast; что открытие чата её зовёт,
//        исполняет check-request-notify [N3];
//   [C8] счётный минимум: сработало не меньше MIN_RULES различных правил.
//
// Usage: node scripts/check-chat-ui.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { stripComments } from './_strip.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const TAG = '[check-chat-ui]';
const SRC = path.resolve(__dirname, '../src');
const CHAT = 'features/requests/chat/';
const UNREAD_STORE = '../../packages/requests/src/chat/unreadStore.svelte.ts';
const TAB_STORE = '../../packages/requests/src/chat/tabStore.svelte.ts';
const TARGET = '../../packages/requests/src/requestTarget.ts';
const MESSAGES = '../../packages/requests/src/notify/messages.ts';
const REQUIRED = [
  `${CHAT}RequestThread.svelte`,
  `${CHAT}RequestChatNotice.svelte`,
  `${CHAT}ChatMuteToggle.svelte`,
  `${CHAT}chatNotifications.svelte.ts`,
  UNREAD_STORE,
  TAB_STORE,
  MESSAGES,
  'features/requests/RequestDetail.svelte',
  'features/layout/sidebar-config.ts',
  '../../packages/kit/src/components/DetailPanel.svelte',
  'lib/platform/systemNotify.ts',
  TARGET,
  'features/requests/requestTarget.ts',
  'features/layout/EmployeeLayout.svelte',
  'features/requests/RequestsPage.svelte',
];
const RUST_REL = '@rust/system_notify.rs';
const RUST_ABS = path.resolve(
  __dirname,
  '../../crates/trackly-app/src/tauri_cmds/system_notify.rs',
);
const MIN_RULES = 9;
const WS_EVENTS = [
  'request_chat_changed',
  'request_chat_state',
  'request_status_changed',
  'attachments_changed',
  'new_request',
  'access_changed',
];

function readFiles() {
  const files = {};
  for (const rel of REQUIRED) {
    const p = path.join(SRC, rel);
    if (fs.existsSync(p)) files[rel] = fs.readFileSync(p, 'utf8');
  }
  if (fs.existsSync(RUST_ABS)) files[RUST_REL] = fs.readFileSync(RUST_ABS, 'utf8');
  // все svelte в chat/ — для C1
  const dir = path.join(SRC, CHAT);
  if (fs.existsSync(dir)) {
    for (const f of fs.readdirSync(dir)) {
      if (f.endsWith('.svelte')) files[CHAT + f] = fs.readFileSync(path.join(dir, f), 'utf8');
    }
  }
  return files;
}

/** Тело функции: от заголовка (RegExp) до парной закрывающей скобки. */
function funcBody(src, headerRe) {
  const m = headerRe.exec(src);
  if (!m) return null;
  const open = src.indexOf('{', m.index + m[0].length - 1);
  if (open < 0) return null;
  let depth = 0;
  for (let i = open; i < src.length; i++) {
    if (src[i] === '{') depth++;
    else if (src[i] === '}' && --depth === 0) return src.slice(open, i + 1);
  }
  return null;
}

/** Содержимое круглых скобок с балансом; `open` — индекс '('. */
function parenBody(src, open) {
  let depth = 0;
  for (let i = open; i < src.length; i++) {
    if (src[i] === '(') depth++;
    else if (src[i] === ')' && --depth === 0) return src.slice(open, i + 1);
  }
  return null;
}

const count = (s, sub) => s.split(sub).length - 1;

export function check(files) {
  const v = [];
  const fired = new Set();
  const fail = (code, msg) => v.push({ code, msg });
  const get = (rel) => (files[rel] === undefined ? null : stripComments(files[rel]));

  // C0
  for (const rel of [...REQUIRED, RUST_REL]) {
    if (files[rel] === undefined) fail('C0', `обязательный файл отсутствует: ${rel}`);
  }
  fired.add('C0');

  // C1
  for (const [rel, raw] of Object.entries(files)) {
    if (!rel.startsWith(CHAT) || !rel.endsWith('.svelte')) continue;
    const s = stripComments(raw);
    if (s.includes('{@html')) fail('C1', `${rel}: {@html} в каталоге чата`);
    if (/<select[\s>]/.test(s)) fail('C1', `${rel}: нативный <select>`);
  }
  fired.add('C1');

  // C5
  const cn = get(`${CHAT}chatNotifications.svelte.ts`);
  if (cn !== null) {
    const rules = get(MESSAGES) ?? '';
    const why = funcBody(rules, /function messageReason\([^)]*\)[^{]*\{/);
    const own = why === null ? -1 : why.indexOf('if (m.isOwn ||');
    if (own < 0 || own > why.indexOf('return '))
      fail('C5', 'messages: messageReason не отсеивает своё сообщение первым');
    if (!cn.includes('= messageReason('))
      fail('C5', 'chatNotifications: повод решает не messageReason');
    const body = funcBody(cn, /function show\([^)]*\)[^{]*\{/);
    if (body === null) fail('C5', 'chatNotifications: show не найден');
    else {
      const de = body.indexOf('decideNotify(');
      const out = body.indexOf('if (!d.show) return;');
      const pt = body.indexOf('pushToast(');
      const sn = body.indexOf('showSystemNotification(');
      if (de < 0 || out < de)
        fail('C5', 'chatNotifications: show не выходит по решению decideNotify');
      if (pt < 0 || pt < out) fail('C5', 'chatNotifications: pushToast( нет или он раньше решения');
      if (sn < 0 || sn < out)
        fail('C5', 'chatNotifications: showSystemNotification( нет или оно раньше решения');
      if (!body.includes('convMuted: conversation.muted === true'))
        fail('C5', 'chatNotifications: заглушение не отдано решению');
      if (!body.includes('windowFocused: appHasFocus()'))
        fail('C5', 'chatNotifications: фокус не проверяется через appHasFocus(');
      if (/\.role\b/.test(body))
        fail('C5', 'chatNotifications: ветка по роли (все роли уведомляются)');
    }
    if (/\bdocument\.hidden\b/.test(cn))
      fail('C5', 'chatNotifications: document.hidden вместо фокуса окна');
    if (cn.includes('new Notification('))
      fail('C5', 'chatNotifications: прямой new Notification( (только через systemNotify)');
    fired.add('C5');
  }

  // C6
  const us = get(UNREAD_STORE);
  if (us !== null) {
    if (!us.includes('registerUserScopedReset('))
      fail('C6', 'unreadStore: нет registerUserScopedReset(');
    if (!us.includes('requestChat.unread('))
      fail('C6', 'unreadStore: счётчики не из requestChat.unread( (там проверка формы ответа)');
    if (!/of res\.mutedRequestIds\)/.test(us))
      fail('C6', 'unreadStore: не читается mutedRequestIds (режим «отключено»)');
    if (!us.includes('export function isMuted(')) fail('C6', 'unreadStore: нет экспорта isMuted(');
    for (const e of WS_EVENTS)
      if (!us.includes(`'${e}'`)) fail('C6', `unreadStore: нет подписки на WS-событие ${e}`);
  }
  const sc = get('features/layout/sidebar-config.ts');
  if (sc !== null && !/counter:\s*'requestsUnread'/.test(sc))
    fail('C6', "sidebar-config: нет counter: 'requestsUnread'");
  fired.add('C6');

  // C7
  const rd = get('features/requests/RequestDetail.svelte');
  const tb = get(TAB_STORE);
  if (rd !== null) {
    const n = count(rd, '<RequestThread');
    if (n !== 1) fail('C7', `RequestDetail: <RequestThread встречается ${n} раз, нужен 1`);
    else {
      const at = rd.indexOf('<RequestThread');
      const ifAt = rd.lastIndexOf('{#if', at);
      const cond = rd.slice(ifAt, rd.indexOf('}', ifAt));
      if (!/activeTab === 'chat'/.test(cond))
        fail('C7', 'RequestDetail: <RequestThread вне ветки вкладки «Чат»');
    }
    if (
      !/showTabs\s*=\s*\$derived\([^;]*ad_register|isAdRegister/.test(rd) ||
      !/showTabs\s*=\s*\$derived\([^;]*!isAdRegister/.test(rd)
    )
      fail('C7', 'RequestDetail: showTabs не исключает ad_register');
  }
  if (tb !== null && !tb.includes('trackly:request-detail-tab'))
    fail('C7', 'tabStore: нет ключа trackly:request-detail-tab');
  fired.add('C7');

  // C10
  const mt = get(`${CHAT}ChatMuteToggle.svelte`);
  if (rd !== null) {
    const n = count(rd, '<ChatMuteToggle');
    if (n !== 1) fail('C10', `RequestDetail: <ChatMuteToggle встречается ${n} раз, нужен 1`);
    else {
      const sStart = rd.indexOf('{#snippet tabsSubheader()}');
      const sEnd = rd.indexOf('{/snippet}', sStart);
      const at = rd.indexOf('<ChatMuteToggle');
      if (sStart < 0 || sEnd < 0 || !(sStart < at && at < sEnd))
        fail('C10', 'RequestDetail: <ChatMuteToggle вне сниппета tabsSubheader (полосы вкладок)');
    }
    if (!rd.includes('subheader={showTabs && request ? tabsSubheader : undefined}'))
      fail('C10', 'RequestDetail: tabsSubheader подключён не только под showTabs');
  }
  if (mt !== null) {
    const code = stripComments(mt);
    if (!code.includes('aria-pressed={')) fail('C10', 'ChatMuteToggle: нет aria-pressed');
    if (
      !code.includes('Отключить оповещения по этой заявке') ||
      !code.includes('Включить оповещения по этой заявке')
    )
      fail('C10', 'ChatMuteToggle: нет обеих aria-подписей');
    if (!/onclick=\{[^}]*toggleMute\(/.test(code))
      fail('C10', 'ChatMuteToggle: onclick не вызывает toggleMute(');
    if (code.includes('$effect')) fail('C10', 'ChatMuteToggle: $effect запрещён');
  }
  fired.add('C10');

  // C12
  const dp = get('../../packages/kit/src/components/DetailPanel.svelte');
  if (dp !== null) {
    const blk = (re) => funcBody(dp, re);
    const base = blk(/(?:^|\n)[ \t]*\.detail-header\s*\{/);
    if (base === null || !/border-bottom:\s*1px solid var\(--tr-border\)/.test(base))
      fail('C12', 'DetailPanel: у базового .detail-header нет линии (другие страницы задеты)');
    const wsh = blk(/(?:^|\n)[ \t]*\.detail-header\.with-subheader\s*\{/);
    if (wsh === null) fail('C12', 'DetailPanel: нет блока .detail-header.with-subheader');
    else {
      if (!/border-bottom:\s*1px solid var\(--tr-border\)/.test(wsh))
        fail('C12', 'DetailPanel: нет линии под вкладками (.detail-header.with-subheader, R3-3)');
      if (/border-bottom:\s*none/.test(wsh))
        fail(
          'C12',
          'DetailPanel: border-bottom: none у шапки с вкладками (линия под вкладками снята)',
        );
    }
    const hr = blk(/(?:^|\n)[ \t]*\.detail-header\.with-subheader \.header-row\s*\{/);
    if (hr === null || !/border-bottom:\s*1px solid var\(--tr-border\)/.test(hr))
      fail(
        'C12',
        'DetailPanel: у .with-subheader .header-row нет линии (она должна быть под заголовком)',
      );
    const subRe = /\.subheader\b[^{};]*\{/g;
    let sm;
    while ((sm = subRe.exec(dp)) !== null) {
      const body = funcBody(dp.slice(sm.index), /^[^{]*\{/);
      if (body !== null && /border-(bottom|top)/.test(body))
        fail('C12', 'DetailPanel: граница в блоке .subheader (линия не под заголовком)');
    }
    const fb = blk(/\.detail-panel\.fill \.fill-body\s*\{/);
    if (fb === null || !/margin:[^;]*calc\(var\(--tr-space-xl\) \* -1\)/.test(fb))
      fail(
        'C12',
        'DetailPanel: .fill .fill-body без отрицательного бокового поля (лента не вплотную)',
      );
    const fh = blk(/\.detail-panel\.fill \.detail-header\.with-subheader\s*\{/);
    if (fh === null || !/margin-bottom:\s*0\s*;/.test(fh))
      fail('C12', 'DetailPanel: у шапки вкладки «Чат» margin-bottom не 0 (зазор до ленты)');
  }
  fired.add('C12');

  // C14 (R3-5): открытие чата заявки снимает её тост
  if (cn !== null) {
    const dj = funcBody(cn, /export function dismissChatToast\(/);
    if (dj === null) fail('C14', 'chatNotifications: нет export function dismissChatToast(');
    else {
      const g = dj.indexOf('toastByRequest.get(');
      const d = dj.indexOf('toastByRequest.delete(');
      if (!dj.includes('removeToast(')) fail('C14', 'dismissChatToast: нет removeToast(');
      if (g < 0 || d < 0 || g > d)
        fail('C14', 'dismissChatToast: toastByRequest.get( должен быть раньше .delete(');
    }
  }
  fired.add('C14');

  // C11
  const sn = get('lib/platform/systemNotify.ts');
  if (sn !== null) {
    if (
      !/export async function showSystemNotification\(\s*title: string,\s*body: string,\s*target\?: NotifyTarget/.test(
        sn,
      )
    )
      fail('C11', 'systemNotify: showSystemNotification без третьего параметра target');
    const sb = funcBody(sn, /export async function showSystemNotification\([^)]*\)[^{]*\{/);
    if (sb === null) fail('C11', 'systemNotify: showSystemNotification не найден');
    else {
      if (!/const n = new Notification\(/.test(sb))
        fail('C11', 'systemNotify: результат new Notification( не сохранён в переменную');
      const oc = funcBody(sb, /n\.onclick = \(\) => \{/);
      if (oc === null) fail('C11', 'systemNotify: у уведомления нет обработчика .onclick');
      else {
        if (!oc.includes('window.focus()')) fail('C11', 'systemNotify: onclick без window.focus()');
        if (!oc.includes('n.close()'))
          fail('C11', 'systemNotify: onclick не закрывает уведомление');
        if (!oc.includes('runOrOffer('))
          fail('C11', 'systemNotify: onclick не вызывает runOrOffer(');
        if (/\bactivate\(/.test(oc))
          fail('C11', 'systemNotify: onclick вызывает activate() напрямую, мимо охраны модалки');
      }
      const nd = sb.indexOf("apiCall<NotifyDesktopOutcome>('notify_desktop'");
      const sp = sb.indexOf('sendNotification({');
      if (nd < 0)
        fail(
          'C11',
          "systemNotify: нет вызова apiCall<NotifyDesktopOutcome>('notify_desktop' (bindings.ts не создаётся в Windows-CI)",
        );
      else if (sp < 0) fail('C11', 'systemNotify: нет вызова sendNotification({');
      else if (nd > sp) fail('C11', 'systemNotify: sendNotification стоит РАНЬШЕ notifyDesktop');
      const sup = sb.indexOf("outcome === 'suppressed'");
      if (sup < 0) fail('C11', "systemNotify: нет ветки outcome === 'suppressed'");
      else {
        if (sup < nd || (sp >= 0 && sup > sp))
          fail(
            'C11',
            "systemNotify: ветка 'suppressed' не между notify_desktop и sendNotification",
          );
        const sBlock = sb.slice(sup, sb.indexOf('}', sup));
        if (!/\breturn false\b/.test(sBlock))
          fail('C11', "systemNotify: ветка 'suppressed' не возвращает false");
      }
      if (!/if \(target && !isWindowsDesktop\(\)\) void armFocusFallback\(/.test(sb))
        fail('C11', 'systemNotify: запасной механизм по фокусу не ограничен не-Windows');
    }
    const lb = funcBody(sn, /await listen<number>\('trackly-notify-activated', \(e\) => \{/);
    if (lb === null) fail('C11', "systemNotify: нет слушателя 'trackly-notify-activated'");
    else {
      if (!lb.includes('runOrOffer('))
        fail('C11', 'systemNotify: активация ОС не идёт через runOrOffer(');
      if (/\bactivate\(/.test(lb))
        fail('C11', 'systemNotify: активация ОС вызывает activate() напрямую');
    }
    if (!sn.includes('[role="dialog"][aria-modal="true"]'))
      fail('C11', 'systemNotify: нет селектора модального окна');
    const rb = funcBody(sn, /function runOrOffer\([^)]*\)[^{]*\{/);
    if (rb === null) fail('C11', 'systemNotify: runOrOffer не найден');
    else {
      const mq = rb.indexOf('MODAL_SELECTOR');
      const of = rb.indexOf('offer(');
      const ac = rb.search(/\btarget\.activate\(/);
      if (mq < 0 || of < 0 || ac < 0)
        fail('C11', 'systemNotify: runOrOffer без MODAL_SELECTOR / offer( / target.activate(');
      else if (mq > ac || of > ac)
        fail('C11', 'systemNotify: переход activate() стоит РАНЬШЕ проверки модального окна');
    }
    const ob = funcBody(sn, /function offer\([^)]*\)[^{]*\{/);
    if (ob === null || !ob.includes('pushToast('))
      fail('C11', 'systemNotify: offer() не показывает тост');
    const wb = funcBody(sn, /function isWindowsDesktop\(\)[^{]*\{/);
    if (wb === null || !/\/Windows\/\.test\(navigator\.userAgent\)/.test(wb))
      fail('C11', 'systemNotify: isWindowsDesktop не проверяет Windows в userAgent');
    const fb = funcBody(sn, /onFocusChanged\(\(\{[^}]*\}\) => \{/);
    if (fb === null) fail('C11', 'systemNotify: нет обработчика onFocusChanged');
    else {
      if (!fb.includes('offer('))
        fail('C11', 'systemNotify: запасной механизм не предлагает (offer)');
      if (/\bactivate\b/.test(fb))
        fail('C11', 'systemNotify: запасной механизм по фокусу переходит сам (activate)');
    }
    if (!/const FOCUS_FALLBACK_MS = \d/.test(sn))
      fail('C11', 'systemNotify: нет константы FOCUS_FALLBACK_MS');
    if (/features\//.test(sn)) fail('C11', 'systemNotify: обёртка знает про features/');
  }
  if (cn !== null) {
    if (
      !/showSystemNotification\(text\.title, text\.body, \{\s*activate: \(\) => openRequestTarget\(requestId, 'chat'\),\s*href: link\.href,/.test(
        cn,
      )
    )
      fail('C11', 'chatNotifications: уведомление без цели openRequestTarget(requestId, chat)');
    if (
      !cn.includes(
        "const link = { label: 'Открыть чат', href: requestTargetHref(requestId, 'chat') };",
      )
    )
      fail('C11', 'chatNotifications: ссылка тоста не через requestTargetHref');
    if (cn.includes('#/requests?id='))
      fail('C11', 'chatNotifications: ссылка собрана вручную, без уникального n');
  }
  const el = get('features/layout/EmployeeLayout.svelte');
  if (el !== null) {
    if (el.includes('new Notification(')) fail('C11', 'EmployeeLayout: прямой new Notification(');
    if (/\bdocument\.hidden\b/.test(el))
      fail('C11', 'EmployeeLayout: document.hidden вместо фокуса');
    const eb = funcBody(el, /function handleEmployeeWsEvent\([^)]*\)[^{]*\{/);
    if (eb === null) fail('C11', 'EmployeeLayout: handleEmployeeWsEvent не найден');
    else {
      const pt = eb.indexOf('pushToast(');
      const fo = eb.indexOf('if (!appHasFocus())');
      const sy = eb.indexOf('showSystemNotification(');
      if (pt < 0 || fo < 0 || sy < 0)
        fail(
          'C11',
          'EmployeeLayout: нет pushToast( / if (!appHasFocus()) / showSystemNotification(',
        );
      else {
        if (pt > fo) fail('C11', 'EmployeeLayout: тост стоит ПОСЛЕ проверки фокуса');
        if (sy < fo) fail('C11', 'EmployeeLayout: уведомление вне проверки фокуса');
        if (/\belse\b/.test(eb)) fail('C11', 'EmployeeLayout: «тост ИЛИ уведомление» (else)');
        if (!eb.slice(pt, fo).includes("requestTargetHref(event.requestId, 'info')"))
          fail('C11', 'EmployeeLayout: у тоста статуса нет ссылки на вкладку «Информация»');
        if (!eb.slice(sy).includes("openRequestTarget(event.requestId, 'info')"))
          fail('C11', 'EmployeeLayout: у уведомления статуса нет цели «Информация»');
      }
    }
  }
  const rp = get('features/requests/RequestsPage.svelte');
  if (rp !== null) {
    if (!/parseRequestTarget\(router\.querystring\)/.test(rp) || !/setTab\(tab\)/.test(rp))
      fail('C11', 'RequestsPage: ссылка не выбирает вкладку');
  }
  const rt = get(TARGET);
  if (rt !== null) {
    if (!rt.includes('&n=${Date.now()') || !rt.includes('counter += 1'))
      fail('C11', 'requestTarget: у ссылки нет уникального параметра n');
    if (!/raw === 'chat' \|\| raw === 'info'/.test(rt))
      fail('C11', 'requestTarget: разбор ссылки понимает не обе вкладки, chat и info');
  }
  const rs = files[RUST_REL] === undefined ? null : stripComments(files[RUST_REL]);
  if (rs !== null) {
    if (!rs.includes('on_activated')) fail('C11', 'system_notify.rs: нет on_activated');
    if (!rs.includes('"trackly-notify-activated"'))
      fail('C11', 'system_notify.rs: нет имени события trackly-notify-activated');
    if (sn !== null && !sn.includes("'trackly-notify-activated'"))
      fail('C11', 'systemNotify: имя события расходится с Rust');
    for (const bad of [
      'windows_registry',
      'CURRENT_USER',
      'AppUserModelId\\',
      '.lnk',
      'APPDATA',
      'SetCurrentProcessExplicitAppUserModelID',
    ])
      if (rs.includes(bad)) fail('C11', `system_notify.rs: запрещённая строка ${bad} (portable)`);
    for (const must of [
      'uninstall.exe',
      'PORTABLE_AUMID',
      '.text2(',
      '.sound(None)',
      'Duration::Short',
      'on_dismissed',
      'async_runtime::spawn(',
      '.Setting()',
    ])
      if (!rs.includes(must)) fail('C11', `system_notify.rs: нет ${must} (R3-1)`);
    if (rs.includes('spawn_blocking')) fail('C11', 'system_notify.rs: вернулся spawn_blocking');
    if (rs.includes('.text1(&body)')) fail('C11', 'system_notify.rs: text1(&body) вместо text2');
    const nb = funcBody(rs, /pub async fn notify_desktop\s*\(/);
    if (nb === null) fail('C11', 'system_notify.rs: notify_desktop не найден');
    else {
      const pd = count(nb, 'probe_decision(');
      const tn = nb.indexOf('Toast::new(');
      if (pd < 2)
        fail('C11', 'system_notify.rs: в notify_desktop меньше двух вызовов probe_decision(');
      else if (tn < 0 || nb.lastIndexOf('probe_decision(') > tn)
        fail('C11', 'system_notify.rs: probe_decision( стоит ПОСЛЕ Toast::new( в notify_desktop');
      if (
        !nb.includes('ProbeDecision::Suppress') ||
        !nb.includes('NotifyDesktopOutcome::Suppressed')
      )
        fail('C11', 'system_notify.rs: notify_desktop не возвращает Suppressed при Suppress');
      const act = funcBody(nb, /\.on_activated\(move \|_action\| \{/);
      if (act === null || !/tracing::\w+!\(/.test(act))
        fail('C11', 'system_notify.rs: on_activated без tracing-вызова');
      const dis = funcBody(nb, /\.on_dismissed\(move \|reason\| \{/);
      if (dis === null || !/tracing::\w+!\(/.test(dis))
        fail('C11', 'system_notify.rs: on_dismissed без tracing-вызова');
    }
    const pb = funcBody(rs, /pub fn probe_decision\s*\(/);
    if (pb === null) fail('C11', 'system_notify.rs: probe_decision не найден');
    else {
      const arms = [...pb.matchAll(/ProbeKind::Disabled\)?\s*=>\s*ProbeDecision::(\w+)/g)];
      if (arms.length === 0) fail('C11', 'system_notify.rs: в probe_decision нет ветки Disabled');
      for (const a of arms)
        if (a[1] !== 'Suppress')
          fail('C11', `system_notify.rs: Disabled ведёт к ${a[1]}, а не к Suppress`);
    }
    // Приватность логов: ни текста, ни путей.
    const logCalls = [...rs.matchAll(/tracing::(?:trace|debug|info|warn|error)!\(/g)];
    let notifyLogs = 0;
    for (const m of logCalls) {
      const call = parenBody(rs, m.index + m[0].length - 1);
      if (call === null) continue;
      if (call.includes('notify_desktop:')) notifyLogs++;
      if (/\b(title|body|exe_dir|app_id)\b/.test(call) || call.includes('display()'))
        fail('C11', 'system_notify.rs: в tracing-вызове текст уведомления или путь');
    }
    if (notifyLogs < 6)
      fail('C11', `system_notify.rs: tracing «notify_desktop:» ${notifyLogs} < 6`);
  }
  fired.add('C11');

  // C8
  if (fired.size < MIN_RULES) fail('C8', `сработало ${fired.size} правил из ${MIN_RULES}`);
  return v;
}

function selftest(files) {
  const real = check(files);
  if (real.length > 0) {
    for (const x of real) console.error(`${TAG} FAIL — [${x.code}] ${x.msg}`);
    console.error(`${TAG} SELFTEST FAIL — реальные файлы не зелёные`);
    process.exit(1);
  }
  const uniq = (src, anchor) => {
    const n = count(src, anchor);
    if (n !== 1) {
      console.error(`${TAG} SELFTEST FAIL — якорь мутации не уникален (${n}): ${anchor}`);
      process.exit(1);
    }
  };
  // Перестановка: вырезать якорь и вставить сразу после `after` (после первого вхождения).
  const reorder = (rel, anchor, after) => () => {
    const src = files[rel];
    uniq(src, anchor);
    uniq(src, after);
    const cut = src.replace(anchor, '');
    const i = cut.indexOf(after) + after.length;
    return { ...files, [rel]: cut.slice(0, i) + '\n' + anchor + cut.slice(i) };
  };
  const swapText = (rel, from, to) => () => {
    uniq(files[rel], from);
    return { ...files, [rel]: files[rel].replace(from, to) };
  };
  const mutants = [
    {
      name: 'C7: лента вне ветки вкладки «Чат»',
      expect: 'C7',
      make: swapText(
        'features/requests/RequestDetail.svelte',
        "{#if request && showTabs && activeTab === 'chat'}",
        '{#if request && showTabs}',
      ),
    },
    {
      name: 'C7: вкладки у «Регистрации в AD»',
      expect: 'C7',
      make: swapText(
        'features/requests/RequestDetail.svelte',
        '$derived(request !== null && !isAdRegister)',
        '$derived(request !== null)',
      ),
    },
    {
      name: 'перестановка: выход по решению после pushToast',
      expect: 'C5',
      make: reorder(
        `${CHAT}chatNotifications.svelte.ts`,
        '  if (!d.show) return;\n',
        '  trimSticky();',
      ),
    },
    {
      name: 'перестановка: выход по решению после уведомления ОС',
      expect: 'C5',
      make: reorder(
        `${CHAT}chatNotifications.svelte.ts`,
        '  if (!d.show) return;\n',
        "  if (d.sound !== 'none') {",
      ),
    },
    {
      name: 'своё сообщение не отсеяно',
      expect: 'C5',
      make: swapText(MESSAGES, 'if (m.isOwn || ', 'if ('),
    },
    {
      name: 'повод решён мимо messageReason',
      expect: 'C5',
      make: swapText(`${CHAT}chatNotifications.svelte.ts`, '= messageReason(', '= ownReason('),
    },
    {
      name: 'перестановка: своё сообщение после повода',
      expect: 'C5',
      make: swapText(
        MESSAGES,
        '  if (m.isOwn || isGoneMessage(m)) return null;\n  if (m.seq === rev) {',
        "  if (m.seq === rev) return 'message';\n  if (m.isOwn || isGoneMessage(m)) return null;\n  if (m.seq === rev) {",
      ),
    },
    {
      name: 'заглушение не отдано решению',
      expect: 'C5',
      make: swapText(
        `${CHAT}chatNotifications.svelte.ts`,
        'convMuted: conversation.muted === true,',
        'convMuted: false,',
      ),
    },
    {
      name: 'возврат document.hidden',
      expect: 'C5',
      make: swapText(
        `${CHAT}chatNotifications.svelte.ts`,
        'windowFocused: appHasFocus(),',
        'windowFocused: !document.hidden,',
      ),
    },
    {
      name: 'возврат ветки по роли',
      expect: 'C5',
      make: swapText(
        `${CHAT}chatNotifications.svelte.ts`,
        '  if (!d.show) return;\n',
        "  if (!d.show) return;\n  if (authStore.user?.role === 'employee') return;\n",
      ),
    },
    {
      name: 'прямой new Notification(',
      expect: 'C5',
      make: swapText(
        `${CHAT}chatNotifications.svelte.ts`,
        '    void showSystemNotification(text.title, text.body, {',
        '    new Notification(text.title);\n    void showSystemNotification(text.title, text.body, {',
      ),
    },
    {
      name: 'внесён {@html}',
      expect: 'C1',
      make: () => ({
        ...files,
        [`${CHAT}RequestThread.svelte`]: files[`${CHAT}RequestThread.svelte`] + '\n{@html text}\n',
      }),
    },
    {
      name: 'внесён нативный <select>',
      expect: 'C1',
      make: () => ({
        ...files,
        [`${CHAT}RequestChatNotice.svelte`]:
          files[`${CHAT}RequestChatNotice.svelte`] + '\n<select></select>\n',
      }),
    },
    {
      name: 'C11: вызов без цели в chatNotifications',
      expect: 'C11',
      make: swapText(
        `${CHAT}chatNotifications.svelte.ts`,
        "activate: () => openRequestTarget(requestId, 'chat'),",
        'activate: () => {},',
      ),
    },
    {
      name: 'C11: ссылка тоста собрана вручную (без n)',
      expect: 'C11',
      make: swapText(
        `${CHAT}chatNotifications.svelte.ts`,
        "href: requestTargetHref(requestId, 'chat') };",
        'href: `#/requests?id=${requestId}&tab=chat` };',
      ),
    },
    {
      name: 'unreadStore не читает mutedRequestIds',
      expect: 'C6',
      make: swapText(UNREAD_STORE, 'of res.mutedRequestIds)', 'of [])'),
    },
    {
      name: 'нет сброса при смене пользователя',
      expect: 'C6',
      make: swapText(UNREAD_STORE, 'registerUserScopedReset(resetUnread);', 'noop(resetUnread);'),
    },
    {
      name: 'C12: перестановка — линия переехала из .header-row в .subheader',
      expect: 'C12',
      make: () => {
        const rel = '../../packages/kit/src/components/DetailPanel.svelte';
        const src = files[rel];
        const hrOpen = '.detail-header.with-subheader .header-row {';
        const subOpen = '.detail-header.with-subheader .subheader {';
        const line = '    border-bottom: 1px solid var(--tr-border);\n';
        uniq(src, hrOpen);
        uniq(src, subOpen);
        const a = src.indexOf(line, src.indexOf(hrOpen));
        const cut = src.slice(0, a) + src.slice(a + line.length);
        const at = cut.indexOf(subOpen) + subOpen.length;
        return { ...files, [rel]: cut.slice(0, at) + '\n' + line + cut.slice(at) };
      },
    },
    {
      name: 'C12: линия под вкладками снята (border-bottom: none)',
      expect: 'C12',
      make: swapText(
        '../../packages/kit/src/components/DetailPanel.svelte',
        '    // Две линии: под строкой «заголовок + кнопки» (.header-row, R2-4) и под строкой вкладок (нижняя граница шапки, R3-3); цвет тот же, что у базовой шапки.\n    border-bottom: 1px solid var(--tr-border);',
        '    border-bottom: none;',
      ),
    },
    {
      name: 'C12: перестановка — линия под вкладками переехала в .subheader',
      expect: 'C12',
      make: () => {
        const rel = '../../packages/kit/src/components/DetailPanel.svelte';
        const src = files[rel];
        const wsOpen = '\n  .detail-header.with-subheader {';
        const subOpen = '.detail-header.with-subheader .subheader {';
        const line = '    border-bottom: 1px solid var(--tr-border);\n';
        uniq(src, wsOpen);
        uniq(src, subOpen);
        const a = src.indexOf(line, src.indexOf(wsOpen));
        if (a < 0 || a > src.indexOf(subOpen)) {
          console.error(`${TAG} SELFTEST FAIL — линия with-subheader не найдена`);
          process.exit(1);
        }
        const cut = src.slice(0, a) + src.slice(a + line.length);
        const at = cut.indexOf(subOpen) + subOpen.length;
        return { ...files, [rel]: cut.slice(0, at) + '\n' + line + cut.slice(at) };
      },
    },
    {
      name: 'C12: у .header-row снята линия',
      expect: 'C12',
      make: swapText(
        '../../packages/kit/src/components/DetailPanel.svelte',
        '    padding: 0 var(--tr-space-xl) var(--tr-space-md);\n    border-bottom: 1px solid var(--tr-border);',
        '    padding: 0 var(--tr-space-xl) var(--tr-space-md);',
      ),
    },
    {
      name: 'C12: fill-body без отрицательного поля',
      expect: 'C12',
      make: swapText(
        '../../packages/kit/src/components/DetailPanel.svelte',
        '.detail-panel.fill .fill-body {\n    margin: 0 calc(var(--tr-space-xl) * -1);',
        '.detail-panel.fill .fill-body {\n    margin: 0;',
      ),
    },
    {
      name: 'C12: у шапки «Чата» вернулся нижний зазор',
      expect: 'C12',
      make: swapText(
        '../../packages/kit/src/components/DetailPanel.svelte',
        '.detail-panel.fill .detail-header.with-subheader {\n    margin-bottom: 0;',
        '.detail-panel.fill .detail-header.with-subheader {\n    margin-bottom: var(--tr-space-xl);',
      ),
    },
    {
      name: 'C12: снята линия с базового .detail-header (регрессия других страниц)',
      expect: 'C12',
      make: swapText(
        '../../packages/kit/src/components/DetailPanel.svelte',
        '    background: var(--tr-surface-raised);\n    border-bottom: 1px solid var(--tr-border);\n  }',
        '    background: var(--tr-surface-raised);\n  }',
      ),
    },
    {
      name: 'C10: перестановка — ChatMuteToggle вынесен перед сниппетом полосы вкладок',
      expect: 'C10',
      make: reorder(
        'features/requests/RequestDetail.svelte',
        '<ChatMuteToggle requestId={request.id} />',
        '</script>',
      ),
    },
    {
      name: 'C10: пустой обработчик вместо toggleMute',
      expect: 'C10',
      make: swapText(
        `${CHAT}ChatMuteToggle.svelte`,
        'onclick={() => void toggleMute(requestId, !muted)}',
        'onclick={() => void 0}',
      ),
    },
    {
      name: 'C10: снят aria-pressed',
      expect: 'C10',
      make: swapText(`${CHAT}ChatMuteToggle.svelte`, 'aria-pressed={muted}', 'data-x={muted}'),
    },
    {
      name: 'C10: $effect в ChatMuteToggle',
      expect: 'C10',
      make: swapText(
        `${CHAT}ChatMuteToggle.svelte`,
        'const muted = $derived(',
        '$effect(() => {});\n  const muted = $derived(',
      ),
    },
    {
      name: 'C10: сниппет полосы вкладок без showTabs',
      expect: 'C10',
      make: swapText(
        'features/requests/RequestDetail.svelte',
        'subheader={showTabs && request ? tabsSubheader : undefined}',
        'subheader={request ? tabsSubheader : undefined}',
      ),
    },
    {
      name: 'C11: снят .onclick',
      expect: 'C11',
      make: swapText('lib/platform/systemNotify.ts', 'n.onclick = () => {', 'n.onclickx = () => {'),
    },
    {
      name: 'C11: перестановка — sendNotification раньше notifyDesktop',
      expect: 'C11',
      make: reorder(
        'lib/platform/systemNotify.ts',
        '      sendNotification({ title, body });\n',
        '      if (!(await isPermissionGranted())) return false;',
      ),
    },
    {
      name: 'C11: перестановка — activate раньше проверки модалки',
      expect: 'C11',
      make: reorder(
        'lib/platform/systemNotify.ts',
        '    target.activate();\n',
        '  try {\n    if (document.querySelector(MODAL_SELECTOR)) {',
      ),
    },
    {
      name: 'C11: onclick зовёт activate мимо runOrOffer',
      expect: 'C11',
      make: swapText(
        'lib/platform/systemNotify.ts',
        '        runOrOffer(target, body);\n      };',
        '        target.activate();\n      };',
      ),
    },
    {
      name: 'C11: активация ОС зовёт activate мимо runOrOffer',
      expect: 'C11',
      make: swapText(
        'lib/platform/systemNotify.ts',
        'if (rec) runOrOffer(rec.target, rec.body);',
        'if (rec) rec.target.activate();',
      ),
    },
    {
      name: 'C11: запасной механизм на Windows тоже',
      expect: 'C11',
      make: swapText(
        'lib/platform/systemNotify.ts',
        'if (target && !isWindowsDesktop()) void armFocusFallback(',
        'if (target) void armFocusFallback(',
      ),
    },
    {
      name: 'C11: запасной механизм навигирует',
      expect: 'C11',
      make: swapText(
        'lib/platform/systemNotify.ts',
        '        offer(p.target, p.body);',
        '        p.target.activate();',
      ),
    },
    {
      name: 'C11: снята проверка модалки',
      expect: 'C11',
      make: swapText(
        'lib/platform/systemNotify.ts',
        'if (document.querySelector(MODAL_SELECTOR)) {',
        'if (false) {',
      ),
    },
    {
      name: 'C11: EmployeeLayout возвращён к «тост ИЛИ уведомление»',
      expect: 'C11',
      make: swapText(
        'features/layout/EmployeeLayout.svelte',
        '    if (!appHasFocus()) {\n      void showSystemNotification',
        '    else if (!appHasFocus()) {\n      void showSystemNotification',
      ),
    },
    {
      name: 'C11: EmployeeLayout снова document.hidden',
      expect: 'C11',
      make: swapText(
        'features/layout/EmployeeLayout.svelte',
        'if (!appHasFocus()) {',
        'if (document.hidden) {',
      ),
    },
    {
      name: 'C11: перестановка — уведомление раньше тоста в EmployeeLayout',
      expect: 'C11',
      make: reorder(
        'features/layout/EmployeeLayout.svelte',
        "    pushToast(negative ? 'info' : 'success', text, {\n      link: { label: 'Открыть заявку', href: requestTargetHref(event.requestId, 'info') },\n    });\n",
        '        label: `Открыть заявку №${event.requestId}`,\n      });\n    }\n',
      ),
    },
    {
      name: 'C11: EmployeeLayout без цели «Информация»',
      expect: 'C11',
      make: swapText(
        'features/layout/EmployeeLayout.svelte',
        "activate: () => openRequestTarget(event.requestId, 'info'),",
        "activate: () => openRequestTarget(event.requestId, 'chat'),",
      ),
    },
    {
      name: 'C11: ссылка с tab=info не выбирает вкладку',
      expect: 'C11',
      make: swapText(TARGET, "raw === 'chat' || raw === 'info'", "raw === 'chat'"),
    },
    {
      name: 'C11: RequestsPage не ставит вкладку из ссылки',
      expect: 'C11',
      make: swapText('features/requests/RequestsPage.svelte', 'setTab(tab);', ';'),
    },
    {
      name: 'C11: ссылка без уникального n',
      expect: 'C11',
      make: swapText(TARGET, '&n=${Date.now()', '&x=${Date.now()'),
    },
    {
      name: 'C11: Rust — регистрация AUMID',
      expect: 'C11',
      make: () => ({
        ...files,
        [RUST_REL]: files[RUST_REL] + '\nfn x() { SetCurrentProcessExplicitAppUserModelID(); }\n',
      }),
    },
    {
      name: 'C11: Rust — запись в реестр (CURRENT_USER)',
      expect: 'C11',
      make: () => ({ ...files, [RUST_REL]: files[RUST_REL] + '\nconst K: u32 = CURRENT_USER;\n' }),
    },
    {
      name: 'C11: Rust — имя события разошлось',
      expect: 'C11',
      make: swapText(RUST_REL, '"trackly-notify-activated"', '"trackly-notify-clicked"'),
    },
    {
      name: 'C11: Rust — вернулся spawn_blocking',
      expect: 'C11',
      make: swapText(
        RUST_REL,
        'tauri::async_runtime::spawn(async move',
        'tauri::async_runtime::spawn_blocking(async move',
      ),
    },
    {
      name: 'C11: Rust — text1(&body) вместо text2',
      expect: 'C11',
      make: swapText(RUST_REL, '.text2(&body)', '.text1(&body)'),
    },
    {
      name: 'C11: Rust — без маркера uninstall.exe',
      expect: 'C11',
      make: swapText(
        RUST_REL,
        'const NSIS_UNINSTALLER: &str = "uninstall.exe";',
        'const NSIS_UNINSTALLER: &str = "x.bin";',
      ),
    },
    {
      name: 'C11: Rust — перестановка: второй probe_decision после Toast::new',
      expect: 'C11',
      make: reorder(
        RUST_REL,
        '            decision = probe_decision(choice, probe_kind);\n',
        'Toast::new(&aumid)',
      ),
    },
    {
      name: 'C11: Rust — откат при Disabled',
      expect: 'C11',
      make: swapText(
        RUST_REL,
        '(_, ProbeKind::Disabled) => ProbeDecision::Suppress,',
        '(_, ProbeKind::Disabled) => ProbeDecision::FallbackToPowershell,',
      ),
    },
    {
      name: 'C11: Rust — в лог попал body',
      expect: 'C11',
      make: swapText(
        RUST_REL,
        'probe = %probe_desc, decision = ?decision, "notify_desktop: probe");\n        if decision',
        'probe = %probe_desc, body = %body, decision = ?decision, "notify_desktop: probe");\n        if decision',
      ),
    },
    {
      name: 'C11: Rust — в лог попал путь',
      expect: 'C11',
      make: swapText(
        RUST_REL,
        'tracing::info!(token, "notify_desktop: called");',
        'tracing::info!(token, "notify_desktop: called");\n    tracing::info!(dir = %exe_dir.display(), "notify_desktop: x");',
      ),
    },
    {
      name: 'C11: Rust — on_dismissed без лога',
      expect: 'C11',
      make: swapText(
        RUST_REL,
        'tracing::info!(token, reason = ?reason, "notify_desktop: toast dismissed");',
        'let _ = reason;',
      ),
    },
    {
      name: 'C11: TS — suppressed после sendNotification',
      expect: 'C11',
      make: () => {
        const src = files['lib/platform/systemNotify.ts'];
        const blk = src.slice(
          src.indexOf("          if (outcome === 'suppressed') {"),
          src.indexOf('        } catch {\n          /* команда недоступна'),
        );
        uniq(src, blk);
        const cut = src.replace(blk, '');
        const k = '      sendNotification({ title, body });\n';
        const i = cut.indexOf(k) + k.length;
        return {
          ...files,
          ['lib/platform/systemNotify.ts']: cut.slice(0, i) + blk + cut.slice(i),
        };
      },
    },
    {
      name: 'C11: TS — нет ветки suppressed',
      expect: 'C11',
      make: swapText(
        'lib/platform/systemNotify.ts',
        "outcome === 'suppressed'",
        "outcome === 'other'",
      ),
    },
    {
      name: 'C11: пропал Rust-файл',
      expect: 'C0',
      make: () => {
        const copy = { ...files };
        delete copy[RUST_REL];
        return copy;
      },
    },
    {
      name: 'C14: в dismissChatToast удалён removeToast(',
      expect: 'C14',
      make: swapText(`${CHAT}chatNotifications.svelte.ts`, '  removeToast(shown.toastId);\n', ''),
    },
    {
      name: 'C14: перестановка — toastByRequest.delete( раньше .get(',
      expect: 'C14',
      make: swapText(
        `${CHAT}chatNotifications.svelte.ts`,
        '  const shown = toastByRequest.get(requestId);\n  if (shown === undefined) return;',
        '  toastByRequest.delete(requestId);\n  const shown = toastByRequest.get(requestId);\n  if (shown === undefined) return;',
      ),
    },
    {
      name: 'пропал файл (не «пропуск», а красный)',
      expect: 'C0',
      make: () => {
        const copy = { ...files };
        delete copy[`${CHAT}RequestThread.svelte`];
        return copy;
      },
    },
  ];
  let bad = 0;
  for (const m of mutants) {
    const codes = check(m.make()).map((x) => x.code);
    const ok = codes.includes(m.expect);
    console.log(`${TAG} мутант «${m.name}»: ${ok ? 'обнаружен' : 'НЕ ОБНАРУЖЕН'} [${m.expect}]`);
    if (!ok) bad++;
  }
  if (bad > 0) process.exit(1);
  console.log(`${TAG} SELFTEST PASS — реальные файлы зелёные, ${mutants.length} мутантов красные`);
}

function main() {
  const files = readFiles();
  if (process.argv.includes('--selftest')) return selftest(files);
  const violations = check(files);
  if (violations.length > 0) {
    for (const x of violations) console.error(`${TAG} FAIL — [${x.code}] ${x.msg}`);
    process.exit(1);
  }
  console.log(`${TAG} PASS — 0 нарушений`);
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) main();
