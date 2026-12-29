// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Отправка сообщений и неотправленное (D-11, D-12, CHT-09). Порядок send: запись в localStorage
// (ключ по пользователю) -> СИНХРОННО drafts.beginSend (снимок текста, пустой редактор) и
// элемент 'sending' -> только потом очередь беседы и im_send с ОДНИМ clientMsgId на все
// попытки (окно автоповтора около минуты). Успех: запись и элемент удалены, сообщение влито,
// drafts.clearAfterSend. То же, если ответ пропал, а сообщение уже в ленте. Не ушло: 'failed' («Повторить» / «Удалить»), текст в редактор не
// возвращается. После перезагрузки reconcileAll сверяет оставшиеся записи с последней
// страницей im_history по clientMsgId: нашлось — запись снимается, не нашлось — текст
// возвращается в черновик (сам не уходит). Если писать в беседу уже нельзя, поля ввода нет: сообщение
// остаётся «Не отправлено», а запись - до «Удалить». Из $effect вызывать через untrack.
import { parseAppError } from '@trackly/transport/errors';
import { newClientId, sendWithRetry } from '@trackly/transport/sendWithRetry';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import { bodyPlain, buildSendWire, mergeRestore } from '../policies/draftDoc';
import {
  CHAT_RETRY_DELAYS_MS,
  interruptibleSleep,
  isGoneOrForbidden,
  isRetryableForChat,
  isUnauthorized,
} from '../policies/sendPolicy';
import { getStorage, noteUser, pendingKey } from '../storage';
import type { ImMessage } from '../types';
import {
  chatDrafts,
  beginSend,
  clearAfterSend,
  endSend,
  isOutside,
  loadDrafts,
  peekText,
  restore,
} from './drafts.svelte';
import { chatMessages, ingestLocal, setOwnArrived } from './messages.svelte';
import { findConversation } from './openContext.svelte';
import { subscribeResync } from './realtime.svelte';
import type { ReplyTarget } from '../policies/replyPolicy';
import { clearReply, currentReply, restoreReply } from './reply.svelte';

/** Сколько открытие беседы ждёт сверку, если сети нет. */
export const RECONCILE_WAIT_MS = 3000;
/** Сколько ждать ответа других вкладок на вопрос «чьи это записи». */
export const TABS_WAIT_MS = 250;

export interface PendingMessage {
  clientMsgId: string;
  conversationId: number;
  /** Тело сообщения: обёртка документа `{"doc":…,"v":1}` (то, что уходит в im_send). */
  text: string;
  /** Проекция тела в обычный текст: показывается в оптимистичной строке. */
  previewText: string;
  status: 'sending' | 'failed';
  createdAtSec: number;
  /** Метка drafts.beginSend: что набрано позже неё, отправка не стирает. */
  sentStamp: number;
  /** Запись легла в хранилище: её исчезновение значит, что текст забрала другая вкладка. */
  stored: boolean;
  /** Оригинал ответа (RTE-06): уходит в im_send как replyToId; null — обычное сообщение. */
  replyToId: number | null;
  /** Снимок выбора ответа: возвращается в беседу, если сообщение удалили неотправленным (WR-05). */
  replyTarget: ReplyTarget | null;
}

interface StoredRecord {
  clientMsgId: string;
  conversationId: number;
  text: string;
  createdAtSec: number;
  /** Беседа вне im_draft_list: до её открытия черновик сервера неизвестен. */
  out?: true;
  /** Выбор ответа на момент отправки: после перезагрузки возвращается вместе с текстом (IN-04). */
  reply?: ReplyTarget | null;
}

function isReplyTarget(v: unknown): v is ReplyTarget {
  const r = v as Partial<ReplyTarget> | null;
  return (
    !!r &&
    typeof r === 'object' &&
    typeof r.id === 'number' &&
    typeof r.seq === 'number' &&
    typeof r.author === 'string' &&
    typeof r.snippet === 'string'
  );
}

export const chatPending = $state({
  items: [] as PendingMessage[],
  /** Нейтральный текст, если документ не удалось подготовить; поле ввода при этом не очищается. */
  sendError: null as string | null,
});

/** Сообщение при отказе зеркала схемы: причина — только в отладочном журнале, без содержимого. */
export const SEND_PREPARE_ERROR = 'Не удалось подготовить сообщение';

/** Что сделать, когда сообщение подтверждено сервером (очистить чипы файлов черновика). */
const sentHooks = new Map<string, () => void>();
/** Исход неизвестен (сообщение забрала другая вкладка): сверить чипы с сервером (WR-04). */
const unknownHooks = new Map<string, () => void>();

