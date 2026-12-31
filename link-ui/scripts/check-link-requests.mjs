#!/usr/bin/env node
// [check-link-requests] Вкладка «Заявки» в Link (Фаза 57; D-04, D-15, DSN-15, T-57-18-01, T-57-18-03).
//
// Исполняются НАСТОЯЩИЕ App, ChatView, RequestsView, ModerationScreen, навигация, запуск сторов и
// сторы @trackly/requests. Заглушены Tauri, сокет, ответы сервера и остальные компоненты.
//
//   [LR1] обе вкладки смонтированы всегда и не пересоздаются, на экране ровно одна; прячет их hidden с
//         правилом CSS; роли, связи и клавиши вкладок; ChatShell знает, что он скрыт и что лента нужна
//         чату заявки;
//   [LR2] навигация: без вкладки - последняя открытая, с вкладкой - названная, повторный переход к
//         тому же сообщению заметен; возврат из «Модерации» - туда, откуда пришли; своя беседа и
//         уведомление ведут на «Чат»;
//   [LR3] выход и смена пользователя убирают ленту, находки, непрочитанное, чат и выбранную заявку, а
//         поздние ответы прежнему не возвращают их; следующему его лента загружается;
//   [LR4] роль вложений и хоста заявок приходит с лентой, а не постоянная;
//   [LR5] в link-ui/src нет includeAdRegister и имён маршрутов, закрытых прокси;
//   [LR6] счётчик вкладки: число заявок, «99+», подпись; открытая не считается, только пока её чат на
//         экране активного окна;
//   [LR7] строка: значок, тип и предмет, вторая строка для сообщения, вложения, события, удалённого и
//         черновика, номер и статус, значки (у заглушённой «@» акцентная), подпись и title;
//   [LR8] событие поднимает строку; видимые строки и фокус остаются на месте, в том числе после
//         скрытой вкладки; следующая порция - за 300px до конца и только на экране;
//   [LR9] пустые состояния по фильтру и роли; кнопки создания без связи неактивны;
//   [LR10] загрузка, ошибка первой загрузки и подгрузки, нет связи; сбой фонового обновления молчит;
//   [LR11] одна остановка Tab, стрелки, Home, End, выбор, роли и подписи списка;
//   [LR12] ad_register не рисуется, даже если сервер его прислал;
//   [LR13] «Обработка заявки пока в Trackly» - у Менеджера и Администратора, пока заявка активна;
//   [LR14] шапка и поля трёх типов, комментарий специалиста у Сотрудника, заходы в сервис, история;
//   [LR15] карточка: ничего не выбрано, загрузка, ошибка с «Повторить», удалена и нет доступа с тостом и
//         без него по событию, обновление на месте; Esc её не закрывает;
//   [LR16] вкладки карточки: последняя открытая и названная, счётчик, клавиши, фокус после перехода
//         не из списка;
//   [LR17] поздний ответ прежней заявки не попадает в новую карточку;
//   [LR18] права на файлы: приём, «Удалить», «Восстановить» и «Удалить навсегда» - только по ответу
//         сервера и своему id, а не по роли; без связи действия неактивны; подтверждения, просмотр,
//         переходы из «Истории» и от захода в сервис;
//   [LR19] вставка и перетаскивание: только на видимой «Информации», без окна поверх, не из поля
//         ввода и не без связи;
//   [LR20] файл уходит в ту заявку, для которой выбран, и в другой карточке не виден; обновление
//         заявки на месте очередь не стирает, уход с карточки - тоже: отказ приходит тостом с номером
//         заявки, вернулись - файлы снова видны, сменился пользователь - остальное не отправляется;
//   [LR21] отказы: размер по свежему пределу, пустой файл, папка, отказ сервера; «Скрыть»;
//   [LR22] attachments_changed чужой карточки список не трогает, своей - обновляет без спиннера;
//   [LR23] чат заявки без ленты: загрузка, раздел «Чат» ещё не отдал ленту, не перенесена, нет доступа,
//         ошибка с «Повторить»; уходя, сначала убирает ленту, потом отдаёт;
//   [LR24] переход к сообщению и к событию, в том числе повторный и обогнавший список событий;
//         исполненный не повторяется; место в ленте возвращается только своей заявке и той же ленте;
//         ссылки на заявку и на файл из события;
//   [LR25] закрытая заявка: ленту видно, писать нельзя, лента не пересоздаётся, о черновике сказано;
//   [LR26] «Переслать» есть, беседа из тоста открывается на вкладке «Чат»;
//   [LR27] «Новая заявка»: открывается из трёх мест у любой роли; три типа, списки, ошибки полей и
//         сервера, фокус; список с ошибкой и «Повторить»; закрытие и пустая форма при новом открытии;
//   [LR28] двойное нажатие и Ctrl+Enter - один запрос, поля неактивны, фокус в окне; закрыли во время
//         отправки - заявка не открывается, о поданной сказано, но не другому пользователю;
//   [LR29] обрыв: у ремонта свой текст и повтор только по нажатию, у картриджа повтор с тем же id;
//         введённое на месте, сырого текста сервера нет;
//   [LR30] устройство уже в ремонте: предупреждение, «Присоединиться», открыта общая заявка;
//   [LR31] принтер стал недоступен: текст у поля, выбор снят, список перечитан;
//   [LR32] поданная заявка открыта и есть в списке, «Закрытые» сменились, поиск очищен, фокус в карточке
//         или в поле чата; уход на «Чат» окно прячет, но не сбрасывает;
//   [LR33] без связи отправить нельзя, введённое цело, фокус остаётся в окне;
//   [LR34] «Отменить заявку»: таблица по автору, роли, типу, статусу и состоянию ремонта; окно, без связи;
//   [LR35] ремонт и прочие отменяются разными маршрутами с той версией, которую видели; итог виден
//         сразу, другой заявке и другому пользователю он не достаётся;
//   [LR36] отказ: свой текст у изменённой заявки, карточка перечитана, фокус не потерян;
//   [LR37] заглушение: кнопка, строка и счётчик вкладки меняются сразу и откатываются при ошибке; без
//         связи неактивно, до переноса переписки кнопки нет;
//   [LR38] заглушение из другого клиента меняет кнопку, строку и счётчик;
//   [LR39] поиск: «Заявки» с одного знака, затем «Сообщения» с двух; прежние находки до ответа, «Показать
//         ещё» у каждой секции, «Ничего не найдено», часть истории, до переноса и без связи;
//   [LR40] где совпало: вторая строка называет поле, которого не видно, видимое подсвечено на месте;
//         разметка в найденном остаётся текстом;
//   [LR41] сбой одной секции не прячет другую и не даёт «Ничего не найдено», «Повторить» просит её же;
//   [LR42] щелчок по заявке - «Информация», по сообщению - «Чат» на нём, повторный тоже; поиск остаётся;
//         клавиши;
//   [LR43] крестик и Esc возвращают фильтр, выбор, прокрутку и фокус в поле;
//   [LR44] смена пользователя стирает поле и находки, поздний ответ их не возвращает;
//   [LR45] уведомления: щелчок ведёт в заявку на нужное место и вкладку, закрывает «Модерацию» и ставит
//         фокус в карточку; число для трея - беседы и заявки без открытого чата заявки; карточек прежнего
//         пользователя у следующего нет;
//   [LR46] «Настройки → Уведомления»: состав, порядок, подписи и подсказки групп у трёх ролей и до
//         первой ленты, «Новых заявок» у Сотрудника нет; порядок раздела и пояснение внизу;
//   [LR47] переключатель пишет только своё поле и показывает своё значение, соседи не меняются;
//   [LR48] отказ сервера возвращает значение и показывает строку, успешная запись её убирает;
//   [LR49] общий выключатель и обрыв связи делают группы неактивными, значения остаются;
//   [LR50] к заявке из уведомления под открытой формой: пустая закрыта, заполненная убрана и
//         возвращается по «Создать заявку»; под открытое окно фокус не уходит;
//   [LR51] вкладку выбрали стрелками: фокус остаётся на ней, поле ввода его не забирает;
//   [LR52] окна и меню заявок видны только на «Заявках», просмотр файла тоже и возвращается;
//   [LR53] файл, который несут мимо «Вложений», не принимается и webview не достаётся;
//   [LR54] миниатюра, не пришедшая из-за обрыва, запрашивается снова, когда связь вернулась;
//   [LR55] фокус окна от Rust главнее DOM: счётчик вкладки не расходится с треем;
//   [LR56] заявку открыли из списка: её карточка «Новая заявка» снята, чужая на месте.
// Ограничение: вида, настоящего фокуса и WebView2 здесь нет, высоты строк в LR8 подставные. Поведение ленты чата при suspended
// держит check-link-two-threads.
//
// Usage: node scripts/check-link-requests.mjs [--selftest]

import fs from 'node:fs';
import path from 'node:path';
import { installComponents } from '../../ui/scripts/_component-harness.mjs';
import { gateMain, pkgUrl, SRC, srcUrl, until } from '../../ui/scripts/_rune-harness.mjs';

const TAG = '[check-link-requests]';
const LINK = '../../link-ui/src/';
const REQ = '../../packages/requests/src/';
const APP = LINK + 'App.svelte';
const VIEW = LINK + 'components/ChatView.svelte';
const REQUESTS = LINK + 'components/requests/RequestsView.svelte';
const SIDEBAR = LINK + 'components/requests/RequestsSidebar.svelte';
const ROW = LINK + 'components/requests/RequestRow.svelte';
const MATCH = '../../packages/requests/src/searchMatch.ts';
const MUTE = LINK + 'components/requests/RequestMuteButton.svelte';
const CARD = LINK + 'components/requests/RequestCard.svelte';
const INFO = LINK + 'components/requests/RequestInfo.svelte';
const HISTORY = LINK + 'components/requests/RequestHistory.svelte';
const FILES = LINK + 'components/requests/LkAttachments.svelte';
const TILE = LINK + 'components/requests/LkAttachmentTile.svelte';
const QUEUE = '../../packages/attachments/src/intakeQueue.svelte.ts';
const TYPE_SVG = '../../packages/attachments/src/AttachmentTypeIcon.svelte';
const CHAT_TAB = LINK + 'components/requests/RequestThread.svelte';
const THREAD = '../../packages/chat/src/components/Thread.svelte';
const SCREEN = LINK + 'components/moderation/ModerationScreen.svelte';
const TYPE_ICON = LINK + 'lib/requestTypeIcon.ts';
const GUARD = '../../packages/kit/src/utils/focusGuard.ts';
const EDITOR = '../../packages/chat/src/editor/Editor.svelte';
const CREATE = LINK + 'components/requests/RequestCreateModal.svelte';
const SUBMIT = REQ + 'form/submitRequest.ts';
const POLICY = REQ + 'cancelPolicy.ts';
const CARD_STORE = LINK + 'lib/requestCard.svelte.ts';
const NAV = LINK + 'lib/requestsNav.svelte.ts';
const BOOT = LINK + 'lib/chatBoot.svelte.ts';
const HOST = LINK + 'lib/requestsHost.ts';
const CHAT_HOST = LINK + 'lib/chatHost.ts';
const BRIDGE = LINK + 'lib/notifyBridge.svelte.ts';
const MODERATION = LINK + 'lib/moderation.svelte.ts';
const FEED = REQ + 'feed.svelte.ts';
const UNREAD = REQ + 'chat/unreadStore.svelte.ts';
const REPO = path.resolve(SRC, '..', '..');
const PROXY = path.join(REPO, 'crates/link-app/src/api_proxy.rs');
const SEARCH = LINK + 'components/requests/RequestSearch.svelte';
const SEARCH_STORE = REQ + 'search.svelte.ts';
const SEARCH_BAR = '../../packages/chat/src/components/SearchBar.svelte';
const SETTINGS = LINK + 'components/SettingsModal.svelte';
const REASONS = LINK + 'components/NotifyReasons.svelte';
const SWITCH = '../../packages/link-design/src/LkSwitch.svelte';
const abs = (rel) => path.join(SRC, rel);
const SEGMENT = '../../packages/link-design/src/LkSegment.svelte';
const COMPOSE = '../../packages/chat/src/components/ComposeButton.svelte';

const STUBS = {
  '@trackly/link-design/surface': `export const setSurface = (f) => void globalThis.__h.surfaces.push(f);
  export const getSurface = () => () => true;`,
  './transport.svelte': 'export const isTauri = true;',
  '@trackly/kit/stores/theme.svelte': `export const themeStore = { preference: 'system', resolved: 'light' };
  export const setTheme = () => {};`,
  '@trackly/chat/soundAssets': 'export const SOUND_URLS = {};',
  '@tauri-apps/api/core': `export const invoke = (cmd, args, opts) => globalThis.__h.invoke(cmd, args, opts);
  export const convertFileSrc = (p) => p;`,
  '@tauri-apps/api/event': `export const listen = async (name, fn) => {
    const m = globalThis.__h.native; if (!m.has(name)) m.set(name, new Set()); m.get(name).add(fn);
    return () => m.get(name).delete(fn); };`,
  '@trackly/transport/ws': `export function onWsEvent(h) { const s = globalThis.__h.ws; s.add(h); return () => s.delete(h); }
  export function onWsResync(h) { const s = globalThis.__h.resync; s.add(h); return () => s.delete(h); }
  export const connectWs = async () => () => {};`,
};

/** Имена маршрутов из REQUESTS_CLOSED прокси. */
function closedRoutes() {
  const src = fs.readFileSync(PROXY, 'utf8');
  const list = /pub const REQUESTS_CLOSED: &\[&str\] = &\[([^\]]*)\]/.exec(src)?.[1] ?? '';
  return [...list.matchAll(/"([a-z_]+)"/g)].map((m) => m[1]);
}

/** Исходники Link без комментариев; порча мутанта применяется и к ним. */
function linkSources(overrides) {
  const out = [];
  const walk = (dir) => {
    for (const e of fs.readdirSync(dir, { withFileTypes: true })) {
      const p = path.join(dir, e.name);
      if (e.isDirectory()) walk(p);
      else if (/\.(svelte|ts)$/.test(e.name)) {
        let src = fs.readFileSync(p, 'utf8');
        for (const [from, to] of overrides[p] ?? []) src = src.replace(from, () => to);
        out.push([
          path.relative(REPO, p),
          src.replace(/<!--[\s\S]*?-->|\/\*[\s\S]*?\*\/|(^|\s)\/\/[^\n]*/g, '$1'),
        ]);
      }
    }
  };
  walk(abs(LINK));
  return out;
}

