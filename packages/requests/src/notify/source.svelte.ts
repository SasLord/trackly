// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Источник уведомлений заявок для Link (Фаза 57, D-14, D-16, D-17, D-26; UI-SPEC §9). Trackly его не
// запускает: там о чате заявки говорит chatNotifications.
//
// Сигнал сервера только будит: сообщения берутся im_sync, события - request_chat_events, оба с
// проверкой доступа (T-57-29-01). Источник слушает сокет сам и от открытого чата не зависит.
//
// Каждое сообщение и событие решается один раз. Отметка заявки (`handledSeq`, `handledAudit`)
// поднимается после любого решения, а не только после показа, и назад не идёт. При сбое чтения она
// остаётся на месте: пропущенное дочитает следующий сигнал.
import { getRequestsHost } from '../host';
import { requestsFeed as fetchFeed } from '../api';
import { requestTypeLabel } from '../labels';
import { requestChat } from '../chat/requestChatApi';
import { messageItem } from '../chat/requestNotifyText';
import type { RequestTab } from '../chat/tabStore.svelte';
import { toThreadEvents } from '../chat/threadEvent';
import { unreadStore } from '../chat/unreadStore.svelte';
import type { RequestChatEventDto, RequestFeedRowDto } from '../types';
import {
  freshReactions,
  isGoneMessage,
  messageKind,
  messageReason,
  reactionCards,
  syncChat,
  type ChangeSignal,
  type ChatDelta,
} from './messages';
import { eventReason } from './reason';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { onWsEvent, onWsResync, type WsEvent } from '@trackly/transport/ws';
import { apiCall } from '@trackly/transport/client';
import type { NotifyItem, NotifyKind, NotifyRequest } from '@trackly/chat/policies/notifyCards';
import { previewText } from '@trackly/chat/policies/preview';
import { isGoneOrForbidden } from '@trackly/chat/policies/sendPolicy';
import {
  dismissNotify,
  getNotifyStack,
  raiseItem,
  removeMessageCard,
  removeNotifyForRequest,
  updateCardText,
} from '@trackly/chat/stores/notifier.svelte';
import type { UnreadReaction } from '../chat/requestNotifyText';

/** Сигналы одной заявки за это время - одно чтение событий (T-57-29-03). */
export const EVENTS_DELAY_MS = 200;

export interface RequestNotifyDeps {
  /** Карточка заявки на экране и её вкладка; null - на экране не заявка (в том числе «Чат» Link). */
  open(): { requestId: number; tab: RequestTab } | null;
}

/** Показанное сообщение: по нему узнаём о правке и о просмотре упоминания. */
interface ShownMessage {
  rev: number;
  mentionUnseen: boolean;
}

interface Track {
  id: number;
  conversationId: number | null;
  /** Код типа; пусто - ещё не известен. */
  type: string;
  /** Изменения беседы без решения: в том числе те, что не удалось прочитать. */
  signals: ChangeSignal[];
  handledSeq: number;
  handledAudit: number;
  /** Последнее чтение событий не удалось. */
  eventsBehind: boolean;
  /** «Новая заявка»: сигнала не было, ждёт решения, решено. */
  announce: 'none' | 'wanted' | 'done';
  /** Событие реакции не называет ни автора, ни сообщения: их даёт изменение перед ним. */
  lastChange: ChangeSignal | null;
  reactionChanges: ChangeSignal[];
  /** Непрочитанные реакции, о которых решено. */
  reactions: Set<string>;
  readTo: number;
  /** Растёт с каждым сигналом о прочтении: ответ, начатый раньше, для решения уже стар. */
  reads: number;
  shown: Map<number, ShownMessage>;
  queue: Promise<void>;
  timer: ReturnType<typeof setTimeout> | null;
}

const EVERYTHING_KNOWN = Number.MAX_SAFE_INTEGER;
/** Пробивают заглушение, поэтому не уходят и при его включении (D-16). */
const LOUD: readonly NotifyKind[] = ['mention', 'reply', 'edit_mention', 'request_new'];
const OF_EVENTS: readonly NotifyKind[] = ['request_new', 'request_status', 'request_event'];