/** Снять показанную ошибку подготовки (начался новый ввод). */
export function clearSendError(): void {
  chatPending.sendError = null;
}

let session = 0;
let reconcilePromise: Promise<void> | null = null;
/** Записи, которые сверит открытие беседы: до него неизвестно, можно ли в неё писать, или не было связи. */
const postponed = new Map<number, StoredRecord[]>();
const chains = new Map<number, Promise<void>>();
let sleepOverride: ((ms: number) => Promise<void>) | null = null;

/** Подмена паузы между попытками (тесты); null возвращает настоящую. */
export function setPendingSleep(fn: ((ms: number) => Promise<void>) | null): void {
  sleepOverride = fn;
}

/** Побудка сна: событие online окна и открытие WebSocket (ресинк). */
function wakeSubscribe(cb: () => void): () => void {
  const g = globalThis as {
    addEventListener?: (t: string, h: () => void) => void;
    removeEventListener?: (t: string, h: () => void) => void;
  };
  g.addEventListener?.('online', cb);
  const offResync = subscribeResync(cb);
  return () => {
    g.removeEventListener?.('online', cb);
    offResync();
  };
}

function sleep(ms: number): Promise<void> {
  return sleepOverride ? sleepOverride(ms) : interruptibleSleep(ms, wakeSubscribe);
}

// Ключи пользователя (draft и pending) стирает сброс drafts.svelte: он запоминает id.
registerUserScopedReset(() => {
  session += 1;
  reconcilePromise = null;
  postponed.clear();
  chains.clear();
  sentHooks.clear();
  unknownHooks.clear();
  chatPending.items = [];
  chatPending.sendError = null;
});

function uid(): number | null {
  const id = getChatHost().userId();
  noteUser(id);
  return id;
}

function readStored(userId: number): StoredRecord[] {
  const raw = getStorage().get(pendingKey(userId));
  if (!raw) return [];
  try {
    const arr = JSON.parse(raw) as unknown;
    if (!Array.isArray(arr)) return [];
    const out: StoredRecord[] = [];
    for (const v of arr) {
      const r = v as Partial<StoredRecord> | null;
      if (
        r &&
        typeof r.clientMsgId === 'string' &&
        typeof r.conversationId === 'number' &&
        typeof r.text === 'string' &&
        typeof r.createdAtSec === 'number'
      ) {
        out.push({
          clientMsgId: r.clientMsgId,
          conversationId: r.conversationId,
          text: r.text,
          createdAtSec: r.createdAtSec,
          reply: isReplyTarget(r.reply) ? r.reply : null,
          ...(r.out === true ? { out: true as const } : {}),
        });
      }
    }
    return out;
  } catch {
    return [];
  }
}

function writeStored(userId: number, list: StoredRecord[]): void {
  if (list.length === 0) getStorage().remove(pendingKey(userId));
  else getStorage().set(pendingKey(userId), JSON.stringify(list));
}

function storeAdd(rec: StoredRecord): void {
  const id = uid();
  if (id === null) return;
  writeStored(id, [...readStored(id).filter((r) => r.clientMsgId !== rec.clientMsgId), rec]);
}

function storeRemove(userId: number | null, ids: string[]): void {
  if (userId === null || ids.length === 0) return;
  const drop = new Set(ids);
  writeStored(
    userId,
    readStored(userId).filter((r) => !drop.has(r.clientMsgId)),
  );
}

function setStatus(clientMsgId: string, status: PendingMessage['status']): void {
  const it = chatPending.items.find((m) => m.clientMsgId === clientMsgId);
  if (it) it.status = status;
}

function dropItem(clientMsgId: string): void {
  chatPending.items = chatPending.items.filter((m) => m.clientMsgId !== clientMsgId);
}

// ---- вкладки: записи неотправленного общие, а отправляет их та вкладка, что создала ----

interface TabMessage {
  t: 'who' | 'mine';
  ask: string;
  ids: string[];
}

let tabs: BroadcastChannel | null = null;
const asks = new Map<string, (ids: string[]) => void>();

function tabChannel(): BroadcastChannel | null {
  if (tabs !== null || typeof BroadcastChannel !== 'function') return tabs;
  tabs = new BroadcastChannel('trackly:chat:pending');
  tabs.onmessage = (e: MessageEvent) => {
    const m = e.data as Partial<TabMessage> | null;
    if (!m || typeof m.ask !== 'string' || !Array.isArray(m.ids)) return;
    if (m.t === 'mine') {
      asks.get(m.ask)?.(m.ids);
      return;
    }
    const wanted = m.ids;
    const ids = chatPending.items.map((i) => i.clientMsgId).filter((id) => wanted.includes(id));
    if (ids.length > 0) tabs?.postMessage({ t: 'mine', ask: m.ask, ids } satisfies TabMessage);
  };
  return tabs;
}

