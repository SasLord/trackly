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
//
// После обрыва связи уведомитель собирает одну сводку на беседы и заявки (`RequestCatchUp`). Часть
// заявок сравнивается со снимком до обрыва, а сигналы, пришедшие тем временем, ждут её конца.
import { untrack } from 'svelte';
import { getRequestsHost } from '../host';
import { requestsFeed as fetchFeed } from '../api';
import { requestTypeLabel } from '../labels';
import { requestChat } from '../chat/requestChatApi';
import { messageItem } from '../chat/requestNotifyText';
import type { RequestTab } from '../chat/tabStore.svelte';
import { toThreadEvents } from '../chat/threadEvent';
import { unreadStore } from '../chat/unreadStore.svelte';
import type { RequestChatEventDto, RequestChatUnreadDto, RequestFeedRowDto } from '../types';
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
import {
  callKey,
  calledAt,
  callsSince,
  eachLimited,
  knownOf,
  newReasons,
  readThreads,
  requestsSince,
  unreadBetween,
  type KnownRequest,
  type RequestChange,
  type ThreadNews,
} from './summary';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { onWsEvent, onWsResync, type WsEvent } from '@trackly/transport/ws';
import { apiCall } from '@trackly/transport/client';
import type { NotifyItem, NotifyKind, NotifyRequest } from '@trackly/chat/policies/notifyCards';
import { previewText } from '@trackly/chat/policies/preview';
import { isGoneOrForbidden } from '@trackly/chat/policies/sendPolicy';
import type { NotifyEvent } from '@trackly/chat/policies/notifyPolicy';
import type { ImMessage } from '@trackly/chat/types';
import {
  decideRequest,
  dismissNotify,
  dropFromSummaries,
  getNotifyStack,
  raiseItem,
  removeMessageCard,
  removeNotifyForRequest,
  setRequestCatchUp,
  updateCardText,
  type RequestSummary,
} from '@trackly/chat/stores/notifier.svelte';
import type { UnreadReaction } from '../chat/requestNotifyText';

/** Сигналы одной заявки за это время - одно чтение событий (T-57-29-03). */
export const EVENTS_DELAY_MS = 200;
/** Дольше сводка после обрыва заявок не ждёт (T-57-30-03). */
export const CATCH_UP_MS = 5000;
/** Больше заявок ради сводки не читаем: остальные входят в неё без разбора поводов. */
const EVENTS_READ_MAX = 20;