let deps: RequestNotifyDeps | null = null;
let started = 0;
let offs: Array<() => void> = [];
/** Сводка непрочитанного получена: до неё карточек нет. */
let ready = false;
/** Граница «старое - новое» в журнале; null - ещё нет или сервер её не шлёт. */
let floor: number | null = null;
/** Растёт со сбросом: граница нового пользователя берётся заново. */
let generation = $state(0);
const tracks = new Map<number, Track>();
/** Сообщения, о которых решено: объединение заявок даёт им новые номера. */
const decided = new Set<number>();

/** Чужих заявок не остаётся. Link при смене пользователя зовёт сам: resetUserScoped зовёт Trackly. */
export function resetRequestNotify(): void {
  for (const t of tracks.values()) {
    stopTimer(t);
    removeNotifyForRequest(t.id);
  }
  tracks.clear();
  decided.clear();
  ready = false;
  floor = null;
  generation += 1;
}

registerUserScopedReset(resetRequestNotify);

/**
 * Всё до этих отметок вошло в сводку после обрыва: отдельной карточкой оно не вернётся. `maxAuditId`
 * общий для всех заявок. Отметки только растут.
 */
export function raiseHandled(upTo: {
  maxAuditId: number;
  seqByRequest: Readonly<Record<number, number>>;
}): void {
  if (upTo.maxAuditId > 0) floor = Math.max(floor ?? 0, upTo.maxAuditId);
  for (const [id, seq] of Object.entries(upTo.seqByRequest)) {
    const t = track(Number(id));
    t.handledSeq = Math.max(t.handledSeq, seq);
    t.signals = t.signals.filter((s) => s.rev > seq);
  }
}

function track(id: number): Track {
  let t = tracks.get(id);
  if (!t) {
    t = {
      id,
      conversationId: null,
      type: '',
      signals: [],
      handledSeq: 0,
      handledAudit: 0,
      eventsBehind: false,
      announce: 'none',
      lastChange: null,
      reactionChanges: [],
      reactions: new Set(),
      readTo: 0,
      reads: 0,
      shown: new Map(),
      queue: Promise.resolve(),
      timer: null,
    };
    tracks.set(id, t);
  }
  return t;
}

/** Заявка та же, и пользователь тот же. */
const live = (t: Track): boolean => deps !== null && tracks.get(t.id) === t;

function stopTimer(t: Track): void {
  if (t.timer !== null) clearTimeout(t.timer);
  t.timer = null;
}

/** Задачи одной заявки - по очереди; сбой тихий. */
function enqueue(t: Track, task: (t: Track) => Promise<void>): void {
  t.queue = t.queue.then(() => (live(t) ? task(t) : undefined)).catch(() => {});
}

/** Читает заново, если за время чтения заявку где-то прочитали. */
async function settled<T>(t: Track, read: () => Promise<T>): Promise<T> {
  for (;;) {
    const before = t.reads;
    const res = await read();
    if (before === t.reads || !live(t)) return res;
  }
}

const cardsOf = (t: Track): NotifyItem[] => getNotifyStack().filter((i) => i.request?.id === t.id);

function dismissCards(t: Track, which: (i: NotifyItem) => boolean): void {
  for (const i of cardsOf(t)) if (which(i)) dismissNotify(i.key);
}

/** Доступ пропал: карточек нет, а отметки остаются - вернувшийся доступ давнего не покажет. */
function deny(t: Track): void {
  removeNotifyForRequest(t.id);
  t.shown.clear();
  t.handledSeq = Math.max(t.handledSeq, ...t.signals.map((s) => s.rev));
  t.signals = [];
  // Своих событий без доступа не прочитать: концом служит журнал на момент последней сводки.
  t.handledAudit = Math.max(t.handledAudit, unreadStore.maxAuditId);
  t.eventsBehind = false;
}

async function readRow(t: Track): Promise<RequestFeedRowDto | null> {
  const page = await fetchFeed({ group: 'all', requestIds: [t.id] });
  const row = page.items.find((r) => r.request.id === t.id) ?? null;
  if (row) t.type = row.request.requestType;
  return row;
}