/** Какие из записей держат другие открытые вкладки. */
async function heldByOtherTabs(ids: string[]): Promise<Set<string>> {
  const held = new Set<string>();
  const ch = tabChannel();
  if (ch === null || ids.length === 0) return held;
  const ask = newClientId();
  asks.set(ask, (got) => got.forEach((id) => held.add(id)));
  ch.postMessage({ t: 'who', ask, ids } satisfies TabMessage);
  await new Promise<void>((resolve) => setTimeout(resolve, TABS_WAIT_MS));
  asks.delete(ask);
  return held;
}

function isStored(userId: number | null, clientMsgId: string): boolean {
  return userId !== null && readStored(userId).some((r) => r.clientMsgId === clientMsgId);
}

const CLAIMED = 'CLAIMED_ELSEWHERE';

async function deliver(
  item: PendingMessage,
  sess: number,
  userId: number | null,
  ready?: Promise<void>,
): Promise<void> {
  if (sess !== session) return;
  const host = getChatHost();
  let res: unknown;
  try {
    if (ready) await ready;
    res = await sendWithRetry(
      async () => {
        // Автора сервер берёт из сессии: попытка идёт только под тем, кто создал сообщение.
        if (sess !== session || host.userId() !== userId) {
          throw { code: 'SESSION_CHANGED', message: '' };
        }
        // Текст уже вернулся в черновик другой вкладки: отправить ещё и отсюда — дубль.
        if (item.stored && !isStored(userId, item.clientMsgId)) {
          throw { code: CLAIMED, message: '' };
        }
        return host.call('im_send', {
          conversationId: item.conversationId,
          clientMsgId: item.clientMsgId,
          doc: item.text,
          ...(item.replyToId !== null ? { replyToId: item.replyToId } : {}),
        });
      },
      { delaysMs: CHAT_RETRY_DELAYS_MS, sleep, isRetryable: isRetryableForChat },
    );
  } catch (e) {
    if (sess !== session) return;
    if (parseAppError(e).code === CLAIMED) {
      dropItem(item.clientMsgId);
      sentHooks.delete(item.clientMsgId);
      unknownHooks.get(item.clientMsgId)?.();
      unknownHooks.delete(item.clientMsgId);
      endSend(item.conversationId, item.sentStamp, false);
      return;
    }
    if (isUnauthorized(e)) host.onUnauthorized?.();
    // Ответ пропал, а сообщение дошло и уже в ленте: «Не отправлено» рядом с ним было бы неправдой.
    if (chatMessages.items.some((m) => m.isOwn && m.clientMsgId === item.clientMsgId)) {
      settle(item, userId);
      return;
    }
    setStatus(item.clientMsgId, 'failed');
    return;
  }
  if (sess !== session) return;
  settle(item, userId, (res as { message?: ImMessage } | null)?.message);
}

/** Сервер принял сообщение: запись, элемент и черновик больше не нужны. */
function settle(item: PendingMessage, userId: number | null, message?: ImMessage): void {
  dropItem(item.clientMsgId);
  storeRemove(userId, [item.clientMsgId]);
  if (message && typeof message === 'object') ingestLocal(message);
  sentHooks.get(item.clientMsgId)?.();
  sentHooks.delete(item.clientMsgId);
  unknownHooks.delete(item.clientMsgId);
  clearAfterSend(item.conversationId, item.sentStamp);
}

// Сообщение пришло в ленту уже после «Не отправлено». Уходящее ('sending') дождётся своего ответа.
setOwnArrived((ids) => {
  const done = chatPending.items.filter(
    (i) => i.status === 'failed' && ids.includes(i.clientMsgId),
  );
  for (const item of done) settle(item, uid());
});

function enqueue(item: PendingMessage, ready?: Promise<void>): void {
  // Сессия и пользователь — на момент постановки, а не на момент, когда дойдёт очередь.
  const sess = session;
  const userId = uid();
  const prev = chains.get(item.conversationId) ?? Promise.resolve();
  const next = prev.then(() => deliver(item, sess, userId, ready)).catch(() => {});
  chains.set(item.conversationId, next);
}

/**
 * Отправка черновика беседы документом; возвращает clientMsgId или null, если слать нечего или
 * документ не прошёл проверку (тогда поле не очищается, а `chatPending.sendError` несёт текст).
 * `attachmentIds` — готовые файлы-чипы (дописываются блоками attachment, кроме уже вставленных
 * в текст); `onSent` вызывается после подтверждения сервера.
 */