async function runCases(overrides) {
  const bad = [];
  // Мутанту хватает случая, который обязан покраснеть, и первого его нарушения: дальше случай только
  // ждёт того, чего уже не будет. Полный прогон всех занял бы минуты.
  const only = MUTANTS[Number(process.env.RUNE_HARNESS_MUTANT ?? -1)]?.expect;
  const CAUGHT = Symbol('мутант пойман');
  let inCase = false;
  const fail = (code, msg) => {
    bad.push(`[${code}] ${msg}`);
    if (inCase && code === only) throw CAUGHT;
  };
  const eq = (code, name, got, want) => {
    if (JSON.stringify(got) !== JSON.stringify(want))
      fail(code, `${name}: ${JSON.stringify(got)} != ${JSON.stringify(want)}`);
  };
  const ok = (code, cond, msg) => {
    if (!cond) fail(code, msg);
  };

  const user = (id) => ({
    id,
    display_name: `Иванов И.И. ${id}`,
    login: `u${id}`,
    can_moderate: true,
  });
  const event = (state) => ({
    state,
    tray_available: true,
    secrets_persistent: true,
    platform: 'windows',
    reset_available: false,
    update_required: false,
  });
  const connected = (id) => ({
    kind: 'connected',
    user: user(id),
    method: 'password',
    server: 's',
  });
  const loggedOut = {
    kind: 'needs_login',
    reason: null,
    can_retry_sso: false,
    after_logout: true,
    server: 's',
  };

  // Сервер: у каждого пользователя своя роль, лента, непрочитанное и находки.
  const S = {
    me: 1,
    unread: [],
    /** Заглушённые заявки. */
    muted: [],
    migrated: true,
    hold: null,
    feed: null,
    card: null,
    broken: {},
    fail: false,
    layout: false,
  };
  const H = {
    /** Кому показывать окна: по функции от каждого экрана. */
    surfaces: [],
    ws: new Set(),
    resync: new Set(),
    native: new Map(),
    calls: [],
    sent: [],
    uploads: [],
    /** Поданные заявки: команда и тело. */
    posts: [],
    /** Отмена и заглушение: команда и доводы. */
    acts: [],
    /** Записанные настройки. */
    prefs: [],
    /** Числа для трея. */
    tray: [],
  };
  globalThis.__h = H;
  const dto = (id, more = {}) => ({
    id,
    requestType: 'repair',
    status: 'open',
    requestedByUserId: 2,
    requesterName: null,
    printerDeviceId: null,
    printerName: null,
    description: null,
    categoryName: null,
    resolutionNotes: null,
    createdAtUtc: 1000,
    version: 1,
    ...more,
  });
  const row = (id) => ({
    request: { id, requestType: 'repair', status: 'open' },
    activityAtUtc: 1000 + id,
    last: null,
    unread: 0,
    mentions: 0,
    reactions: 0,
    muted: false,
    involved: true,
    draft: null,
  });
  const hit = (id) => ({
    row: row(id),
    field: 'description',
    snippet: 'картридж',
    matchStart: 0,
    matchLen: 8,
  });
  const unreadRow = (requestId, count = 3) => ({
    requestId,
    count,
    requestType: 'repair',
    involved: true,
    mentions: 0,
    reactions: 0,
    lastSeq: count,
    lastAuditId: 1,
  });
  // Чат заявки: беседа 700+id, три сообщения, события 10 и 11.
  const conv = (requestId, more = {}) => ({
    id: 700 + requestId,
    kind: 'request',
    requestId,
    title: null,
    lastSeq: 3,
    lastReadSeq: 3,
    readOnly: false,
    readOnlyReason: null,
    leftSeq: null,
    unreadCount: 0,
    memberNames: [],
    pinnedMessage: null,
    ...more,
  });
  const chatEvent = (auditId, action = 'create', more = {}) => ({
    auditId,
    action,
    atUtc: 1000 + auditId,
    actorUserId: 2,
    actorName: 'Петров П.П.',
    notes: null,
    relatedRequestId: null,
    placePath: null,
    showNotes: false,
    resolutionNotes: null,
    attachment: null,
    ...more,
  });
  const opened = (requestId, more = {}) => ({
    state: 'ok',
    conversation: conv(requestId),
    events: [chatEvent(10), chatEvent(11, 'custom:accept')],
    readAuditId: 11,
    draft: null,
    mergedIntoRequestId: null,
    ...more,
  });
  const message = (conversationId, seq) => ({
    id: conversationId * 100 + seq,
    conversationId,
    seq,
    rev: seq,
    kind: 'text',
    authorUserId: 2,
    clientMsgId: null,
    isOwn: false,
    bodyJson: '{}',
    bodyText: 'Текст',
    createdAtUtc: 1000 + seq,
  });
  const NO_FILES = {
    items: [],
    deleted: [],
    maxSizeBytes: 0,
    maxVideoBytes: 0,
    canAttach: false,
    canDeleteAny: false,
    canManageDeleted: false,
    readonly: false,
  };
  const reply = {
    requests_feed: (me, params) =>
      S.feed?.(params) ?? {
        items: [row(me * 100)],
        nextCursor: null,
        role: me === 1 ? 'admin' : 'employee',
        migrated: true,
      },
    request_chat_unread: () => ({
      migrated: S.migrated,
      maxAuditId: 5,
      items: S.unread,
      mutedRequestIds: S.muted,
    }),
    requests_get: (me, { id }) => S.card?.(id) ?? dto(id),
    requests_get_history: (me, { id }) => S.history?.(id) ?? [],
    attachments_list: (me, { parentId }) => ({ ...NO_FILES, ...S.list?.(parentId) }),
    attachments_history: (me, { parentId }) => S.files?.(parentId) ?? [],
    repairs_get_state: (me, { requestId }) => S.repair?.(requestId) ?? { requestId, visits: [] },
    request_chat_open: (me, { requestId }) => opened(requestId, S.chat?.(requestId)),
    request_chat_events: (me, { requestId }) => {
      const { events, readAuditId } = opened(requestId, S.chat?.(requestId));
      return { events, readAuditId };
    },
    im_history: (me, { conversationId }) => ({
      messages: [1, 2, 3].map((seq) => message(conversationId, seq)),
      hasOlder: false,
      hasNewer: false,
    }),
    im_reactions_unread: () => ({ items: [] }),
    im_draft_list: () => ({ drafts: [] }),
    link_prefs_get: () => S.prefs,
    link_prefs_set: (me, patch) => {
      H.prefs.push(patch);
      if (S.broken.link_prefs_set) return null;
      return (S.prefs = { ...S.prefs, ...patch });
    },
    request_printer_options: () => [
      { id: 1, name: 'Принтер 1', place: 'Кабинет 3' },
      { id: 2, name: 'Принтер 2', place: null },
      { id: 3, name: 'Принтер 3', place: 'Кабинет 3' },
    ],
    repairs_device_options: () => [
      { id: 21, name: 'Ноутбук', inventoryNo: '000123', typeName: 'Ноутбуки', inRepair: true },
      { id: 22, name: 'Монитор', inventoryNo: null, typeName: 'Мониторы', inRepair: false },
    ],
    requests_list_categories: () => [{ id: 4, name: 'Доступы' }],
    requests_create: (me, { dto: d }) => dto(500, { requestType: d.requestType }),
    repairs_create: (me, { dto: d }) => ({
      request: dto(d.deviceId === 21 ? 21 : 500),
      joined: d.deviceId === 21,
    }),
    requests_cancel: (me, { id }) => ({ ...(S.card?.(id) ?? dto(id)), status: 'cancelled' }),
    repairs_cancel_by_author: (me, { dto: { requestId: id } }) => ({
      request: { ...(S.card?.(id) ?? dto(id)), status: 'cancelled' },
      state: { requestId: id, moved: false, visits: [] },
    }),
    requests_search: (me, params) =>
      S.find?.(params) ?? { items: [hit(me * 100)], nextCursor: null },
    request_chat_search: (me, params) => S.findText?.(params) ?? { items: [], hasMore: false },
  };
  H.invoke = async (cmd, args, opts) => {
    if (cmd === 'link_upload') {
      const name = decodeURIComponent(opts.headers['x-att-name']);
      H.uploads.push([Number(opts.headers['x-att-parent-id']), name]);
      if (S.hold?.names.includes(cmd)) await S.hold.wait;
      const code = S.reject?.(name) ?? null;
      return { attachment: code === null ? {} : null, rejectCode: code };
    }
    if (cmd === 'link_save_file') {
      H.sent.push(`${cmd} ${args.id}`);
      return 'saved';
    }
    if (cmd === 'link_get_state') return event(connected(S.me));
    if (cmd === 'link_set_unread') H.tray.push(args.count);
    if (cmd !== 'link_api') return null;
    const { name } = args;
    H.calls.push(name);
    if (/^attachments_(delete|restore|purge)$/.test(name)) H.sent.push(`${name} ${args.args.id}`);
    if (/^(requests|repairs)_create$/.test(name)) H.posts.push([name, args.args.dto]);
    if (/^(requests_cancel|repairs_cancel_by_author|request_chat_mute)$/.test(name))
      H.acts.push([name, args.args]);
    // Ответ собран для того, кто спросил, даже если придёт позже.
    const answer = reply[name]?.(S.me, args.args) ?? {};
    if (S.fail && name === 'requests_feed') throw { code: 'INTERNAL', message: 'сбой' };
    if (S.hold?.names.includes(name)) await S.hold.wait;
    const broken = S.broken[name];
    if (broken) throw typeof broken === 'string' ? { code: broken, message: 'сбой' } : broken;
    return answer;
  };

  const ui = await installComponents({
    real: [
      APP,
      VIEW,
      REQUESTS,
      SIDEBAR,
      ROW,
      CARD,
      MUTE,
      INFO,
      HISTORY,
      FILES,
      TILE,
      TYPE_SVG,
      CHAT_TAB,
      CREATE,
      THREAD,
      SCREEN,
      SEGMENT,
      COMPOSE,
      SEARCH,
      SEARCH_BAR,
      SETTINGS,
      REASONS,
      SWITCH,
    ].map(abs),
    stubs: STUBS,
    overrides,
    roots: [path.resolve(abs(LINK))],
  });
  globalThis.window.__TAURI_INTERNALS__ = {};
  const doc = globalThis.document;
  const nodes = (n = doc.body) => [n, ...n.childNodes.flatMap((x) => nodes(x))];
  const byId = (id) => nodes().find((n) => n.attrs?.get('id') === id);
  globalThis.HTMLElement.prototype.querySelector = function (sel) {
    if (sel === 'input') return nodes(this).find((n) => n.localName === 'input') ?? null;
    if (sel !== '[aria-selected="true"]') return null;
    return nodes(this).find((n) => n.attrs?.get('aria-selected') === 'true') ?? null;
  };

  // Свойство, как в браузере: без него svelte пишет hidden="false" атрибутом.
  Object.defineProperty(globalThis.HTMLElement.prototype, 'hidden', {
    configurable: true,
    get() {
      return this.__hidden === true;
    },
    set(v) {
      this.__hidden = v;
    },
  });

  // bind:clientHeight у ленты чата.
  globalThis.ResizeObserver = class {
    observe() {}
    unobserve() {}
    disconnect() {}
  };
  // Svelte сверяет с ним узел, на котором слушают прокрутку.
  globalThis.HTMLMediaElement ??= class {};
  // Раскладка панели для LR8: окно списка 500px, строки по 73px. Без S.layout размеров нет.
  let viewPx = 500;
  const PITCH = 73;
  const isOption = (n) => n.attrs?.get('role') === 'option';
  const shown = (n) => S.layout && n !== null && !lineage(n).some((x) => x.hidden === true);
  const lineage = (n) => (n === null ? [] : [n, ...lineage(n.parentNode)]);
  const prop = (name, get, set) =>
    Object.defineProperty(globalThis.HTMLElement.prototype, name, { configurable: true, get, set });
  const isBody = (n) => n.className === 'body';
  prop('clientHeight', function () {
    return isBody(this) && shown(this) ? viewPx : 0;
  });
  prop('scrollHeight', function () {
    return isBody(this) && shown(this) ? nodes(this).filter(isOption).length * PITCH + 60 : 0;
  });
  prop('offsetHeight', function () {
    return isOption(this) && shown(this) ? PITCH - 1 : 0;
  });
  prop('offsetTop', function () {
    if (!isOption(this) || !shown(this)) return 0;
    return 1 + PITCH * this.parentNode.childNodes.filter(isOption).indexOf(this);
  });
  prop(
    'scrollTop',
    function () {
      const max = Math.max(0, this.scrollHeight - this.clientHeight);
      return shown(this) ? (this.__top = Math.min(this.__top ?? 0, max)) : 0;
    },
    function (v) {
      const max = Math.max(0, this.scrollHeight - this.clientHeight);
      if (shown(this)) this.__top = Math.min(Math.max(0, v), max);
    },
  );
  prop('dataset', function () {
    return { request: this.getAttribute('data-request') ?? undefined };
  });
  globalThis.HTMLElement.prototype.querySelectorAll = function (sel) {
    if (sel === '[data-message]') return nodes(this).filter((n) => n.attrs?.has('data-message'));
    if (sel !== '[role="option"]') throw new Error(`стенд не знает селектора ${sel}`);
    return nodes(this).filter(isOption);
  };
  // Убранный или переставленный узел теряет фокус, как в браузере.
  globalThis.HTMLElement.prototype.scrollIntoView = function () {
    S.scrolledTo = this;
  };
  doc.querySelector = (sel) => {
    if (sel === '[aria-modal="true"]') return S.modal ? doc.body : null;
    return sel === '#request-panel [contenteditable="true"]' ? S.field : null;
  };
  const topWindow = doc.createElement('div');
  doc.querySelectorAll = (sel) => (sel === '[aria-modal="true"]' && S.modal ? [topWindow] : []);
  // Поля «Новой заявки» - заглушки: стенд запоминает, куда просили поставить фокус.
  const askFocus = (name) => ({ focus: () => (S.focused = name) });
  doc.getElementById = (id) =>
    id.startsWith('request-new-')
      ? { ...askFocus(id.slice(12)), closest: () => askFocus('окно') }
      : id.startsWith('request-tab-')
        ? (byId(id) ?? null)
        : null;
  const { remove } = globalThis.HTMLElement.prototype;
  globalThis.HTMLElement.prototype.remove = function () {
    if (this.parentNode !== null && this.contains(doc.activeElement)) doc.activeElement = doc.body;
    remove.call(this);
  };

  const nav = await import(srcUrl(NAV));
  const mod = await import(srcUrl(MODERATION));
  const { requestsNav } = nav;
  const { tabStore, setTab } = await import(pkgUrl('requests', 'chat/tabStore.svelte.ts'));
  const { unreadStore } = await import(pkgUrl('requests', 'chat/unreadStore.svelte.ts'));
  const { requestsFeed, setFeedGroup } = await import(pkgUrl('requests', 'feed.svelte.ts'));
  const { requestCard } = await import(srcUrl(LINK + 'lib/requestCard.svelte.ts'));
  const search = await import(pkgUrl('requests', 'search.svelte.ts'));
  const thread = await import(pkgUrl('requests', 'chat/requestThreadStore.svelte.ts'));
  const { getRequestsHost } = await import(pkgUrl('requests', 'host.ts'));
  const { currentUser } = await import(pkgUrl('attachments', 'host.ts'));

  /** Событие по цепочке от узла к window, как в браузере. */
  const fire = async (el, type, props = {}) => {
    const chain = [];
    for (let x = el; x; x = x.parentNode) chain.push(x);
    if (el !== globalThis.window) chain.push(doc, globalThis.window);
    const e = {
      type,
      target: el,
      cancelBubble: false,
      defaultPrevented: false,
      composedPath: () => chain,
      preventDefault() {
        this.defaultPrevented = true;
      },
      stopPropagation() {
        this.cancelBubble = true;
      },
      ...props,
    };
    for (const [capture, list] of [
      [true, [...chain].reverse()],
      [false, chain],
    ])
      for (const node of list) {
        if (e.cancelBubble) break;
        Object.defineProperty(e, 'currentTarget', { configurable: true, value: node });
        node.fire(e, capture);
      }
    await ui.settle();
    return e;
  };
  const setState = async (state) => {
    if (state.kind === 'connected') S.me = state.user.id;
    for (const fn of H.native.get('link-event') ?? []) fn({ payload: event(state) });
    await ui.settle();
  };

  const NAMES = ['chat', 'requests'];
  const tabEl = (name) => byId(`link-tab-${name}`);
  const panel = (name) => byId(`link-panel-${name}`);
  const onScreen = () => NAMES.filter((n) => !panel(n).hidden);
  const selected = () => NAMES.filter((n) => tabEl(n).getAttribute('aria-selected') === 'true');
  const stops = () => NAMES.filter((n) => tabEl(n).getAttribute('tabindex') === '0');
  const shell = () => {
    const { chatHidden, suspended } = ui.one('ChatShell');
    return [chatHidden, suspended];
  };
  const label = (name) => tabEl(name).getAttribute('aria-label');
  const pill = () => tabEl('requests').textContent.replace('Заявки', '').trim();

  const app = await ui.open(abs(APP));
  const loaded = (id) => until(() => requestsFeed.items[0]?.request.id === id * 100);

  const guard = async (code, f) => {
    if (only !== undefined && only !== code) return;
    try {
      S.hold = null;
      S.unread = [];
      S.muted = [];
      S.migrated = true;
      S.feed = null;
      S.card = S.history = S.files = S.repair = S.list = S.reject = S.scrolledTo = S.chat = null;
      S.find = S.findText = null;
      S.prefs = {};
      H.prefs = [];
      S.modal = false;
      S.field = S.focused = null;
      H.posts = [];
      H.sent = [];
      H.uploads = [];
      H.acts = [];
      S.broken = {};
      S.fail = false;
      S.layout = false;
      doc.activeElement = doc.body;
      doc.visibilityState = 'visible';
      doc.hasFocus = () => true;
      mod.leaveModeration();
      await setState(loggedOut);
      setTab('info');
      await setState(connected(1));
      if (!(await loaded(1))) throw new Error('лента не загрузилась');
      await until(() => unreadStore.loaded);
      await ui.settle();
      H.calls = [];
      inCase = true;
      await f();
    } catch (e) {
      if (e === CAUGHT) return;
      bad.push(`[${code}] кейс бросил ${e && e.stack ? e.stack : e}`);
    } finally {
      inCase = false;
    }
  };

  await guard('LR1', async () => {
    eq('LR1', 'вход', [onScreen(), selected(), stops()], [['chat'], ['chat'], ['chat']]);
    for (const n of NAMES) {
      const [t, p] = [tabEl(n), panel(n)];
      eq(
        'LR1',
        `связи «${n}»`,
        [t.getAttribute('role'), t.getAttribute('aria-controls'), p.getAttribute('role')],
        ['tab', `link-panel-${n}`, 'tabpanel'],
      );
      eq('LR1', `подпись панели «${n}»`, p.getAttribute('aria-labelledby'), `link-tab-${n}`);
    }
    eq('LR1', 'ChatShell на «Чате»', shell(), [false, false]);
    const list = panel('requests').childNodes.find((n) => n.nodeType === 1);
    const chat = ui.seen('ChatShell')[0];
    ok('LR1', list !== undefined, 'RequestsView не смонтирован до первого показа');

    await fire(tabEl('requests'), 'click');
    eq(
      'LR1',
      'щелчок',
      [onScreen(), selected(), stops()],
      [['requests'], ['requests'], ['requests']],
    );
    eq('LR1', 'ChatShell под списком заявок', shell(), [true, false]);
    nav.openRequest(7, { tab: 'chat' });
    await ui.settle();
    eq('LR1', 'ChatShell под чатом заявки', shell(), [true, true]);
    mod.openModeration();
    await ui.settle();
    eq('LR1', '«Модерация»', [onScreen(), selected()], [[], []]);
    eq('LR1', 'ChatShell под «Модерацией»', shell(), [true, false]);
    await fire(tabEl('chat'), 'click');
    eq('LR1', 'обратно', [onScreen(), selected(), shell()], [['chat'], ['chat'], [false, false]]);
    ok('LR1', panel('requests').childNodes.includes(list), 'RequestsView пересоздан');
    ok('LR1', ui.seen('ChatShell')[0] === chat, 'ChatShell пересоздан');

    for (const [key, want] of [
      ['ArrowRight', 'requests'],
      ['ArrowRight', 'chat'],
      ['ArrowLeft', 'requests'],
      ['Home', 'chat'],
      ['End', 'requests'],
    ]) {
      const e = await fire(tabEl(selected()[0]), 'keydown', { key });
      eq('LR1', key, [selected(), e.defaultPrevented], [[want], true]);
      ok('LR1', doc.activeElement === tabEl(want), `${key}: фокус не на вкладке «${want}»`);
    }
    const e = await fire(tabEl('requests'), 'keydown', { key: 'Tab' });
    eq('LR1', 'чужая клавиша', [selected(), e.defaultPrevented], [['requests'], false]);

    const css = linkSources(overrides).find(([f]) => f.endsWith('src/App.svelte'))[1];
    ok(
      'LR1',
      /\.pane \{[^}]*&\[hidden\]\s*\{\s*display: none;/.test(css) &&
        nodes().filter((n) => n.className === 'pane').length === 2,
      'скрытая вкладка остаётся на экране: нет .pane[hidden] { display: none }',
    );
  });

  await guard('LR2', async () => {
    const at = () => [requestsNav.requestId, tabStore.active, selected()[0]];
    setTab('chat');
    nav.openRequest(7);
    await ui.settle();
    eq('LR2', 'без вкладки', at(), [7, 'chat', 'requests']);
    eq('LR2', 'без места', requestsNav.jump, null);
    nav.openRequest(8, { tab: 'info' });
    nav.openRequest(9);
    await ui.settle();
    eq('LR2', 'названная вкладка стала последней', at(), [9, 'info', 'requests']);
    getRequestsHost().openRequest(9, 'chat', 12);
    await ui.settle();
    eq('LR2', 'место из хоста', [...at(), requestsNav.jump.seq], [9, 'chat', 'requests', 12]);
    const { n } = requestsNav.jump;
    getRequestsHost().openRequest(9, 'chat', 12);
    ok('LR2', requestsNav.jump.n !== n, 'повторный переход к тому же сообщению незаметен');
    setTab('info');
    nav.openRequest(9, { auditId: 3 });
    eq('LR2', 'к событию', [tabStore.active, requestsNav.jump.auditId], ['chat', 3]);
    eq('LR2', 'чат заявки виден', nav.requestThreadVisible(), true);
    setTab('info');
    eq('LR2', 'на «Информации» чата не видно', nav.requestThreadVisible(), false);
    setTab('chat');
    nav.closeRequest();
    eq('LR2', 'закрыта', [requestsNav.requestId, requestsNav.jump], [null, null]);
    eq('LR2', 'без заявки чата нет', nav.requestThreadVisible(), false);

    nav.openRequest(9);
    for (const [from, back] of [
      ['requests', 'К заявкам'],
      ['chat', 'К чату'],
    ]) {
      nav.showTab(from);
      mod.openModeration();
      await ui.settle();
      eq('LR2', 'на «Модерации»', [nav.currentTab(), nav.requestThreadVisible()], [null, false]);
      await app.click(back);
      eq('LR2', `«${back}»`, [selected(), mod.moderation.open], [[from], false]);
    }
    // ChatShell здесь заглушка: вместо его openById беседу принимает стенд.
    const opened = [];
    const off = mod.setConversationOpener((id) => opened.push([id, nav.currentTab()]));
    for (const [name, go] of [
      ['своя беседа', () => mod.openOwnConversation(5)],
      [
        'тост беседы',
        () => ui.one('NotifyToastHost').onOpen({ kind: 'message', convId: 5, key: 'k' }),
      ],
      [
        'тост-сводка',
        () => ui.one('NotifyToastHost').onOpen({ kind: 'summary', convId: null, key: 'k' }),
      ],
      ['действие тоста чата', () => ui.one('ChatShell').onreveal()],
    ]) {
      nav.showTab('requests');
      mod.openModeration();
      go();
      await ui.settle();
      eq('LR2', name, [selected(), mod.moderation.open], [['chat'], false]);
    }
    off();
    eq('LR2', 'беседу открывают на «Чате»', opened, [
      [5, 'chat'],
      [5, 'chat'],
    ]);
    nav.showTab('requests');
    mod.openModeration();
    nav.openRequest(9);
    await ui.settle();
    eq('LR2', 'заявка с «Модерации»', [selected(), mod.moderation.open], [['requests'], false]);
  });

  await guard('LR3', async () => {
    const seen = () => ({
      rows: requestsFeed.items.map((r) => r.request.id),
      unread: Object.keys(unreadStore.byRequest),
      group: requestsFeed.group,
      query: requestSearchState(),
      open: [requestsNav.requestId, requestsNav.jump, thread.requestThread.requestId],
      tab: requestsNav.tab,
      card: [requestCard.id, requestCard.request?.id ?? null],
    });
    const requestSearchState = () => [
      search.requestSearch.query,
      search.requestSearch.requests.items.length,
    ];
    const CLEAN = {
      group: 'active',
      query: ['', 0],
      open: [null, null, null],
      tab: 'chat',
      card: [null, null],
    };
    const fill = async () => {
      S.unread = [unreadRow(100)];
      for (const h of H.ws) h({ type: 'request_chat_state', requestId: 100, scope: 'read' });
      setFeedGroup('all');
      search.searchRequests('картридж');
      nav.openRequest(100, { tab: 'chat', seq: 3 });
      // Чат открыт без вкладки «Чат»: убрать его обязан сам сброс.
      setTab('info');
      thread.openRequestThread(100);
      const full = await until(
        () =>
          unreadStore.byRequest[100] !== undefined &&
          search.requestSearch.requests.items.length > 0 &&
          requestsFeed.items.length > 0 &&
          requestCard.request !== null,
      );
      ok('LR3', full, `стенд не наполнил сторы: ${JSON.stringify(seen())}`);
      S.unread = [];
    };

    /** Просит всё заново и держит ответы, собранные для прежнего пользователя. */
    const holdAnswers = async () => {
      let release;
      S.unread = [unreadRow(100)];
      S.hold = {
        names: ['requests_feed', 'request_chat_unread', 'requests_search', 'requests_get'],
        wait: new Promise((done) => (release = done)),
      };
      H.calls = [];
      for (const h of H.resync) h();
      search.searchRequests('тонер');
      // Поиск по сообщениям уходит вместе с поиском по заявкам, но может дойти позже него.
      const sent = [...S.hold.names, 'request_chat_search'];
      const asked = await until(() => sent.every((n) => H.calls.includes(n)));
      ok('LR3', asked, `стенд: ответов в пути не хватает: ${H.calls}`);
      S.hold = null;
      S.unread = [];
      H.calls = [];
      return release;
    };

    await fill();
    let release = await holdAnswers();
    await setState(loggedOut);
    eq('LR3', 'после выхода', seen(), { rows: [], unread: [], ...CLEAN });
    release();
    await ui.settle();
    eq('LR3', 'поздний ответ после выхода', seen(), { rows: [], unread: [], ...CLEAN });
    eq('LR3', 'роль после выхода', requestsFeed.role, 'employee');
    eq(
      'LR3',
      'запросы после выхода',
      H.calls.filter((c) => /^request/.test(c)),
      [],
    );
    eq('LR3', 'подписки после выхода', H.ws.size, 0);
    await setState(connected(2));
    await loaded(2);
    eq('LR3', 'вошёл другой', seen(), { rows: [200], unread: [], ...CLEAN });

    // Состояние «вошёл» сменилось сразу на другого.
    await setState(connected(1));
    await loaded(1);
    await fill();
    release = await holdAnswers();
    await setState(connected(2));
    eq('LR3', 'смена без выхода', { ...seen(), rows: [] }, { rows: [], unread: [], ...CLEAN });
    ok('LR3', await loaded(2), 'лента следующего не загружена');
    release();
    await ui.settle();
    eq('LR3', 'поздний ответ прежнему', seen(), { rows: [200], unread: [], ...CLEAN });
    H.calls = [];
    for (const h of H.ws) h({ type: 'access_changed' });
    await until(() => H.calls.includes('requests_feed') && H.calls.includes('request_chat_unread'));
    eq(
      'LR3',
      'после смены события доходят по одному разу',
      ['requests_feed', 'request_chat_unread'].map((n) => H.calls.filter((c) => c === n).length),
      [1, 1],
    );
  });

  await guard('LR4', async () => {
    const roles = () => [currentUser(), getRequestsHost().role()];
    eq('LR4', 'первый', roles(), [{ id: 1, role: 'admin' }, 'admin']);
    eq('LR4', 'id хоста', getRequestsHost().userId(), 1);
    await setState(connected(2));
    await loaded(2);
    eq('LR4', 'второй', roles(), [{ id: 2, role: 'employee' }, 'employee']);
    getRequestsHost().toast('success', 'Готово');
    getRequestsHost().toast('error', 'Сбой');
    const { chatToasts } = await import(pkgUrl('chat', 'toast.svelte.ts'));
    eq(
      'LR4',
      'тосты',
      chatToasts.items.slice(-2).map((t) => t.kind),
      ['info', 'error'],
    );
  });

  // LR5
  const closed = closedRoutes();
  const files = linkSources(overrides);
  ok('LR5', closed.length >= 20, `в REQUESTS_CLOSED найдено ${closed.length} имён`);
  ok('LR5', files.length > 30, `в link-ui/src найдено ${files.length} файлов`);
  const banned = new RegExp(`\\b(includeAdRegister|${closed.join('|')})\\b`);
  for (const [file, src] of files) {
    const hit = banned.exec(src);
    ok('LR5', hit === null, `${file}: ${hit?.[1]}`);
  }

  await guard('LR6', async () => {
    const show = async (rows) => {
      S.unread = rows;
      for (const h of H.resync) h();
      await until(() => Object.keys(unreadStore.byRequest).length === rows.length);
      await ui.settle();
    };
    eq('LR6', 'пусто', [pill(), label('requests')], ['', 'Заявки']);
    await show([unreadRow(7), unreadRow(8, 5)]);
    // Заявок две, сообщений восемь.
    eq('LR6', 'две заявки', [pill(), label('requests')], ['2', 'Заявки, с непрочитанным: 2']);
    nav.openRequest(7, { tab: 'info' });
    await ui.settle();
    eq('LR6', 'открыта «Информация»', pill(), '2');
    setTab('chat');
    await ui.settle();
    eq('LR6', 'открыт «Чат»', pill(), '1');
    doc.hasFocus = () => false;
    await fire(globalThis.window, 'blur');
    eq('LR6', 'окно без фокуса', pill(), '2');
    doc.hasFocus = () => true;
    await fire(globalThis.window, 'focus');
    eq('LR6', 'фокус вернулся', pill(), '1');
    doc.visibilityState = 'hidden';
    await fire(doc, 'visibilitychange');
    eq('LR6', 'окно скрыто', pill(), '2');
    doc.visibilityState = 'visible';
    await fire(doc, 'visibilitychange');
    nav.showTab('chat');
    await ui.settle();
    eq('LR6', 'ушли на «Чат»', pill(), '2');
    const many = (n) => Array.from({ length: n }, (_, i) => unreadRow(i + 1));
    await show(many(99));
    eq('LR6', '99', pill(), '99');
    await show(many(100));
    eq('LR6', '100', [pill(), label('requests')], ['99+', 'Заявки, с непрочитанным: 100']);
  });

  // --- Список (LR7-LR12) ---
  const NOW = Math.floor(Date.now() / 1000);
  const squash = (n) => n.textContent.replace(/\s+/g, ' ').trim();
  const options = () => nodes(panel('requests')).filter(isOption);
  const ids = () => options().map((n) => Number(n.getAttribute('data-request')));
  const option = (id) => options().find((n) => n.getAttribute('data-request') === String(id));
  const inPanel = (cls) => nodes(panel('requests')).find((n) => n.className === cls);
  const hintText = () => {
    const h = inPanel('hint');
    return h ? squash(h) : null;
  };
  const spinners = () => ui.seen('LkSpinner').map((p) => p.label);
  const request = (id, more = {}) => ({
    ...row(id),
    ...more,
    request: {
      id,
      requestType: 'repair',
      status: 'open',
      printerName: `Ноутбук ${id}`,
      ...more.request,
    },
  });
  const CLOSED = ['completed', 'rejected', 'cancelled'];
  /** Лента сервера: фильтр, порядок и порции; `raw` - строки, которые он отдаёт вопреки фильтру. */
  const serve = (rows, { role = 'admin', page = 50, raw = [] } = {}) => {
    const key = (r) => r.activityAtUtc * 1000 + r.request.id;
    S.feed = ({ group, cursor, requestIds, limit = 50 }) => {
      const all = rows
        .filter(
          (r) => group === 'all' || CLOSED.includes(r.request.status) === (group === 'closed'),
        )
        .sort((a, b) => key(b) - key(a));
      if (requestIds)
        return {
          items: [...raw, ...all].filter((r) => requestIds.includes(r.request.id)),
          nextCursor: null,
          role,
          migrated: true,
        };
      const from = cursor
        ? all.filter((r) => key(r) < cursor.activityAtUtc * 1000 + cursor.id)
        : all;
      const n = Math.min(limit, page);
      const items = from.slice(0, n);
      const last = items.at(-1);
      const more = from.length > n;
      return {
        items: cursor ? items : [...raw, ...items],
        nextCursor: more ? { activityAtUtc: last.activityAtUtc, id: last.request.id } : null,
        role,
        migrated: true,
      };
    };
  };
  const idle = () => !requestsFeed.loading && !requestsFeed.loadingMore;
  /** Меняет фильтр и ждёт ответа. */
  const pick = async (group) => {
    setFeedGroup(group);
    await until(idle);
    await ui.settle();
  };
  /** Полная загрузка с начала. */
  const reload = async (group = 'all') => {
    await pick(group === 'closed' ? 'all' : 'closed');
    await pick(group);
  };

  await guard('LR7', async () => {
    const message = (authorUserId, authorName, bodyText, more = {}) => ({
      kind: 'message',
      authorUserId,
      authorName,
      atUtc: NOW,
      bodyText,
      deleted: false,
      files: [],
      event: null,
      ...more,
    });
    const event = (action, authorUserId, authorName, more = {}) => ({
      ...message(authorUserId, authorName, ''),
      kind: 'event',
      event: {
        auditId: 1,
        action,
        atUtc: NOW,
        actorUserId: authorUserId,
        actorName: authorName,
        notes: null,
        relatedRequestId: null,
        placePath: null,
        showNotes: false,
        resolutionNotes: null,
        attachment: null,
        ...more,
      },
    });
    const PETROV = [2, 'Петров П.П.'];
    const ME = [1, 'Иванов И.И.'];
    const draft = { conversationId: 9, body: 'Текст такой', format: 'text', updatedAtUtc: NOW };
    const at = (cls, el) => nodes(el).find((n) => n.className === cls);
    const show = async (more) => {
      serve([request(7, { activityAtUtc: NOW - 86400, ...more })]);
      await reload();
      const el = option(7);
      const prev = nodes(at('prev', el)).find((n) => n.className?.startsWith('pt'));
      return {
        el,
        // Значок 48px - карточка «ничего не выбрано», 18px - её шапка, 16px - статус.
        icons: ui
          .seen('Icon')
          .filter((p) => p.size === 20 || p.size === 12)
          .map((p) => p.name),
        head: squash(at('head', el)),
        prev: squash(at('prev', el)),
        italic: prev.className.includes('it'),
        foot: squash(at('foot', el)),
        status: nodes(el).find((n) => n.className?.startsWith('status')).className,
        badges: at('badges', el)
          .childNodes.filter((n) => n.nodeType === 1)
          .map((n) => [n.className, squash(n)]),
      };
    };

    const full = await show({
      last: message(...PETROV, 'Заберу завтра'),
      unread: 2,
      request: { requesterName: 'Сидоров С.С.', status: 'in_progress' },
    });
    eq(
      'LR7',
      'сообщение',
      [full.icons, full.head, full.prev, full.italic, full.foot, full.status, full.badges],
      [
        ['wrench'],
        'Ремонт · Ноутбук 7',
        'Петров П.П.: Заберу завтра',
        false,
        '№7 · В работе',
        'status warning',
        [['cnt', '2']],
      ],
    );
    eq('LR7', 'время', squash(at('time', full.el)), 'вчера');
    eq(
      'LR7',
      'title и подпись',
      ['title', 'aria-label'].map((a) => full.el.getAttribute(a)),
      [
        'Ремонт · Ноутбук 7. Автор: Сидоров С.С.',
        'Ремонт, Ноутбук 7, №7, В работе, непрочитанных: 2',
      ],
    );

    const type = async (requestType, printerName, description) => {
      const r = await show({ request: { requestType, printerName, description } });
      return [r.icons[0], r.head, r.el.getAttribute('title')];
    };
    eq('LR7', 'картридж', await type('cartridge_replace', null, 'бледно'), [
      'printer',
      'Замена картриджа · Принтер не указан',
      'Замена картриджа · Принтер не указан',
    ]);
    eq('LR7', 'свободная форма', await type('free_form', null, 'Нужен монитор'), [
      'request',
      'Свободная форма · Нужен монитор',
      'Свободная форма · Нужен монитор',
    ]);
    eq('LR7', 'без предмета', await type('free_form', null, null), [
      'request',
      'Свободная форма',
      'Свободная форма',
    ]);

    const file = (name, mime = 'application/pdf') => ({ name, mime });
    for (const [name, last, want] of [
      ['своё сообщение', message(...ME, 'Готово'), 'Вы: Готово'],
      ['файл', message(...PETROV, '', { files: [file('акт.pdf')] }), 'Петров П.П.: Файл: акт.pdf'],
      [
        'картинка',
        message(...PETROV, '', { files: [file('а.png', 'image/png')] }),
        'Петров П.П.: Изображение',
      ],
      [
        'три файла',
        message(...PETROV, '', { files: [file('а'), file('б'), file('в')] }),
        'Петров П.П.: 3 файла',
      ],
      ['файлы удалены', message(...PETROV, ''), 'Петров П.П.: Вложение'],
      ['событие', event('custom:accept', ...PETROV), 'Принята в работу · Петров П.П.'],
      ['своё событие', event('custom:create', ...ME), 'Создана · вы'],
      ['событие без автора', event('custom:cancel', null, null), 'Отменена'],
      [
        'событие с файлом',
        event('attachment_added', ...PETROV, { attachment: { id: 1, name: 'акт.pdf' } }),
        'Приложен файл «акт.pdf» · Петров П.П.',
      ],
      [
        'событие с заявкой',
        event('custom:repair_merged_into', ...PETROV, { relatedRequestId: 23 }),
        'Объединена с заявкой №23 · Петров П.П.',
      ],
    ]) {
      const r = await show({ last });
      eq('LR7', name, [r.prev, r.italic], [want, false]);
    }
    const gone = await show({ last: message(...PETROV, 'секрет', { deleted: true }) });
    eq('LR7', 'удалённое', [gone.prev, gone.italic], ['Сообщение удалено', true]);

    const last = event('custom:accept', ...PETROV);
    eq('LR7', 'черновик', (await show({ last, draft })).prev, 'Черновик: Текст такой');
    const doc7 = {
      type: 'doc',
      content: [{ type: 'paragraph', content: [{ type: 'text', text: 'Из документа' }] }],
    };
    const body = JSON.stringify({ doc: doc7, v: 1 });
    eq(
      'LR7',
      'черновик-документ',
      (await show({ last, draft: { ...draft, body, format: 'doc' } })).prev,
      'Черновик: Из документа',
    );
    nav.openRequest(7, { tab: 'chat' });
    eq('LR7', 'чат открыт', (await show({ last, draft })).prev, 'Принята в работу · Петров П.П.');
    setTab('info');
    await ui.settle();
    eq('LR7', 'открыта «Информация»', squash(at('prev', option(7))), 'Черновик: Текст такой');

    S.muted = [7];
    for (const h of H.resync) h();
    await until(() => unreadStore.mutedIds[7]);
    const muted = await show({ last, unread: 140, mentions: 1, reactions: 1, muted: true });
    eq(
      'LR7',
      'заглушённая',
      [muted.icons, muted.badges],
      [
        ['wrench', 'bell-off', 'heart'],
        [
          ['bdg mute', ''],
          ['bdg', '@'],
          ['cnt mute', '99+'],
        ],
      ],
    );
    eq(
      'LR7',
      'подпись заглушённой',
      muted.el.getAttribute('aria-label'),
      'Ремонт, Ноутбук 7, №7, Создана, непрочитанных: 140, вас упомянули, новая реакция на ваше сообщение, уведомления отключены',
    );
    unreadStore.loaded = false;
    unreadStore.mutedIds = {};
    const early = await show({ unread: 1, muted: true });
    eq('LR7', 'сводки ещё нет', early.badges, [['cnt mute', '1']]);
    for (const [status, tone] of [
      ['open', 'info'],
      ['in_repair', 'warning'],
      ['completed', 'success'],
      ['rejected', 'danger'],
      ['cancelled', 'muted'],
    ])
      eq('LR7', `тон ${status}`, (await show({ request: { status } })).status, `status ${tone}`);
  });

  await guard('LR8', async () => {
    const rows = Array.from({ length: 40 }, (_, i) => request(i + 1));
    let clock = 5000;
    const bump = async (id) => {
      rows.find((r) => r.request.id === id).activityAtUtc = ++clock;
      for (const h of H.ws) h({ type: 'request_chat_changed', requestId: id });
      ok('LR8', await until(() => requestsFeed.items[0].request.id === id), `№${id} не поднялась`);
      await ui.settle();
    };
    const box = () => inPanel('body');
    /** Строки на экране и их место. */
    const seen = () =>
      options()
        .map((n) => [Number(n.getAttribute('data-request')), n.offsetTop - box().scrollTop])
        .filter(([, top]) => top + PITCH - 1 > 0 && top < viewPx);
    const scrollTo = async (px) => {
      box().scrollTop = px;
      await fire(box(), 'scroll');
    };
    serve(rows);
    S.layout = true;
    nav.showTab('requests');
    await reload();
    eq('LR8', 'порядок', ids().slice(0, 3), [40, 39, 38]);
    await bump(5);
    eq('LR8', 'поднялась', [ids().slice(0, 3), box().scrollTop], [[5, 40, 39], 0]);

    await scrollTo(1000);
    let before = seen();
    await bump(2);
    eq('LR8', 'вставка выше видимых', seen(), before);
    // Прокрутили, а событие прокрутки ещё не пришло.
    box().scrollTop = 1100;
    before = seen();
    await bump(3);
    eq('LR8', 'вставка сразу после прокрутки', seen(), before);
    // Верхняя видимая уходит наверх: остальные не едут за ней.
    before = seen();
    await bump(before[0][0]);
    eq('LR8', 'поднялась видимая', seen().slice(-6), before.slice(1));
    before = seen();
    const [held] = before[2];
    option(held).focus();
    await bump(held);
    eq('LR8', 'фокус на поднявшейся', doc.activeElement === option(held), true);
    eq('LR8', 'место при фокусе', seen().slice(0, 2), before.slice(0, 2));
    // Строка с фокусом вышла из фильтра: фокус на соседней.
    const at = ids().indexOf(held);
    rows.splice(
      rows.findIndex((r) => r.request.id === held),
      1,
    );
    for (const h of H.ws) h({ type: 'request_removed', requestId: held });
    await ui.settle();
    eq('LR8', 'фокус на соседней', doc.activeElement === options()[at], true);

    before = seen();
    doc.activeElement = doc.body;
    nav.showTab('chat');
    await ui.settle();
    await bump(7);
    nav.showTab('requests');
    await ui.settle();
    eq('LR8', 'после скрытой вкладки', seen(), before);
    eq('LR8', 'фокус при возвращении', doc.activeElement === doc.body, true);
    await reload();
    eq('LR8', 'новый список сверху', box().scrollTop, 0);

    serve(rows, { page: 20 });
    await reload();
    eq('LR8', 'одна порция', options().length, 20);
    const end = 20 * PITCH + 60 - viewPx;
    await scrollTo(end - 300);
    eq('LR8', 'ровно 300px до конца', [options().length, requestsFeed.loadingMore], [20, false]);
    await scrollTo(end - 299);
    ok('LR8', await until(() => options().length === rows.length), 'порция не подгрузилась');
    // Порция короче экрана: прокручивать нечего.
    serve(rows, { page: 3 });
    await reload();
    ok('LR8', await until(() => options().length >= 10), `короткий список: ${options().length}`);
    // Окно вытянули: до конца списка стало ближе 300px.
    serve(rows, { page: 20 });
    await reload();
    viewPx = 1300;
    await fire(globalThis.window, 'resize');
    ok('LR8', await until(() => options().length > 20), 'после роста окна порция не подгрузилась');
    viewPx = 500;
    serve(rows, { page: 3 });
    nav.showTab('chat');
    await ui.settle();
    await reload();
    await fire(globalThis.window, 'resize');
    eq('LR8', 'скрытая вкладка не листает', requestsFeed.items.length, 3);
  });

  await guard('LR9', async () => {
    const ACT = 'Активных заявок нет';
    const MAKE = 'Создайте заявку — выберите тип и опишите проблему. Создать заявку';
    const COME = 'Новые заявки от сотрудников появятся здесь.';
    const shut = 'Закрытых заявок нет Здесь будут выполненные, отклонённые и отменённые заявки.';
    let created = 0;
    const own = await ui.open(abs(SIDEBAR), { oncreate: () => (created += 1) });
    for (const [role, active, all] of [
      ['employee', `${ACT} ${MAKE}`, `У вас пока нет заявок ${MAKE}`],
      ['manager', `${ACT} ${COME}`, `Заявок пока нет ${COME}`],
      ['admin', `${ACT} ${COME}`, `Заявок пока нет ${COME}`],
    ]) {
      serve([], { role });
      for (const [group, want] of [
        ['closed', shut],
        ['active', active],
        ['all', all],
      ]) {
        await pick(group);
        eq('LR9', `${role}, ${group}`, hintText(), want);
        const buttons = own.labels().filter((l) => l === 'Создать заявку').length;
        eq(
          'LR9',
          `кнопки: ${role}, ${group}`,
          buttons,
          role === 'employee' && group !== 'closed' ? 2 : 1,
        );
        await pick(group === 'all' ? 'closed' : 'all');
      }
    }
    serve([], { role: 'employee' });
    await reload('active');
    await own.click('Создать заявку');
    await own.click('Создать заявку', 1);
    eq('LR9', 'обе кнопки создают', created, 2);
    await setState({ kind: 'offline', server: 's' });
    eq('LR9', 'без связи пустой список прежний', hintText(), `${ACT} ${MAKE}`);
    const off = [true, 'Нет связи с сервером'];
    eq(
      'LR9',
      'без связи',
      [
        nodes()
          .filter((n) => n.className === 'compose')
          .map((n) => [n.disabled, n.getAttribute('title')]),
        // Пустой список и «ничего не выбрано» в App, пустой список отдельной панели.
        ui
          .seen('LkButton')
          .filter((p) => 'title' in p)
          .map((p) => [p.disabled, p.title]),
      ],
      [
        [off, off],
        [off, off, off],
      ],
    );
    await own.close();
  });

  await guard('LR10', async () => {
    nav.showTab('requests');
    const rows = Array.from({ length: 30 }, (_, i) => request(i + 1));
    serve(rows, { page: 20 });
    let release;
    S.hold = { names: ['requests_feed'], wait: new Promise((done) => (release = done)) };
    setFeedGroup('all');
    await ui.settle();
    eq('LR10', 'первая загрузка', [spinners(), hintText()], [['Загрузка заявок…'], null]);
    S.hold = null;
    release();
    await until(idle);
    await ui.settle();
    eq('LR10', 'есть ещё', [spinners(), options().length], [['Загрузка'], 20]);

    S.fail = true;
    for (const h of H.resync) h();
    await ui.settle();
    eq('LR10', 'фоновый сбой', [options().length, hintText()], [20, null]);
    S.layout = true;
    inPanel('body').scrollTop = 1e6;
    await fire(inPanel('body'), 'scroll');
    await until(() => requestsFeed.moreError);
    await ui.settle();
    eq(
      'LR10',
      'ошибка подгрузки',
      [options().length, hintText(), spinners()],
      [20, 'Не удалось загрузить ещё заявки. Повторить', []],
    );
    S.fail = false;
    await app.click('Повторить');
    ok('LR10', doc.activeElement === inPanel('body'), 'после «Повторить» фокус потерян');
    ok('LR10', await until(() => options().length === 30), 'подгрузка не повторена');
    await ui.settle();
    eq('LR10', 'всё загружено', [spinners(), hintText()], [[], null]);

    await setState({ kind: 'offline', server: 's' });
    eq('LR10', 'без связи список остаётся', [options().length, hintText()], [30, null]);
    S.fail = true;
    await pick('active');
    eq(
      'LR10',
      'без связи до загрузки',
      hintText(),
      'Нет связи с сервером Список появится, когда связь восстановится.',
    );
    await setState(connected(1));
    eq('LR10', 'ошибка первой загрузки', hintText(), 'Не удалось загрузить заявки. Повторить');
    S.fail = false;
    await app.click('Повторить');
    ok('LR10', await until(() => options().length > 0), 'первая загрузка не повторена');
    const css = linkSources(overrides).find(([f]) => f.endsWith('RequestsSidebar.svelte'))[1];
    ok(
      'LR10',
      /\.first-load \{[^}]*opacity: 0;[^}]* 0\.3s forwards;/.test(css),
      'спиннер без задержки',
    );
    ok('LR10', /\.body \{[^}]*overflow-anchor: none;/.test(css), 'место держит ещё и браузер');
  });

  await guard('LR11', async () => {
    nav.showTab('requests');
    serve([1, 2, 3, 4].map((id) => request(id)));
    await reload();
    const stop = () =>
      options()
        .filter((n) => n.getAttribute('tabindex') === '0')
        .map((n) => n.getAttribute('data-request'));
    const chosen = () =>
      options()
        .filter((n) => n.getAttribute('aria-selected') === 'true')
        .map((n) => n.getAttribute('data-request'));
    const box = nodes(panel('requests')).find((n) => n.attrs?.get('role') === 'listbox');
    eq('LR11', 'список', [box.getAttribute('aria-label'), options().length], ['Заявки', 4]);
    const filter = nodes(panel('requests')).find((n) => n.attrs?.get('role') === 'group');
    const pressed = () =>
      nodes(filter)
        .filter((n) => n.attrs?.get('aria-pressed') === 'true')
        .map(squash);
    eq(
      'LR11',
      'фильтр',
      [filter.getAttribute('aria-label'), pressed()],
      ['Какие заявки показать', ['Все']],
    );
    eq('LR11', 'без выбора', [stop(), chosen()], [['4'], []]);

    option(4).focus();
    await fire(option(4), 'focus');
    for (const [key, want] of [
      ['ArrowUp', 4],
      ['ArrowDown', 3],
      ['ArrowDown', 2],
      ['ArrowUp', 3],
      ['End', 1],
      ['ArrowDown', 1],
      ['Home', 4],
      ['ArrowDown', 3],
    ]) {
      const e = await fire(doc.activeElement, 'keydown', { key });
      ok('LR11', doc.activeElement === option(want), `${key}: фокус не на №${want}`);
      await fire(doc.activeElement, 'focus');
      eq('LR11', key, [stop(), e.defaultPrevented], [[String(want)], true]);
    }
    for (const key of ['Enter', ' ', 'Tab'])
      eq(
        'LR11',
        `«${key}» оставлена кнопке`,
        (await fire(option(3), 'keydown', { key })).defaultPrevented,
        false,
      );
    eq('LR11', 'фокус не выбирает', requestsNav.requestId, null);
    await fire(option(2), 'click');
    eq('LR11', 'щелчок', [requestsNav.requestId, chosen(), stop()], [2, ['2'], ['3']]);
    await fire(option(3), 'focusout', { relatedTarget: option(1) });
    eq('LR11', 'фокус внутри списка', stop(), ['3']);
    await fire(option(3), 'focusout', { relatedTarget: null });
    eq('LR11', 'фокус ушёл: остановка на выбранной', stop(), ['2']);
    await app.click('Активные');
    await until(idle);
    eq('LR11', 'фильтр нажат', [requestsFeed.group, pressed()], ['active', ['Активные']]);
  });

  await guard('LR12', async () => {
    nav.showTab('requests');
    const ad = request(90, {
      request: { requestType: 'ad_register', description: 'Учётная запись' },
    });
    serve([request(1)], { raw: [ad] });
    await reload();
    eq('LR12', 'в ответе ленты', ids(), [1]);
    for (const h of H.ws) h({ type: 'request_chat_changed', requestId: 90 });
    H.calls = [];
    await until(() => H.calls.includes('requests_feed'));
    await ui.settle();
    eq('LR12', 'по событию', ids(), [1]);
  });

  // --- Карточка (LR13-LR17) ---
  const cardEl = () =>
    nodes(panel('requests')).find((n) => n.getAttribute?.('aria-label') === 'Заявка');
  const cardText = () => squash(cardEl());
  const tag = (name, el = cardEl()) => nodes(el).filter((n) => n.localName === name);
  const fields = (el = cardEl()) =>
    tag('dt', el).map((dt) => [
      squash(dt),
      squash(dt.parentNode.childNodes.find((n) => n.localName === 'dd')),
    ]);
  const field = (name) => fields().find(([dt]) => dt === name)?.[1];
  const cardTab = (name) => byId(`request-tab-${name}`);
  const send = async (event) => {
    for (const h of [...H.ws]) h(event);
    await ui.settle();
  };
  const { chatToasts } = await import(pkgUrl('chat', 'toast.svelte.ts'));
  const toasts = () => chatToasts.items.map((t) => t.text);
  /** Открывает заявку, как щелчок по строке, и ждёт ответа. */
  const openCard = async (id, more = {}, opts) => {
    S.card = (x) => dto(x, more);
    nav.closeRequest();
    await ui.settle();
    nav.openRequest(id, opts);
    if (!(await until(() => requestCard.request?.id === id && requestCard.history !== null)))
      throw new Error(`карточка №${id} не загрузилась`);
    await ui.settle();
  };
  const role = async (name) => {
    serve([], { role: name });
    await reload();
  };
  const HANDLING = 'Обработка заявки пока в Trackly';

  await guard('LR13', async () => {
    for (const [who, sees] of [
      ['employee', false],
      ['manager', true],
      ['admin', true],
    ]) {
      await role(who);
      for (const [status, active] of [
        ['open', true],
        ['in_progress', true],
        ['in_repair', true],
        ['completed', false],
        ['rejected', false],
        ['cancelled', false],
      ]) {
        // Своя заявка от чужой не отличается.
        await openCard(7, { status, requestedByUserId: status === 'open' ? 1 : 2 });
        const plates = ui.seen('LkCallout').map((p) => p.tone);
        eq(
          'LR13',
          `${who}, ${status}`,
          [cardText().includes(HANDLING), plates],
          [sees && active, sees && active ? ['info'] : []],
        );
      }
    }
    await openCard(7);
    eq('LR13', 'кнопок обработки нет', tag('button').map(squash), ['', 'Информация', 'Чат']);
  });

  await guard('LR14', async () => {
    const visit = (seq, more) => ({
      id: seq,
      seq,
      actNumber: String(10 + seq),
      servicePlacePath: 'Сервисный центр',
      // 12.12.2026, полночь UTC.
      sentAtUtc: 1797033600,
      returnedAtUtc: null,
      faultDescription: 'Не включается',
      worksDone: null,
      costDisplay: null,
      scanCount: 0,
      ...more,
    });
    const old = visit(1, {
      returnedAtUtc: 1797120000,
      worksDone: 'Замена блока питания',
      costDisplay: '1 500,00',
      scanCount: 2,
    });
    S.repair = (requestId) => ({
      requestId,
      deviceName: 'Ноутбук',
      deviceInventoryNo: '000123',
      deviceTypeName: 'Ноутбуки',
      deviceStatusName: 'В ремонте',
      currentPlacePath: 'Здание 1 / Кабинет 2',
      visits: [old, visit(2)],
    });
    await role('employee');
    const common = {
      requesterName: 'Сидоров С.С.',
      createdAtUtc: NOW - 40 * 86400,
      categoryName: 'Прочее',
    };
    await openCard(7, {
      ...common,
      status: 'in_repair',
      printerDeviceId: 5,
      printerName: 'Ноутбук',
      description: ' Не\nвключается ',
    });
    const created = field('Создана');
    ok('LR14', /^\d{1,2} [а-я]+( \d{4})?$/.test(created), `дата создания: ${created}`);
    const createdDd = tag('dd').find((n) => squash(n) === created);
    ok(
      'LR14',
      /^\d{1,2} [а-я]+ \d{4}, \d\d:\d\d$/.test(createdDd.getAttribute('title')),
      'полная дата в title',
    );
    eq(
      'LR14',
      'шапка',
      [
        squash(tag('h2')[0]),
        tag('h2')[0].getAttribute('title'),
        cardText().includes('№7 · Сидоров С.С.'),
      ],
      ['Ремонт · Ноутбук', 'Ремонт · Ноутбук', true],
    );
    eq('LR14', 'ремонт', fields(tag('dl')[0]), [
      ['Статус', 'В ремонте'],
      ['Автор', 'Сидоров С.С.'],
      ['Создана', created],
      ['Устройство', 'Ноутбук (инв. № 000123, Ноутбуки)'],
      ['Статус устройства', 'В ремонте'],
      ['Место', 'Здание 1 / Кабинет 2'],
      ['Категория', 'Прочее'],
      ['Описание', 'Не включается'],
    ]);
    ok(
      'LR14',
      tag('dd').some((n) => n.textContent === 'Не\nвключается'),
      'переносы строк описания потеряны',
    );
    const visits = tag('article');
    eq('LR14', 'заголовок заходов', tag('h3').map(squash), [
      'Заходы в сервис (2)',
      'Вложения',
      'История',
    ]);
    eq(
      'LR14',
      'заходы',
      visits.map((v) => [
        squash(tag('header', v)[0]),
        squash(nodes(v).find((n) => n.className === 'route')),
        fields(v),
      ]),
      [
        [
          'Заход 2 · Акт № 12 В сервисе',
          'Сервисный центр · ушло 12.12.2026 · вернулось —',
          [
            ['Неисправность', 'Не включается'],
            ['Скан результатов', 'нет'],
          ],
        ],
        [
          'Заход 1 · Акт № 11 Возвращён',
          'Сервисный центр · ушло 12.12.2026 · вернулось 13.12.2026',
          [
            ['Неисправность', 'Не включается'],
            ['Выполнено', 'Замена блока питания'],
            ['Стоимость', '1 500,00'],
            ['Скан результатов', 'есть (2)'],
          ],
        ],
      ],
    );
    S.repair = (requestId) => ({ requestId, visits: [visit(1)] });
    await openCard(8, { ...common, printerDeviceId: null });
    eq(
      'LR14',
      'ремонт без устройства',
      [field('Устройство'), field('Место'), tag('h3').map(squash)],
      ['Не указано', undefined, ['Заходы в сервис', 'Вложения', 'История']],
    );

    await openCard(9, {
      requestType: 'cartridge_replace',
      printerName: 'Принтер 1',
      description: 'бледно',
      requestedByUserId: 1,
    });
    ok('LR14', cardText().includes('№9 · ваша заявка'), 'своя заявка не названа');
    eq(
      'LR14',
      'картридж',
      fields().filter(([dt]) => dt !== 'Создана'),
      [
        ['Статус', 'Создана'],
        ['Автор', '—'],
        ['Принтер', 'Принтер 1'],
        ['Комментарий', 'бледно'],
      ],
    );
    await openCard(9, { requestType: 'cartridge_replace', description: '  ' });
    eq('LR14', 'картридж без принтера', [field('Принтер'), field('Комментарий')], ['—', undefined]);
    for (const [status, seen] of [
      ['open', undefined],
      ['cancelled', undefined],
      ['completed', 'Готово'],
      ['rejected', 'Готово'],
    ]) {
      await openCard(10, {
        ...common,
        requestType: 'free_form',
        description: 'Нужен монитор',
        resolutionNotes: 'Готово',
        status,
      });
      eq(
        'LR14',
        `свободная форма, ${status}`,
        [
          field('Категория'),
          field('Описание'),
          field('Комментарий специалиста'),
          field('Устройство'),
        ],
        ['Прочее', 'Нужен монитор', seen, undefined],
      );
    }

    const entry = (id, action, more = {}) => ({
      id,
      action,
      createdAtUtc: NOW + id,
      actorName: 'Петров П.П.',
      notes: null,
      relatedRequestId: null,
      ...more,
    });
    const file = (attachmentId, action, state, name = 'акт.pdf') => ({
      attachmentId,
      action,
      state,
      name,
      userName: 'Иванов И.И.',
      createdAtUtc: NOW + attachmentId,
    });
    const list = () =>
      tag('li').map((li) => [
        squash(li).replace(/^\d\d\.\d\d\.\d{4} \d\d:\d\d — /, ''),
        tag('button', li).map(squash),
      ]);
    S.history = () => [
      entry(1, 'custom:accept'),
      entry(3, 'custom:attachment_added'),
      entry(6, 'custom:repair_merged_into', { relatedRequestId: 23 }),
    ];
    S.files = () => [
      file(2, 'added', 'active'),
      file(4, 'deleted', 'deleted'),
      file(5, 'purged', 'purged', ''),
      file(5, 'added', 'purged', 'фото.jpg'),
    ];
    await openCard(11);
    const want = (open) => [
      ['Принята в работу; Петров П.П.', []],
      ['Приложен файл «акт.pdf»; Иванов И.И.', open.includes(2) ? ['акт.pdf'] : []],
      ['Удалён файл «акт.pdf»; Иванов И.И.', open.includes(4) ? ['акт.pdf'] : []],
      ['Файл удалён навсегда, имя стёрто; Иванов И.И.', []],
      ['Приложен файл «фото.jpg»; Иванов И.И.', []],
      ['Заявка объединена с другой; Петров П.П.; Заявка №23', ['Заявка №23']],
    ];
    eq('LR14', 'история', list(), want([2]));
    setTab('chat');
    await app.click('Заявка №23');
    eq(
      'LR14',
      'ссылка на заявку',
      [requestsNav.requestId, tabStore.active, doc.activeElement === cardTab('info')],
      [23, 'info', true],
    );
    await until(() => requestCard.history !== null);
    const files = [];
    const own = await ui.open(abs(HISTORY), { onfile: (id) => files.push(id) });
    const ownList = () =>
      list()
        .slice(0, 0)
        .concat(
          nodes()
            .filter((n) => n.localName === 'li' && !panel('requests').contains(n))
            .map((li) => [
              squash(li).replace(/^\d\d\.\d\d\.\d{4} \d\d:\d\d — /, ''),
              tag('button', li).map(squash),
            ]),
        );
    eq('LR14', 'файлы Сотрудника', ownList(), want([2]));
    await own.click('акт.pdf');
    eq('LR14', 'щелчок по файлу', files, [2]);
    await role('admin');
    eq('LR14', 'файлы Администратора', ownList(), want([2, 4]));
    await own.close();
    S.history = S.files = null;
    await openCard(12);
    ok(
      'LR14',
      cardText().endsWith('История История пуста') || cardText().endsWith('ИсторияИстория пуста'),
      `пустая история: ${cardText()}`,
    );
  });

  await guard('LR15', async () => {
    const NONE = 'Выберите заявку слева или создайте новую Создать заявку';
    nav.showTab('requests');
    await ui.settle();
    eq('LR15', 'ничего не выбрано', cardText(), NONE);
    serve([request(7)]);
    await reload();
    let release;
    const hold = (...names) => (S.hold = { names, wait: new Promise((done) => (release = done)) });
    hold('requests_get', 'requests_get_history');
    nav.openRequest(7);
    await ui.settle();
    const loading = () => nodes(cardEl()).some((n) => n.className === 'state loading');
    eq(
      'LR15',
      'загрузка: шапка из строки',
      [squash(tag('h2')[0]), loading(), spinners()],
      ['Ремонт · Ноутбук 7', true, ['Загрузка заявки…']],
    );
    S.hold = null;
    release();
    await until(() => requestCard.history !== null);
    await ui.settle();
    eq('LR15', 'загружена', [loading(), field('Статус'), spinners()], [false, 'Создана', []]);

    const e = await fire(cardTab('info'), 'keydown', { key: 'Escape' });
    eq('LR15', 'Esc', [requestsNav.requestId, e.defaultPrevented], [7, false]);

    // Обновление на месте: без спиннера и без новой разметки.
    const body = tag('dl')[0];
    hold('requests_get', 'requests_get_history');
    S.card = (id) => dto(id, { status: 'in_progress' });
    H.calls = [];
    const status = {
      type: 'request_status_changed',
      newStatus: 'in_progress',
      statusChanged: true,
    };
    await send({ ...status, requestId: 7 });
    await send({ type: 'attachments_changed', parentKind: 'request', parentId: 7 });
    ok('LR15', await until(() => H.calls.includes('requests_get')), 'событие не перечитало заявку');
    await ui.settle();
    eq('LR15', 'пока читается', [field('Статус'), spinners()], ['Создана', []]);
    S.hold = null;
    release();
    await until(() => requestCard.request.status === 'in_progress');
    await ui.settle();
    eq('LR15', 'обновлена', [field('Статус'), tag('dl')[0] === body], ['В работе', true]);
    eq('LR15', 'два события - одно чтение', H.calls.filter((c) => c === 'requests_get').length, 1);
    H.calls = [];
    await send({ ...status, requestId: 8 });
    await send({ type: 'attachments_changed', parentKind: 'request', parentId: 8 });
    await send({ type: 'attachments_changed', parentKind: 'device', parentId: 7 });
    await new Promise((done) => setTimeout(done, 200));
    eq(
      'LR15',
      'чужие события',
      H.calls.filter((c) => c === 'requests_get'),
      [],
    );
    await send({ type: 'entities_changed' });
    ok(
      'LR15',
      await until(() => H.calls.includes('repairs_get_state')),
      'место устройства не перечитано',
    );
    H.calls = [];
    for (const h of [...H.resync]) h();
    ok('LR15', await until(() => H.calls.includes('requests_get')), 'ресинк не перечитал заявку');
    await ui.settle();

    // Сбой обновления не виден.
    S.broken = { requests_get: 'INTERNAL', requests_get_history: 'INTERNAL' };
    for (const h of [...H.resync]) h();
    await ui.settle();
    eq(
      'LR15',
      'сбой обновления',
      [field('Статус'), cardText().includes('Не удалось')],
      ['В работе', false],
    );

    // Первая загрузка не прошла.
    nav.openRequest(8);
    await until(() => requestCard.error);
    await ui.settle();
    eq(
      'LR15',
      'ошибка',
      [
        squash(tag('h2')[0]),
        cardText().includes('Не удалось загрузить заявку.'),
        requestsNav.requestId,
      ],
      ['Заявка №8', true, 8],
    );
    S.broken = { requests_get_history: 'INTERNAL' };
    await app.click('Повторить');
    ok('LR15', doc.activeElement === cardTab('info'), '«Повторить»: фокус потерян');
    await until(() => requestCard.request !== null && requestCard.historyError);
    await ui.settle();
    eq(
      'LR15',
      'история с ошибкой',
      [field('Статус'), cardText().includes('Не удалось загрузить историю.')],
      ['В работе', true],
    );
    S.broken = {};
    await app.click('Повторить');
    eq('LR15', '«Повторить» в истории: фокус', squash(doc.activeElement), 'История');
    ok('LR15', await until(() => requestCard.history !== null), 'история не повторена');

    // Заявки больше нет.
    for (const [code, text] of [
      ['NOT_FOUND', 'Заявка не найдена: возможно, её удалили'],
      ['FORBIDDEN', 'Заявка больше недоступна'],
    ]) {
      chatToasts.items = [];
      S.broken = { requests_get: code };
      H.calls = [];
      nav.openRequest(30);
      ok('LR15', await until(() => requestsNav.requestId === null), `${code}: карточка осталась`);
      await ui.settle();
      eq('LR15', `${code} после открытия`, [cardText(), toasts()], [NONE, [text]]);
      ok('LR15', H.calls.includes('requests_feed'), `${code}: список не перечитан`);
      chatToasts.items = [];
      S.broken = {};
      await openCard(30);
      S.broken = { requests_get: code };
      await send({ type: 'access_changed', userId: 1 });
      ok(
        'LR15',
        await until(() => requestsNav.requestId === null),
        `${code}: доступ пропал, карточка осталась`,
      );
      await ui.settle();
      eq('LR15', `${code} по событию`, [cardText(), toasts()], [NONE, []]);
      S.broken = {};
    }
    await openCard(31);
    await send({ type: 'request_removed', requestId: 32 });
    eq('LR15', 'удалили другую', requestsNav.requestId, 31);
    await send({ type: 'request_removed', requestId: 31 });
    eq('LR15', 'удалили эту', [requestsNav.requestId, cardText(), toasts()], [null, NONE, []]);
  });

  await guard('LR16', async () => {
    const cardTabs = () => [cardTab('info'), cardTab('chat')];
    const state = () => [
      cardTabs()
        .filter((n) => n.getAttribute('aria-selected') === 'true')
        .map((n) => n.getAttribute('id')),
      cardTabs()
        .filter((n) => n.getAttribute('tabindex') === '0')
        .map((n) => n.getAttribute('id')),
      byId('request-panel').getAttribute('aria-labelledby'),
      ui.seen('Feed').map((p) => `переписка ${p.conversation.requestId}`)[0] ?? 'поля',
    ];
    const chat = (id) => [
      ['request-tab-chat'],
      ['request-tab-chat'],
      'request-tab-chat',
      `переписка ${id}`,
    ];
    const info = [['request-tab-info'], ['request-tab-info'], 'request-tab-info', 'поля'];
    await openCard(8, {}, { tab: 'chat' });
    eq('LR16', 'названная', state(), chat(8));
    await openCard(9);
    eq('LR16', 'последняя открытая', state(), chat(9));
    await fire(cardTab('info'), 'click');
    eq('LR16', 'щелчок', [state(), tabStore.active], [info, 'info']);
    await openCard(8);
    eq('LR16', 'выбранная запомнена', state(), info);
    for (const [key, want] of [
      ['ArrowRight', 'chat'],
      ['ArrowRight', 'info'],
      ['ArrowLeft', 'chat'],
      ['Home', 'info'],
      ['End', 'chat'],
    ]) {
      const from = tabStore.active;
      const e = await fire(cardTab(from), 'keydown', { key });
      eq('LR16', key, [tabStore.active, e.defaultPrevented], [want, true]);
      ok('LR16', doc.activeElement === cardTab(want), `${key}: фокус не на вкладке «${want}»`);
    }

    // Фокус: щелчок по строке его не уводит, переход из уведомления ведёт на вкладку.
    doc.activeElement = doc.body;
    await openCard(7);
    eq('LR16', 'из списка фокус на месте', doc.activeElement === doc.body, true);
    getRequestsHost().openRequest(9, 'info');
    await ui.settle();
    ok('LR16', doc.activeElement === cardTab('info'), 'после уведомления фокус не на вкладке');
    doc.activeElement = doc.body;
    getRequestsHost().openRequest(9, 'info');
    await ui.settle();
    ok('LR16', doc.activeElement === cardTab('info'), 'повторный переход: фокус не на вкладке');

    const count = async (n) => {
      S.unread = [unreadRow(9, n)];
      for (const h of H.resync) h();
      await until(() => unreadStore.byRequest[9]?.count === n);
      await ui.settle();
      return [
        squash(cardTab('chat')).replace('Чат', '').trim(),
        cardTab('chat').getAttribute('aria-label'),
      ];
    };
    eq('LR16', 'непрочитанное', await count(2), ['2', 'Чат, непрочитанных: 2']);
    eq('LR16', 'много', await count(100), ['99+', 'Чат, непрочитанных: 100']);
    await openCard(8);
    eq('LR16', 'чужое непрочитанное', cardTab('chat').getAttribute('aria-label'), null);
  });

  await guard('LR17', async () => {
    let release;
    const hold = (...names) => (S.hold = { names, wait: new Promise((done) => (release = done)) });
    S.card = (id) => dto(id, { description: `заявка ${id}`, printerDeviceId: id });
    S.repair = (requestId) => ({ requestId, deviceName: `Устройство ${requestId}`, visits: [] });
    S.history = (id) => [
      { id, action: 'custom:accept', createdAtUtc: NOW, actorName: `Автор ${id}`, notes: null },
    ];
    for (const part of ['requests_get', 'repairs_get_state', 'requests_get_history']) {
      nav.closeRequest();
      await ui.settle();
      hold(part);
      H.calls = [];
      nav.openRequest(7);
      ok('LR17', await until(() => H.calls.includes(part)), `стенд: ${part} не запрошен`);
      S.hold = null;
      nav.openRequest(8);
      const seen = () => [
        requestCard.request?.id,
        field('Описание'),
        field('Устройство'),
        cardText().includes('Автор 8'),
      ];
      await until(() => requestCard.repair !== null && requestCard.history !== null);
      await ui.settle();
      const want = [8, 'заявка 8', 'Устройство 8', true];
      eq('LR17', `${part}: новая`, seen(), want);
      release();
      await ui.settle();
      eq('LR17', `${part}: после позднего ответа`, seen(), want);
    }
    // Карточку закрыли, пока шёл ответ.
    nav.closeRequest();
    await ui.settle();
    hold('requests_get');
    nav.openRequest(7);
    await ui.settle();
    nav.closeRequest();
    await ui.settle();
    S.hold = null;
    release();
    await ui.settle();
    eq('LR17', 'закрыта до ответа', [requestCard.id, requestCard.request], [null, null]);
    // Прежняя заявка стирается сразу, до ответа на новую.
    await openCard(7, { description: 'заявка 7' });
    hold('requests_get', 'requests_get_history');
    nav.openRequest(8);
    await ui.settle();
    ok(
      'LR17',
      !cardText().includes('заявка 7') && field('Статус') === undefined,
      'данные прежней видны до ответа',
    );
    S.hold = null;
    release();
    await ui.settle();
  });

  // --- Вложения (LR18-LR22) ---
  const att = (id, more = {}) => ({
    id,
    originalName: `файл${id}.pdf`,
    mime: 'application/pdf',
    sizeBytes: 9,
    hasThumbnail: false,
    viewable: true,
    missing: false,
    uploadedByName: 'Иванов И.И.',
    uploadedById: 1,
    createdAtUtc: NOW,
    deletedByName: null,
    deletedById: null,
    deletedAtUtc: null,
    fromMessage: false,
    removedByEdit: false,
    ...more,
  });
  const removed = (id, more) => att(id, { deletedAtUtc: NOW, deletedById: 2, ...more });
  const OPEN = { canAttach: true, maxSizeBytes: 1024 * 1024 };
  const button = (name) =>
    tag('button').find((n) => (n.getAttribute('aria-label') ?? squash(n)) === name);
  const heading = () => tag('h3').find((n) => squash(n).startsWith('Вложения'));
  const area = () => heading().parentNode.parentNode;
  const tiles = () =>
    tag('button')
      .map((n) => n.getAttribute('aria-label') ?? '')
      .filter((x) => x.startsWith('Действия: '))
      .map((x) => x.slice(10));
  const closeMenu = async () => {
    for (const m of ui.seen('LkMenu')) m.onclose();
    await ui.settle();
  };
  /** Пункты меню файла; `pick` нажимает один из них. */
  const fileMenu = async (id, pick) => {
    await fire(button(`Действия: файл${id}.pdf`), 'click');
    const { items, onselect } = ui.one('LkMenu');
    const found = items.map((i) => i.label);
    if (pick === undefined) await closeMenu();
    else {
      onselect(items.find((i) => i.label === pick).id);
      await ui.settle();
    }
    return found;
  };
  const file = (name, size = 3, type = '') =>
    new globalThis.File([new Uint8Array(size)], name, { type });
  const clip = (files) => ({
    items: files.map((f) => ({ kind: 'file', getAsFile: () => f })),
  });
  const outside = { closest: () => null, isContentEditable: false };
  const paste = async (f = file('image.png', 3, 'image/png'), target = outside) =>
    (await fire(globalThis.window, 'paste', { target, clipboardData: clip([f]) })).defaultPrevented;
  const drop = async (files) => {
    const dataTransfer = { types: ['Files'], ...clip(files) };
    const e = await fire(area(), 'dragover', { dataTransfer });
    const hint = squash(area()).includes('Отпустите, чтобы приложить');
    await fire(area(), 'drop', { dataTransfer });
    // Отказ App тоже гасит событие, но с видом «нельзя».
    return [e.defaultPrevented && dataTransfer.dropEffect !== 'none', hint];
  };
  const uploaded = async (n) => {
    await until(() => H.uploads.length >= n, 500);
    await ui.settle();
    return H.uploads.splice(0);
  };
  const holdUploads = () => {
    let release;
    S.hold = { names: ['link_upload'], wait: new Promise((done) => (release = done)) };
    return async () => {
      S.hold = null;
      release();
      await ui.settle();
    };
  };
  const filesReady = () => until(() => H.calls.filter((c) => c === 'attachments_list').length > 0);

  await guard('LR18', async () => {
    const mine = att(1);
    const other = att(2, { uploadedById: 5 });
    const nobody = att(3, { uploadedById: null, viewable: false });
    const lost = att(4, { missing: true });
    const all = { items: [mine, other, nobody, lost], deleted: [removed(6)] };
    // Роль в ленте - Администратор, но права решает ответ сервера.
    S.list = () => ({ ...all, ...OPEN });
    await openCard(7);
    eq('LR18', 'заголовок', squash(heading()), 'Вложения (4)');
    ok('LR18', button('Приложить файлы')?.disabled === false, 'приложить нельзя');
    const [OPEN_IT, SAVE, DELETE] = ['Открыть', 'Скачать', 'Удалить'];
    eq('LR18', 'свой файл', await fileMenu(1), [OPEN_IT, SAVE, DELETE]);
    eq('LR18', 'чужой файл', await fileMenu(2), [OPEN_IT, SAVE]);
    eq('LR18', 'файл без автора', await fileMenu(3), [SAVE]);
    eq('LR18', '«Удалённых» нет', button('Удалённые (1)'), undefined);

    await fileMenu(1, DELETE);
    const own = ui.one('LkConfirm');
    eq(
      'LR18',
      'подтверждение автора',
      [own.title, own.text],
      [
        'Удалить вложение?',
        'Файл «файл1.pdf» исчезнет из карточки. Вернуть его сможет только администратор.',
      ],
    );
    eq('LR18', 'до подтверждения', H.sent, []);
    H.calls = [];
    chatToasts.items = [];
    await own.onconfirm();
    await ui.settle();
    eq(
      'LR18',
      'удалён',
      [
        H.sent.splice(0),
        toasts(),
        ui.seen('LkConfirm').length,
        H.calls.includes('attachments_list'),
      ],
      [['attachments_delete 1'], ['Вложение «файл1.pdf» удалено'], 0, true],
    );

    await fire(button('Открыть «файл1.pdf»'), 'click');
    let viewer = ui.one('AttachmentViewer');
    eq(
      'LR18',
      'просмотр',
      [viewer.open, viewer.startId, viewer.items.map((i) => i.id)],
      [true, 1, [1, 2]],
    );
    viewer.onClose();
    await fire(button('Файл не найден: «файл4.pdf»'), 'click');
    viewer = ui.one('AttachmentViewer');
    eq('LR18', 'потерянный', [viewer.open, viewer.items.map((i) => i.id)], [true, [4]]);
    viewer.onClose();
    await fire(button('Скачать «файл3.pdf»'), 'click');
    eq('LR18', 'скачивает Link', H.sent.splice(0), ['link_save_file 3']);

    S.list = () => ({ ...all, canDeleteAny: true });
    await openCard(8);
    eq('LR18', 'приём закрыт', [button('Приложить файлы'), tag('input').length], [undefined, 0]);
    eq('LR18', 'удалять может любые', await fileMenu(2), [OPEN_IT, SAVE, DELETE]);

    S.list = () => ({
      items: [mine],
      deleted: [removed(6), removed(7, { removedByEdit: true })],
      canManageDeleted: true,
      canDeleteAny: true,
    });
    // Сотрудник по ленте: пункты даёт сервер.
    await role('employee');
    await openCard(9);
    await fileMenu(1, DELETE);
    eq(
      'LR18',
      'подтверждение управляющего',
      ui.one('LkConfirm').text,
      'Файл «файл1.pdf» переместится в «Удалённые» этой карточки. Его можно будет восстановить или удалить навсегда.',
    );
    ui.one('LkConfirm').oncancel();
    await ui.settle();
    eq('LR18', 'свёрнуты', tiles(), ['файл1.pdf']);
    await fire(button('Удалённые (2)'), 'click');
    const PURGE = 'Удалить навсегда';
    eq('LR18', 'убран правкой', await fileMenu(7), [OPEN_IT, SAVE, PURGE]);
    eq('LR18', 'удалённый', await fileMenu(6, 'Восстановить'), [
      OPEN_IT,
      SAVE,
      'Восстановить',
      PURGE,
    ]);
    eq('LR18', 'восстановлен', H.sent.splice(0), ['attachments_restore 6']);
    await fileMenu(6, PURGE);
    const purge = ui.one('LkConfirm');
    eq(
      'LR18',
      'стереть: подтверждение',
      [purge.title, purge.text, H.sent.length],
      [
        'Удалить навсегда?',
        'Вложение «файл6.pdf» будет удалено безвозвратно. Восстановить его из интерфейса будет нельзя.',
        0,
      ],
    );
    await purge.onconfirm();
    await ui.settle();
    eq('LR18', 'стёрт', H.sent.splice(0), ['attachments_purge 6']);

    // Переходы внутри карточки.
    S.list = () => ({ items: [att(1), lost], ...OPEN });
    S.repair = (requestId) => ({
      requestId,
      visits: [{ id: 1, seq: 1, actNumber: '1', sentAtUtc: 0, returnedAtUtc: null, scanCount: 2 }],
    });
    S.files = () => [
      { attachmentId: 1, action: 'added', state: 'active', name: 'акт', createdAtUtc: NOW },
      { attachmentId: 4, action: 'added', state: 'active', name: 'утрачен', createdAtUtc: NOW },
    ];
    await openCard(10);
    await until(() => button('есть (2)') !== undefined);
    await fire(button('есть (2)'), 'click');
    ok(
      'LR18',
      S.scrolledTo === heading() && doc.activeElement === heading(),
      '«есть (2)» не ведёт к разделу',
    );
    await fire(button('акт'), 'click');
    viewer = ui.one('AttachmentViewer');
    eq('LR18', 'файл из истории', [viewer.open, viewer.startId], [true, 1]);
    viewer.onClose();
    await ui.settle();
    await fire(button('утрачен'), 'click');
    viewer = ui.one('AttachmentViewer');
    eq('LR18', 'потерянный из истории', [viewer.open, viewer.items.map((i) => i.id)], [true, [4]]);
    viewer.onClose();

    await setState({ kind: 'offline', server: 's' });
    eq(
      'LR18',
      'без связи',
      ['Приложить файлы', 'Открыть «файл1.pdf»', 'Действия: файл1.pdf'].map(
        (n) => button(n).disabled,
      ),
      [true, true, true],
    );
    await setState(connected(1));

    S.list = () => ({});
    await openCard(11);
    ok('LR18', squash(area()).includes('Файлов нет'), 'пусто, приложить нельзя');
    S.list = () => OPEN;
    await openCard(12);
    ok('LR18', squash(area()).includes('Файлов пока нет'), 'пусто, приложить можно');
    S.broken = { attachments_list: 'INTERNAL' };
    await openCard(13);
    ok('LR18', squash(area()).includes('Не удалось загрузить вложения.'), 'ошибка не видна');
    S.broken = {};
    await fire(button('Повторить'), 'click');
    ok('LR18', squash(area()).includes('Файлов пока нет'), '«Повторить» не помогло');
    ok('LR18', doc.activeElement === heading(), '«Повторить»: фокус потерян');
  });

  await guard('LR19', async () => {
    S.list = () => OPEN;
    await openCard(7);
    await filesReady();
    const SHOT = /^Скриншот \d{4}-\d\d-\d\d \d\d-\d\d-\d\d\.png$/;
    eq('LR19', 'вставка принята', await paste(), true);
    const [shot] = await uploaded(1);
    ok('LR19', shot?.[0] === 7 && SHOT.test(shot[1]), `ушло ${JSON.stringify(shot)}`);
    eq('LR19', 'перетаскивание', await drop([file('a.txt')]), [true, true]);
    eq('LR19', 'бросили', await uploaded(1), [[7, 'a.txt']]);
    const picker = tag('input')[0];
    picker.files = [file('b.txt')];
    await fire(picker, 'change');
    eq('LR19', 'выбрали', await uploaded(1), [[7, 'b.txt']]);

    const refused = async (name) => {
      eq('LR19', `${name}: вставка`, await paste(), false);
      eq('LR19', `${name}: перетаскивание`, await drop([file('a.txt')]), [false, false]);
      await ui.settle();
      eq('LR19', `${name}: ушло`, H.uploads.splice(0), []);
    };
    S.modal = true;
    await refused('окно поверх');
    S.modal = false;
    nav.showTab('chat');
    await ui.settle();
    await refused('вкладка «Чат» Link');
    nav.showTab('requests');
    mod.openModeration();
    await ui.settle();
    await refused('«Модерация»');
    mod.leaveModeration();
    await setState({ kind: 'offline', server: 's' });
    await refused('нет связи');
    await setState(connected(1));
    const field = { closest: (sel) => (sel.includes('textarea') ? {} : null) };
    eq('LR19', 'вставка в поле', [await paste(undefined, field), H.uploads], [false, []]);
    eq('LR19', 'снова принимает', await paste(), true);
    await uploaded(1);
    S.list = () => ({});
    await openCard(8);
    await refused('приём закрыт сервером');

    // «Чат» карточки: файл достаётся полю ввода.
    S.list = () => OPEN;
    await openCard(9);
    eq('LR19', 'снова «Информация»', [await paste(), (await uploaded(1)).length], [true, 1]);
    setTab('chat');
    await ui.settle();
    eq('LR19', '«Чат» карточки', [await paste(), H.uploads.splice(0)], [false, []]);

    // Признак окна, на который смотрит проверка, ставят оба вида окон.
    for (const rel of ['link-design/src/LkModal.svelte', 'kit/src/components/Modal.svelte'])
      ok(
        'LR19',
        fs.readFileSync(path.join(REPO, 'packages', rel), 'utf8').includes('aria-modal="true"'),
        `${rel}: нет aria-modal`,
      );
  });

  await guard('LR20', async () => {
    S.list = () => OPEN;
    await openCard(7);
    await filesReady();
    let release = holdUploads();
    await drop([file('первый.txt'), file('второй.txt')]);
    ok('LR20', squash(area()).includes('первый.txt'), 'загрузка не видна');
    // Обновление на месте подменяет объект заявки.
    H.calls = [];
    await send({ type: 'request_status_changed', requestId: 7 });
    await until(() => H.calls.includes('requests_get'));
    await ui.settle();
    ok('LR20', squash(area()).includes('второй.txt'), 'обновление заявки стёрло очередь');
    ok('LR20', !H.calls.includes('attachments_list'), 'обновление заявки начало раздел заново');
    await release();
    eq('LR20', 'обе в свою', await uploaded(2), [
      [7, 'первый.txt'],
      [7, 'второй.txt'],
    ]);

    release = holdUploads();
    S.reject = (name) => (name === 'третий.txt' ? 'type_not_allowed' : null);
    await drop([file('третий.txt')]);
    await openCard(8);
    ok('LR20', !squash(area()).includes('третий.txt'), 'файл виден в другой заявке');
    await drop([file('свой.txt')]);
    await release();
    eq('LR20', 'после смены', await uploaded(2), [
      [7, 'третий.txt'],
      [8, 'свой.txt'],
    ]);
    ok('LR20', !squash(area()).includes('третий.txt'), 'отказ прежней виден в другой заявке');
    const REFUSED = (name) =>
      `«${name}» — такой файл приложить нельзя. Подходят фото (JPEG, PNG, WebP, GIF, HEIC), PDF, документы Word, Excel и OpenDocument, TXT, CSV, LOG, архивы ZIP и 7z.`;
    eq('LR20', 'отказ прежней тостом', toasts(), [`Заявка №7: ${REFUSED('третий.txt')}`]);

    // Ушли на «Чат» карточки: раздел выгружен, очередь доходит до конца.
    chatToasts.items = [];
    release = holdUploads();
    S.reject = (name) => (name === 'пятый.txt' ? 'type_not_allowed' : null);
    await drop([file('четвёртый.txt'), file('пятый.txt'), file('шестой.txt')]);
    setTab('chat');
    await ui.settle();
    await release();
    eq('LR20', 'после ухода с раздела', await uploaded(3), [
      [8, 'четвёртый.txt'],
      [8, 'пятый.txt'],
      [8, 'шестой.txt'],
    ]);
    eq('LR20', 'отказ после ухода', toasts(), [`Заявка №8: ${REFUSED('пятый.txt')}`]);

    // Пользователь сменился: не отправляется и не показывается ничего.
    setTab('info');
    await ui.settle();
    await filesReady();
    await until(() => button('Приложить файлы') !== undefined);
    chatToasts.items = [];
    release = holdUploads();
    S.reject = () => 'type_not_allowed';
    await drop([file('седьмой.txt'), file('восьмой.txt')]);
    await setState(connected(2));
    await release();
    eq(
      'LR20',
      'после смены пользователя',
      [await uploaded(2), toasts()],
      [[[8, 'седьмой.txt']], []],
    );
    S.reject = null;
    await setState(connected(1));

    // Очередь сама по себе, без пересоздания компонента: так её держит Trackly.
    const { createIntakeQueue } = await import(pkgUrl('attachments', 'intakeQueue.svelte.ts'));
    let parent = 20;
    const told = [];
    const q = createIntakeQueue({
      kind: () => 'request',
      id: () => parent,
      intakeAllowed: () => true,
      toast: (kind, text) => told.push([kind, text.slice(0, 24)]),
    });
    await q.load(false);
    release = holdUploads();
    q.enqueue([file('а.txt'), file('б.txt')]);
    parent = 21;
    await release();
    eq('LR20', 'номер взят при выборе', await uploaded(2), [
      [20, 'а.txt'],
      [20, 'б.txt'],
    ]);
    S.reject = () => 'type_not_allowed';
    release = holdUploads();
    q.enqueue([file('в.txt'), file('г.txt')]);
    parent = 22;
    q.confirmDelete = att(1);
    q.confirmPurge = att(2);
    q.handleDragOver({ dataTransfer: { types: ['Files'] }, preventDefault() {} });
    eq('LR20', 'стенд: подсветка', q.dragging, true);
    q.reset();
    eq('LR20', 'сброс убирает плитки', q.pending.length, 0);
    eq(
      'LR20',
      'сброс закрывает вопросы и подсветку',
      [q.confirmDelete, q.confirmPurge, q.dragging],
      [null, null, false],
    );
    await release();
    eq('LR20', 'очередь прежней дошла', await uploaded(2), [
      [21, 'в.txt'],
      [21, 'г.txt'],
    ]);
    eq('LR20', 'отказ прежней не показан', [q.errors, told.length], [[], 2]);
    eq('LR20', 'отказ назван', told[0], ['error', 'Заявка №21: «в.txt» — та']);

    // Вернулись к своей карточке: оставшееся снова видно, отказ достаётся ей.
    release = holdUploads();
    q.enqueue([file('д.txt'), file('е.txt')]);
    parent = 21;
    q.reset();
    parent = 22;
    q.reset();
    eq(
      'LR20',
      'вернулись: плитки',
      q.pending.map((p) => p.originalName),
      ['д.txt', 'е.txt'],
    );
    await release();
    await uploaded(2);
    eq('LR20', 'вернулись: отказы', [q.errors.length, q.pending.length, told.length], [2, 0, 2]);
    S.reject = null;
    // Предел перечитывается, а карточку уже сменили.
    let answer;
    S.hold = { names: ['attachments_list'], wait: new Promise((done) => (answer = done)) };
    q.enqueue([file('большой.bin', 1024 * 1024 + 1)]);
    parent = 23;
    S.list = () => ({ ...OPEN, maxSizeBytes: 0 });
    q.reset();
    S.hold = null;
    answer();
    eq('LR20', 'большой ушёл в свою', await uploaded(1), [[22, 'большой.bin']]);
    eq('LR20', 'и в новой о нём ни слова', q.errors, []);
  });

  await guard('LR21', async () => {
    const MB = 1024 * 1024;
    let limit = MB;
    S.list = () => ({ canAttach: true, maxSizeBytes: limit });
    await openCard(7);
    await filesReady();
    const lines = () => {
      const box = nodes(area()).find((n) => n.getAttribute?.('role') === 'alert');
      return box ? [squash(tag('strong', box)[0]), ...tag('li', box).map(squash)] : [];
    };
    H.calls = [];
    await drop([file('большой.bin', 2 * MB), file('пустой.txt', 0)]);
    eq('LR21', 'отказы', lines(), [
      'Не приложено файлов: 2',
      '«пустой.txt» — файл пустой.',
      '«большой.bin» — больше 1 МБ (размер файла 2 МБ).',
    ]);
    ok('LR21', H.calls.includes('attachments_list'), 'предел не перечитан');
    eq('LR21', 'ничего не ушло', H.uploads, []);
    await fire(button('Скрыть'), 'click');
    eq('LR21', '«Скрыть»', [lines(), doc.activeElement === heading()], [[], true]);
    limit = 3 * MB;
    await drop([file('большой.bin', 2 * MB)]);
    eq('LR21', 'предел подняли', [await uploaded(1), lines()], [[[7, 'большой.bin']], []]);
    limit = MB;
    S.reject = () => 'too_large';
    await drop([file('большой.bin', 2 * MB)]);
    await uploaded(1);
    eq('LR21', 'отказ сервера', lines(), [
      'Не приложено файлов: 1',
      '«большой.bin» — больше 1 МБ (размер файла 2 МБ).',
    ]);
    S.reject = null;
    await openCard(8);
    eq('LR21', 'другая заявка', lines(), []);
    const folder = {
      types: ['Files'],
      items: [
        {
          kind: 'file',
          webkitGetAsEntry: () => ({ isDirectory: true, name: 'Папка' }),
          getAsFile: () => file('Папка'),
        },
      ],
    };
    await fire(area(), 'drop', { dataTransfer: folder });
    eq(
      'LR21',
      'папка',
      [lines()[1], H.uploads],
      ['«Папка» — это папка. Приложите файлы из неё.', []],
    );
  });

  await guard('LR22', async () => {
    let items = [att(1)];
    S.list = () => ({ items, ...OPEN });
    await openCard(7);
    eq('LR22', 'загружены', tiles(), ['файл1.pdf']);
    items = [att(1), att(2)];
    const change = async (parentKind, parentId) => {
      H.calls = [];
      await send({ type: 'attachments_changed', parentKind, parentId });
      return H.calls.includes('attachments_list');
    };
    eq('LR22', 'чужая заявка', [await change('request', 8), tiles()], [false, ['файл1.pdf']]);
    eq('LR22', 'устройство', [await change('device', 7), tiles()], [false, ['файл1.pdf']]);
    let answer;
    S.hold = { names: ['attachments_list'], wait: new Promise((done) => (answer = done)) };
    eq('LR22', 'своя', await change('request', 7), true);
    eq('LR22', 'пока читается', [tiles(), spinners()], [['файл1.pdf'], []]);
    S.hold = null;
    answer();
    await ui.settle();
    eq('LR22', 'обновлена', tiles(), ['файл1.pdf', 'файл2.pdf']);
    items = [];
    for (const h of [...H.resync]) h();
    await until(() => tiles().length === 0);
    eq('LR22', 'ресинк', tiles(), []);
  });

  // --- «Чат» заявки (LR23-LR26) ---
  const chatStore = (name) => import(pkgUrl('chat', `stores/${name}.svelte.ts`));
  const { chatMessages } = await chatStore('messages');
  const { threadEvents } = await chatStore('threadEvents');
  const { setText } = await chatStore('drafts');
  const { releaseThread, takeThread, threadOwner } = await chatStore('threadOwner');
  const { requestThread } = thread;
  const chatPanel = () => squash(byId('request-panel'));
  const bars = () => ui.seen('StateBar').map((p) => [p.model.status, p.model.targetKey]);
  const feeds = () => ui.seen('Feed').map((p) => p.conversation.requestId);
  const toTab = async (name) => {
    setTab(name);
    await ui.settle();
  };
  const toApp = async (name) => {
    nav.showTab(name);
    await ui.settle();
  };

  await guard('LR23', async () => {
    let release;
    S.hold = { names: ['request_chat_open'], wait: new Promise((done) => (release = done)) };
    await openCard(7, {}, { tab: 'chat' });
    eq('LR23', 'загрузка', [spinners(), feeds()], [['Загрузка переписки…'], []]);
    eq('LR23', 'полоса до ответа не кнопка', bars(), [['Создана', null]]);
    S.hold = null;
    release();
    await ui.settle();
    eq('LR23', 'лента', [feeds(), spinners(), bars()], [[7], [], [['Создана', 'evt:10']]]);

    // Лента уходит с экрана раньше, чем достаётся разделу «Чат».
    for (const [name, leave, back] of [
      ['«Информация»', () => setTab('info'), () => setTab('chat')],
      ['«Чат» Link', () => nav.showTab('chat'), () => nav.showTab('requests')],
      ['«Модерация»', () => mod.openModeration(), () => mod.leaveModeration()],
    ]) {
      const seen = [];
      void takeThread('shell').then(() =>
        seen.push(feeds().length, chatMessages.conversationId, requestThread.requestId),
      );
      eq('LR23', `${name}: пока открыта`, [threadOwner.current, seen], ['request', []]);
      leave();
      await ui.settle();
      eq('LR23', `${name}: ушли`, [threadOwner.current, seen], ['shell', [0, null, null]]);
      back();
      await ui.settle();
      eq('LR23', `${name}: занята`, [feeds(), spinners()], [[], ['Загрузка переписки…']]);
      releaseThread('shell');
      await ui.settle();
      eq('LR23', `${name}: досталась`, [feeds(), threadOwner.current], [[7], 'request']);
    }

    S.chat = () => ({ state: 'not_migrated', conversation: null });
    for (const [who, why] of [
      ['admin', true],
      ['manager', false],
      ['employee', false],
    ]) {
      await role(who);
      await openCard(7);
      const text = chatPanel();
      eq(
        'LR23',
        `не перенесена, ${who}`,
        [
          text.startsWith('Переписка ещё не перенесена После обновления'),
          text.includes('Причина записана в журнал'),
          tag('button', byId('request-panel')).length,
          feeds(),
          bars(),
        ],
        [true, why, 0, [], [['Создана', null]]],
      );
    }

    // Доступ пропал, пока чат открыт.
    S.chat = null;
    await openCard(7);
    eq('LR23', 'снова лента', feeds(), [7]);
    S.broken = { request_chat_open: 'FORBIDDEN' };
    await send({ type: 'access_changed' });
    await until(() => feeds().length === 0);
    await ui.settle();
    eq(
      'LR23',
      'нет доступа',
      [chatPanel(), bars(), chatMessages.conversationId, requestThread.events.length],
      ['Нет доступа к переписке этой заявки.', [], null, 0],
    );

    S.broken = { request_chat_open: 'NETWORK_ERROR' };
    await openCard(8);
    eq('LR23', 'ошибка', chatPanel(), 'Не удалось загрузить переписку. Повторить');
    S.broken = {};
    await fire(button('Повторить'), 'click');
    eq('LR23', 'повторили', feeds(), [8]);
  });

  await guard('LR24', async () => {
    const seqAt = () => [chatMessages.focusReq?.seq, chatMessages.focusReq?.n];
    const eventAt = () => [threadEvents.focusReq?.key, threadEvents.focusReq?.n];
    const go = async (id, opts) => {
      nav.openRequest(id, opts);
      await until(() => requestCard.request?.id === id && feeds()[0] === id);
      await ui.settle();
    };
    const place = () => ui.one('Feed').restoreAt ?? null;
    S.card = (id) => dto(id);

    await go(7, { seq: 2 });
    let [seq, n] = seqAt();
    eq('LR24', 'к сообщению', seq, 2);
    await go(7, { seq: 2 });
    eq('LR24', 'повторно', seqAt(), [2, n + 1]);
    await go(7, { seq: 1 });
    eq('LR24', 'к другому', seqAt(), [1, n + 2]);
    // Исполненный переход: уход и возврат его не повторяют.
    for (const [name, leave, back] of [
      ['«Информация»', () => toTab('info'), () => toTab('chat')],
      ['«Чат» Link', () => toApp('chat'), () => toApp('requests')],
    ]) {
      await go(7, { seq: 2 });
      await leave();
      eq('LR24', `${name}: забыт`, requestsNav.jump, null);
      await back();
      eq('LR24', `${name}: не повторён`, [feeds(), chatMessages.focusReq], [[7], null]);
    }

    await go(7, { auditId: 11 });
    [seq, n] = eventAt();
    eq('LR24', 'к событию', seq, 'evt:11');
    await go(7, { auditId: 11 });
    eq('LR24', 'к событию повторно', eventAt(), ['evt:11', n + 1]);
    // Уведомление обогнало список событий.
    S.chat = () => ({ events: [chatEvent(10), chatEvent(11), chatEvent(12, 'complete')] });
    H.calls = [];
    await go(7, { auditId: 12 });
    eq('LR24', 'к новому событию', eventAt(), ['evt:12', n + 2]);
    eq('LR24', 'события перечитаны', H.calls.includes('request_chat_events'), true);
    S.chat = null;

    // Переход в другую заявку: прежняя его не видит и не стирает.
    await go(8, { seq: 3 });
    eq('LR24', 'в другую заявку', [chatMessages.conversationId, seqAt()[0]], [708, 3]);

    // Место в ленте.
    await go(7, { tab: 'chat' });
    eq('LR24', 'без места', place(), null);
    const spot = { seq: 2, offset: -5 };
    ui.one('Feed').onanchor(spot);
    await toTab('info');
    await toTab('chat');
    eq('LR24', 'после «Информации»', place(), spot);
    await toApp('chat');
    await toApp('requests');
    eq('LR24', 'после «Чата» Link', place(), spot);
    await toApp('chat');
    await go(7, { seq: 3 });
    eq('LR24', 'переход важнее места', [place(), seqAt()[0]], [null, 3]);
    await toTab('info');
    await go(7, { auditId: 11 });
    eq('LR24', 'событие важнее места', [place(), eventAt()[0]], [null, 'evt:11']);
    ui.one('Feed').onanchor(spot);
    await go(8, { tab: 'chat' });
    eq('LR24', 'у другой заявки', place(), null);
    await go(7, { tab: 'chat' });
    ui.one('Feed').onanchor(spot);
    // Объединили, пока чат был закрыт: номера сообщений другие.
    await toTab('info');
    const merged = { events: [chatEvent(10), chatEvent(13, 'repair_merge')] };
    S.chat = () => merged;
    await toTab('chat');
    eq('LR24', 'после объединения', place(), null);
    // Объединили при открытом чате: номер из перехода к новой ленте не относится.
    await go(7, { seq: 2 });
    const { epoch } = requestThread;
    merged.events = [...merged.events, chatEvent(14, 'repair_merge')];
    await send({ type: 'request_status_changed', requestId: 7 });
    await until(() => requestThread.epoch === epoch + 1 && feeds().length === 1);
    await ui.settle();
    eq('LR24', 'лента новая, перехода нет', chatMessages.focusReq, null);
    S.chat = null;

    // Файл из события.
    S.list = () => ({ items: [att(1), att(2, { viewable: false }), att(3, { missing: true })] });
    chatToasts.items.length = 0;
    await go(7, { tab: 'chat' });
    H.sent = [];
    const viewers = () => ui.seen('AttachmentViewer').map((p) => p.startId);
    ui.one('Feed').onfile(1);
    await ui.settle();
    eq('LR24', 'просмотр', [viewers(), H.sent], [[1], []]);
    ui.one('AttachmentViewer').onClose();
    ui.one('Feed').onfile(2);
    await ui.settle();
    eq('LR24', 'скачивание', [viewers(), H.sent], [[], ['link_save_file 2']]);
    for (const [name, id] of [
      ['потерян', 3],
      ['нет в заявке', 4],
    ]) {
      ui.one('Feed').onfile(id);
      await ui.settle();
      eq('LR24', name, [viewers(), toasts()], [[], ['Файл не найден на диске.']]);
      chatToasts.items.length = 0;
    }

    // Ссылка на заявку открывает её «Информацию».
    ui.one('Feed').onrequest(23);
    await until(() => requestCard.request?.id === 23);
    await ui.settle();
    eq('LR24', 'связанная заявка', [requestsNav.requestId, tabStore.active], [23, 'info']);
    ok('LR24', doc.activeElement === cardTab('info'), 'связанная заявка: фокус не на вкладке');
  });

  await guard('LR25', async () => {
    const shut = { readOnly: true, readOnlyReason: 'request_closed' };
    chatToasts.items.length = 0;
    await openCard(7, {}, { tab: 'chat' });
    ok('LR25', await until(() => ui.seen('Composer').length === 1), 'поля ввода нет');
    setText(707, 'Набрано');
    const feed = ui.seen('Feed')[0];
    S.chat = () => ({
      conversation: conv(7, shut),
      events: [chatEvent(10), chatEvent(12, 'complete')],
    });
    S.card = (id) => dto(id, { status: 'completed' });
    await send({ type: 'request_status_changed', requestId: 7, newStatus: 'completed' });
    await until(() => ui.seen('Composer').length === 0 && bars()[0][0] === 'Выполнена');
    eq(
      'LR25',
      'закрыли при открытом чате',
      [ui.seen('Composer').length, ui.seen('ReadOnlyBar').map((p) => p.reason), bars()],
      [0, ['request_closed'], [['Выполнена', 'evt:12']]],
    );
    ok('LR25', ui.seen('Feed')[0] === feed, 'лента пересоздана');
    eq('LR25', 'черновик', toasts(), ['Заявка закрыта. Черновик удалён.']);
    await openCard(8, { status: 'completed' });
    S.chat = (id) => ({ conversation: conv(id, shut) });
    await openCard(9, { status: 'completed' });
    eq(
      'LR25',
      'открыли закрытую',
      [feeds(), ui.seen('Composer').length, ui.seen('ReadOnlyBar').length],
      [[9], 0, 1],
    );
    chatToasts.items.length = 0;
  });

  await guard('LR26', async () => {
    await openCard(7, {}, { tab: 'chat' });
    eq('LR26', '«Переслать»', ui.one('Feed').canForward, true);
    const got = [];
    const off = mod.setConversationOpener((id) => got.push([id, nav.currentTab()]));
    ui.one('ForwardModal').onopenconv(5);
    await ui.settle();
    off();
    eq('LR26', 'беседа из тоста', [got, selected(), feeds()], [[[5, 'chat']], ['chat'], []]);
  });

  // --- «Новая заявка» (LR27-LR33) ---
  const CART = 'Замена картриджа';
  const FREE = 'Свободная форма';
  const NEW = 'Создать заявку';
  const TEXT = 'Текст заявки';
  const mine = (name) => ui.seen(name).filter((p) => p.id?.startsWith('request-new-'));
  /** null - окна нет; false - спрятано вместе с вкладкой. */
  const win = () => ui.seen('LkModal').find((p) => p.title === 'Новая заявка')?.open ?? null;
  const list = () => mine('LkCombobox')[0];
  const text = () => mine('LkTextarea')[0];
  const main = () => mine('LkButton')[0];
  const dialog = () => ui.seen('LkModal').find((p) => p.title === 'Новая заявка');
  const formNode = () => nodes().find((n) => n.className === 'form');
  const callouts = () =>
    ui
      .seen('LkCallout')
      .map((p) => p.tone)
      .filter((tone) => tone === 'warning' || tone === 'danger');
  const notice = () => {
    const n = nodes().find((x) => x.className === 'notice');
    return n ? squash(n) : null;
  };
  const says = (words) => squash(formNode()).includes(words);
  const type = async (name) => {
    await fire(
      tag('button', formNode()).find((n) => squash(n) === name),
      'click',
    );
  };
  const choose = async (value) => {
    list().onchange(value);
    await ui.settle();
  };
  const write = async (value) => {
    text().oninput(value);
    await ui.settle();
  };
  const press = async () => {
    void main().onclick();
    await ui.settle();
  };
  const key = (props, inside = true) =>
    fire(
      Object.assign(doc.createElement('textarea'), { closest: () => (inside ? {} : null) }),
      'keydown',
      { key: 'Enter', ...props },
    );
  const openForm = async (name = CART) => {
    nav.showTab('requests');
    await ui.settle();
    await app.click(NEW);
    if (name !== CART) await type(name);
    chatToasts.items.length = 0;
  };
  const holdPost = () => {
    let release;
    const wait = new Promise((done) => (release = done));
    S.hold = { names: ['requests_create', 'repairs_create'], wait };
    return async () => {
      S.hold = null;
      release();
      await ui.settle();
    };
  };
  const posted = () => H.posts.map(([name]) => name);

  await guard('LR27', async () => {
    nav.showTab('requests');
    for (const who of ['employee', 'manager', 'admin']) {
      await role(who);
      const ways = app.labels().filter((l) => l === NEW).length;
      eq('LR27', `${who}: кнопок`, ways, who === 'employee' ? 3 : 2);
      for (let i = 0; i < ways; i++) {
        const opener = nodes(panel('requests')).filter(
          (n) => n.localName === 'button' && (n.getAttribute('aria-label') ?? squash(n)) === NEW,
        )[i];
        opener.focus();
        await app.click(NEW, i);
        eq('LR27', `${who}: кнопка ${i + 1}`, win(), true);
        doc.activeElement = doc.body;
        dialog().onClose();
        await ui.settle();
        eq('LR27', 'закрыто, фокус вернулся', [win(), doc.activeElement === opener], [null, true]);
      }
    }

    H.calls = [];
    await openForm();
    const { width, initialFocus, pinFooter } = dialog();
    eq('LR27', 'окно', [width, initialFocus, pinFooter], [560, '[aria-pressed="true"]', true]);
    const types = () =>
      tag('button', formNode()).map((n) => [squash(n), n.getAttribute('aria-pressed')]);
    eq('LR27', 'типы', types(), [
      [CART, 'true'],
      ['Ремонт', 'false'],
      [FREE, 'false'],
    ]);
    const labels = (groups) =>
      groups.map((g) => [
        g.label,
        ...g.options.map((o) => [o.value, o.label, o.hint, o.badge].filter((x) => x !== undefined)),
      ]);
    const fields = () => [list().placeholder, text().placeholder, squash(mainNode())];
    const mainNode = () =>
      nodes().filter((n) => n.localName === 'button' && MAIN.includes(squash(n)))[0];
    const MAIN = ['Отправить заявку', 'Присоединиться к заявке'];
    eq('LR27', 'картридж', fields(), [
      'Выберите принтер',
      'Опишите проблему (необязательно)',
      'Отправить заявку',
    ]);
    eq('LR27', 'принтеры', labels(list().groups), [
      ['Кабинет 3', [1, 'Принтер 1'], [3, 'Принтер 3']],
      ['Без места', [2, 'Принтер 2']],
    ]);
    const wrong = () => [list().error ?? null, text().error ?? null, S.focused];
    await press();
    eq('LR27', 'картридж: ошибки', wrong(), ['Выберите принтер', null, 'printer']);
    await choose(1);
    eq('LR27', 'выбрали принтер', wrong()[0], null);
    eq('LR27', 'устройства до «Ремонта»', H.calls.includes('repairs_device_options'), false);

    await write(TEXT);
    await type('Ремонт');
    eq('LR27', 'текст остался', text().value, TEXT);
    eq('LR27', 'устройства', labels(list().groups), [
      ['Мониторы', ['22', 'Монитор']],
      ['Ноутбуки', ['21', 'Ноутбук', 'инв. № 000123', 'уже в ремонте']],
    ]);
    eq('LR27', '«Другое»', list().pinned, { value: 'other', label: 'Другое' });
    await write(' ');
    await press();
    eq('LR27', 'ремонт: ошибки', wrong(), [
      'Выберите устройство.',
      'Опишите неисправность.',
      'device',
    ]);
    await choose('other');
    await press();
    eq('LR27', 'ремонт: описание', wrong(), [null, 'Опишите неисправность.', 'description']);
    await type(FREE);
    eq('LR27', 'другой тип: ошибок нет', wrong().slice(0, 2), [null, null]);
    eq(
      'LR27',
      'категории',
      [list().value, labels(list().groups)],
      [0, [['', [0, 'Без категории'], [4, 'Доступы']]]],
    );
    await press();
    eq('LR27', 'свободная: ошибки', wrong(), [null, 'Опишите вашу заявку', 'description']);
    await write(TEXT);
    eq('LR27', 'ввели текст', wrong()[1], null);
    eq('LR27', 'ничего не ушло', H.posts, []);

    // Отказ сервера по полю.
    const long = 'Описание длиннее 4000 символов.';
    S.broken = {
      requests_create: {
        code: 'VALIDATION',
        message: 'сбой',
        details: { field: 'description', message: long },
      },
    };
    S.focused = null;
    await press();
    eq('LR27', 'отказ сервера', [wrong(), notice()], [[null, long, 'description'], null]);
    S.broken = {};
    await app.click('Отмена');
    eq('LR27', '«Отмена»', win(), null);
    await openForm();
    eq('LR27', 'форма пустая', [list().value, text().value, text().error], [null, '', undefined]);
    dialog().onClose();
    await ui.settle();

    // Список не загрузился.
    S.broken = { request_printer_options: 'INTERNAL' };
    await openForm();
    const FAILED = 'Не удалось загрузить список.';
    eq('LR27', 'список с ошибкой', [says(FAILED), list().emptyText], [true, FAILED]);
    S.broken = {};
    S.focused = null;
    await app.click('Повторить');
    eq(
      'LR27',
      '«Повторить»',
      [says(FAILED), list().groups.length, S.focused, list().emptyText.slice(0, 22)],
      [false, 2, 'printer', 'Нет доступных принтеро'],
    );
    dialog().onClose();
    await ui.settle();
  });

  await guard('LR28', async () => {
    await openForm();
    await choose(1);
    let release = holdPost();
    // Два нажатия до первого обновления экрана и ещё одно с клавиатуры.
    void main().onclick();
    void main().onclick();
    await ui.settle();
    await key({ ctrlKey: true });
    eq(
      'LR28',
      'идёт отправка',
      [main().loading, main().keepFocus, list().disabled, text().disabled, S.focused],
      [true, true, true, true, 'submit'],
    );
    ok(
      'LR28',
      tag('button', formNode()).every((n) => n.disabled),
      'тип можно сменить',
    );
    await release();
    eq('LR28', 'один запрос', [posted(), toasts()], [['requests_create'], ['Заявка отправлена']]);

    // Клавиши.
    for (const [name, props, inside, count] of [
      ['Enter', {}, true, 0],
      ['Ctrl+Enter мимо окна', { ctrlKey: true }, false, 0],
      ['удержание', { ctrlKey: true, repeat: true }, true, 0],
      ['Ctrl+Enter', { ctrlKey: true }, true, 1],
      ['Cmd+Enter', { metaKey: true }, true, 1],
    ]) {
      await openForm('Ремонт');
      await choose('other');
      await write(TEXT);
      H.posts = [];
      const e = await key(props, inside);
      eq('LR28', name, [H.posts.length, win()], [count, count ? null : true]);
      if (count) ok('LR28', e.defaultPrevented, `${name}: нажмётся и кнопка под фокусом`);
      else dialog().onClose();
      await ui.settle();
    }

    // Окно закрыли, пока заявка уходила.
    nav.closeRequest();
    const closeEarly = async (after) => {
      await openForm(FREE);
      await write(TEXT);
      release = holdPost();
      await press();
      dialog().onClose();
      await ui.settle();
      await after();
      H.calls = [];
      await release();
      return [requestsNav.requestId, toasts()];
    };
    eq('LR28', 'закрыли', await closeEarly(() => {}), [null, ['Заявка отправлена']]);
    ok('LR28', H.calls.includes('requests_feed'), 'поданной заявки нет в списке');
    const other = await closeEarly(() => setState(connected(2)));
    eq('LR28', 'ответ пришёл другому', other, [null, []]);

    // Окно закрыли, а отправка не удалась.
    await setState(connected(1));
    await loaded(1);
    const FAILED = 'Не удалось создать заявку. Повторите попытку.';
    const BAD_FIELD = {
      code: 'VALIDATION',
      message: 'x',
      details: { field: 'description', message: 'Длинно' },
    };
    for (const [name, why, want] of [
      ['сбой', 'INTERNAL', FAILED],
      ['отказ по полю', BAD_FIELD, 'Заявка не отправлена'],
    ]) {
      S.broken = { requests_create: why };
      eq('LR28', `закрыли, ${name}`, await closeEarly(() => {}), [null, [want]]);
    }
    const foreign = await closeEarly(() => setState(connected(2)));
    eq('LR28', 'отказ пришёл другому', foreign[1], []);
  });

  await guard('LR29', async () => {
    await openForm('Ремонт');
    await choose('22');
    await write(TEXT);
    S.broken = { repairs_create: 'NETWORK_ERROR' };
    // Паузы автоповтора здесь не проверяются.
    const { setTimeout: real } = globalThis;
    globalThis.setTimeout = (fn, ms, ...rest) => real(fn, Math.min(ms ?? 0, 5), ...rest);
    try {
      await press();
      await until(() => notice() !== null);
      await new Promise((done) => real(done, 40));
      await ui.settle();
      eq(
        'LR29',
        'обрыв ремонта',
        [notice(), callouts(), posted()],
        [
          'Связь прервалась. Заявка могла уже создаться: проверьте список, прежде чем отправлять ещё раз.',
          ['danger'],
          ['repairs_create'],
        ],
      );
      eq(
        'LR29',
        'введённое цело',
        [list().value, text().value, main().loading],
        ['22', TEXT, false],
      );
      S.broken = { repairs_create: 'INTERNAL' };
      await press();
      eq('LR29', 'прочая ошибка', notice(), 'Не удалось создать заявку. Повторите попытку.');

      await type(CART);
      eq('LR29', 'другой тип: плашки нет', notice(), null);
      await choose(1);
      S.broken = { requests_create: 'NETWORK_ERROR' };
      H.posts = [];
      await press();
      await until(() => notice() !== null);
      eq(
        'LR29',
        'обрыв картриджа',
        notice(),
        'Не удалось отправить: нет связи с сервером. Повторите попытку.',
      );
      const auto = H.posts.length;
      ok('LR29', auto > 1, 'картридж не повторён сам');
      S.broken = {};
      await press();
      await until(() => win() === null);
      const ids = new Set(H.posts.map(([, d]) => d.clientRequestId));
      eq('LR29', 'повтор с тем же id', [H.posts.length, ids.size], [auto + 1, 1]);
      ok('LR29', !ids.has(undefined), 'повтор без id');
    } finally {
      globalThis.setTimeout = real;
    }
  });

  await guard('LR30', async () => {
    await openForm('Ремонт');
    const HINT = 'По этому устройству уже есть заявка на ремонт.';
    const state = () => [says(HINT), callouts(), app.labels().includes('Присоединиться к заявке')];
    await choose('22');
    eq('LR30', 'свободное устройство', state(), [false, [], false]);
    await choose('21');
    eq('LR30', 'уже в ремонте', state(), [true, ['warning'], true]);
    await write(` ${TEXT} `);
    await press();
    eq(
      'LR30',
      'присоединились',
      [H.posts, requestsNav.requestId, toasts(), win()],
      [
        [['repairs_create', { deviceId: 21, description: TEXT }]],
        21,
        ['Вы присоединились к заявке на ремонт'],
        null,
      ],
    );
  });

  await guard('LR31', async () => {
    await openForm();
    await choose(1);
    await write(TEXT);
    S.broken = { requests_create: 'FORBIDDEN' };
    H.calls = [];
    await press();
    eq(
      'LR31',
      'недоступен',
      [list().error, list().value, text().value, S.focused, notice(), toasts()],
      [
        'Этот принтер недоступен: он не связан с вашей группой. Выберите другой.',
        null,
        TEXT,
        'printer',
        null,
        [],
      ],
    );
    ok('LR31', H.calls.includes('request_printer_options'), 'список принтеров не перечитан');
    S.broken = {};
    await choose(2);
    await press();
    eq(
      'LR31',
      'другой принтер',
      [H.posts.at(-1)[1].printerDeviceId, requestsNav.requestId],
      [2, 500],
    );
  });

  await guard('LR32', async () => {
    const rows = [request(7, { request: { status: 'completed' } }), request(8)];
    serve(rows);
    await reload('closed');
    search.searchRequests('тонер');
    await openForm(FREE);
    await write(TEXT);
    await choose(4);
    // События о новой заявке не было: список перечитывает сам экран.
    rows.push(request(500));
    await press();
    await until(() => ids().includes(500));
    const card = () => [requestsNav.requestId, currentCard(), requestsFeed.group];
    const currentCard = () => requestCard.request?.id ?? null;
    eq('LR32', 'открыта', card(), [500, 500, 'active']);
    eq('LR32', 'список и поиск', [ids(), search.requestSearch.query], [[500, 8], '']);
    eq('LR32', 'тело', [H.posts[0][1].categoryId, H.posts[0][1].description], [4, TEXT]);
    ok('LR32', doc.activeElement === cardTab('info'), 'фокус не на вкладке карточки');

    // Фильтр «Все» не меняется; заявка уже открыта на «Чате» - фокус в поле ввода.
    await pick('all');
    await openCard(21, {}, { tab: 'chat' });
    S.field = askFocus('поле чата');
    rows.push(request(21));
    await openForm('Ремонт');
    await choose('21');
    await write(TEXT);
    await press();
    await until(() => ids().includes(21));
    eq(
      'LR32',
      'на «Чате»',
      [S.focused, requestsFeed.group, ids().includes(21)],
      ['поле чата', 'all', true],
    );

    // Ушли на «Чат»: окно ждёт, поданная заявка экран не отнимает.
    setTab('info');
    await openForm(FREE);
    await write(TEXT);
    nav.showTab('chat');
    await ui.settle();
    eq('LR32', 'на «Чате» окна не видно', win(), false);
    nav.showTab('requests');
    await ui.settle();
    eq('LR32', 'вернулись', [win(), text().value], [true, TEXT]);
    const release = holdPost();
    await press();
    nav.showTab('chat');
    await release();
    eq(
      'LR32',
      'подана с «Чата»',
      [selected(), requestsNav.requestId, toasts(), win()],
      [['chat'], 500, ['Заявка отправлена'], null],
    );

    await openForm(FREE);
    await write(TEXT);
    await setState(connected(2));
    eq('LR32', 'форма прежнего пользователя', win(), null);
  });

  await guard('LR33', async () => {
    await openForm(FREE);
    await write(TEXT);
    S.focused = null;
    await setState({ kind: 'offline', server: 's' });
    eq(
      'LR33',
      'без связи',
      [main().disabled, notice(), callouts(), text().value, S.focused],
      [
        true,
        'Нет связи с сервером. Введённое сохранится, пока окно открыто.',
        ['warning'],
        TEXT,
        'окно',
      ],
    );
    await key({ ctrlKey: true });
    eq('LR33', 'Ctrl+Enter', H.posts, []);
    await setState(connected(1));
    eq('LR33', 'связь вернулась', [main().disabled, notice(), text().value], [false, null, TEXT]);
    await press();
    eq('LR33', 'ушла', [H.posts[0][1].description, win()], [TEXT, null]);
  });

  // --- Отмена и заглушение (LR34-LR38) ---
  const CANCEL = 'Отменить заявку';
  const confirmBox = () => ui.seen('LkConfirm').find((p) => p.title === 'Отменить заявку?') ?? null;
  const cancelButton = () => tag('button').find((n) => squash(n) === CANCEL);
  const acts = () => H.acts.splice(0);
  /** Открывает свою заявку с нужным состоянием ремонта; null - состояние не загрузилось. */
  const openOwn = async (more = {}, repair = {}) => {
    S.broken = repair === null ? { repairs_get_state: 'INTERNAL' } : {};
    S.repair = (requestId) => ({ requestId, moved: false, visits: [], ...repair });
    H.calls = [];
    await openCard(7, { requestedByUserId: 1, ...more });
    if ((more.requestType ?? 'repair') === 'repair') {
      const came = () =>
        repair === null ? H.calls.includes('repairs_get_state') : requestCard.repair !== null;
      if (!(await until(came))) throw new Error('состояние ремонта не запрошено');
    }
    await ui.settle();
    S.broken = {};
  };
  const askCancel = async () => {
    doc.activeElement = cancelButton();
    await app.click(CANCEL);
  };

  await guard('LR34', async () => {
    const CART = { requestType: 'cartridge_replace' };
    const FORM = { requestType: 'free_form' };
    const work = { status: 'in_progress' };
    const other = { requestedByUserId: 2 };
    const visit = { id: 1, seq: 1, actNumber: '1', sentAtUtc: 0, returnedAtUtc: 1, scanCount: 0 };
    for (const [name, who, more, repair, want] of [
      ['картридж, автор', 'employee', CART, {}, true],
      ['свободная форма, Менеджер-автор', 'manager', FORM, {}, true],
      ['картридж, Администратор-автор', 'admin', CART, {}, true],
      ['картридж, участник', 'employee', { ...CART, ...other }, {}, false],
      ['чужая у Менеджера', 'manager', { ...FORM, ...other }, {}, false],
      ['чужая у Администратора', 'admin', { ...CART, ...other }, {}, false],
      ['чужой ремонт в работе у Администратора', 'admin', { ...work, ...other }, {}, false],
      ['картридж в работе', 'employee', { ...CART, ...work }, {}, false],
      ['свободная форма в работе', 'employee', { ...FORM, ...work }, {}, false],
      ['картридж выполнен', 'employee', { ...CART, status: 'completed' }, {}, false],
      ['свободная форма отклонена', 'employee', { ...FORM, status: 'rejected' }, {}, false],
      ['картридж отменён', 'employee', { ...CART, status: 'cancelled' }, {}, false],
      ['ремонт создан', 'employee', {}, {}, true],
      ['ремонт создан, состояние не загружено', 'employee', {}, null, true],
      ['ремонт в работе', 'employee', work, {}, true],
      ['ремонт в работе, Менеджер-автор', 'manager', work, {}, true],
      ['ремонт в работе, участник', 'employee', { ...work, ...other }, {}, false],
      ['ремонт в работе, перемещали', 'employee', work, { moved: true }, false],
      ['ремонт в работе, был заход', 'employee', work, { visits: [visit] }, false],
      ['ремонт в работе, состояние не загружено', 'employee', work, null, false],
      ['в сервисе', 'employee', { status: 'in_repair' }, {}, false],
      ['ремонт выполнен', 'employee', { status: 'completed' }, {}, false],
      ['ремонт отклонён', 'employee', { status: 'rejected' }, {}, false],
      ['ремонт отменён', 'employee', { status: 'cancelled' }, {}, false],
    ]) {
      if (requestsFeed.role !== who) await role(who);
      await openOwn(more, repair);
      eq('LR34', name, cancelButton() !== undefined, want);
    }
    const { canCancelRequest } = await import(pkgUrl('requests', 'cancelPolicy.ts'));
    const own = { id: 7, requestType: 'repair', status: 'in_progress', requestedByUserId: 1 };
    const state = (requestId) => ({ requestId, moved: false, visits: [] });
    for (const [name, request, repairState, userId, want] of [
      ['сверка', own, state(7), 1, true],
      ['состояние прежней заявки', own, state(8), 1, false],
      ['не вошёл', { ...own, status: 'open' }, state(7), null, false],
      ['Регистрация AD', { ...own, status: 'open', requestType: 'ad_register' }, null, 1, false],
    ])
      eq('LR34', name, canCancelRequest({ request, repairState, userId }), want);

    await role('manager');
    await openOwn(CART);
    const seen = () => ui.seen('LkButton').find((p) => 'title' in p);
    ok(
      'LR34',
      cardText().includes(`${HANDLING} ${CANCEL}`) || cardText().includes(HANDLING + CANCEL),
      'кнопка не под плашкой',
    );
    eq(
      'LR34',
      'вид',
      [seen().variant ?? 'secondary', seen().disabled, seen().title ?? null],
      ['secondary', false, null],
    );
    await askCancel();
    const { title, text, confirmLabel, cancelLabel, danger, open } = confirmBox();
    eq(
      'LR34',
      'подтверждение',
      [title, text, confirmLabel, cancelLabel, danger, open],
      [
        'Отменить заявку?',
        'Заявка будет отменена. Чтобы продолжить работу с этим запросом, потребуется создать новую заявку.',
        CANCEL,
        'Не отменять',
        true,
        true,
      ],
    );
    nav.showTab('chat');
    await ui.settle();
    eq('LR34', 'окно поверх «Чата»', confirmBox().open, false);
    nav.showTab('requests');
    await ui.settle();
    eq('LR34', 'вернулись', confirmBox().open, true);
    confirmBox().oncancel();
    await ui.settle();
    eq('LR34', '«Не отменять»', [confirmBox(), acts()], [null, []]);
    await setState({ kind: 'offline', server: 's' });
    eq('LR34', 'без связи', [seen().disabled, seen().title], [true, 'Нет связи с сервером']);
    await setState(connected(1));
  });

  await guard('LR35', async () => {
    let release;
    for (const [name, more, want] of [
      [
        'картридж',
        { requestType: 'cartridge_replace' },
        ['requests_cancel', { id: 7, version: 3 }],
      ],
      ['свободная форма', { requestType: 'free_form' }, ['requests_cancel', { id: 7, version: 3 }]],
      [
        'ремонт',
        { status: 'in_progress' },
        ['repairs_cancel_by_author', { dto: { requestId: 7, version: 3 } }],
      ],
    ]) {
      chatToasts.items = [];
      await openOwn({ ...more, version: 3 });
      await askCancel();
      // Пока окно открыто, заявку изменили: уйти должна та версия, которую видели.
      S.card = (id) => dto(id, { requestedByUserId: 1, ...more, version: 4 });
      await send({ type: 'request_status_changed', requestId: 7, newStatus: 'open' });
      await until(() => requestCard.request.version === 4);
      // Итог виден из ответа, а чтение, начатое до отмены, его не затирает.
      S.hold = { names: ['requests_get'], wait: new Promise((done) => (release = done)) };
      for (const h of [...H.resync]) h();
      await confirmBox().onconfirm();
      await ui.settle();
      eq('LR35', name, acts(), [want]);
      eq(
        'LR35',
        `${name}: после отмены`,
        [requestsNav.requestId, field('Статус'), cancelButton(), confirmBox(), toasts()],
        [7, 'Отменена', undefined, null, ['Заявка отменена']],
      );
      ok('LR35', doc.activeElement === cardTab('info'), `${name}: фокус потерян`);
      S.hold = null;
      release();
      await ui.settle();
      eq('LR35', `${name}: прежнее чтение дошло позже`, field('Статус'), 'Отменена');
    }

    // Ответ пришёл, когда открыта другая заявка или вошёл другой пользователь.
    const slow = async () => {
      chatToasts.items = [];
      await openOwn({ requestType: 'free_form', version: 3 });
      await askCancel();
      S.hold = { names: ['requests_cancel'], wait: new Promise((done) => (release = done)) };
      const done = confirmBox().onconfirm();
      await until(() => H.acts.length === 1);
      S.hold = null;
      H.acts = [];
      return async () => {
        release();
        await done;
        await ui.settle();
      };
    };
    let finish = await slow();
    S.card = (id) => dto(id);
    nav.openRequest(8);
    await until(() => requestCard.request?.id === 8);
    await finish();
    eq(
      'LR35',
      'открыта другая',
      [requestCard.request.id, field('Статус'), toasts()],
      [8, 'Создана', ['Заявка отменена']],
    );
    finish = await slow();
    await setState(connected(2));
    chatToasts.items = [];
    await finish();
    eq('LR35', 'вошёл другой', [requestCard.id, toasts()], [null, []]);
  });

  await guard('LR36', async () => {
    const CHANGED = 'Заявка уже изменилась. Проверьте её состояние и повторите.';
    const FAILED = 'Не удалось отменить заявку. Повторите попытку.';
    for (const [code, text] of [
      ['OPTIMISTIC_LOCK_MISMATCH', CHANGED],
      ['CONFLICT', CHANGED],
      ['VALIDATION', CHANGED],
      ['INTERNAL', FAILED],
      ['NETWORK_ERROR', FAILED],
    ]) {
      chatToasts.items = [];
      const changed = text === CHANGED;
      const more = { requestType: 'cartridge_replace', requestedByUserId: 1 };
      await openOwn({ ...more, version: 3 });
      await askCancel();
      S.card = (id) => dto(id, { ...more, version: 4, status: changed ? 'in_progress' : 'open' });
      S.broken = { requests_cancel: code };
      H.calls = [];
      await confirmBox().onconfirm();
      await ui.settle();
      eq(
        'LR36',
        code,
        [
          toasts(),
          confirmBox(),
          H.calls.filter((c) => c === 'requests_get').length,
          field('Статус'),
          cancelButton() !== undefined,
          doc.activeElement === (changed ? cardTab('info') : cancelButton()),
        ],
        [[text], null, 1, changed ? 'В работе' : 'Создана', !changed, true],
      );
      // Повтор уходит уже с новой версией.
      if (!changed) {
        S.broken = {};
        acts();
        await askCancel();
        await confirmBox().onconfirm();
        eq('LR36', `${code}: повтор`, acts(), [['requests_cancel', { id: 7, version: 4 }]]);
      }
      acts();
    }
    // Устройство увезли, пока окно было открыто: кнопка исчезает вместе с состоянием ремонта.
    chatToasts.items = [];
    await openOwn({ status: 'in_progress', version: 3 });
    await askCancel();
    S.repair = (requestId) => ({ requestId, moved: true, visits: [] });
    S.broken = { repairs_cancel_by_author: 'VALIDATION' };
    await confirmBox().onconfirm();
    await ui.settle();
    eq(
      'LR36',
      'ремонт',
      [toasts(), cancelButton(), doc.activeElement === cardTab('info')],
      [[CHANGED], undefined, true],
    );
  });

  const MUTE_ON = 'Отключить оповещения по этой заявке';
  const MUTE_OFF = 'Включить оповещения по этой заявке';
  const bell = () => tag('button').find((n) => n.getAttribute('aria-pressed') !== null);
  const LOUD = [
    'false',
    MUTE_ON,
    MUTE_ON,
    'bell',
    [
      ['bdg', '@'],
      ['cnt', '2'],
    ],
    'pill',
  ];
  const QUIET = [
    'true',
    MUTE_OFF,
    `${MUTE_OFF}. Упоминания и ответы вам приходят всегда`,
    'bell-off',
    [
      ['bdg', '@'],
      ['cnt mute', '2'],
    ],
    'pill mute',
  ];
  /** Кнопка, строка списка и счётчик вкладки. */
  const muteView = () => [
    ...['aria-pressed', 'aria-label', 'title'].map((a) => bell().getAttribute(a)),
    ui.seen('Icon').find((p) => p.size === 18 && /^bell/.test(p.name))?.name,
    nodes(option(7))
      .find((n) => n.className === 'badges')
      .childNodes.filter((n) => n.nodeType === 1)
      .map((n) => [n.className, squash(n)]),
    tag('span', cardTab('chat'))[0]?.className,
  ];
  const openMuted = async () => {
    serve([request(7, { unread: 2, mentions: 1 })]);
    S.unread = [{ ...unreadRow(7, 2), mentions: 1 }];
    for (const h of [...H.resync]) h();
    await until(() => unreadStore.byRequest[7] !== undefined);
    await reload();
    await openCard(7);
  };

  await guard('LR37', async () => {
    let release;
    await openMuted();
    eq('LR37', 'до нажатия', muteView(), LOUD);
    const hold = () =>
      (S.hold = { names: ['request_chat_mute'], wait: new Promise((done) => (release = done)) });
    const free = async () => {
      S.hold = null;
      release();
      await ui.settle();
    };
    hold();
    await fire(bell(), 'click');
    eq('LR37', 'сразу', muteView(), QUIET);
    await free();
    eq(
      'LR37',
      'принято',
      [muteView(), acts()],
      [QUIET, [['request_chat_mute', { requestId: 7, muted: true }]]],
    );
    chatToasts.items = [];
    S.broken = { request_chat_mute: 'INTERNAL' };
    hold();
    await fire(bell(), 'click');
    eq('LR37', 'снято сразу', muteView(), LOUD);
    await free();
    eq('LR37', 'откат', [muteView(), toasts()], [QUIET, ['Не удалось изменить оповещения']]);
    S.broken = {};
    await setState({ kind: 'offline', server: 's' });
    eq(
      'LR37',
      'без связи',
      [bell().disabled, bell().getAttribute('title')],
      [true, 'Нет связи с сервером'],
    );
    await setState(connected(1));
    eq('LR37', 'связь вернулась', bell().disabled, false);
    await openCard(7, { status: 'completed' });
    ok('LR37', bell() !== undefined, 'у закрытой заявки кнопки нет');

    S.chat = () => ({ state: 'not_migrated', conversation: null });
    await openCard(8, {}, { tab: 'chat' });
    await until(() => thread.requestThread.phase === 'not_migrated');
    await ui.settle();
    eq('LR37', 'переписка не перенесена', bell(), undefined);
    S.chat = null;
    setTab('info');
    S.migrated = false;
    for (const h of [...H.resync]) h();
    await until(() => !unreadStore.migrated);
    await openCard(7);
    eq('LR37', 'не перенесена, чат не открывали', bell(), undefined);
  });

  await guard('LR38', async () => {
    await openMuted();
    for (const [name, ids, want] of [
      ['заглушили', [7], QUIET],
      ['включили', [], LOUD],
    ]) {
      S.muted = ids;
      await send({ type: 'request_chat_state', requestId: 7, scope: 'mute', userId: 1 });
      await until(() => (unreadStore.mutedIds[7] === true) === ids.includes(7));
      await ui.settle();
      eq('LR38', name, muteView(), want);
    }
    eq('LR38', 'сам Link ничего не менял', acts(), []);
  });

  // --- Поиск (LR39-LR44) ---
  const { requestSearch } = search;
  const found = () => inPanel('found') ?? null;
  const foundText = () => (found() ? squash(found()) : null);
  const foundRows = () => nodes(found() ?? doc.createTextNode('')).filter(isOption);
  const foundIds = () => foundRows().map((n) => Number(n.getAttribute('data-request')));
  const messageHits = () => nodes(found()).filter((n) => n.attrs?.has('data-message'));
  const marks = (el) => tag('mark', el).map((n) => n.textContent);
  const box = () => tag('input', panel('requests'))[0];
  const searched = () => !requestSearch.requests.loading && !requestSearch.messages.loading;
  /** Ввод без ожидания ответа. */
  const typeIn = async (q) => {
    box().value = q;
    // Саму паузу ввода держит check-request-search-store; здесь она только удлиняла бы прогон.
    const real = globalThis.setTimeout;
    globalThis.setTimeout = (f, ms, ...rest) =>
      real(f, ms === search.REQUEST_SEARCH_DEBOUNCE_MS ? 0 : ms, ...rest);
    const typed = fire(box(), 'input');
    globalThis.setTimeout = real;
    await typed;
  };
  const find = async (q) => {
    await typeIn(q);
    if (!(await until(searched))) throw new Error(`поиск «${q}» не ответил`);
    await ui.settle();
  };
  const NOTHING = 'Ничего не найдено Проверьте написание или поищите другое слово.';
  const FAILED = (where) => `Не удалось выполнить поиск по ${where}. Повторить`;
  const found1 = (id, field, snippet, match, more = {}) => ({
    row: request(id, more),
    field,
    snippet,
    matchStart: Array.from(snippet.slice(0, snippet.indexOf(match))).length,
    matchLen: Array.from(match).length,
  });
  const said = (messageId, more = {}) => ({
    messageId,
    requestId: 7,
    requestType: 'repair',
    seq: messageId * 10,
    authorName: 'Петров П.П.',
    createdAtUtc: NOW,
    snippet: `слово-${messageId}`,
    matchStart: 0,
    matchLen: 5,
    ...more,
  });
  const hitsPage = (items, nextCursor = null) => ({ items, nextCursor });
  const textPage = (items, hasMore = false) => ({ items, hasMore });

  await guard('LR39', async () => {
    nav.showTab('requests');
    serve([request(1)]);
    await reload('active');
    const asked = [];
    const ask = (name, answer) => (params) => {
      asked.push([name, params.query, params.cursor?.id ?? params.beforeId ?? null]);
      return answer(params);
    };
    const NEXT = { activityAtUtc: 1, id: 8 };
    S.find = ask('заявки', ({ cursor }) =>
      cursor
        ? hitsPage([found1(9, 'subject', 'Ноутбук 9', 'Ноут')])
        : hitsPage(
            [7, 8].map((id) => found1(id, 'subject', `Ноутбук ${id}`, 'Ноут')),
            NEXT,
          ),
    );
    S.findText = ask('сообщения', ({ beforeId }) =>
      beforeId ? textPage([said(2)]) : textPage([said(4), said(3)], true),
    );
    eq(
      'LR39',
      'поле',
      [box().getAttribute('aria-label'), String(box().getAttribute('maxlength'))],
      ['Поиск по заявкам', '200'],
    );
    await find('н');
    eq('LR39', 'один знак', asked, [['заявки', 'н', null]]);
    ok('LR39', !foundText().includes('Сообщения'), `«Сообщения» с одного знака: ${foundText()}`);
    eq('LR39', 'фильтр и список', [inPanel('filter').hidden, inPanel('body').hidden], [true, true]);
    await find('но');
    const text = foundText();
    const at = ['Заявки', '№7', '№8', 'Сообщения', 'слово-4', 'слово-3'].map((t) =>
      text.indexOf(t),
    );
    ok(
      'LR39',
      at.every((x, i) => x > (at[i - 1] ?? -1)),
      `порядок секций: ${text}`,
    );
    eq('LR39', 'строки', foundIds(), [7, 8]);

    asked.length = 0;
    await app.click('Показать ещё', 1);
    await until(() => messageHits().length === 3);
    eq('LR39', 'ещё сообщения', [asked, foundIds()], [[['сообщения', 'но', 3]], [7, 8]]);
    ok('LR39', doc.activeElement === messageHits()[1], 'фокус не на последнем прежнем сообщении');
    await app.click('Показать ещё');
    await until(() => foundRows().length === 3);
    eq(
      'LR39',
      'ещё заявки',
      [asked.at(-1), foundIds()],
      [
        ['заявки', 'но', 8],
        [7, 8, 9],
      ],
    );
    ok('LR39', doc.activeElement === foundRows()[1], 'фокус не на последней прежней заявке');
    ok('LR39', !foundText().includes('Показать ещё'), 'кнопка осталась в конце выдачи');

    let release;
    S.hold = {
      names: ['requests_search', 'request_chat_search'],
      wait: new Promise((done) => (release = done)),
    };
    S.find = () => hitsPage([]);
    S.findText = () => textPage([]);
    await typeIn('нов');
    eq('LR39', 'до ответа', [foundIds(), spinners().includes('Поиск')], [[7, 8, 9], true]);
    ok('LR39', !foundText().includes('Ничего'), 'сказано до ответа');
    release();
    await until(searched);
    S.hold = null;
    await ui.settle();
    eq('LR39', 'пусто', [foundText(), spinners().includes('Поиск')], [NOTHING, false]);

    const PART =
      'Просмотрена только часть истории. Введите три знака и больше — поиск будет полным.';
    S.findText = () => textPage([], true);
    await find('ъщ');
    eq('LR39', 'часть', foundText(), `В недавних сообщениях заявок совпадений нет ${PART}`);
    S.findText = ({ beforeId }) => textPage(beforeId ? [] : [said(4)], true);
    await find('ъщё');
    await app.click('Показать ещё');
    await until(() => requestSearch.messages.partial);
    await ui.settle();
    ok(
      'LR39',
      foundText().endsWith(`Более старые сообщения заявок не просмотрены ${PART}`),
      `тупик: ${foundText()}`,
    );

    // Без связи находок не видно; сорвавшийся запрос после неё уходит сам.
    S.broken = { requests_search: 'OFFLINE', request_chat_search: 'OFFLINE' };
    await setState({ kind: 'offline', server: 's' });
    await find('ноут');
    eq('LR39', 'нет связи', foundText(), 'Поиск недоступен без связи с сервером.');
    S.broken = {};
    S.find = () => hitsPage([found1(7, 'subject', 'Ноутбук 7', 'Ноут')]);
    await setState(connected(1));
    await until(() => foundRows().length === 1);
    eq('LR39', 'связь вернулась', foundIds(), [7]);
  });

  await guard('LR40', async () => {
    nav.showTab('requests');
    const last = {
      kind: 'message',
      authorUserId: 2,
      authorName: 'Петров П.П.',
      atUtc: NOW,
      bodyText: 'Последнее',
      deleted: false,
      files: [],
      event: null,
    };
    const view = async (item) => {
      S.find = () => hitsPage([item]);
      await find(`запрос ${(view.n = (view.n ?? 0) + 1)}`);
      const el = foundRows()[0];
      const at = (cls) => squash(nodes(el).find((n) => n.className === cls));
      return [at('head'), at('prev'), at('foot'), marks(el)];
    };
    const HEAD = 'Ремонт · Ноутбук 7';
    const FOOT = '№7 · Создана';
    const LAST = 'Петров П.П.: Последнее';
    for (const [field, word] of [
      ['description', 'Описание'],
      ['author', 'Автор'],
      ['inventory', 'Инв. №'],
      ['category', 'Категория'],
      ['resolution', 'Итог'],
    ]) {
      const line = `${word}: …😀 до <b>жир</b> после`;
      eq('LR40', field, await view(found1(7, field, '…😀 до <b>жир</b> после', 'жир', { last })), [
        HEAD,
        line,
        FOOT,
        ['жир'],
      ]);
      ok(
        'LR40',
        foundRows()[0].getAttribute('aria-label').endsWith(line),
        `${field}: в подписи строки не сказано, где совпало`,
      );
    }
    eq('LR40', 'предмет', await view(found1(7, 'subject', 'Ноутбук 7', 'утб', { last })), [
      HEAD,
      LAST,
      FOOT,
      ['утб'],
    ]);
    eq('LR40', 'номер', await view(found1(7, 'number', '7', '7', { last })), [
      HEAD,
      LAST,
      FOOT,
      ['7'],
    ]);
    const free = { requestType: 'free_form', printerName: null, description: 'Нужен монитор <i>' };
    eq(
      'LR40',
      'описание видно в предмете',
      await view(found1(7, 'description', free.description, 'монитор', { last, request: free })),
      ['Свободная форма · Нужен монитор <i>', LAST, FOOT, ['монитор']],
    );
    const long = { ...free, description: 'Не открывается общая папка' };
    eq(
      'LR40',
      'описание обрезано',
      await view(found1(7, 'description', '…общая папка', 'общая', { last, request: long })),
      ['Свободная форма · Не открывается общая папка', 'Описание: …общая папка', FOOT, ['общая']],
    );
    // «Принтер не указан» - не предмет заявки, а подпись о его отсутствии.
    const cart = {
      requestType: 'cartridge_replace',
      printerName: null,
      description: 'Принтер бледный',
    };
    eq(
      'LR40',
      'картридж без принтера',
      await view(found1(7, 'description', cart.description, 'Принтер', { last, request: cart })),
      ['Замена картриджа · Принтер не указан', 'Описание: Принтер бледный', FOOT, ['Принтер']],
    );

    S.find = () => hitsPage([]);
    S.findText = () =>
      textPage([
        said(5, { snippet: '😀 до <b>жир</b>', matchStart: 8, matchLen: 3 }),
        said(4, { requestId: 23, requestType: 'cartridge_replace', authorName: null }),
        said(3, { createdAtUtc: NOW - 86400 }),
      ]);
    await find('жир');
    const texts = messageHits().map(squash);
    ok(
      'LR40',
      /^Заявка №7 · Ремонт \d\d:\d\d Петров П\.П\. 😀 до <b>жир<\/b>$/.test(texts[0]),
      `сообщение: ${texts[0]}`,
    );
    ok(
      'LR40',
      /^Заявка №23 · Замена картриджа \d\d:\d\d слово-4$/.test(texts[1]),
      `без автора: ${texts[1]}`,
    );
    ok('LR40', / вчера, \d\d:\d\d /.test(texts[2]), `вчерашнее: ${texts[2]}`);
    eq('LR40', 'подсветка сообщений', marks(found()), ['жир', 'слово', 'слово']);
    for (const f of ['RequestSearch', 'RequestRow'])
      ok(
        'LR40',
        !/\{@html/.test(files.find(([p]) => p.endsWith(`/${f}.svelte`))[1]),
        `{@html} в ${f}`,
      );
  });

  await guard('LR41', async () => {
    nav.showTab('requests');
    S.find = () => hitsPage([found1(7, 'subject', 'Ноутбук 7', 'Ноут')]);
    S.findText = () => textPage([said(4)]);
    for (const [name, where, other] of [
      ['requests_search', 'заявкам', 'слово-4'],
      ['request_chat_search', 'сообщениям', '№7'],
    ]) {
      S.broken = { [name]: 'INTERNAL' };
      await find(`ноут ${where}`);
      const text = foundText();
      ok('LR41', text.includes(FAILED(where)) && text.includes(other), `сбой ${name}: ${text}`);
      eq('LR41', `ошибок при сбое ${name}`, text.split('Не удалось').length, 2);
      S.broken = {};
      H.calls = [];
      await app.click('Повторить');
      await until(searched);
      await ui.settle();
      ok('LR41', !foundText().includes('Не удалось'), `повтор: ${foundText()}`);
      eq(
        'LR41',
        `повтор ${name}`,
        H.calls.filter((c) => /search$/.test(c)),
        [name],
      );
    }
    S.find = () => hitsPage([]);
    S.broken = { request_chat_search: 'INTERNAL' };
    await find('пусто');
    eq('LR41', 'сбой и пусто', foundText(), FAILED('сообщениям'));
    ok('LR41', doc.activeElement !== null, 'фокус');
    await app.click('Повторить');
    ok('LR41', doc.activeElement === found(), 'после «Повторить» фокус потерян');
  });

  await guard('LR42', async () => {
    nav.showTab('requests');
    S.card = (id) => dto(id);
    S.find = () => hitsPage([7, 8].map((id) => found1(id, 'description', 'слово дела', 'слово')));
    S.findText = () => textPage([said(4), said(3, { requestId: 8 })]);
    await find('слово');
    const place = () => [requestsNav.requestId, tabStore.active, requestsNav.jump?.seq ?? null];
    const kept = () => [box().value, foundIds()];
    // Чат ждёт ответа: переход к сообщению виден, пока его не исполнили.
    let release;
    S.hold = { names: ['request_chat_open'], wait: new Promise((done) => (release = done)) };
    setTab('chat');
    for (const name of ['заявка', 'заявка ещё раз']) {
      await fire(foundRows()[1], 'click');
      eq(
        'LR42',
        name,
        [place(), kept()],
        [
          [8, 'info', null],
          ['слово', [7, 8]],
        ],
      );
    }
    eq(
      'LR42',
      'выбрана',
      foundRows().map((n) => n.getAttribute('aria-selected')),
      ['false', 'true'],
    );
    await fire(messageHits()[0], 'click');
    eq(
      'LR42',
      'сообщение',
      [place(), kept()],
      [
        [7, 'chat', 40],
        ['слово', [7, 8]],
      ],
    );
    const { n } = requestsNav.jump;
    await fire(messageHits()[0], 'click');
    ok('LR42', requestsNav.jump.n !== n, 'повторный щелчок по сообщению незаметен');
    nav.showTab('chat');
    await ui.settle();
    nav.showTab('requests');
    await ui.settle();
    eq('LR42', 'после «Чата»', kept(), ['слово', [7, 8]]);
    release();
    S.hold = null;

    box().focus();
    const down = await fire(box(), 'keydown', { key: 'ArrowDown' });
    ok('LR42', down.defaultPrevented && doc.activeElement === foundRows()[0], '↓ из поля');
    for (const [key, want] of [
      ['ArrowDown', () => foundRows()[1]],
      ['ArrowDown', () => messageHits()[0]],
      ['End', () => messageHits()[1]],
      ['ArrowDown', () => messageHits()[1]],
      ['ArrowUp', () => messageHits()[0]],
      ['Home', () => foundRows()[0]],
      ['ArrowUp', () => foundRows()[0]],
    ]) {
      const e = await fire(doc.activeElement, 'keydown', { key });
      ok('LR42', e.defaultPrevented && doc.activeElement === want(), `${key}: фокус не там`);
    }
    const stops = () => foundRows().map((r) => r.getAttribute('tabindex'));
    eq('LR42', 'остановка на выбранной', stops(), ['0', '-1']);
    await fire(foundRows()[1], 'focus');
    eq('LR42', 'остановка на строке с фокусом', stops(), ['-1', '0']);
  });

  await guard('LR43', async () => {
    const rows = Array.from({ length: 40 }, (_, i) => request(i + 1));
    serve(rows);
    S.layout = true;
    nav.showTab('requests');
    await reload('all');
    nav.openRequest(30, { tab: 'info' });
    const list = () => inPanel('body');
    const seen = () =>
      nodes(list())
        .filter(isOption)
        .map((n) => [Number(n.getAttribute('data-request')), n.offsetTop - list().scrollTop])
        .filter(([, top]) => top + PITCH - 1 > 0 && top < viewPx);
    list().scrollTop = 1000;
    await fire(list(), 'scroll');
    const before = seen();
    const chosen = () =>
      nodes(list())
        .filter((n) => isOption(n) && n.getAttribute('aria-selected') === 'true')
        .map((n) => Number(n.getAttribute('data-request')));
    let clock = NOW;
    for (const [name, clear] of [
      ['крестик', () => app.click('Очистить')],
      ['Esc в поле', () => fire(box(), 'keydown', { key: 'Escape' })],
      ['Esc в находках', () => fire(foundRows()[0], 'keydown', { key: 'Escape' })],
      ['стёрли текст', () => typeIn('')],
    ]) {
      await find('ноут');
      eq('LR43', `${name}: ищем`, [list().hidden, foundIds()], [true, [100]]);
      // За время поиска наверх поднялась невидимая строка.
      rows[1].activityAtUtc = ++clock;
      for (const h of H.ws) h({ type: 'request_chat_changed', requestId: 2 });
      await until(() => requestsFeed.items[0].activityAtUtc === clock);
      await ui.settle();
      doc.activeElement = doc.body;
      if (name === 'стёрли текст') box().focus();
      await clear();
      eq(
        'LR43',
        name,
        [found(), box().value, inPanel('filter').hidden, requestsFeed.group, chosen(), seen()],
        [null, '', false, 'all', [30], before],
      );
      ok('LR43', doc.activeElement === box(), `${name}: фокус не в поле`);
    }
    await find('ноут');
    search.clearRequestSearch();
    await ui.settle();
    eq('LR43', 'сняли поиск не из поля', [found(), box().value], [null, '']);
  });

  await guard('LR44', async () => {
    nav.showTab('requests');
    await find('ноут');
    eq('LR44', 'первый', foundIds(), [100]);
    await setState(connected(2));
    await loaded(2);
    nav.showTab('requests');
    await ui.settle();
    eq('LR44', 'второй', [box().value, found(), ids()], ['', null, [200]]);
    // Ответ первому в пути, а вошёл уже второй и ищет своё.
    await setState(connected(1));
    await loaded(1);
    let release;
    S.hold = { names: ['requests_search'], wait: new Promise((done) => (release = done)) };
    H.calls = [];
    await typeIn('ноут');
    await until(() => H.calls.includes('requests_search'));
    S.hold = null;
    await setState(connected(2));
    await loaded(2);
    release();
    await ui.settle();
    eq('LR44', 'поздний ответ', [found(), requestSearch.requests.items.length], [null, 0]);
    nav.showTab('requests');
    await find('ноут');
    eq('LR44', 'свой поиск', foundIds(), [200]);
  });

  await guard('LR45', async () => {
    S.unread = [unreadRow(7), unreadRow(8)];
    for (const h of H.resync) h();
    await until(() => H.tray.at(-1) === 2);
    eq('LR45', 'в трее две заявки', H.tray.at(-1), 2);
    const asked = requestsNav.focusAsked;
    const click = async (name, item, want) => {
      nav.showTab('chat');
      mod.openModeration();
      ui.one('NotifyToastHost').onOpen({ key: 'k', convId: 0, ...item });
      await ui.settle();
      const { requestId, jump } = requestsNav;
      const at = [requestId, tabStore.active, jump && (jump.seq ?? jump.auditId)];
      eq('LR45', name, [selected(), mod.moderation.open, ...at], [['requests'], false, ...want]);
    };
    const seq = { id: 7, tab: 'chat', seq: 3 };
    await click('сообщение', { kind: 'message', request: seq }, [7, 'chat', 3]);
    eq('LR45', 'фокус в карточке', requestsNav.focusAsked, asked + 1);
    await until(() => H.tray.at(-1) === 1);
    eq('LR45', 'открытый чат заявки не посчитан', H.tray.at(-1), 1);
    const event = { id: 8, tab: 'chat', auditId: 11 };
    await click('событие', { kind: 'request_event', request: event }, [8, 'chat', 11]);
    await click('новая', { kind: 'request_new', request: { id: 7, tab: 'info' } }, [
      7,
      'info',
      null,
    ]);
    const many = { messages: 0, conversations: 0, targetConvId: null, requests: 2 };
    await click('сводка', { kind: 'summary', summary: many }, [7, 'info', null]);

    // Настоящая карточка по сигналу сокета.
    const visible = () => ui.one('NotifyToastHost').view.visible.map((i) => i.request?.id);
    for (const h of H.ws)
      h({ type: 'new_request', requestId: 100, requestType: 'repair', requestedByUserId: 2 });
    await until(() => visible().length > 0);
    eq('LR45', 'новая заявка показана', visible(), [100]);
    await setState(connected(2));
    await loaded(2);
    await ui.settle();
    eq('LR45', 'следующему не досталась', visible(), []);
  });

  // --- «Настройки → Уведомления» (LR46-LR49) ---
  const openSettings = async () => {
    ui.one('AccountMenu').onsettings();
    await until(() => modal() !== undefined);
    await ui.settle();
  };
  const modal = () => ui.seen('LkModal').find((p) => p.title === 'Настройки' && p.open);
  const elems = (name, root) => nodes(root).filter((n) => n.localName === name);
  const sw = (n) => ({
    el: n,
    label: n.getAttribute('aria-label'),
    on: n.getAttribute('aria-checked') === 'true',
    off: n.disabled,
    hint: nodes(n.parentNode).find((x) => x.className === 'hint')?.textContent ?? null,
  });
  const switches = (root) =>
    nodes(root)
      .filter((n) => n.attrs?.get('role') === 'switch')
      .map(sw);
  /** Группы поводов: у них переключатели, у «Вида уведомлений» их нет. */
  const groups = () =>
    elems('fieldset')
      .map((f) => [elems('legend', f)[0]?.textContent, switches(f)])
      .filter(([, list]) => list.length > 0);
  const reasons = () => groups().flatMap(([, list]) => list);
  const common = (label) => switches().find((s) => s.label === label);
  const alertText = () =>
    nodes()
      .find((n) => n.className === 'alert')
      ?.textContent.trim() ?? null;
  const REACT = 'Когда кто-то реагирует на ваше сообщение.';
  const CHAT_ROWS = [
    ['Сообщения', null],
    ['Упоминания и ответы мне', 'Приходят, даже если уведомления беседы отключены.'],
    ['Реакции', REACT],
  ];
  const REQUEST_ROWS = [
    ['Сообщения в заявках', null],
    ['Упоминания и ответы мне', 'Приходят, даже если оповещения по заявке отключены.'],
    ['Реакции', REACT],
    ['Новые заявки', null],
    ['Смена статуса', 'В работе, выполнена, отклонена и другие — по вашим заявкам.'],
    ['Прочие события', 'Файлы, перемещения устройства, новые участники.'],
  ];
  /** Поля в порядке строк у персонала. */
  const FIELDS = [
    'notifChatMessages',
    'notifChatMentions',
    'notifChatReactions',
    'notifReqMessages',
    'notifReqMentions',
    'notifReqReactions',
    'notifReqNew',
    'notifReqStatus',
    'notifReqOther',
  ];

  await guard('LR46', async () => {
    await openSettings();
    const look = () => groups().map(([title, list]) => [title, list.map((s) => [s.label, s.hint])]);
    for (const role of ['admin', 'manager', 'employee', 'до ленты']) {
      requestsFeed.role = role === 'до ленты' ? 'employee' : role;
      requestsFeed.loaded = role !== 'до ленты';
      await ui.settle();
      const staff = role === 'admin' || role === 'manager';
      eq('LR46', role, look(), [
        ['Чат', CHAT_ROWS],
        ['Заявки', REQUEST_ROWS.filter(([label]) => staff || label !== 'Новые заявки')],
      ]);
      eq('LR46', `${role}: всё включено`, reasons().filter((s) => !s.on || s.off).length, 0);
    }
    // Порядок раздела: общие настройки, группы, пояснение последним.
    const text = elems('fieldset')[0].parentNode.textContent.replace(/\s+/g, ' ').trim();
    const marks = [
      'Показывать уведомления',
      'Вид уведомлений',
      'Сколько показывать',
      'Звук',
      'Набор звуков',
      'Прослушать сигнал упоминания',
      'Сообщения в заявках',
      'Прочие события',
    ].map((m) => text.indexOf(m));
    ok(
      'LR46',
      marks.every((at, i) => at > (marks[i - 1] ?? -1)),
      `порядок раздела: ${marks}`,
    );
    ok(
      'LR46',
      text.endsWith(
        'Отключить уведомления отдельной беседы можно в её меню (⋯ → «Отключить уведомления»), ' +
          'отдельной заявки — колокольчиком в её карточке.',
      ),
      `пояснение: ${text.slice(-160)}`,
    );
  });

  await guard('LR47', async () => {
    await openSettings();
    // Каждый повод: запись ровно одного поля, на экране меняется только его строка.
    for (const [i, field] of FIELDS.entries()) {
      for (const next of [false, true]) {
        H.prefs = [];
        await fire(reasons()[i].el, 'click');
        await until(() => H.prefs.length > 0);
        await ui.settle();
        eq('LR47', field, H.prefs, [{ [field]: next }]);
        eq(
          'LR47',
          `${field}: на экране`,
          reasons().map((s) => s.on),
          FIELDS.map((f) => (f === field ? next : true)),
        );
      }
    }
    // Значение с сервера ложится в свою строку.
    for (const field of FIELDS) {
      S.prefs = { [field]: false };
      for (const h of H.ws) h({ type: 'im_state_changed', scope: 'prefs' });
      const want = FIELDS.map((f) => f !== field);
      await until(() => JSON.stringify(reasons().map((s) => s.on)) === JSON.stringify(want));
      eq(
        'LR47',
        `${field} с сервера`,
        reasons().map((s) => s.on),
        want,
      );
    }
  });

  await guard('LR48', async () => {
    await openSettings();
    eq('LR48', 'строки ещё нет', alertText(), null);
    S.broken = { link_prefs_set: 'INTERNAL' };
    let release;
    S.hold = { names: ['link_prefs_set'], wait: new Promise((done) => (release = done)) };
    const status = () => reasons()[FIELDS.indexOf('notifReqStatus')];
    await fire(status().el, 'click');
    eq('LR48', 'сразу', [status().on, alertText()], [false, null]);
    release();
    await until(() => alertText() !== null);
    eq(
      'LR48',
      'отказ',
      [status().on, alertText()],
      [true, 'Не удалось сохранить настройку. Проверьте связь с сервером и повторите.'],
    );
    S.hold = null;
    S.broken = {};
    await fire(status().el, 'click');
    await until(() => alertText() === null);
    eq('LR48', 'повтор прошёл', [status().on, alertText()], [false, null]);
  });

  await guard('LR49', async () => {
    S.prefs = { notifReqOther: false, notifChatMessages: false };
    await openSettings();
    const want = FIELDS.map((f) => !(f in { notifReqOther: 1, notifChatMessages: 1 }));
    for (const h of H.ws) h({ type: 'im_state_changed', scope: 'prefs' });
    await until(() => !reasons()[0].on);
    const state = () => [reasons().map((s) => s.on), [...new Set(reasons().map((s) => s.off))]];
    eq('LR49', 'со связью', state(), [want, [false]]);
    H.prefs = [];
    await fire(common('Показывать уведомления').el, 'click');
    await until(() => !common('Показывать уведомления').on);
    await ui.settle();
    eq('LR49', 'общий снят', state(), [want, [true]]);
    eq('LR49', 'записан только общий', H.prefs, [{ notifEnabled: false }]);
    await fire(common('Показывать уведомления').el, 'click');
    await ui.settle();
    eq('LR49', 'общий возвращён', state(), [want, [false]]);
    await setState({ kind: 'offline', server: 's' });
    eq(
      'LR49',
      'нет связи',
      [...state(), common('Показывать уведомления').off],
      [want, [true], true],
    );
    ok('LR49', modal() !== undefined, 'обрыв закрыл окно');
    await setState(connected(1));
    await until(() => !reasons()[0].off);
    eq('LR49', 'связь вернулась', state(), [want, [false]]);
  });

  // --- Окна и фокус (LR50, LR51) ---
  const notified = async (id, name = 'info') => {
    ui.one('NotifyToastHost').onOpen({
      key: 'k',
      convId: 0,
      kind: 'message',
      request: { id, tab: name },
    });
    await ui.settle();
  };

  await guard('LR50', async () => {
    await openForm(FREE);
    await notified(8);
    eq('LR50', 'пустая закрыта', [win(), requestsNav.requestId], [null, 8]);
    ok('LR50', doc.activeElement === cardTab('info'), 'фокус не в карточке');

    await openForm(FREE);
    await write(TEXT);
    await notified(9);
    eq('LR50', 'заполненная убрана', [win(), requestsNav.requestId], [false, 9]);
    ok('LR50', doc.activeElement === cardTab('info'), 'фокус не в карточке под убранной формой');
    H.posts = [];
    await key({ ctrlKey: true });
    eq('LR50', 'убранная по клавишам не уходит', H.posts, []);
    await app.click(NEW);
    eq('LR50', 'введённое вернулось', [win(), text().value], [true, TEXT]);

    // Ушли на «Чат» и вернулись вкладкой: форма ждёт, как прежде.
    nav.showTab('chat');
    await ui.settle();
    nav.showTab('requests');
    await ui.settle();
    eq('LR50', 'вкладкой', [win(), text().value], [true, TEXT]);
    // С «Чата» по уведомлению о заявке: форма карточку не закрывает.
    nav.showTab('chat');
    await ui.settle();
    await notified(8);
    eq('LR50', 'с «Чата» к заявке', [win(), requestsNav.requestId], [false, 8]);

    // Заявка уходила, когда форму убрали: подана, но экран не отнят.
    await app.click(NEW);
    chatToasts.items = [];
    const release = holdPost();
    await press();
    await notified(9);
    await release();
    eq(
      'LR50',
      'подана убранной',
      [win(), requestsNav.requestId, toasts()],
      [null, 9, ['Заявка отправлена']],
    );
    // То же, но отправка не удалась: сказано сразу, введённое ждёт.
    await openForm(FREE);
    await write(TEXT);
    S.broken = { requests_create: 'INTERNAL' };
    const refuse = holdPost();
    await press();
    await notified(8);
    await refuse();
    const FAILED = 'Не удалось создать заявку. Повторите попытку.';
    eq('LR50', 'не подана убранной', [win(), toasts()], [false, [FAILED]]);
    S.broken = {};
    await app.click(NEW);
    eq('LR50', 'вернули', [text().value, notice(), main().loading], [TEXT, FAILED, false]);
    dialog().onClose();
    await ui.settle();
    await openForm(FREE);
    eq('LR50', 'следующая пустая', text().value, '');
    dialog().onClose();
    await ui.settle();

    // Поверх карточки открыто окно («Настройки»): фокус остаётся в нём.
    S.modal = true;
    const inside = (doc.activeElement = doc.createElement('button'));
    await notified(8);
    ok('LR50', doc.activeElement === inside, 'фокус ушёл под окно');
    // Карточка уведомления исчезла вместе с фокусом: он возвращается в окно.
    doc.activeElement = doc.body;
    await notified(9);
    ok('LR50', doc.activeElement === topWindow, 'фокус не вернулся в окно');
    S.modal = false;
  });

  await guard('LR51', async () => {
    const { mayTakeFocus } = await import(pkgUrl('kit', 'utils/focusGuard.ts'));
    const field = doc.createElement('div');
    const may = () => mayTakeFocus(field);
    eq('LR51', 'обычно поле берёт фокус', may(), true);
    for (const [name, el, k] of [
      ['раздел', () => tabEl(selected()[0]), 'ArrowRight'],
      ['вкладка карточки', () => cardTab(tabStore.active), 'ArrowRight'],
    ]) {
      if (name !== 'раздел') await openCard(7);
      el().focus();
      await fire(el(), 'keydown', { key: k });
      eq('LR51', `${name}: стрелкой`, [doc.activeElement === el(), may()], [true, false]);
      await fire(el(), 'blur');
      eq('LR51', `${name}: фокус ушёл`, may(), true);
    }
    // Щелчок мышью: поле ввода берёт фокус, как раньше.
    tabEl('chat').focus();
    await fire(tabEl('chat'), 'click');
    eq('LR51', 'щелчок', [selected(), may()], [['chat'], true]);
    S.modal = true;
    eq('LR51', 'под окном', may(), false);
    doc.querySelectorAll = () => [doc.createElement('div'), field];
    eq('LR51', 'поле в верхнем окне', may(), true);
    const src = (overrides[abs(EDITOR)] ?? []).reduce(
      (s, [from, to]) => s.replace(from, () => to),
      fs.readFileSync(abs(EDITOR), 'utf8'),
    );
    ok(
      'LR51',
      src.includes("if (!disabled && host && mayTakeFocus(host)) ed.commands.focus('end');"),
      'Editor берёт фокус без спроса',
    );
  });

  await guard('LR52', async () => {
    S.list = () => ({ items: [att(1)], ...OPEN });
    await openCard(7);
    await until(() => button('Открыть «файл1.pdf»') !== undefined);
    await fire(button('Открыть «файл1.pdf»'), 'click');
    const viewer = () => ui.seen('AttachmentViewer').some((p) => p.open);
    // Экраны прежних входов убраны, но их функции остались: смотрим последнюю.
    const shown = H.surfaces.filter((f) => f()).at(-1);
    eq('LR52', 'на «Заявках»', [viewer(), shown?.()], [true, true]);
    nav.showTab('chat');
    await ui.settle();
    eq('LR52', 'на «Чате»', [viewer(), shown?.()], [false, false]);
    nav.showTab('requests');
    await ui.settle();
    eq('LR52', 'вернулись', [viewer(), shown?.()], [true, true]);
    mod.openModeration();
    await ui.settle();
    eq('LR52', 'на «Модерации»', [viewer(), shown?.()], [false, false]);
    mod.leaveModeration();
    await ui.settle();
    ui.one('AttachmentViewer').onClose();
  });

  await guard('LR53', async () => {
    S.list = () => OPEN;
    await openCard(7);
    await filesReady();
    const carry = async (type, el, types = ['Files']) => {
      const dataTransfer = { types, ...clip([file('a.txt')]), dropEffect: 'copy' };
      const e = await fire(el, type, { dataTransfer });
      return [e.defaultPrevented, dataTransfer.dropEffect];
    };
    for (const type of ['dragover', 'drop'])
      for (const [name, el] of [
        ['описание', byId('request-panel')],
        ['список', panel('requests')],
        ['шапка', tabEl('chat')],
      ])
        eq('LR53', `${type}: ${name}`, await carry(type, el), [true, 'none']);
    eq('LR53', 'текст не трогаем', await carry('dragover', panel('requests'), ['text/plain']), [
      false,
      'copy',
    ]);
    eq('LR53', 'на «Вложения»', await carry('dragover', area()), [true, 'copy']);
    await setState({ kind: 'offline', server: 's' });
    eq('LR53', 'на «Вложения» без связи', await carry('dragover', area()), [true, 'none']);
    eq('LR53', 'ничего не ушло', H.uploads, []);
  });

  await guard('LR54', async () => {
    S.list = () => ({ items: [att(1, { hasThumbnail: true })], ...OPEN });
    await openCard(7);
    const thumb = () => tag('img', area())[0];
    await until(() => thumb() !== undefined);
    await setState({ kind: 'offline', server: 's' });
    await fire(thumb(), 'error');
    eq('LR54', 'не пришла: значок', thumb(), undefined);
    await setState(connected(1));
    ok('LR54', thumb() !== undefined, 'связь вернулась, а миниатюры нет');
    await fire(thumb(), 'error');
    eq('LR54', 'при связи не повторяем без конца', thumb(), undefined);
  });

  await guard('LR56', async () => {
    const visible = () => ui.one('NotifyToastHost').view.visible.map((i) => i.request?.id);
    for (const h of H.ws)
      h({ type: 'new_request', requestId: 100, requestType: 'repair', requestedByUserId: 2 });
    await until(() => visible().length > 0);
    nav.openRequest(8, { tab: 'info' });
    await ui.settle();
    eq('LR56', 'открыли другую', visible(), [100]);
    nav.openRequest(100, { tab: 'info' });
    await ui.settle();
    eq('LR56', 'открыли её', visible(), []);
  });

  // Последний: дальше стенд слушает фокус от Rust, а не от DOM.
  await guard('LR55', async () => {
    S.unread = [unreadRow(7), unreadRow(8)];
    for (const h of H.resync) h();
    await until(() => pill() === '2');
    await openCard(7, {}, { tab: 'chat' });
    const native = async (on) => {
      for (const fn of H.native.get('link-window-focus') ?? []) fn({ payload: on });
      await ui.settle();
      await until(() => String(H.tray.at(-1)) === pill());
      return [pill(), H.tray.at(-1)];
    };
    doc.hasFocus = () => false;
    await fire(globalThis.window, 'blur');
    eq('LR55', 'фокуса нет', pill(), '2');
    eq('LR55', 'из трея, DOM ещё молчит', await native(true), ['1', 1]);
    await fire(globalThis.window, 'blur');
    eq('LR55', 'запоздалый blur', pill(), '1');
    doc.hasFocus = () => true;
    eq('LR55', 'ушло в трей', await native(false), ['2', 2]);
  });

  await app.close();
  return bad;
}

const MUTANTS = [
  {
    name: '«Заявки» монтируются только на своей вкладке',
    file: APP,
    from: '<RequestsView />',
    to: "{#if tabNow === 'requests'}<RequestsView />{/if}",
    expect: 'LR1',
  },
  {
    name: '«Чат» выгружается на «Заявках»',
    file: APP,
    from: '<ChatView onprofile={openProfile} />',
    to: "{#if tabNow === 'chat'}<ChatView onprofile={openProfile} />{/if}",
    expect: 'LR1',
  },
  {
    name: '«Заявки» не прячутся',
    file: APP,
    from: "hidden={tabNow !== 'requests'}",
    to: 'hidden={false}',
    expect: 'LR1',
  },
  {
    name: 'hidden без правила CSS',
    file: APP,
    from: 'display: none;',
    to: 'display: flex;',
    expect: 'LR1',
  },
  {
    name: 'на «Модерации» вкладка выбрана',
    file: NAV,
    from: 'return moderationScreenOpen() ? null : requestsNav.tab;',
    to: 'return requestsNav.tab;',
    expect: 'LR1',
  },
  {
    name: 'две остановки Tab',
    file: APP,
    from: "tabindex={requestsNav.tab === 'requests' ? 0 : -1}",
    to: 'tabindex={0}',
    expect: 'LR1',
  },
  {
    name: 'панель без связи с вкладкой',
    file: APP,
    from: 'aria-labelledby="link-tab-requests"',
    to: '',
    expect: 'LR1',
  },
  {
    name: 'стрелка влево не по кругу',
    file: APP,
    from: '(at - 1 + TABS.length) % TABS.length',
    to: 'Math.max(0, at - 1)',
    expect: 'LR1',
  },
  {
    name: 'End не работает',
    file: APP,
    from: "else if (e.key === 'End') next = TABS.length - 1;",
    to: '',
    expect: 'LR1',
  },
  {
    name: 'фокус остаётся на прежней вкладке',
    file: APP,
    from: `focusFromKeyboard(tablist?.querySelector<HTMLButtonElement>('[aria-selected="true"]'));`,
    to: '',
    expect: 'LR1',
  },
  {
    name: 'ChatShell не знает, что скрыт «Заявками»',
    file: VIEW,
    from: "chatHidden={currentTab() !== 'chat'}",
    to: 'chatHidden={currentTab() === null}',
    expect: 'LR1',
  },
  {
    name: 'лента не отдаётся чату заявки',
    file: VIEW,
    from: 'suspended={requestThreadVisible()}',
    to: '',
    expect: 'LR1',
  },
  {
    name: 'лента отдаётся под «Модерацией»',
    file: NAV,
    from: "currentTab() !== 'requests'",
    to: "requestsNav.tab !== 'requests'",
    expect: 'LR1',
  },
  {
    name: 'лента отдаётся на «Информации»',
    file: NAV,
    from: "openedRequest()?.tab === 'chat'",
    to: 'openedRequest() !== null',
    expect: 'LR2',
  },
  {
    name: 'лента отдаётся без открытой заявки',
    file: NAV,
    from: 'requestId === null || ',
    to: '',
    expect: 'LR2',
  },
  {
    name: 'без вкладки всегда «Информация»',
    file: NAV,
    from: "(toPlace ? 'chat' : undefined)",
    to: "(toPlace ? 'chat' : 'info')",
    expect: 'LR2',
  },
  {
    name: 'названная вкладка не запоминается',
    file: NAV,
    from: 'if (target !== undefined) setTab(target);',
    to: '',
    expect: 'LR2',
  },
  {
    name: 'повторный переход неотличим',
    file: NAV,
    from: 'n: ++jumps',
    to: 'n: jumps',
    expect: 'LR2',
  },
  {
    name: 'событие открывает не «Чат»',
    file: NAV,
    from: 'seq !== undefined || auditId !== undefined',
    to: 'seq !== undefined',
    expect: 'LR2',
  },
  {
    name: 'хост теряет место',
    file: HOST,
    from: 'openRequest(id, { tab, seq, focus: true })',
    to: 'openRequest(id, { tab, focus: true })',
    expect: 'LR2',
  },
  {
    name: 'переход не закрывает «Модерацию»',
    file: NAV,
    from: '  leaveModeration();\n',
    to: '',
    expect: 'LR2',
  },
  {
    name: 'возврат подписан всегда «К чату»',
    file: SCREEN,
    from: "requestsNav.tab === 'requests' ? 'К заявкам' : 'К чату'",
    to: "'К чату'",
    expect: 'LR2',
  },
  {
    name: 'возврат всегда на «Чат»',
    file: SCREEN,
    from: 'onclick={leaveModeration}',
    to: "onclick={() => { requestsNav.tab = 'chat'; leaveModeration(); }}",
    expect: 'LR2',
  },
  {
    name: 'своя беседа не включает «Чат»',
    file: MODERATION,
    from: "showTab('chat');",
    to: 'leaveModeration();',
    expect: 'LR2',
  },
  {
    name: 'сводка не ведёт на «Чат»',
    file: VIEW,
    from: "id === null ? showTab('chat')",
    to: 'id === null ? undefined',
    expect: 'LR2',
  },
  {
    name: 'действие тоста не показывает «Чат»',
    file: VIEW,
    from: "onreveal={() => showTab('chat')}",
    to: '',
    expect: 'LR2',
  },
  {
    name: 'App не сбрасывает данные пользователя',
    file: APP,
    from: '        resetUserData();\n',
    to: '',
    expect: 'LR3',
  },
  // Сбросы сторов стоят в общем реестре; порядок и навигация - в chatBoot.
  ...[
    ['весь реестр', BOOT, '  resetUserScoped();\n'],
    ['лента', FEED, 'registerUserScopedReset(resetRequestsFeed);'],
    ['находки', SEARCH_STORE, 'registerUserScopedReset(clearRequestSearch);'],
    ['непрочитанное', UNREAD, 'registerUserScopedReset(resetUnread);'],
    ['чат заявки', BOOT, '  closeRequestThread();\n'],
    ['выбранная заявка', BOOT, '  resetRequestsNav();\n'],
    ['карточка', CARD_STORE, 'registerUserScopedReset(() => showRequest(null));'],
  ].map(([name, file, from]) => ({
    name: `сброс: остаётся ${name}`,
    file,
    from,
    to: '',
    expect: 'LR3',
  })),
  {
    name: 'после сброса остаётся вкладка «Заявки»',
    file: NAV,
    from: "  closeRequest();\n  requestsNav.tab = 'chat';",
    to: '  closeRequest();',
    expect: 'LR3',
  },
  {
    name: 'у следующего лента не загружается',
    file: BOOT,
    from: '  if (refs > 0 && linkUserId() !== null) start();\n',
    to: '',
    expect: 'LR3',
  },
  {
    name: 'выход оставляет подписки заявок',
    file: BOOT,
    // Останавливают двое: уход экрана и сброс данных пользователя.
    edits: [
      ['  if (refs > 0) return;\n  stop();\n', '  if (refs > 0) return;\n'],
      ['  stop();\n  closeRequestThread();', '  closeRequestThread();'],
    ],
    expect: 'LR3',
  },
  {
    name: 'поздний ответ о непрочитанном',
    file: UNREAD,
    from: 'export function resetUnread(): void {\n  token += 1;',
    to: 'export function resetUnread(): void {',
    expect: 'LR3',
  },
  {
    name: 'роль вложений постоянная',
    file: CHAT_HOST,
    from: 'role: requestsFeed.role }',
    to: "role: 'employee' }",
    expect: 'LR4',
  },
  {
    name: 'роль хоста заявок постоянная',
    file: HOST,
    from: 'role: () => requestsFeed.role',
    to: "role: () => 'employee'",
    expect: 'LR4',
  },
  {
    name: 'ошибка показана как сообщение',
    file: HOST,
    from: "kind === 'error' ? 'error' : 'info'",
    to: "'info'",
    expect: 'LR4',
  },
  {
    name: 'закрытый маршрут',
    file: NAV,
    from: 'let jumps = 0;',
    to: "let jumps = 0;\nexport const LIST = 'requests_list';",
    expect: 'LR5',
  },
  {
    name: 'поиск заявок на регистрацию AD',
    file: NAV,
    from: 'let jumps = 0;',
    to: 'let jumps = 0;\nexport const opts = { includeAdRegister: true };',
    expect: 'LR5',
  },
  {
    name: 'открытая заявка считается',
    file: APP,
    from: 'windowActive && requestThreadVisible() ? requestsNav.requestId : null',
    to: 'null',
    expect: 'LR6',
  },
  {
    name: 'на «Информации» заявка не считается',
    file: APP,
    from: 'windowActive && requestThreadVisible() ?',
    to: 'windowActive ?',
    expect: 'LR6',
  },
  {
    name: 'фокус окна не учтён',
    file: APP,
    from: 'windowActive && requestThreadVisible() ?',
    to: 'requestThreadVisible() ?',
    expect: 'LR6',
  },
  {
    name: 'уход фокуса не замечен',
    file: APP,
    from: '  onblur={syncWindow}\n',
    to: '',
    expect: 'LR6',
  },
  {
    name: 'скрытие окна не замечено',
    file: APP,
    from: '<svelte:document onvisibilitychange={syncWindow} />',
    to: '',
    expect: 'LR6',
  },
  {
    name: '«99+» уже на 99',
    file: APP,
    from: "n > 99 ? '99+'",
    to: "n > 98 ? '99+'",
    expect: 'LR6',
  },
  {
    name: 'подпись без числа',
    file: APP,
    from: '`Заявки, с непрочитанным: ${unreadRequests}`',
    to: "'Заявки'",
    expect: 'LR6',
  },
  ...[
    ['тип и предмет без разделителя', '· {subject}', '{subject}'],
    ['чужое сообщение без автора', "kind: 'room',", "kind: 'request',"],
    [
      'своё сообщение не узнано',
      '      meId,\n      previewText',
      '      null,\n      previewText',
    ],
    ['вложения потеряны', 'media: last.files,', 'media: [],'],
    ['текст удалённого', 'deleted: last.deleted,', ''],
    ['удалённое без курсива', 'class:it={second.italic}', ''],
    ['событие без автора', "(who ? ` · ${who}` : '')", "''"],
    ['своё событие с именем', "own ? 'вы' : last", 'last'],
    ['событие без имени файла', 'text + file + label', 'text + label'],
    ['событие без номера заявки', 'text + file + label', 'text + file'],
    ['черновик не показан', "chatOpen || !row.draft ? '' : row.draft.body", "''"],
    ['черновик при открытом чате', 'chatOpen || !row.draft', '!row.draft'],
    ['черновик сырым телом', 'previewText(draft, bodyPlain(draft))', 'draft'],
    ['колокольчик', '{#if muted}', '{#if false}'],
    ['счётчик заглушённой акцентный', 'class="cnt" class:mute={badges.countMuted}', 'class="cnt"'],
    ['«99+»', 'badges.count > 99', 'badges.count > 999'],
    ['тон статуса', 'status {requestStatusTone(row.request.status)}', 'status info'],
    ['подпись без упоминания', "(badges.mention ? ', вас упомянули' : '')", "''"],
    [
      'подпись без непрочитанного',
      "(badges.count > 0 ? `, непрочитанных: ${badges.count}` : '')",
      "''",
    ],
    ['title без автора', 'author ? `${name}. Автор: ${author}` : name', 'name'],
    ['время не той минуты', 'row.activityAtUtc)}', 'getChatHost().now())}'],
  ].map(([name, from, to]) => ({ name: `строка: ${name}`, file: ROW, from, to, expect: 'LR7' })),
  {
    name: 'строка: значок типа',
    file: TYPE_ICON,
    from: "repair: 'wrench', cartridge_replace: 'printer'",
    to: "repair: 'wrench'",
    expect: 'LR7',
  },
  {
    name: 'событие не поднимает строку',
    file: FEED,
    from: 'b.activityAtUtc - a.activityAtUtc || b.id - a.id',
    to: 'b.id - a.id',
    expect: 'LR8',
  },
  ...[
    ['место не держится', '      restore();\n', ''],
    ['якорь - поднявшаяся строка', 'activity.get(r.id) === r.activity', 'activity.has(r.id)'],
    [
      'место запомнено до прокрутки',
      '    untrack(() => {\n      capture();\n',
      '    untrack(() => {\n',
    ],
    [
      'скрытая вкладка стирает место',
      'function capture(): void {\n    if (!scroller || !(scroller.clientHeight > 0)) return;',
      'function capture(): void {\n    if (!scroller) return;',
    ],
    [
      'возврат на вкладку не восстанавливает место',
      "if (currentTab() !== 'requests' || requestSearch.active) return;",
      "if (untrack(currentTab) !== 'requests') return;",
    ],
    [
      'фокус теряется',
      'if (held === null || document.activeElement !== document.body) return;',
      'return;',
    ],
    ['фокус не переходит на соседнюю', ' ?? els[Math.min(index, els.length - 1)]', ''],
    ['подгрузка только в самом конце', 'const NEAR_END_PX = 300;', 'const NEAR_END_PX = 100;'],
    ['подгрузка раньше срока', 'const NEAR_END_PX = 300;', 'const NEAR_END_PX = 301;'],
    [
      'прокрутка не подгружает',
      '    capture();\n    loadIfNearEnd();\n  }\n\n  /** Строки',
      '    capture();\n  }\n\n  /** Строки',
    ],
    [
      'скрытая вкладка листает',
      'function loadIfNearEnd(): void {\n    if (!scroller || !(scroller.clientHeight > 0)) return;',
      'function loadIfNearEnd(): void {\n    if (!scroller) return;',
    ],
    ['рост окна не подгружает', '<svelte:window onresize={loadIfNearEnd} />', ''],
  ].map(([name, from, to]) => ({
    name: `список: ${name}`,
    file: SIDEBAR,
    from,
    to,
    expect: 'LR8',
  })),
  ...[
    ['роль не учтена', "requestsFeed.role === 'employee'", 'true'],
    ['«Закрытые» как «Все»', "if (requestsFeed.group === 'closed')", 'if (false)'],
    [
      '«Все» как «Активные»',
      "const active = requestsFeed.group === 'active';",
      'const active = true;',
    ],
    ['кнопка у Менеджера', '{#if empty.create}', '{#if true}'],
    [
      '«Создать» активна без связи',
      '      disabled={offline}\n      onclick={oncreate}',
      '      onclick={oncreate}',
    ],
    [
      'кнопка пустого списка активна без связи',
      '<LkButton disabled={offline} title',
      '<LkButton title',
    ],
    [
      'без связи нет объяснения',
      "title={offline ? NO_LINK : 'Создать заявку'}",
      'title="Создать заявку"',
    ],
  ].map(([name, from, to]) => ({ name: `пусто: ${name}`, file: SIDEBAR, from, to, expect: 'LR9' })),
  {
    name: 'пусто: кнопка «ничего не выбрано» активна без связи',
    file: CARD,
    from: '        disabled={offline}\n',
    to: '',
    expect: 'LR9',
  },
  ...[
    ['ошибка первой загрузки как загрузка', '{:else if requestsFeed.error}', '{:else if false}'],
    ['ошибка подгрузки не видна', '{#if requestsFeed.moreError}', '{#if false}'],
    ['«Повторить» не повторяет', '<LkButton onclick={onretry}>', '<LkButton>'],
    ['после «Повторить» фокус потерян', 'scroller?.focus({ preventScroll: true })', '{}'],
    ['нет спиннера подгрузки', '{#if requestsFeed.hasMore}', '{#if false}'],
    ['без связи как ошибка', '{:else if offline}', '{:else if false}'],
    ['спиннер без задержки', 'linear 0.3s forwards', 'linear forwards'],
    ['браузерный якорь прокрутки', '    overflow-anchor: none;\n', ''],
  ].map(([name, from, to]) => ({
    name: `состояние: ${name}`,
    file: SIDEBAR,
    from,
    to,
    expect: 'LR10',
  })),
  {
    name: 'фоновый сбой показан ошибкой',
    file: FEED,
    from: '    // Повторит следующее событие или ресинк.\n    dirtyAll = true;',
    to: '    requestsFeed.moreError = true;',
    expect: 'LR10',
  },
  ...[
    ['каждая строка - остановка Tab', 'row.request.id === tabStopId ? 0 : -1', '0'],
    ['остановка всегда на первой', '[focusedId, requestsNav.requestId].find(', '[null].find('],
    [
      'остановка не идёт за фокусом',
      '[focusedId, requestsNav.requestId]',
      '[requestsNav.requestId]',
    ],
    ['остановка не возвращается', 'focusedId = null;\n  }', '{}\n  }'],
    ['Home', "else if (e.key === 'Home') next = 0;", ''],
    ['End', "else if (e.key === 'End') next = els.length - 1;", ''],
    ['стрелка прокручивает список', '    e.preventDefault();\n    els[next]', '    els[next]'],
    ['список без имени', 'role="listbox"\n        aria-label="Заявки"', 'role="listbox"'],
    ['фильтр не действует', 'onchange={setFeedGroup}', 'onchange={() => {}}'],
    ['щелчок не открывает', 'onopen={openRequest}', 'onopen={() => {}}'],
  ].map(([name, from, to]) => ({
    name: `клавиши: ${name}`,
    file: SIDEBAR,
    from,
    to,
    expect: 'LR11',
  })),
  {
    name: 'выбранная не отмечена',
    file: ROW,
    from: 'aria-selected={selected}',
    to: 'aria-selected={false}',
    expect: 'LR11',
  },
  {
    name: 'ad_register в списке',
    file: FEED,
    from: "  if (row.request.requestType === 'ad_register') return false;\n",
    to: '',
    expect: 'LR12',
  },
  ...[
    ['строка у Сотрудника', "requestsFeed.role !== 'employee' && isActive", 'isActive'],
    ['строка у закрытой', ' && isActiveStatus(request.status),', ','],
    [
      'строка только у Администратора',
      "requestsFeed.role !== 'employee'",
      "requestsFeed.role === 'admin'",
    ],
  ].map(([name, from, to]) => ({
    name: `карточка: ${name}`,
    file: INFO,
    from,
    to,
    expect: 'LR13',
  })),
  ...[
    [
      'комментарий только персоналу',
      '{#if processed}',
      "{#if processed && requestsFeed.role !== 'employee'}",
    ],
    ['комментарий у отклонённой', " || request.status === 'rejected'", ''],
    ['комментарий у отменённой', '{#if processed}', '{#if request.resolutionNotes}'],
    ['принтер не показан', "{@render field('Принтер'", "{@render field('Устройство'"],
    ['«Не указано»', "if (!hasDevice) return 'Не указано';", "if (!hasDevice) return '';"],
    ['инвентарный номер', 'inv ? `инв. № ${inv}` : null', 'null'],
    ['место', "{@render field('Место', repair?.currentPlacePath)}", ''],
    ['статус устройства', "{@render field('Статус устройства', repair?.deviceStatusName)}", ''],
    ['категория', "{@render field('Категория', request.categoryName)}", ''],
    ['пустые поля видны', '{#if value?.trim()}', '{#if value}'],
    ['дата без полной', ' title={fullDateTitle(request.createdAtUtc)}', ''],
    ['заходы не по порядку', 'b.seq - a.seq', 'a.seq - b.seq'],
    ['число заходов у одного', 'visits.length > 1 ?', 'visits.length > 0 ?'],
    ['возврат не отличается', 'visit.returnedAtUtc !== null', 'false'],
    ['скан результатов', 'visit.scanCount > 0', 'false'],
  ].map(([name, from, to]) => ({ name: `поля: ${name}`, file: INFO, from, to, expect: 'LR14' })),
  ...[
    ['двойные события файлов', ".filter((e) => !e.action.startsWith('custom:attachment_'))", ''],
    ['не по времени', '.sort((a, b) => a.at - b.at)', ''],
    [
      'удалённый файл открывается',
      "(e.state === 'deleted' && requestsFeed.role === 'admin')",
      "e.state === 'deleted'",
    ],
    ['стёртый файл открывается', "e.state === 'active' ||", "e.state !== 'deleted' ||"],
    ['файл без автора', 'who: e.userName,', ''],
    ['ссылка на заявку', 'openRequest(mergedInto,', 'openRequest(1,'],
    ['ссылка открывает последнюю вкладку', "{ tab: 'info', focus: true }", '{ focus: true }'],
    ['ссылка теряет фокус', "{ tab: 'info', focus: true }", "{ tab: 'info' }"],
    ['пустая история молчит', 'rows.length === 0', 'false'],
  ].map(([name, from, to]) => ({
    name: `история: ${name}`,
    file: HISTORY,
    from,
    to,
    expect: 'LR14',
  })),
  ...[
    ['шапка без типа', '`${type} · ${subject}`', 'subject'],
    ['своя заявка с именем', "own ? 'ваша заявка' :", "false ? '' :"],
  ].map(([name, from, to]) => ({ name: `шапка: ${name}`, file: CARD, from, to, expect: 'LR14' })),
  ...[
    ['шапка ждёт ответа', 'feedRow(id)?.request', 'null'],
    ['ошибка как загрузка', '{:else if requestCard.error}', '{:else if false}'],
    ['«Повторить» теряет фокус', '    focusTab();\n  }\n</script>', '  }\n</script>'],
    ['«Повторить» не повторяет', '    retryRequest();\n', ''],
    ['события не слушают', '  $effect(() => startRequestCard());\n', ''],
  ].map(([name, from, to]) => ({
    name: `состояния: ${name}`,
    file: CARD,
    from,
    to,
    expect: 'LR15',
  })),
  ...[
    ['тост по событию', "first ? 'load' : 'ws'", "'load'"],
    ['после открытия молчит', "first ? 'load' : 'ws'", "'ws'"],
    ['карточка остаётся после отказа', 'if (gone) close();', 'if (gone) requestCard.error = true;'],
    ['список не перечитан', 'if (refresh) void refreshFeed();', ''],
    ['удаление не закрывает', '        close,\n      });', '        close: () => {},\n      });'],
    ['потеря доступа не замечена', 'reloadSelected: mark,', 'reloadSelected: () => {},'],
    [
      'сбой обновления виден',
      'else if (first) requestCard.error = true;',
      'else requestCard.request = null;',
    ],
    ['сбой обновления истории виден', ' && requestCard.history === null)', ')'],
    ['ошибка истории не видна', 'requestCard.historyError = true;', '{}'],
    [
      'чужая заявка',
      "case 'request_status_changed':\n      return ev.requestId === id;",
      "case 'request_status_changed':\n      return true;",
    ],
    ['чужие файлы', ' && ev.parentId === id', ''],
    ['файлы устройства', "ev.parentKind === 'request' && ", ''],
    [
      'место устройства не перечитывается',
      "requestCard.request?.requestType === 'repair'",
      'false',
    ],
    ['ресинк пропущен', 'onWsResync(reload)', 'onWsResync(() => {})'],
    ['каждое событие читает отдельно', 'timer ??= setTimeout', 'timer = setTimeout'],
    [
      'обновление стирает показанное',
      '    timer = null;\n    reload();',
      '    timer = null;\n    Object.assign(requestCard, empty());\n    reload();',
    ],
  ].map(([name, from, to]) => ({
    name: `стор: ${name}`,
    file: CARD_STORE,
    from,
    to,
    expect: 'LR15',
  })),
  {
    name: 'история: «Повторить» теряет фокус',
    file: HISTORY,
    from: '    void tick().then(() => heading?.focus());\n',
    to: '',
    expect: 'LR15',
  },
  ...[
    ['вкладки «Чат» нет', "= ['info', 'chat'];", "= ['info'];"],
    ['на «Чате» поля', "{#if tab === 'chat'}", '{#if false}'],
    ['щелчок не запоминает', 'onclick={() => setTab(t)}', 'onclick={() => {}}'],
    ['две остановки Tab', 'tabindex={t === tab ? 0 : -1}', 'tabindex={0}'],
    ['стрелка влево не по кругу', '(at - 1 + TABS.length) % TABS.length', 'Math.max(0, at - 1)'],
    [
      'фокус не идёт за клавишей',
      '    setTab(TABS[next]);\n    void tick().then(() => focusFromKeyboard(selectedTab()));',
      '    setTab(TABS[next]);',
    ],
    [
      'после уведомления фокус не на вкладке',
      '    focusDone = requestsNav.focusAsked;\n    void tick().then(focusCard);',
      '    focusDone = requestsNav.focusAsked;',
    ],
    ['«99+»', "unread > 99 ? '99+'", "unread > 999 ? '99+'"],
    ['подпись без числа', '`Чат, непрочитанных: ${unread}`', 'undefined'],
  ].map(([name, from, to]) => ({ name: `вкладки: ${name}`, file: CARD, from, to, expect: 'LR16' })),
  {
    name: 'вкладки: щелчок по строке уводит фокус',
    file: NAV,
    from: 'if (focus) requestsNav',
    to: 'requestsNav',
    expect: 'LR16',
  },
  {
    name: 'вкладки: уведомление не просит фокус',
    file: HOST,
    from: ', focus: true',
    to: '',
    expect: 'LR16',
  },
  ...[
    [
      'заявка',
      '    if (mine !== last.request) return;\n    requestCard.request = dto;',
      '    requestCard.request = dto;',
    ],
    ['состояние ремонта', 'if (mine === last.repair) requestCard', 'requestCard'],
    ['история', '    if (mine !== last.history) return;\n', ''],
    [
      'закрытие не отменяет заявку',
      '  last.request += 1;\n  last.repair += 1;\n  last.history',
      '  last.history',
    ],
    ['прежняя не стёрта', '{ id, ...empty() });\n  reload', '{ id });\n  reload'],
  ].map(([name, from, to]) => ({
    name: `поздний ответ: ${name}`,
    file: CARD_STORE,
    from,
    to,
    expect: 'LR17',
  })),
  ...[
    [
      'кнопка приёма всегда',
      FILES,
      '{#if q.canAttach}\n      <LkButton',
      '{#if true}\n      <LkButton',
    ],
    ['«Удалить» у чужого', FILES, 'if (q.canDeleteItem(item))', 'if (item)'],
    ['«Удалённые» всем', FILES, '{#if q.canManageDeleted && q.deletedItems', '{#if q.deletedItems'],
    ['«Восстановить» после правки', FILES, 'if (!item.removedByEdit) own', 'own'],
    ['чужой файл считается своим', QUEUE, 'item.uploadedById === currentUser()?.id', 'true'],
    ['право удалять любые не учтено', QUEUE, 'if (list.canDeleteAny) return true;', ''],
    [
      'право на удалённые по роли',
      QUEUE,
      '$derived(list?.canManageDeleted ?? false)',
      "$derived(currentUser()?.role === 'admin')",
    ],
    [
      'стереть без права',
      QUEUE,
      'list?.canAttach ?? false',
      "(list?.canAttach ?? false) || currentUser()?.role === 'admin'",
    ],
    [
      'тексты подтверждений перепутаны',
      QUEUE,
      '  canManageDeleted\n    ?',
      '  !canManageDeleted\n    ?',
    ],
    ['удаление без подтверждения', FILES, 'q.confirmDelete = item;', 'void q.doDelete();'],
    [
      'стирание вместо удаления',
      QUEUE,
      'attachments.remove(item.id)',
      'attachments.purge(item.id)',
    ],
    ['после удаления список прежний', QUEUE, 'удалено`);\n      await load(true);', 'удалено`);'],
    ['потерянный файл как удалённый', FILES, 'start?.missing ? [start] :', ''],
    ['файл из истории не открывается', INFO, 'files?.open(id)', '{}'],
    ['«есть (2)» никуда не ведёт', INFO, 'files?.reveal()', '{}'],
    ['без связи всё доступно', FILES, "offline ? 'Нет связи с сервером' : undefined", 'undefined'],
    ['«Повторить» теряет фокус', FILES, 'void keepFocus(q.load(false))', 'void q.load(false)'],
    [
      'меню без связи доступно',
      TILE,
      'aria-haspopup="menu"\n      disabled={disabledWhy !== undefined}',
      'aria-haspopup="menu"',
    ],
  ].map(([name, f, from, to]) => ({ name: `права: ${name}`, file: f, from, to, expect: 'LR18' })),
  ...[
    [
      'окно поверх не мешает',
      FILES,
      `document.querySelector('[aria-modal="true"]') === null`,
      'true',
    ],
    ['скрытая вкладка принимает', FILES, "currentTab() === 'requests' &&", ''],
    ['владельца не спрашивают', QUEUE, 'canAttach && owner.intakeAllowed()', 'canAttach'],
    [
      'право приёма не учтено',
      FILES,
      '$derived(q.canAttach && !offline)',
      '$derived(true)',
      [[QUEUE, [['canAttach && owner.intakeAllowed()', 'owner.intakeAllowed()']]]],
    ],
    [
      'без связи принимает',
      FILES,
      '      !offline &&\n',
      '',
      [],
      ['$derived(q.canAttach && !offline)', '$derived(q.canAttach)'],
    ],
    [
      'вставка из поля ввода',
      QUEUE,
      "target.closest('input, textarea, [contenteditable]')",
      'false',
    ],
    [
      'имя скриншота',
      QUEUE,
      'new globalThis.File([f], screenshotName(ext), { type: f.type })',
      'f',
    ],
    ['брошенное не принимается', FILES, 'ondrop={q.handleDrop}', ''],
    ['выбранное не принимается', FILES, 'onchange={q.handlePicked}', ''],
  ].map(([name, f, from, to, also, second]) => ({
    name: `приём: ${name}`,
    file: f,
    edits: second ? [[from, to], second] : [[from, to]],
    also,
    expect: 'LR19',
  })),
  ...[
    [
      'номер на момент отправки',
      QUEUE,
      'target.parentKind, target.parentId, file',
      'owner.kind(), owner.id(), file',
    ],
    [
      'отказ прежней в новой',
      QUEUE,
      'if (!shown(target)) {',
      'if (false) {',
      [],
      ['if (shown(target)) errors', 'if (true) errors'],
    ],
    ['очередь прежней снята', QUEUE, '    view += 1;\n', '    view += 1;\n    queue = [];\n'],
    [
      'уход с раздела снимает очередь',
      QUEUE,
      '      destroyed = true;\n',
      '      destroyed = true;\n      queue = [];\n',
    ],
    [
      'отказ прежней молча',
      QUEUE,
      'if (sameUser(target)) toastAway(target, file, code, limit);',
      '',
    ],
    [
      'очередь переживает смену пользователя',
      QUEUE,
      '    return t.epoch === userEpoch && t.userId === (currentUser()?.id ?? null);',
      '    return t.epoch >= 0;',
    ],
    [
      'вернулись, а плиток нет',
      QUEUE,
      'pending = left.map((e) => placeholder(e.key, e.file));',
      'pending = [];',
    ],
    [
      'вопрос об удалении переживает смену',
      QUEUE,
      '    viewerOpen = false;\n    confirmDelete = null;\n',
      '    viewerOpen = false;\n',
    ],
    [
      'вопрос о стирании переживает смену',
      QUEUE,
      '    confirmPurge = null;\n    dragging',
      '    dragging',
    ],
    [
      'подсветка переживает смену',
      QUEUE,
      '    dragging = false;\n    void load(false);',
      '    void load(false);',
    ],
    [
      'большой файл уходит в другую',
      QUEUE,
      'if (shown(target)) {\n      const fits',
      'if (!destroyed) {\n      const fits',
    ],
    ['обновление стирает очередь', FILES, '    void id;\n', '    void requestId;\n'],
  ].map(([name, f, from, to, also, second]) => ({
    name: `очередь: ${name}`,
    file: f,
    edits: second ? [[from, to], second] : [[from, to]],
    also,
    expect: 'LR20',
  })),
  ...[
    ['большой отправляется', 'if (maxBytes > 0 && file.size > maxBytes)', 'if (false)'],
    [
      'предел не перечитан',
      'const target = here();\n    await load(true);',
      'const target = here();',
    ],
    ['предел после отказа прежний', "if (code === 'too_large') await load(true);", ''],
    ['пустой отправляется', 'file.size === 0', 'false'],
    ['папка как файл', 'entry?.isDirectory', 'false'],
    ['«Скрыть» не скрывает', 'hideErrors: () => (errors = [])', 'hideErrors: () => {}'],
  ].map(([name, from, to]) => ({ name: `отказы: ${name}`, file: QUEUE, from, to, expect: 'LR21' })),
  {
    name: 'отказы: «Скрыть» теряет фокус',
    file: FILES,
    from: '            void keepFocus(Promise.resolve());\n',
    to: '',
    expect: 'LR21',
  },
  ...[
    ['чужая заявка', QUEUE, ' &&\n        ev.parentId === owner.id()', ''],
    ['чужой вид карточки', QUEUE, 'ev.parentKind === owner.kind() &&', ''],
    ['подписка не запущена', FILES, '  onMount(q.start);\n', ''],
    [
      'ресинк пропущен',
      QUEUE,
      'onWsResync(() => {\n      void load(true);\n    })',
      'onWsResync(() => {})',
    ],
    [
      'обновление со спиннером',
      FILES,
      'q.loading && q.list === null',
      'q.loading',
      [[QUEUE, [['    if (!silent) {\n      loading = true;', '    {\n      loading = true;']]]],
    ],
  ].map(([name, f, from, to, also]) => ({
    name: `события: ${name}`,
    file: f,
    from,
    to,
    also,
    expect: 'LR22',
  })),
  ...[
    ['лента без владельца', '&& owned && visible}', '&& visible}'],
    [
      'лента остаётся на скрытой вкладке',
      '  const visible = $derived(requestThreadVisible());',
      '  const visible = $derived(requestThreadVisible() || threadOpen());\n  const threadOpen = () => requestThread.requestId === request.id;',
    ],
    ['лента не отдана', "      releaseThread('request');\n", ''],
    ['чат остаётся открытым', '      closeRequestThread();\n', ''],
    ['полоса видна без доступа', "{#if phase !== 'denied'}", '{#if true}'],
    ['полоса без ленты - кнопка', '{ ...stateBar, targetKey: null }', 'stateBar'],
    ['причина видна всем', "{#if requestsFeed.role === 'admin'}", '{#if true}'],
    ['«Повторить» ничего не делает', 'onclick={retryRequestThread}', 'onclick={() => {}}'],
  ].map(([name, from, to]) => ({
    name: `чат заявки: ${name}`,
    file: CHAT_TAB,
    from,
    to,
    expect: 'LR23',
  })),
  ...[
    ['исполненный повторяется', '      if (taken !== null) dropJump(taken);\n', ''],
    [
      'события не перечитаны',
      "if (seq === undefined && !known && phase === 'ready') await reloadEvents();",
      '',
    ],
    ['к событию не ведёт', 'jumpEvent={target.event}', ''],
    ['к сообщению не ведёт', 'jumpSeq={target.seq}', ''],
    [
      'номер действует и в новой ленте',
      'jump.epoch === requestThread.epoch ? jump : NO_JUMP',
      'jump',
    ],
    ['место не запомнено', 'onanchor={(place) => rememberChatPlace(feed, place)}', ''],
    ['место прежней нумерации', ':${mergesIn(rawEvents)}`', '`'],
    ['потерянный файл открывается', '!found || found.missing', '!found'],
    ['ссылка ведёт на «Чат»', "tab: 'info', focus: true", "tab: 'chat', focus: true"],
    ['после ссылки фокус потерян', "tab: 'info', focus: true", "tab: 'info'"],
  ].map(([name, from, to]) => ({
    name: `переход: ${name}`,
    file: CHAT_TAB,
    from,
    to,
    expect: 'LR24',
  })),
  {
    name: 'переход: между повторами нет null',
    file: CHAT_TAB,
    from: 'if (again) await tick();',
    to: '',
    equivalent: true,
    reason: 'svelte перезапускает эффект Thread и от нового объекта; null требует договор Thread',
    expect: 'LR24',
  },
  {
    name: 'переход: уходя, прежняя заявка стирает чужой',
    file: NAV,
    from: 'if (requestsNav.jump?.n === n) requestsNav.jump = null;',
    to: 'if (n > 0) requestsNav.jump = null;',
    expect: 'LR24',
  },
  {
    name: 'переход: место досталось другой заявке',
    file: CARD_STORE,
    edits: [
      [
        'return chatPlace?.feed === feed ? chatPlace.place : null;',
        'return chatPlace?.place ?? null;',
      ],
      ['  chatPlace = null;\n', ''],
    ],
    expect: 'LR24',
  },
  {
    name: 'переход: место важнее события',
    file: THREAD,
    from: 'jumpSeq === null && jumpEvent === null ?',
    to: 'jumpSeq === null ?',
    expect: 'LR24',
  },
  {
    name: 'закрыта: писать можно',
    file: THREAD,
    from: '{#if live.readOnly}',
    to: '{#if false}',
    expect: 'LR25',
  },
  {
    name: 'закрыта: лента пересоздаётся',
    file: CHAT_TAB,
    from: '{#key `${id}:${requestThread.epoch}`}',
    to: '{#key request.status}',
    expect: 'LR25',
  },
  {
    name: 'пересылка: беседа не открывается',
    file: CHAT_TAB,
    from: 'onopenconv={openOwnConversation}',
    to: '',
    expect: 'LR26',
  },
  {
    name: 'пересылка: «Переслать» нет',
    file: CHAT_TAB,
    from: '        externalToasts\n',
    to: '        externalToasts\n        canForward={false}\n',
    expect: 'LR26',
  },
  ...[
    [
      'смена типа стирает текст',
      '    requestType = next;\n',
      "    requestType = next;\n    description = '';\n",
    ],
    ['смена типа оставляет ошибки', "    errors = {};\n    failed = '';\n", "    failed = '';\n"],
    ['фокус не на поле с ошибкой', 'if (first) byId(IDS[first])?.focus();', ''],
    [
      '«Без места» первой',
      '[...placed, { label: NO_PLACE, options: rest }]',
      '[{ label: NO_PLACE, options: rest }, ...placed]',
    ],
    [
      'нет «Другое»',
      '          pinned={{ value: OTHER_DEVICE_KEY, label: FORM_TEXTS.device.other }}\n',
      '',
    ],
    ['нет метки «уже в ремонте»', '        badge: o.meta,\n', ''],
    [
      'нет «Без категории»',
      '        { value: NO_CATEGORY, label: FORM_TEXTS.category.none },\n',
      '',
    ],
    ['ошибка списка не видна', '        list.error = true;\n', ''],
    [
      'сбой списка выглядит как пустой',
      'printers.list.error ? LIST_FAILED : FORM_TEXTS.printer.empty',
      'FORM_TEXTS.printer.empty',
    ],
    ['«Повторить» не повторяет', '    void LISTS[requestType].load();\n', ''],
    ['«Повторить» теряет фокус', '    byId(field)?.focus();\n', ''],
    ['ошибка поля остаётся', 'errors = { ...errors, [field]: undefined };', 'void field;'],
    ['проверки нет', 'if (Object.keys(wrong).length > 0) return showErrors(wrong);', ''],
    [
      'отказ по полю показан плашкой',
      'if (result.field) return showErrors({ [result.field]: result.text });',
      '',
    ],
    [
      'устройства запрошены сразу',
      'onMount(() => void printers.load());',
      'onMount(() => (void printers.load(), void devices.load()));',
    ],
    ['подвал уезжает', '  pinFooter\n', ''],
  ].map(([name, from, to]) => ({ name: `форма: ${name}`, file: CREATE, from, to, expect: 'LR27' })),
  ...[
    [
      'карточка не открывает',
      '<RequestCard oncreate={create} />',
      '<RequestCard oncreate={() => {}} />',
    ],
    [
      'панель не открывает',
      '<RequestsSidebar oncreate={create} />',
      '<RequestsSidebar oncreate={() => {}} />',
    ],
    ['фокус не вернулся', '    opener?.focus();\n', ''],
  ].map(([name, from, to]) => ({
    name: `форма: ${name}`,
    file: REQUESTS,
    from,
    to,
    expect: 'LR27',
  })),
  {
    name: 'отправка: два нажатия - два запроса',
    file: CREATE,
    from: 'if (sending || offline) return;',
    to: 'if (offline) return;',
    also: [[SUBMIT, [['if (pending !== null) return pending;', '']]]],
    expect: 'LR28',
  },
  {
    name: 'отправка: второе нажатие доходит до createSubmitter',
    file: CREATE,
    from: 'if (sending || offline) return;',
    to: 'if (offline) return;',
    equivalent: true,
    reason: 'второго запроса не даёт сам createSubmitter, одинаковый тост стопка не повторяет',
    expect: 'LR28',
  },
  ...[
    ['текст можно менять', '      disabled={sending}\n      oninput', '      oninput'],
    ['фокус потерян', '    byId(IDS.submit)?.focus();\n    sending = true;', '    sending = true;'],
    ['Ctrl+Enter не действует', 'if (!e.repeat) void submit();', ''],
    ['удержание отправляет', 'if (!e.repeat) void submit();', 'void submit();'],
    ['Enter отправляет', '!(e.ctrlKey || e.metaKey) ||', ''],
    ['Cmd+Enter не действует', '!(e.ctrlKey || e.metaKey)', '!e.ctrlKey'],
    [
      'клавиша мимо окна',
      'if (!(e.target as HTMLElement).closest?.(\'[role="dialog"]\')) return;',
      '',
    ],
    [
      'кнопка под фокусом нажмётся',
      '    e.preventDefault();\n    if (!e.repeat)',
      '    if (!e.repeat)',
    ],
    [
      'о поданной не сказано',
      '      if (result.ok)\n        return ondone(',
      '      if (result.ok)\n        return void (',
    ],
    ['чужой ответ виден', '      if (me !== linkUserId()) return;\n', ''],
  ].map(([name, from, to]) => ({
    name: `отправка: ${name}`,
    file: CREATE,
    from,
    to,
    expect: 'LR28',
  })),
  {
    name: 'отправка: закрытая форма открывает заявку',
    file: REQUESTS,
    from: 'if (late) {',
    to: 'if (false) {',
    expect: 'LR28',
  },
  ...[
    [
      'у ремонта общий текст',
      "return fail('network_repair', FORM_TEXTS.failed.networkRepair);",
      "return fail('network', FORM_TEXTS.failed.network);",
    ],
    [
      'ремонт повторяется сам',
      'const res = await repairs.create({',
      'const res = await sendWithRetry(() => repairs.create({',
    ],
    [
      'у повтора новый id',
      '      const attemptId = ids.idFor(',
      '      ids.reset();\n      const attemptId = ids.idFor(',
    ],
  ].map(([name, from, to]) => ({
    name: `обрыв: ${name}`,
    file: SUBMIT,
    ...(name === 'ремонт повторяется сам'
      ? {
          edits: [
            [from, to],
            [
              '          description: description.trim(),\n        });',
              '          description: description.trim(),\n        }));',
            ],
          ],
        }
      : { from, to }),
    expect: 'LR29',
  })),
  ...[
    ['плашки нет', '    failed = result.text;\n', ''],
    ['сырой текст сервера', 'failed = result.text;', "failed = result.rawMessage ?? '';"],
    ['плашка не красная', "offline ? 'warning' : 'danger'", "'warning'"],
    ['форма занята после ошибки', '    sending = false;\n', ''],
  ].map(([name, from, to]) => ({ name: `обрыв: ${name}`, file: CREATE, from, to, expect: 'LR29' })),
  {
    name: 'присоединение: предупреждения нет',
    file: CREATE,
    from: '{#if joining}',
    to: '{#if false}',
    expect: 'LR30',
  },
  {
    name: 'присоединение: кнопка прежняя',
    file: CREATE,
    from: 'submitLabel(form, devices.list.items)',
    to: 'submitLabel(form, [])',
    expect: 'LR30',
  },
  {
    name: 'присоединение: тост о новой заявке',
    file: REQUESTS,
    from: 'joined ? FORM_TEXTS.done.joined : FORM_TEXTS.done.sent',
    to: 'FORM_TEXTS.done.sent',
    expect: 'LR30',
  },
  ...[
    ['выбор не снят', '      printerDeviceId = null;\n', ''],
    ['список не перечитан', '      void printers.load();\n', ''],
  ].map(([name, from, to]) => ({ name: `403: ${name}`, file: CREATE, from, to, expect: 'LR31' })),
  ...[
    [
      '«Закрытые» остались',
      "if (requestsFeed.group === 'closed') setFeedGroup('active');\n    else void refreshFeed();",
      'void refreshFeed();',
    ],
    [
      'фильтр меняется всегда',
      "if (requestsFeed.group === 'closed') setFeedGroup",
      'if (true) setFeedGroup',
    ],
    ['поиск не очищен', '    clearRequestSearch();\n', ''],
    ['список не перечитан', '    else void refreshFeed();\n', ''],
    ['заявка не открыта', 'openRequest(id, { focus: true });', '{}'],
    ['фокус не в карточке', 'openRequest(id, { focus: true });', 'openRequest(id);'],
    [
      'экран отнят у «Чата»',
      "if (currentTab() === 'requests') openRequest",
      'if (true) openRequest',
    ],
    ['форма досталась другому', '      creating = false;\n      shelved = false;\n', ''],
  ].map(([name, from, to]) => ({
    name: `подана: ${name}`,
    file: REQUESTS,
    from,
    to,
    expect: 'LR32',
  })),
  {
    name: 'подана: окно поверх «Чата»',
    file: CREATE,
    from: "const visible = $derived(currentTab() === 'requests' && !shelved);",
    to: 'const visible = $derived(!shelved);',
    expect: 'LR32',
  },
  {
    name: 'подана: фокус не в поле чата',
    file: CARD,
    from: 'if (field) field.focus();',
    to: 'if (false) field?.focus();',
    expect: 'LR32',
  },
  ...[
    ['кнопка активна', '      disabled={offline}\n      loading', '      loading'],
    ['Ctrl+Enter отправляет', 'if (sending || offline) return;', 'if (sending) return;'],
    ['объяснения нет', '{#if offline || failed}', '{#if failed}'],
    ['фокус потерян', '?.closest<HTMLElement>(\'[role="dialog"]\')?.focus();', ';'],
  ].map(([name, from, to]) => ({
    name: `нет связи: ${name}`,
    file: CREATE,
    from,
    to,
    expect: 'LR33',
  })),
  ...[
    ['роль решает', 'if (request.requestedByUserId !== userId) return false;', ''],
    [
      'картридж в любом статусе',
      "    case 'free_form':\n      return request.status === 'open';",
      "    case 'free_form':\n      return true;",
    ],
    ['картридж нельзя', "    case 'cartridge_replace':\n", ''],
    ['созданный ремонт ждёт состояния', "      if (request.status === 'open') return true;\n", ''],
    ['ремонт в любом статусе', "        request.status === 'in_progress' &&\n", ''],
    ['чужое состояние ремонта', '        repairState?.requestId === request.id &&\n', ''],
    ['перемещение не важно', '!state.moved && ', ''],
    ['заход не важен', ' && state.visits.length === 0', ''],
    [
      '«Регистрация AD»',
      '    default:\n      return false;',
      "    default:\n      return request.status === 'open';",
    ],
  ].map(([name, from, to]) => ({
    name: `отмена: ${name}`,
    file: POLICY,
    from,
    to,
    expect: 'LR34',
  })),
  ...[
    ['без связи активна', '              disabled={offline}\n', '', 'LR34'],
    [
      'нет подписи без связи',
      "title={offline ? 'Нет связи с сервером' : undefined}",
      'title={undefined}',
      'LR34',
    ],
    [
      'кнопка над плашкой',
      '        {#if handledInTrackly}\n          <LkCallout tone="info" align="center">Обработка заявки пока в Trackly</LkCallout>\n        {/if}\n',
      '',
      'LR34',
    ],
    ['окно поверх «Чата»', "open={currentTab() === 'requests'}", 'open={true}', 'LR34'],
    ['«Отмена» вместо «Не отменять»', '    cancelLabel="Не отменять"\n', '', 'LR34'],
    ['не красная', '    danger\n', '', 'LR34'],
    ['один маршрут на всё', "if (requestType === 'repair') {", 'if (false) {', 'LR35'],
    [
      'версия на момент ответа',
      'const { id, version, requestType } = asked;',
      'const { id, requestType } = asked; const { version } = request;',
      'LR35',
    ],
    ['итог не показан', 'if (linkUserId() === me) takeRequest(result, null);', '', 'LR35'],
    [
      'итог ремонта не показан',
      'if (linkUserId() === me) takeRequest(result.request, result.state);',
      '',
      'LR35',
    ],
    ['тост другому пользователю', '    if (linkUserId() !== me) return;\n', '', 'LR35'],
    ['окно осталось', '    asked = null;\n    getRequestsHost()', '    getRequestsHost()', 'LR35'],
    ['фокус потерян', "document.getElementById('request-tab-info')?.focus();", '{}', 'LR35'],
    ['отказ по версии - общий текст', "'OPTIMISTIC_LOCK_MISMATCH', ", '', 'LR36'],
    ['отказ по статусу - общий текст', "'CONFLICT', 'VALIDATION'", "'CONFLICT'", 'LR36'],
    ['любой отказ - «изменилась»', 'CHANGED.includes(parseAppError(e).code)', 'true', 'LR36'],
    ['не перечитана', 'if (failure !== null) await rereadRequest();', '', 'LR36'],
    ['фокус раньше чтения', 'await rereadRequest();', 'void rereadRequest();', 'LR36'],
  ].map(([name, from, to, expect]) => ({ name: `отмена: ${name}`, file: INFO, from, to, expect })),
  {
    name: 'отмена: итог затёрт прежним чтением',
    file: CARD_STORE,
    from: '  last.request += 1;\n  last.repair += 1;\n  requestCard',
    to: '  requestCard',
    expect: 'LR35',
  },
  {
    name: 'отмена: ответ попал в другую заявку',
    file: CARD_STORE,
    from: '  if (requestCard.id !== request.id) return;\n',
    to: '',
    expect: 'LR35',
  },
  {
    name: 'отмена: чтение не ждёт состояния ремонта',
    file: CARD_STORE,
    from: "if (dto.requestType === 'repair') await readRepair(id);",
    to: "if (dto.requestType === 'repair') setTimeout(() => void readRepair(id), 20);",
    expect: 'LR36',
  },
  ...[
    ['без связи активно', '    disabled={offline}\n', ''],
    ['подпись не меняется', "muted ? 'Включить оповещения по этой заявке' : ", 'false ? label : '],
    ['нет слов об упоминаниях', '`${label}. Упоминания и ответы вам приходят всегда`', 'label'],
    ['нет aria-pressed', 'aria-pressed={muted}', 'aria-pressed={false}'],
    ['значок прежний', "muted ? 'bell-off' : 'bell'", "'bell'"],
    ['видно до переноса', 'unreadStore.migrated &&\n', 'true &&\n'],
    ['видно на экране «не перенесена»', "requestThread.phase === 'not_migrated'", 'false'],
    ['не нажимается', 'void toggleMute(requestId, !muted)', '{}'],
  ].map(([name, from, to]) => ({
    name: `заглушение: ${name}`,
    file: MUTE,
    from,
    to,
    expect: 'LR37',
  })),
  {
    name: 'заглушение: нет отката',
    file: UNREAD,
    from: '    unreadStore.mutedIds = withMuted(requestId, prev);\n',
    to: '',
    expect: 'LR37',
  },
  {
    name: 'заглушение: счётчик вкладки яркий',
    file: CARD,
    from: ' class:mute={isMuted(id)}',
    to: '',
    expect: 'LR37',
  },
  {
    name: 'заглушение: строка ждёт ленту',
    file: ROW,
    from: 'unreadStore.loaded ? isMuted(id) : row.muted',
    to: 'row.muted',
    expect: 'LR38',
  },
  {
    name: 'заглушение: до сводки строка без него',
    file: ROW,
    from: 'unreadStore.loaded ? isMuted(id) : row.muted',
    to: 'isMuted(id)',
    expect: 'LR7',
  },
  {
    name: 'заглушение: чужой клиент не виден',
    file: UNREAD,
    from: "if (ev.scope !== 'draft') scheduleRefresh();",
    to: "if (ev.scope === 'read') scheduleRefresh();",
    expect: 'LR38',
  },
  ...[
    [
      'порог сообщений снят',
      SEARCH_STORE,
      '[...query].length >= MESSAGE_SEARCH_MIN && ',
      '',
      'LR39',
    ],
    [
      'фильтр остаётся',
      SIDEBAR,
      'class="filter" hidden={requestSearch.active}',
      'class="filter"',
      'LR39',
    ],
    [
      'сообщения выше заявок',
      SEARCH,
      '    {#if requests.items.length > 0}\n',
      '    {#each messages.items as m (m.messageId)}<p>{m.snippet}</p>{/each}\n    {#if requests.items.length > 0}\n',
      'LR39',
    ],
    [
      '«ещё» просит не ту секцию',
      SEARCH,
      'run(section, loadMoreHits)',
      "run('requests', loadMoreHits)",
      'LR39',
    ],
    ['«ещё» теряет фокус', SEARCH, '?? box)?.focus(', '?? box)?.contains(', 'LR39'],
    ['поиска не видно', SEARCH, 'label="Поиск"', 'label="Загрузка"', 'LR39'],
    ['«Ничего не найдено» нет', SEARCH, 'nothingFound()}', 'false}', 'LR39'],
    ['о части истории не сказано', SEARCH, '{#if messages.partial}', '{#if false}', 'LR39'],
    ['без связи видны находки', SEARCH, '  {#if offline}\n', '  {#if false}\n', 'LR39'],
    ['после связи не повторён', SEARCH, 'if (wasOffline && !offline)', 'if (false)', 'LR39'],
    ['предела ввода нет', SIDEBAR, '      maxlength={REQUEST_SEARCH_MAX}\n', '', 'LR39'],
    ['поле не названо', MATCH, "author: 'Автор'", "author: ''", 'LR40'],
    ['видимое названо второй раз', ROW, 'match && subjectAt < 0', 'match', 'LR40'],
    ['в подписи строки поля нет', ROW, 'hiddenField ? `', 'false ? `', 'LR40'],
    ['номер не подсвечен', ROW, "match?.field === 'number' && found", 'false', 'LR40'],
    ['предмет не подсвечен', ROW, "if (match.field === 'subject')", 'if (false)', 'LR40'],
    [
      'обрезанное описание «видно»',
      MATCH,
      '!text.startsWith(upTo)',
      '!text.includes(found.match)',
      'LR40',
    ],
    [
      'совпадение в «Принтер не указан»',
      ROW,
      "      row.request.requestType !== 'cartridge_replace' &&\n",
      '',
      'LR40',
    ],
    [
      'разметка исполняется',
      SEARCH,
      '>{parts.before}',
      '>{#if false}{@html parts.before}{/if}{parts.before}',
      'LR40',
    ],
    ['сообщение без подсветки', SEARCH, "{#if parts.match !== ''}", '{#if false}', 'LR40'],
    [
      'день не назван',
      SEARCH,
      'return day === time ? time : `${day}, ${time}`;',
      'return time;',
      'LR40',
    ],
    [
      'сбой сообщений прячет заявки',
      SEARCH,
      '    {#if requests.items.length > 0}\n',
      '    {#if requests.items.length > 0 && !messages.error}\n',
      'LR41',
    ],
    [
      'сбой назван чужим',
      SEARCH,
      "'Не удалось выполнить поиск по сообщениям.'",
      "'Не удалось выполнить поиск по заявкам.'",
      'LR41',
    ],
    [
      '«Повторить» просит обе',
      SEARCH,
      'run(section, retrySearch)',
      "(run(section, retrySearch), requestSearch.active && (requests.error = true), retrySearch('requests'))",
      'LR41',
    ],
    [
      'сбой считается пустотой',
      SEARCH_STORE,
      '!sec.error && !sec.partial',
      '!sec.partial',
      'LR41',
      'sec.hidden || (sec.answered',
      'sec.hidden || ((sec.answered || sec.error)',
    ],
    [
      'заявка на прежней вкладке',
      SEARCH,
      "openRequest(id, { tab: 'info' })",
      'openRequest(id)',
      'LR42',
    ],
    ['сообщение без места', SEARCH, ', seq: it.seq }', ' }', 'LR42'],
    [
      'щелчок снимает поиск',
      SEARCH,
      "onopen={() => openRequest(id, { tab: 'info' })}",
      "onopen={() => (openRequest(id, { tab: 'info' }), onescape())}",
      'LR42',
    ],
    ['↓ из поля не ведёт', SIDEBAR, '      ondown={() => results?.focusFirst()}\n', '', 'LR42'],
    ['↓ не слышит поле', SEARCH_BAR, "e.key === 'ArrowDown' && ondown", 'false', 'LR42'],
    [
      'стрелки не доходят до сообщений',
      SEARCH,
      '[...all(REQUEST), ...all(MESSAGE)]',
      'all(REQUEST)',
      'LR42',
    ],
    ['выбор не виден', SEARCH, '            {selected}\n', '', 'LR42'],
    ['две остановки Tab', SEARCH, 'tabindex={id === tabStopId ? 0 : -1}', 'tabindex={0}', 'LR42'],
    [
      'место после поиска не возвращено',
      SIDEBAR,
      ' || requestSearch.active) return;',
      ') return;',
      'LR43',
    ],
    [
      'фокус после очистки потерян',
      SIDEBAR,
      "    side?.querySelector('input')?.focus();\n",
      '',
      'LR43',
    ],
    ['Esc в находках не слышен', SEARCH, "e.key === 'Escape'", 'false', 'LR43'],
    ['поле не следит за поиском', SIDEBAR, "if (!requestSearch.active) query = '';", '', 'LR43'],
    [
      'смена пользователя поиск не снимает',
      SEARCH_STORE,
      'registerUserScopedReset(clearRequestSearch);',
      '',
      'LR44',
    ],
    [
      'поздний ответ прежнему',
      SEARCH_STORE,
      '    }\n    if (mine !== token) return;\n    sec.loading = false;',
      '    }\n    sec.loading = false;',
      'LR44',
    ],
  ].map(([name, file, from, to, expect, from2, to2]) => ({
    name: `поиск: ${name}`,
    file,
    edits: from2
      ? [
          [from, to],
          [from2, to2],
        ]
      : [[from, to]],
    expect,
  })),
  ...[
    ['фокус остаётся на прежнем месте', VIEW, '{ ...place, focus: true }', 'place'],
    [
      'сводка ведёт на «Чат»',
      VIEW,
      "openList: () => showTab('requests')",
      "openList: () => showTab('chat')",
    ],
    ['трей считает открытый чат', VIEW, 'opened: openedRequest', 'opened: () => null'],
    ['тост не ведёт никуда', APP, 'onOpen={openNotify}', 'onOpen={() => {}}'],
  ].map(([name, file, from, to]) => ({
    name: `уведомления: ${name}`,
    file,
    from,
    to,
    expect: 'LR45',
  })),
  {
    // Уносят двое: реестр сбросов и пересозданный мост.
    name: 'уведомления: карточки прежнего пользователя',
    file: BOOT,
    from: '  resetUserScoped();\n',
    to: '',
    also: [[APP, [['{#key accountId}', '{#key 0}']]]],
    expect: 'LR45',
  },
  ...[
    ['«Новые заявки» видит Сотрудник', REASONS, ', staff: true }', ' }', 'LR46'],
    [
      'Менеджер не видит «Новых заявок»',
      REASONS,
      "requestsFeed.role === 'admin' || requestsFeed.role === 'manager'",
      "requestsFeed.role === 'admin'",
      'LR46',
    ],
    [
      'роль не следит за лентой',
      REASONS,
      "$derived(requestsFeed.role === 'admin' || requestsFeed.role === 'manager')",
      'true',
      'LR46',
    ],
    ['подсказка другая', REASONS, 'новые участники.', 'участники.', 'LR46'],
    ['подсказки не видно', REASONS, 'hint={r.hint}', '', 'LR46'],
    ['группа без названия', REASONS, '<legend>{g.title}</legend>', '', 'LR46'],
    [
      'пояснение прежнее',
      SETTINGS,
      `уведомления»),
          отдельной заявки — колокольчиком в её карточке.`,
      'уведомления»).',
      'LR46',
    ],
    [
      'группы под пояснением',
      SETTINGS,
      '<NotifyReasons {prefs} disabled={subLocked} onset={set} />\n        <p class="note">',
      '<p class="note">',
      'LR46',
      "      {:else if section === 'look'}",
      "        <NotifyReasons {prefs} disabled={subLocked} onset={set} />\n      {:else if section === 'look'}",
    ],
    [
      'две строки пишут одно поле',
      REASONS,
      '[r.key]: v }',
      "[r.key === 'notifReqOther' ? 'notifReqStatus' : r.key]: v }",
      'LR47',
    ],
    [
      'реакции заявок пишут поле чата',
      REASONS,
      "key: 'notifReqReactions'",
      "key: 'notifChatReactions'",
      'LR47',
    ],
    [
      'реакции пишут прежнее общее поле',
      SETTINGS,
      'onset={set}',
      "onset={(p) => set('notifChatReactions' in p ? { notifReactions: p.notifChatReactions } : p)}",
      'LR47',
    ],
    [
      'пишет все настройки',
      REASONS,
      'onset({ [r.key]: v })',
      'onset({ ...prefs, [r.key]: v })',
      'LR47',
    ],
    ['пишет прежнее значение', REASONS, '[r.key]: v }', '[r.key]: !v }', 'LR47'],
    [
      'показывает чужое значение',
      REASONS,
      'checked={prefs[r.key]}',
      'checked={prefs.notifSound}',
      'LR47',
    ],
    ['об отказе молчит', SETTINGS, 'failed = s.failed;', '', 'LR48'],
    [
      'отказ не откатывает',
      SETTINGS,
      'prefs = s.prefs;',
      'if (!s.failed) prefs = s.prefs;',
      'LR48',
    ],
    [
      'общий выключатель групп не касается',
      SETTINGS,
      'offline || !prefs.notifEnabled',
      'offline',
      'LR49',
    ],
    [
      'без связи группы активны',
      SETTINGS,
      'offline || !prefs.notifEnabled',
      '!prefs.notifEnabled',
      'LR49',
    ],
    [
      'снятый общий гасит значения',
      REASONS,
      'checked={prefs[r.key]}',
      'checked={prefs[r.key] && !disabled}',
      'LR49',
    ],
    ['группы не слушают запрет', REASONS, '          {disabled}\n', '', 'LR49'],
  ].map(([name, file, from, to, expect, from2, to2]) => ({
    name: `настройки: ${name}`,
    file,
    edits: from2
      ? [
          [from, to],
          [from2, to2],
        ]
      : [[from, to]],
    expect,
  })),
  ...[
    [
      'об отказе не сказано',
      CREATE,
      "      showChatToast('error', result.field ? NOT_SENT : result.text);\n",
      '',
      'LR28',
    ],
    [
      'отказ по полю дословно',
      CREATE,
      'result.field ? NOT_SENT : result.text',
      'result.text',
      'LR28',
    ],
    [
      'пустая форма остаётся',
      REQUESTS,
      'if (form?.isEmpty()) creating = false;\n      else ',
      '',
      'LR50',
    ],
    [
      'введённое теряется',
      REQUESTS,
      'if (form?.isEmpty()) creating = false;',
      'if (true) creating = false;',
      'LR50',
    ],
    [
      'форма закрывает карточку',
      REQUESTS,
      '      focusSeen = asked;\n',
      '      focusSeen = asked;\n      return;\n',
      'LR50',
    ],
    [
      'убранная не возвращается',
      REQUESTS,
      '    creating = true;\n    shelved = false;\n',
      '    creating = true;\n',
      'LR50',
    ],
    [
      'убранная отправляется клавишами',
      CREATE,
      "currentTab() === 'requests' && !shelved",
      "currentTab() === 'requests'",
      'LR50',
    ],
    [
      'поданная убранной отнимает экран',
      CREATE,
      'if (!alive || shelved) {',
      'if (!alive) {',
      'LR50',
    ],
    [
      'поданная убранной остаётся',
      REQUESTS,
      '      if (result.shelved) creating = shelved = false;\n',
      '',
      'LR50',
    ],
    [
      'фокус уходит под окно',
      CARD,
      '    if (coveredByDialog(tablist)) return refocusDialog();\n',
      '',
      'LR50',
    ],
    ['фокус потерян рядом с окном', CARD, 'return refocusDialog();', 'return;', 'LR50'],
    [
      'раздел стрелкой без отметки',
      APP,
      'focusFromKeyboard(tablist',
      '((el) => el?.focus())(tablist',
      'LR51',
    ],
    [
      'вкладка карточки без отметки',
      CARD,
      'focusFromKeyboard(selectedTab())',
      'focusTab()',
      'LR51',
    ],
    ['отметка не снимается', GUARD, 'el.removeAttribute(KEEP)', '{}', 'LR51'],
    ['поле не спрашивает об окне', GUARD, 'return !coveredByDialog(el);', 'return true;', 'LR51'],
    ['смотрит на нижнее окно', GUARD, 'dialogs[dialogs.length - 1]', 'dialogs[0]', 'LR51'],
    ['файл мимо раздела достаётся webview', APP, '  ondrop={refuseStrayFiles}\n', '', 'LR53'],
    [
      'файл мимо раздела: вид «можно»',
      APP,
      "    e.dataTransfer.dropEffect = 'none';\n",
      '',
      'LR53',
    ],
    [
      'потерянный из истории не открывается',
      FILES,
      "if (item) activate(item, active ? 'active' : 'deleted');",
      'q.open(attachmentId);',
      'LR18',
    ],
    [
      'карточка открытой заявки висит',
      BRIDGE,
      '        if (focused) untrack(dropSeenRequest);\n',
      '',
      'LR56',
    ],
    [
      'миниатюра не возвращается',
      TILE,
      'if (disabledWhy === undefined) thumbFailed = false;',
      '',
      'LR54',
    ],
    [
      'вкладка не слушает фокус от Rust',
      APP,
      "        if (typeof visible === 'boolean') nativeFocus = visible;\n",
      '',
      'LR55',
    ],
    [
      'фокус DOM главнее',
      APP,
      "return nativeFocus ?? (document.visibilityState === 'visible' && document.hasFocus());",
      "return document.visibilityState === 'visible' && document.hasFocus();",
      'LR55',
    ],
    ['«Вложения» глушатся вместе со всеми', APP, 'e.defaultPrevented || ', '', 'LR53'],
    [
      'перетаскивание текста запрещено',
      APP,
      "!e.dataTransfer?.types.includes('Files')",
      '!e.dataTransfer',
      'LR53',
    ],
    [
      'окна заявок остаются на экране',
      REQUESTS,
      "  setSurface(() => currentTab() === 'requests');\n",
      '',
      'LR52',
    ],
    [
      'просмотр файла остаётся на экране',
      FILES,
      "open={q.viewerOpen && currentTab() === 'requests'}",
      'open={q.viewerOpen}',
      'LR52',
    ],
    ['Editor не спрашивает', EDITOR, 'host && mayTakeFocus(host)', 'host', 'LR51'],
  ].map(([name, file, from, to, expect]) => ({
    name: `фокус: ${name}`,
    file,
    from,
    to,
    expect,
  })),
];

await gateMain({
  tag: TAG,
  scriptUrl: import.meta.url,
  mutants: MUTANTS,
  runCases,
  // Мутанты большей частью ждут таймеров, а рядом в lint никто не работает.
  workers: 6,
});