/** Тип нужен только для подписи: без него карточка всё равно выходит. */
async function learnType(t: Track): Promise<void> {
  t.type ||= unreadStore.byRequest[t.id]?.requestType ?? '';
  if (t.type === '') await readRow(t).catch(() => null);
}

function raise(
  t: Track,
  item: Omit<NotifyItem, 'convId' | 'convKind' | 'convTitle' | 'count' | 'createdAt'>,
  place: Omit<NotifyRequest, 'id' | 'type'>,
  input: Pick<Parameters<typeof raiseItem>[1], 'event' | 'attention' | 'muted' | 'message'>,
): void {
  const open = deps?.open() ?? null;
  // Сообщения видны только на «Чате», статус и события - на любой вкладке заявки.
  const onScreen = open?.requestId === t.id && (input.message === undefined || open.tab === 'chat');
  raiseItem(
    {
      ...item,
      convId: 0,
      convKind: 'dm',
      convTitle: '',
      request: { id: t.id, type: t.type ? requestTypeLabel(t.type) : '', ...place },
      count: 1,
      createdAt: 0,
    },
    { ...input, open: onScreen },
  );
}

// ------------------------------------------------------------------ сообщения

/** Сверяет показанное с ответом сервера: удалённое и прочитанное уходит, правка видна. */
function applyDelta(t: Track, { conversation, messages }: ChatDelta): void {
  t.readTo = Math.max(t.readTo, conversation.lastReadSeq);
  // Переписка ушла в другую заявку: показанного сообщения здесь больше нет.
  if (messages.length === 0 && conversation.readOnly)
    dismissCards(t, (i) => !OF_EVENTS.includes(i.kind));
  for (const m of messages) {
    if (isGoneMessage(m)) {
      removeMessageCard(m.id);
      t.shown.delete(m.id);
      continue;
    }
    const was = t.shown.get(m.id);
    if (!was || m.rev < was.rev) continue;
    if (was.mentionUnseen && m.mentionUnseen !== true) {
      removeMessageCard(m.id);
      t.shown.delete(m.id);
      continue;
    }
    if (m.rev > was.rev) updateCardText(m.id, previewText(m.bodyJson, m.bodyText ?? ''));
    t.shown.set(m.id, { rev: m.rev, mentionUnseen: m.mentionUnseen === true });
  }
  removeNotifyForRequest(t.id, { seq: t.readTo });
  if (conversation.muted === true) dismissCards(t, (i) => !LOUD.includes(i.kind));
}

async function readMessages(t: Track): Promise<void> {
  const conv = t.conversationId;
  const batch = t.signals.slice();
  if (conv === null || batch.length === 0) return;
  const from = Math.max(0, Math.min(...batch.map((s) => s.rev)) - 1);
  const delta = await settled(t, async () => {
    const res = await syncChat(conv, from);
    if (res?.messages.some((m) => !m.isOwn)) await learnType(t);
    return res;
  });
  if (!live(t)) return;
  if (delta === null) {
    deny(t);
    return;
  }
  applyDelta(t, delta);
  for (const signal of batch) {
    // Пока шёл запрос, это изменение могло войти в сводку.
    if (!t.signals.includes(signal)) continue;
    for (const m of delta.messages) {
      const event = messageReason(m, signal, { decided: decided.has(m.id), readTo: t.readTo });
      if (m.seq === signal.rev) decided.add(m.id);
      if (event === null || !ready) continue;
      const attention = m.attention ?? null;
      if (event === 'edit_mention') removeMessageCard(m.id);
      t.shown.set(m.id, { rev: m.rev, mentionUnseen: m.mentionUnseen === true });
      raise(
        t,
        { ...messageItem(messageKind(event, attention), m), authorUserId: m.authorUserId },
        { tab: 'chat', seq: m.seq, conversationId: conv },
        {
          event,
          attention,
          muted: delta.conversation.muted === true,
          message: { id: m.id, readBase: t.readTo },
        },
      );
    }
    t.handledSeq = Math.max(t.handledSeq, signal.rev);
  }
  t.signals = t.signals.filter((s) => !batch.includes(s));
}

// -------------------------------------------------------------------- реакции