export function send(
  conversationId: number,
  opts: { attachmentIds?: number[]; onSent?: () => void; onUnknown?: () => void } = {},
): string | null {
  const draft = peekText(conversationId);
  const ids = opts.attachmentIds ?? [];
  if (draft.trim() === '' && ids.length === 0) return null;
  const wire = buildSendWire(draft, ids);
  if (!wire.ok) {
    // Причина — без содержимого сообщения.
    console.debug('chat: документ не прошёл проверку', wire.reason);
    chatPending.sendError = SEND_PREPARE_ERROR;
    return null;
  }
  chatPending.sendError = null;
  const text = wire.wire;
  const clientMsgId = newClientId();
  const createdAtSec = getChatHost().now();
  const userId = uid();
  tabChannel();
  // Оригинал запоминается в момент отправки: дальше беседа может выбрать другой ответ.
  const replyTarget = currentReply(conversationId);
  const replyToId = replyTarget?.id ?? null;
  storeAdd({
    clientMsgId,
    conversationId,
    text,
    createdAtSec,
    reply: replyTarget,
    ...(isOutside(conversationId) ? { out: true } : {}),
  });
  const snap = beginSend(conversationId, text);
  if (snap.text === '') {
    storeRemove(userId, [clientMsgId]);
    return null;
  }
  // Ответ снимается сразу (WR-05): пока сообщение в пути, следующее не должно уйти ответом на
  // тот же оригинал. При «Удалить» неотправленного он возвращается.
  if (replyTarget !== null) clearReply(conversationId);
  if (opts.onSent) sentHooks.set(clientMsgId, opts.onSent);
  if (opts.onUnknown) unknownHooks.set(clientMsgId, opts.onUnknown);
  const item: PendingMessage = {
    clientMsgId,
    conversationId,
    text: snap.text,
    previewText: bodyPlain(snap.text),
    status: 'sending',
    createdAtSec,
    sentStamp: snap.stamp,
    stored: isStored(userId, clientMsgId),
    replyToId,
    replyTarget,
  };
  chatPending.items.push(item);
  enqueue(item, snap.ready);
  return clientMsgId;
}

/** «Повторить»: тот же clientMsgId. */
export function retry(clientMsgId: string): void {
  const it = chatPending.items.find((m) => m.clientMsgId === clientMsgId);
  if (!it || it.status !== 'failed') return;
  it.status = 'sending';
  enqueue({ ...it });
}

/** «Удалить»: запись и локальная копия стираются. */
export function discard(clientMsgId: string): void {
  const it = chatPending.items.find((m) => m.clientMsgId === clientMsgId);
  if (!it || it.status !== 'failed') return;
  sentHooks.delete(clientMsgId);
  unknownHooks.delete(clientMsgId);
  dropItem(clientMsgId);
  storeRemove(uid(), [clientMsgId]);
  endSend(it.conversationId, it.sentStamp, true);
  if (it.replyTarget !== null && !findConversation(it.conversationId)?.readOnly) {
    restoreReply(it.conversationId, it.replyTarget);
  }
}

interface LastPage {
  own: Set<string>;
  complete: boolean;
}

interface HistoryShape {
  messages: ImMessage[];
  hasNewer: boolean;
}

function asHistory(v: unknown): HistoryShape {
  const r = v as { messages?: unknown; hasNewer?: unknown } | null;
  if (!r || !Array.isArray(r.messages)) throw new Error('im_history: неверный ответ');
  return { messages: r.messages as ImMessage[], hasNewer: r.hasNewer === true };
}

async function fetchLastPage(conversationId: number): Promise<LastPage> {
  const host = getChatHost();
  const ask = async (): Promise<HistoryShape> =>
    asHistory(await host.call('im_history', { conversationId, limit: 50 }));
  let res = await ask();
  if (res.hasNewer) res = await ask();
  const own = new Set<string>();
  for (const m of res.messages) {
    if (m && m.isOwn && typeof m.clientMsgId === 'string') own.add(m.clientMsgId);
  }
  return { own, complete: !res.hasNewer };
}