export interface RequestNotifyDeps {
  /** Карточка заявки на экране и её вкладка; null - на экране не заявка (в том числе «Чат» Link). */
  open(): { requestId: number; tab: RequestTab } | null;
  catchUpMs?: number;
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
  /**
   * Упоминания за время обрыва не дочитаны: читать после `rev` (0 - неизвестно). Всё до `upTo` вошло
   * в сводку, обычным сообщением оттуда уже ничего не показываем.
   */
  owed: { rev: number; upTo: number } | null;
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
/** Упоминания и ответы, о которых решено: их находят и сигнал, и чтение после обрыва. */
const called = new Set<string>();

/** Непрочитанное до обрыва; null - первого ответа ещё не было. */
let known: Map<number, KnownRequest> | null = null;
/** Прошлая сводка не удалась: снимок не меняется, здесь `handledSeq` заявок на тот момент. */
let frozen: Map<number, number> | null = null;
/** Идёт сводка: сигналы ждут здесь. */
let held: WsEvent[] | null = null;

/** Одна попытка собрать часть заявок. */
interface CatchRun {
  /** Срок вышел, сводка кончилась или пользователь сменился: поздний ответ не нужен. */
  closed: boolean;
  answer: RequestChatUnreadDto | null;
  changes: RequestChange[];
  /** С какой ревизии читали сообщения заявки. */
  asked: Map<number, number>;
  threads: Map<number, ThreadNews | null>;
  reasons: Map<number, NotifyEvent[]>;
  summary: { requests: { id: number; type: string }[] };
}
let run: CatchRun | null = null;
/** Заявки показанных сводок; true - непрочитанное о них уже знает и стор. */
const summarized = new Map<number, boolean>();

/** Чужих заявок не остаётся. Link при смене пользователя зовёт сам: resetUserScoped зовёт Trackly. */
export function resetRequestNotify(): void {
  for (const t of tracks.values()) {
    stopTimer(t);
    removeNotifyForRequest(t.id);
  }
  tracks.clear();
  decided.clear();
  called.clear();
  for (const id of summarized.keys()) dropFromSummaries(id);
  summarized.clear();
  known = null;
  frozen = null;
  if (held) held = [];
  if (run) {
    run.closed = true;
    // Собранное для прежнего пользователя в сводку не попадёт.
    run.summary.requests = [];
  }
  run = null;
  ready = false;
  floor = null;
  generation += 1;
}

registerUserScopedReset(resetRequestNotify);

/**
 * Всё до этих отметок вошло в сводку после обрыва: отдельной карточкой оно не вернётся. `maxAuditId`
 * общий для всех заявок. Отметки только растут; у заявки с недочитанными упоминаниями она ждёт их.
 */
export function raiseHandled(upTo: {
  maxAuditId: number;
  seqByRequest: Readonly<Record<number, number>>;
}): void {
  if (upTo.maxAuditId > 0) floor = Math.max(floor ?? 0, upTo.maxAuditId);
  for (const [id, seq] of Object.entries(upTo.seqByRequest)) {
    const t = track(Number(id));
    if (t.owed) {
      t.owed.upTo = Math.max(t.owed.upTo, seq);
      continue;
    }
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
      owed: null,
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

/** «Прочитано» на карточке: до показанного, а не до конца (T-57-30-04). */
export async function markCardRead(card: NotifyRequest): Promise<void> {
  const { id, conversationId, seq, auditId } = card;
  try {
    if (conversationId !== undefined && seq !== undefined)
      await apiCall('im_mark_read', { conversationId, upToSeq: seq });
    if (auditId !== undefined) await requestChat.eventsRead(id, auditId);
  } catch {
    // Непрочитанное остаётся в счётчике.
  }
}

/** Доступ пропал: карточек нет, а отметки остаются - вернувшийся доступ давнего не покажет. */
function deny(t: Track): void {
  removeNotifyForRequest(t.id);
  dropFromSummaries(t.id);
  t.shown.clear();
  t.owed = null;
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

/** Сообщения видны только на «Чате», статус и события - на любой вкладке заявки. */
function onScreen(id: number, message: boolean): boolean {
  const open = deps?.open() ?? null;
  return open?.requestId === id && (!message || open.tab === 'chat');
}

function raise(
  t: Track,
  item: Omit<NotifyItem, 'convId' | 'convKind' | 'convTitle' | 'count' | 'createdAt'>,
  place: Omit<NotifyRequest, 'id' | 'type'>,
  input: Omit<Parameters<typeof raiseItem>[1], 'open'>,
): void {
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
    { ...input, open: onScreen(t.id, input.message !== undefined) },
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

function raiseMessage(
  t: Track,
  m: ImMessage,
  event: NotifyEvent,
  { conversation }: Pick<ChatDelta, 'conversation'>,
  catchingUp = false,
): void {
  const attention = m.attention ?? null;
  if (event === 'edit_mention') removeMessageCard(m.id);
  t.shown.set(m.id, { rev: m.rev, mentionUnseen: m.mentionUnseen === true });
  raise(
    t,
    { ...messageItem(messageKind(event, attention), m), authorUserId: m.authorUserId },
    { tab: 'chat', seq: m.seq, conversationId: conversation.id },
    {
      event,
      attention,
      muted: conversation.muted === true,
      message: { id: m.id, readBase: Math.max(t.readTo, conversation.lastReadSeq) },
      catchingUp,
    },
  );
}

/** Упоминания и ответы за время обрыва - отдельными карточками, остальное остаётся сводке. */
function raiseCalls(t: Track, news: ThreadNews): void {
  t.conversationId = news.conversation.id;
  for (const m of callsSince(news)) {
    // Выключенные «Упоминания»: это обычное сообщение, его считает сводка.
    if (called.has(callKey(m)) || inSummary(t.id, 'message', news, m)) continue;
    called.add(callKey(m));
    raiseMessage(t, m, calledAt(m) === m.seq ? 'message' : 'edit_mention', news, true);
  }
}

/** Дочитывает упоминания, которые не успела или не смогла прочитать сводка; сбой - ошибка. */
async function payOwed(t: Track): Promise<void> {
  const { owed } = t;
  if (!owed) return;
  let news: ThreadNews | null | undefined;
  await readThreads([{ requestId: t.id, rev: owed.rev }], (_, got) => (news = got));
  if (news === undefined) throw new Error('упоминания не прочитаны');
  // За это время их могла дочитать следующая сводка.
  if (!live(t) || t.owed !== owed) return;
  if (news) raiseCalls(t, news);
  settleOwed(t);
}

function settleOwed(t: Track): void {
  if (!t.owed) return;
  t.handledSeq = Math.max(t.handledSeq, t.owed.upTo);
  t.owed = null;
  t.signals = t.signals.filter((s) => s.rev > t.handledSeq);
}

async function readMessages(t: Track): Promise<void> {
  await payOwed(t);
  if (!live(t)) return;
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
      if (m.attention && called.has(callKey(m))) continue;
      if (m.attention) called.add(callKey(m));
      raiseMessage(t, m, event, delta);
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
  // Пока шёл ответ, заявка могла войти в сводку.
  if (!live(t) || t.announce !== 'wanted') return;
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

// ------------------------------------------------------------ сводка после обрыва

/** Непрочитанное изменилось: снимок идёт за стором, пока связь есть и прошлая сводка удалась. */
function onUnread(rows: typeof unreadStore.byRequest, maxAuditId: number): void {
  ready = true;
  if (floor === null && maxAuditId > 0) floor = maxAuditId;
  if (known === null || (held === null && frozen === null)) known = knownOf(rows);
  // Прочитанная заявка уходит и из показанной сводки. Ответ стора мог быть старше сводки, поэтому
  // сначала стор должен о ней узнать.
  for (const [id, seen] of summarized) {
    if (rows[id]) summarized.set(id, true);
    else if (seen) {
      summarized.delete(id);
      dropFromSummaries(id);
    }
  }
}

/** Ревизия, до которой о сообщениях решено; 0 - неизвестна. */
const handledRev = (id: number): number =>
  frozen ? (frozen.get(id) ?? 0) : (tracks.get(id)?.handledSeq ?? 0);

/** Что об этой заявке было известно до обрыва. Полученное, но не прочитанное тогда - новое. */
function before(id: number): KnownRequest {
  const was = known?.get(id) ?? { lastSeq: 0, lastAuditId: 0, mentions: 0 };
  const t = tracks.get(id);
  const waiting = (t?.signals ?? [])
    .filter((s) => s.rev > (t?.owed?.upTo ?? 0))
    .map((s) => s.rev - 1);
  const events = Math.max(t?.handledAudit ?? 0, floor ?? 0);
  const behind = t !== undefined && (t.eventsBehind || t.timer !== null || t.announce === 'wanted');
  return {
    lastSeq: Math.min(Math.max(was.lastSeq, handledRev(id)), ...waiting),
    lastAuditId: behind ? events : Math.max(events, was.lastAuditId),
    mentions: t?.owed ? -1 : was.mentions,
  };
}

/** Входит ли повод в сводку: решает та же политика, что и карточку. */
function inSummary(id: number, event: NotifyEvent, news?: ThreadNews | null, m?: ImMessage) {
  const decision = decideRequest({
    event,
    attention: m?.attention ?? null,
    muted: news?.conversation.muted === true,
    open: onScreen(id, event === 'message'),
    catchingUp: true,
  });
  return decision?.summarize === true;
}

/** Читает всё нужное сводке. Готовое остаётся в `r`, даже если до конца не дошло. */
async function gather(r: CatchRun): Promise<void> {
  const answer = await requestChat.unread();
  if (r.closed) return;
  r.answer = answer;
  const muted = new Set(answer.mutedRequestIds);
  r.changes = requestsSince(before, answer.items);
  for (const { item, mentions } of r.changes) {
    if (!mentions) continue;
    const t = track(item.requestId);
    t.type ||= item.requestType;
    r.asked.set(t.id, t.owed ? t.owed.rev : handledRev(t.id) || before(t.id).lastSeq);
  }
  const me = getRequestsHost().userId();
  const staff = getRequestsHost().role() !== 'employee';
  const withEvents = r.changes.filter((c) => c.events && !muted.has(c.item.requestId));
  await Promise.all([
    readThreads(
      [...r.asked].map(([requestId, rev]) => ({ requestId, rev })),
      (id, news) => {
        if (r.closed) return;
        r.threads.set(id, news);
        if (news) raiseCalls(track(id), news);
      },
    ),
    eachLimited(withEvents.slice(0, EVENTS_READ_MAX), async ({ item }) => {
      const id = item.requestId;
      try {
        const { events, readAuditId } = await requestChat.events(id);
        const after = Math.max(before(id).lastAuditId, readAuditId);
        const range = { after, upTo: answer.maxAuditId };
        r.reasons.set(id, newReasons(events, range, { me, involved: item.involved, staff }));
      } catch (e) {
        if (isGoneOrForbidden(e)) r.reasons.set(id, []);
      }
    }),
  ]);
}

/** Есть ли в заявке новое, о котором говорит сводка. */
function worthSummary(r: CatchRun, { item, messages, events }: RequestChange): boolean {
  const id = item.requestId;
  const was = before(id);
  if (messages && item.lastSeq > was.lastSeq) {
    const news = r.threads.get(id);
    // Не прочитали: известно только, что новое есть.
    const plain = news
      ? unreadBetween(news, was.lastSeq, item.lastSeq).some((m) =>
          inSummary(id, 'message', news, m),
        )
      : news === undefined && inSummary(id, 'message');
    if (plain) return true;
  }
  if (!events || item.lastAuditId <= was.lastAuditId) return false;
  const reasons = r.reasons.get(id) ?? [
    ...(item.involved ? (['request_status'] as const) : []),
    'request_event' as const,
  ];
  return reasons.some((reason) => inSummary(id, reason));
}

async function collect(): Promise<RequestSummary | null> {
  if (known === null || !deps) return null;
  const r: CatchRun = {
    closed: false,
    answer: null,
    changes: [],
    asked: new Map(),
    threads: new Map(),
    reasons: new Map(),
    summary: { requests: [] },
  };
  run = r;
  let timer: ReturnType<typeof setTimeout> | undefined;
  const late = new Promise<void>((done) => {
    timer = setTimeout(done, deps?.catchUpMs ?? CATCH_UP_MS);
  });
  await Promise.race([gather(r).catch(() => {}), late]);
  clearTimeout(timer);
  if (r.closed || r.answer === null) return null;
  r.closed = true;
  const muted = new Set(r.answer.mutedRequestIds);
  r.summary.requests = r.changes
    .filter((c) => !muted.has(c.item.requestId) && worthSummary(r, c))
    .map(({ item }) => ({ id: item.requestId, type: requestTypeLabel(item.requestType) }));
  return r.summary;
}

/** Сводка решена, показана она или нет: вошедшее в неё отдельной карточкой не вернётся. */
function commit(s: RequestSummary): void {
  if (!run?.answer || run.summary !== s) return;
  const { answer, asked, threads } = run;
  const unread = new Set([...asked.keys()].filter((id) => !threads.has(id)));
  for (const t of tracks.values()) if (!unread.has(t.id)) settleOwed(t);
  for (const id of unread) track(id).owed ??= { rev: asked.get(id)!, upTo: 0 };
  for (const { requestId } of answer.items) {
    const t = track(requestId);
    // Заявка из ответа создана до него: сигнал «новая» о ней ничего не добавит.
    t.announce = 'done';
  }
  raiseHandled({
    maxAuditId: answer.maxAuditId,
    seqByRequest: Object.fromEntries(answer.items.map((i) => [i.requestId, i.lastSeq])),
  });
  known = knownOf(Object.fromEntries(answer.items.map((i) => [i.requestId, i])));
  frozen = null;
  run = null;
  for (const { id } of s.requests) summarized.set(id, unreadStore.byRequest[id] !== undefined);
}

/** Конец сводки при любом исходе. Без `commit` следующая сравнит с тем же снимком. */
function endCatchUp(): void {
  if (run) {
    run.closed = true;
    run = null;
    frozen ??= new Map([...tracks.values()].map((t) => [t.id, t.handledSeq]));
  }
  const waiting = held ?? [];
  held = null;
  for (const ev of waiting) dispatch(ev);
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
  if (held) held.push(ev);
  else dispatch(ev);
}

function dispatch(ev: WsEvent): void {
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
      dropFromSummaries(t.id);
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
  if (t.owed) enqueue(t, payOwed);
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
      // Пропущенное за обрыв идёт в сводку, здесь только сверка показанного.
      onWsResync(reconcileAll),
      $effect.root(() => {
        $effect(() => {
          void generation;
          if (!unreadStore.loaded) return;
          const { byRequest, maxAuditId } = unreadStore;
          untrack(() => onUnread(byRequest, maxAuditId));
        });
      }),
    ];
    setRequestCatchUp({
      begin: () => (held ??= []),
      collect,
      commit,
      end: endCatchUp,
    });
  }
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    started -= 1;
    if (started > 0) return;
    for (const off of offs) off();
    offs = [];
    setRequestCatchUp(null);
    resetRequestNotify();
    held = null;
    deps = null;
  };
}