async function unreadReactions(conversationId: number): Promise<UnreadReaction[]> {
  const res = await apiCall<{ items?: UnreadReaction[] } | null>('im_reactions_unread', {
    conversationId,
  });
  if (!Array.isArray(res?.items)) throw new Error('im_reactions_unread: неверный ответ');
  return res.items;
}

/** Снятые и просмотренные реакции: карточки уходят, поставленная снова будет новой. */
function pruneReactions(t: Track, present: ReadonlySet<string>): void {
  for (const key of [...t.reactions]) if (!present.has(key)) t.reactions.delete(key);
  dismissCards(t, (i) => i.kind === 'reaction' && !present.has(i.key));
}

async function readReactions(t: Track): Promise<void> {
  const conv = t.conversationId;
  if (conv === null) return;
  const changes = t.reactionChanges.slice();
  const from = Math.max(0, Math.min(EVERYTHING_KNOWN, ...changes.map((c) => c.rev - 1)));
  const [delta, items] = await settled(t, () =>
    Promise.all([syncChat(conv, from), unreadReactions(conv), learnType(t)]),
  );
  if (!live(t)) return;
  if (delta === null) {
    deny(t);
    return;
  }
  t.reactionChanges = t.reactionChanges.filter((c) => !changes.includes(c));
  const cards = reactionCards(conv, items);
  pruneReactions(t, new Set(cards.map((c) => c.item.key)));
  const me = getRequestsHost().userId();
  for (const { actorUserId } of changes) {
    for (const { r, item } of freshReactions(cards, actorUserId, delta, t.reactions)) {
      t.reactions.add(item.key);
      if (!ready || (me !== null && r.reactorUserId === me)) continue;
      raise(
        t,
        { ...item, authorUserId: r.reactorUserId },
        { tab: 'chat', seq: r.seq, conversationId: conv },
        {
          event: 'reaction',
          attention: null,
          muted: delta.conversation.muted === true,
          message: { id: r.messageId, readBase: t.readTo },
        },
      );
    }
  }
}

// -------------------------------------------------------------------- события

/** Запись «Создана»: её прочтение снимает карточку «Новая заявка». */
function dropReadEvents(
  t: Track,
  events: readonly RequestChatEventDto[],
  readAuditId: number,
): void {
  removeNotifyForRequest(t.id, { auditId: readAuditId });
  const created = events.find((e) => eventReason(e.action) === 'created')?.auditId ?? null;
  if (created !== null && created <= readAuditId) dismissNotify(newKey(t.id));
}

const newKey = (id: number): string => `n:${id}`;

/** Доступ пропал - не сбой: повторять нечего. */
async function guarded<T>(t: Track, read: () => Promise<T>): Promise<T | null> {
  try {
    return await settled(t, read);
  } catch (e) {
    if (live(t) && isGoneOrForbidden(e)) {
      deny(t);
      return null;
    }
    throw e;
  }
}

async function readEvents(t: Track): Promise<void> {
  t.eventsBehind = true;
  const res = await guarded(t, () => requestChat.events(t.id));
  if (res === null || !live(t)) return;
  dropReadEvents(t, res.events, res.readAuditId);
  const me = getRequestsHost().userId();
  const lines = toThreadEvents(res.events, { meId: me });
  const isNew = (e: RequestChatEventDto): boolean =>
    e.auditId !== null && e.auditId > Math.max(t.handledAudit, floor ?? EVERYTHING_KNOWN);
  const worth = res.events.flatMap((e, i) => {
    const reason = eventReason(e.action);
    const line = lines[i]!;
    // «Создана» - это «Новая заявка». Рядовой «статус» - возврат из сервиса вместе с «Выполнена».
    if (reason === 'created' || (reason === 'status' && line.level === 'plain')) return [];
    if (!isNew(e) || line.own || (e.auditId ?? 0) <= res.readAuditId) return [];
    return [{ e, line, reason }];
  });
  const row = worth.length === 0 ? null : await readRow(t);
  if (!live(t)) return;
  for (const { e, line, reason } of worth) {
    // Пока читалась строка, событие могло войти в сводку.
    if (!row || row.request.requestType === 'ad_register' || !isNew(e)) continue;
    if (reason === 'status' && !row.involved) continue;
    const text = [line.text, line.request?.label, line.file && `«${line.file.name}»`]
      .filter(Boolean)
      .join(' ');
    const status = reason === 'status';
    raise(
      t,
      {
        key: `e:${e.auditId}`,
        kind: status ? 'request_status' : 'request_event',
        authorName: line.actor ?? '',
        authorUserId: e.actorUserId,
        text: status ? (line.comment ?? '') : text,
        ...(status ? { eventText: text } : {}),
      },
      { tab: 'chat', auditId: e.auditId! },
      {
        event: status ? 'request_status' : 'request_event',
        attention: null,
        muted: row.muted,
      },
    );
  }
  t.handledAudit = Math.max(t.handledAudit, ...res.events.map((e) => e.auditId ?? 0));
  t.eventsBehind = false;
}