async function reconcileConversation(
  userId: number,
  conversationId: number,
  recs: StoredRecord[],
  sess: number,
  opening = false,
): Promise<void> {
  let page: LastPage;
  try {
    page = await fetchLastPage(conversationId);
  } catch (e) {
    if (sess === session && isGoneOrForbidden(e)) {
      storeRemove(
        userId,
        recs.map((r) => r.clientMsgId),
      );
      return;
    }
    // Сеть недоступна: записи ждут открытия беседы или следующего старта.
    if (sess === session) postponed.set(conversationId, recs);
    return;
  }
  if (sess !== session) return;
  const missing = (page.complete ? recs.filter((r) => !page.own.has(r.clientMsgId)) : recs)
    .map((r, i) => ({ r, i }))
    .sort((a, b) => a.r.createdAtSec - b.r.createdAtSec || a.i - b.i)
    .map((x) => x.r);
  if (missing.length > 0) {
    if (!chatDrafts.loaded && missing.some((r) => !r.out)) await loadDrafts();
    if (sess !== session) return;
    const known = findConversation(conversationId);
    const later = !opening && known === undefined && missing.some((r) => r.out);
    if (later || known?.readOnly) {
      const kept = new Set(missing.map((r) => r.clientMsgId));
      storeRemove(
        userId,
        recs.map((r) => r.clientMsgId).filter((x) => !kept.has(x)),
      );
      if (later) postponed.set(conversationId, missing);
      else showUnsent(missing);
      return;
    }
    // Тела — документы или прежний текст: склеиваются по порядку отправки.
    restore(
      conversationId,
      missing.map((r) => r.text).reduce((acc, t) => mergeRestore(acc, t)),
    );
    // Вернулся текст ответа — возвращается и выбор оригинала (последний из ответов, IN-04).
    const reply = missing
      .map((r) => r.reply ?? null)
      .filter((x) => x !== null)
      .at(-1);
    if (reply) restoreReply(conversationId, reply);
  }
  storeRemove(
    userId,
    recs.map((r) => r.clientMsgId),
  );
}

/** Писать в беседу нельзя: неотправленное прошлого запуска видно в ленте, пока его не удалят. */
function showUnsent(recs: StoredRecord[]): void {
  const shown = new Set(chatPending.items.map((i) => i.clientMsgId));
  for (const r of recs) {
    if (shown.has(r.clientMsgId)) continue;
    chatPending.items.push({
      clientMsgId: r.clientMsgId,
      conversationId: r.conversationId,
      text: r.text,
      previewText: bodyPlain(r.text),
      status: 'failed',
      createdAtSec: r.createdAtSec,
      sentStamp: 0,
      stored: true,
      replyToId: r.reply?.id ?? null,
      replyTarget: r.reply ?? null,
    });
  }
}

/** Сверяет отложенное, когда беседа открыта. */
async function reconcilePostponed(conversationId: number): Promise<void> {
  const userId = uid();
  const recs = postponed.get(conversationId);
  if (!recs || userId === null) return;
  postponed.delete(conversationId);
  // Часть могла забрать другая вкладка.
  const left = recs.filter((r) => isStored(userId, r.clientMsgId));
  if (left.length > 0) await reconcileConversation(userId, conversationId, left, session, true);
}

async function doReconcile(): Promise<void> {
  const sess = session;
  try {
    const userId = uid();
    if (userId === null) return;
    const live = new Set(chatPending.items.map((m) => m.clientMsgId));
    const orphans = readStored(userId).filter((r) => !live.has(r.clientMsgId));
    const held = await heldByOtherTabs(orphans.map((r) => r.clientMsgId));
    if (sess !== session) return;
    for (const id of held) live.add(id);
    const groups = new Map<number, StoredRecord[]>();
    for (const r of readStored(userId)) {
      if (live.has(r.clientMsgId)) continue;
      const g = groups.get(r.conversationId);
      if (g) g.push(r);
      else groups.set(r.conversationId, [r]);
    }
    await Promise.all(
      [...groups].map(([conv, recs]) => reconcileConversation(userId, conv, recs, sess)),
    );
  } catch {
    // сверка не должна падать наружу: записи остаются до следующего старта
  }
}

/** Сверка записей прошлого сеанса; параллельные вызовы делят один promise. */
export function reconcileAll(): Promise<void> {
  if (reconcilePromise === null) reconcilePromise = doReconcile();
  return reconcilePromise;
}

/**
 * Ждёт сверку не дольше timeoutMs (нет сети — открытие беседы не зависает). С `conversationId` -
 * ещё и сверку того, что было отложено до открытия этой беседы.
 */
export function awaitReconcile(
  timeoutMs: number = RECONCILE_WAIT_MS,
  conversationId?: number,
): Promise<void> {
  if (reconcilePromise === null) return Promise.resolve();
  const p = reconcilePromise.then(() =>
    conversationId === undefined ? undefined : reconcilePostponed(conversationId),
  );
  return new Promise<void>((resolve) => {
    const t = setTimeout(resolve, timeoutMs);
    void p.then(() => {
      clearTimeout(t);
      resolve();
    });
  });
}