function scheduleEvents(t: Track): void {
  // Окно не продлевается: частые сигналы не откладывают чтение бесконечно.
  t.timer ??= setTimeout(() => {
    t.timer = null;
    enqueue(t, readEvents);
  }, EVENTS_DELAY_MS);
}

async function readNew(t: Track): Promise<void> {
  if (t.announce !== 'wanted' || !ready) return;
  const page = await fetchFeed({ group: 'all', requestIds: [t.id] });
  if (!live(t)) return;
  t.announce = 'done';
  const row = page.items.find((r) => r.request.id === t.id);
  if (!row || page.role === 'employee' || row.request.requestType === 'ad_register') return;
  const { request } = row;
  const me = getRequestsHost().userId();
  // Старый сервер подавшего в событии не называет.
  if (me !== null && request.requestedByUserId === me) return;
  t.type = request.requestType;
  raise(
    t,
    {
      key: newKey(t.id),
      kind: 'request_new',
      authorName: request.requesterName ?? '',
      authorUserId: request.requestedByUserId,
      text: request.description?.trim() ?? '',
    },
    { tab: 'info', subject: request.printerName?.trim() || undefined },
    { event: 'request_new', attention: null, muted: row.muted },
  );
}

// ------------------------------------------------------------ сверка показанного

/** Перечитывает показанное: прочтение, удаление, правка, заглушение, доступ. Новых карточек не даёт. */
async function reconcile(t: Track): Promise<void> {
  if (cardsOf(t).length === 0) {
    t.shown.clear();
    return;
  }
  const conv = t.conversationId;
  if (conv !== null) {
    const revs = [...t.shown.values()].map((m) => m.rev - 1);
    const delta = await syncChat(conv, Math.max(0, Math.min(EVERYTHING_KNOWN, ...revs)));
    if (!live(t)) return;
    if (delta === null) {
      deny(t);
      return;
    }
    applyDelta(t, delta);
    if (cardsOf(t).some((i) => i.kind === 'reaction')) {
      const items = await unreadReactions(conv);
      if (!live(t)) return;
      pruneReactions(t, new Set(reactionCards(conv, items).map((c) => c.item.key)));
    }
  }
  if (!cardsOf(t).some((i) => OF_EVENTS.includes(i.kind))) return;
  const res = await guarded(t, () => requestChat.events(t.id));
  if (res !== null && live(t)) dropReadEvents(t, res.events, res.readAuditId);
}

function reconcileAll(): void {
  for (const t of tracks.values()) enqueue(t, reconcile);
}

/**
 * Заглушение включили или сняли, а часть сигналов до него прочитать не удалось: отметки поднимаются
 * до текущего конца без карточек, иначе следующий сигнал показал бы давнее (D-17).
 */
function skipUnread(t: Track): void {
  const missed = t.signals.slice();
  // Событие, чтение которого ещё не началось, пришло до переключения.
  if (t.timer !== null) {
    stopTimer(t);
    t.eventsBehind = true;
  }
  if (missed.length === 0 && !t.eventsBehind) return;
  enqueue(t, async () => {
    // Прочитанное, пока задача ждала очереди, решено обычным порядком.
    for (const s of missed) t.handledSeq = Math.max(t.handledSeq, s.rev);
    t.signals = t.signals.filter((s) => !missed.includes(s));
    if (!t.eventsBehind) return;
    const res = await guarded(t, () => requestChat.events(t.id));
    if (res === null || !live(t)) return;
    t.handledAudit = Math.max(t.handledAudit, ...res.events.map((e) => e.auditId ?? 0));
    t.eventsBehind = false;
  });
}

// -------------------------------------------------------------------- сигналы

function onNewRequest(ev: Extract<WsEvent, { type: 'new_request' }>): void {
  // В Link таких заявок нет до Фазы 58 (D-26): не спрашиваем и сервер.
  if (ev.requestType === 'ad_register') return;
  const me = getRequestsHost().userId();
  if (me !== null && (ev.requestedByUserId ?? null) === me) return;
  if (!ready) return;
  const t = track(ev.requestId);
  if (t.announce === 'done') return;
  t.announce = 'wanted';
  enqueue(t, readNew);
}

function onChanged(ev: Extract<WsEvent, { type: 'request_chat_changed' }>): void {
  const t = track(ev.requestId);
  t.conversationId = ev.conversationId;
  const signal = { rev: ev.rev, actorUserId: ev.actorUserId ?? null };
  t.lastChange = signal;
  if (ev.rev <= t.handledSeq || t.signals.some((s) => s.rev === ev.rev)) return;
  t.signals.push(signal);
  enqueue(t, readMessages);
}

function onState(ev: Extract<WsEvent, { type: 'request_chat_state' }>): void {
  if (ev.scope === 'draft') return;
  const t = ev.scope === 'reaction' ? track(ev.requestId) : tracks.get(ev.requestId);
  if (!t) return;
  t.conversationId = ev.conversationId;
  if (ev.scope === 'reaction') {
    if (t.lastChange) t.reactionChanges.push(t.lastChange);
    t.lastChange = null;
    enqueue(t, readReactions);
    return;
  }
  if (ev.scope === 'mute') skipUnread(t);
  else t.reads += 1;
  enqueue(t, reconcile);
}

function onEvent(ev: WsEvent): void {
  switch (ev.type) {
    case 'new_request':
      onNewRequest(ev);
      break;
    case 'request_chat_changed':
      onChanged(ev);
      break;
    case 'request_chat_state':
      onState(ev);
      break;
    case 'request_status_changed':
      wakeEvents(ev.requestId);
      break;
    case 'attachments_changed':
      if (ev.parentKind === 'request') wakeEvents(ev.parentId);
      break;
    case 'request_removed': {
      // Заявки больше нет: ответ на начатое чтение карточки не даст.
      const t = tracks.get(ev.requestId);
      if (!t) break;
      stopTimer(t);
      removeNotifyForRequest(t.id);
      tracks.delete(t.id);
      break;
    }
    case 'access_changed':
      reconcileAll();
      break;
  }
}

function wakeEvents(requestId: number): void {
  // До границы новое от старого не отличить; старый сервер её не шлёт вовсе.
  if (floor === null) return;
  const t = track(requestId);
  if (t.announce === 'wanted') enqueue(t, readNew);
  scheduleEvents(t);
}

/**
 * Запускает источник (повтор не плодит подписок); возвращает остановку. Нужны запущенные уведомитель
 * и `startUnreadRealtime`: граница событий приходит с первой сводкой непрочитанного.
 */
export function startRequestNotify(d: RequestNotifyDeps): () => void {
  started += 1;
  if (started === 1) {
    deps = d;
    offs = [
      onWsEvent(onEvent),
      // Ресинк тихий: пропущенное за обрыв идёт в сводку, здесь только сверка показанного.
      onWsResync(reconcileAll),
      $effect.root(() => {
        $effect(() => {
          void generation;
          if (!unreadStore.loaded) return;
          ready = true;
          if (floor === null && unreadStore.maxAuditId > 0) floor = unreadStore.maxAuditId;
        });
      }),
    ];
  }
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    started -= 1;
    if (started > 0) return;
    for (const off of offs) off();
    offs = [];
    resetRequestNotify();
    deps = null;
  };
}
