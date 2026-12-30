// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Лента открытой беседы (CHT-08, D-06, ADR 0003 §6-§7): окно вокруг первого непрочитанного,
// листание вверх/вниз, дельта по im_changed через im_sync, слияние без дублей. Вызывающий из
// $effect оборачивает вызовы в untrack. Подписка на кадры — только через realtime.svelte.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import {
  FEED_CEILING,
  highestSeq,
  lowestSeq,
  maxRev,
  mergeMessages,
  trimToCeiling,
} from '../policies/merge';
import { shouldDropEdit } from '../policies/editPolicy';
import { requoteReplies } from '../policies/replyPolicy';
import { inWindow } from '../policies/threadEvents';
import type { ImConversation, ImFrame, ImMessage } from '../types';
import { upsertConversation } from './conversations.svelte';
import { chatEdit, cancelEdit } from './edit.svelte';
import { closeInfoIfDeleted } from './messageInfo.svelte';
import { forgetDeletedHits } from './messageSearch.svelte';
import { findConversation } from './openContext.svelte';
import { clearReply, currentReplyId } from './reply.svelte';
import {
  startChatRealtime,
  stopChatRealtime,
  subscribeFrames,
  subscribeResync,
} from './realtime.svelte';

export const chatMessages = $state({
  conversationId: null as number | null,
  items: [] as ImMessage[],
  hasOlder: false,
  hasNewer: false,
  /** lastReadSeq на момент открытия: якорь разделителя «Новые сообщения» (D-06). */
  readSeqAtOpen: 0,
  loading: false,
  /** Не удалась первая загрузка беседы. */
  error: false,
  /** Не удалась подгрузка истории вверх. */
  olderError: false,
  /** Не удалась дельта или подгрузка вниз: тихо, повтор по ресинку и прокрутке (D-09). */
  syncError: false,
  atBottom: true,
  /** Запрос «прокрутить к сообщению и подсветить» (переход по цитате ответа); n растёт на каждый. */
  focusReq: null as { seq: number; n: number } | null,
  /** До какого seq хвост догрузил extendToTime: это не новые сообщения, лента к ним не едет. */
  extendedSeq: 0,
});

let token = 0;
let focusN = 0;
/** Поколение окна: растёт при замене окна; страница или дельта к прежнему окну не вливается. */
let gen = 0;
/**
 * Курсор im_sync. Двигают его только страницы im_history и дельты im_sync: своё сообщение из
 * ответа im_send может иметь rev больше ещё не полученных чужих.
 */
let syncedRev = 0;
/** Сигнал пришёл во время первой загрузки: дельту запросить после неё. */
let syncAfterLoad = false;
let busy = false;
let syncing = false;
let syncDirty = false;
let offs: Array<() => void> = [];

function teardown(): void {
  for (const off of offs) off();
  offs = [];
}

function clear(): void {
  token += 1;
  gen += 1;
  syncedRev = 0;
  syncAfterLoad = false;
  busy = false;
  syncing = false;
  syncDirty = false;
  chatMessages.conversationId = null;
  chatMessages.items = [];
  chatMessages.hasOlder = false;
  chatMessages.hasNewer = false;
  chatMessages.readSeqAtOpen = 0;
  chatMessages.loading = false;
  chatMessages.error = false;
  chatMessages.olderError = false;
  chatMessages.syncError = false;
  chatMessages.atBottom = true;
  chatMessages.extendedSeq = 0;
  chatMessages.focusReq = null;
}

registerUserScopedReset(() => {
  const wasOpen = offs.length > 0;
  clear();
  if (wasOpen) {
    teardown();
    stopChatRealtime();
  }
});

function isMessage(m: unknown): m is ImMessage {
  if (!m || typeof m !== 'object') return false;
  const r = m as ImMessage;
  return typeof r.id === 'number' && typeof r.seq === 'number' && typeof r.rev === 'number';
}

function parseHistory(
  res: unknown,
): { messages: ImMessage[]; hasOlder: boolean; hasNewer: boolean } | null {
  const r = res as { messages?: unknown; hasOlder?: unknown; hasNewer?: unknown } | null;
  if (!r || !Array.isArray(r.messages) || !r.messages.every(isMessage)) return null;
  return { messages: r.messages, hasOlder: r.hasOlder === true, hasNewer: r.hasNewer === true };
}

function applyTrim(items: ImMessage[]): void {
  const t = trimToCeiling(items, FEED_CEILING, chatMessages.atBottom);
  chatMessages.items = t.items;
  if (t.trimmedOlder) chatMessages.hasOlder = true;
}

/**
 * Слияние принятых сообщений с окном и клиентские последствия изменения оригинала (D-04, D-06):
 * цитаты кэшированных ответов переписываются (ответ сам в дельту не попадает, rev растёт только у
 * оригинала), а выбранный в ReplyBar удалённый оригинал сбрасывается (T-50-16).
 * Удаление правимого сообщения сбрасывает режим правки без вызова сервера (план 09).
 */
/** Свои сообщения пришли в ленту: их clientMsgId. Неотправленное (pending.svelte) сверяется по ним. */
let ownArrived: ((ids: string[]) => void) | null = null;
export function setOwnArrived(fn: (ids: string[]) => void): void {
  ownArrived = fn;
}

function noteOwn(incoming: ImMessage[]): void {
  const ids = incoming.flatMap((m) => (m.isOwn && m.clientMsgId ? [m.clientMsgId] : []));
  if (ids.length > 0) ownArrived?.(ids);
}

function mergeAccepted(incoming: ImMessage[]): ImMessage[] {
  noteOwn(incoming);
  let merged = mergeMessages(chatMessages.items, incoming);
  for (const m of incoming) {
    const changed = m.deleted === true || m.purged === true || (m.editedAtUtc ?? null) !== null;
    if (!changed) continue;
    merged = requoteReplies(merged, m);
  }
  dropDeletedReply(incoming);
  return merged;
}

/** Выбранный в ReplyBar оригинал удалён: ответ сбрасывается (T-50-16). */
function dropDeletedReply(incoming: ImMessage[]): void {
  // Удалённое сообщение больше не правится: режим правки сбрасывается без вызова сервера (D-01).
  // Надгробие purged (Фаза 52) считается удалением и здесь, даже если `deleted` не выставлен.
  const asDeleted = incoming.map((m) => (m.purged === true ? { ...m, deleted: true } : m));
  if (shouldDropEdit(chatEdit.messageId, asDeleted)) cancelEdit();
  for (const m of incoming) {
    if ((m.deleted === true || m.purged === true) && currentReplyId(m.conversationId) === m.id) {
      clearReply(m.conversationId);
    }
  }
  // Снимки вне ленты — результаты поиска и «Информация» — не показывают удалённое (C-WR-05).
  const gone = incoming.filter((m) => m.deleted === true || m.purged === true).map((m) => m.id);
  if (gone.length > 0) {
    forgetDeletedHits(gone);
    closeInfoIfDeleted(gone);
  }
}

/** Заменяет окно целиком (открытие, переход в конец, reload). */
function replaceWindow(messages: ImMessage[], hasOlder: boolean, hasNewer: boolean): void {
  gen += 1;
  busy = false;
  chatMessages.items = mergeMessages([], messages);
  noteOwn(messages);
  chatMessages.hasOlder = hasOlder;
  chatMessages.hasNewer = hasNewer;
  syncedRev = maxRev(messages);
}

/** Закрывает ленту: очищает окно, снимает подписки; поздние ответы отбрасываются токеном. */
export function closeConversation(): void {
  const wasOpen = offs.length > 0;
  clear();
  if (wasOpen) {
    teardown();
    stopChatRealtime();
  }
}

/**
 * Открывает беседу: с непрочитанным — окно вокруг lastReadSeq + 1, иначе последняя страница.
 * Курсор берётся из переданной сводки (чат заявки), иначе из известной беседы. `aroundSeq` задаёт
 * окно сам (возврат на прежнее место): число - вокруг этого сообщения, null - последняя страница.
 * Завершается после первой загрузки (items и readSeqAtOpen заданы); при ошибке — false.
 */
export async function openConversation(
  id: number,
  opts: { summary?: ImConversation; aroundSeq?: number | null } = {},
): Promise<boolean> {
  closeConversation();
  const mine = token;
  const summary = opts.summary ?? findConversation(id);
  const args: Record<string, number> = { conversationId: id };
  if (opts.aroundSeq != null) args.aroundSeq = opts.aroundSeq;
  else if (opts.aroundSeq === undefined && summary && summary.unreadCount > 0) {
    args.aroundSeq = summary.lastReadSeq + 1;
  }
  chatMessages.conversationId = id;
  chatMessages.loading = true;
  startChatRealtime();
  offs = [subscribeFrames(onFrame), subscribeResync(() => void syncOpen())];
  try {
    const page = parseHistory(await getChatHost().call('im_history', args));
    if (mine !== token) return false;
    if (!page) {
      chatMessages.error = true;
      chatMessages.loading = false;
      return false;
    }
    replaceWindow(page.messages, page.hasOlder, page.hasNewer);
    chatMessages.readSeqAtOpen = summary
      ? summary.lastReadSeq
      : (highestSeq(chatMessages.items) ?? 0);
    chatMessages.error = false;
    chatMessages.loading = false;
    if (syncAfterLoad) {
      syncAfterLoad = false;
      void syncOpen();
    }
    return true;
  } catch {
    if (mine !== token) return false;
    chatMessages.error = true;
    chatMessages.loading = false;
    return false;
  }
}

async function page(dir: 'older' | 'newer'): Promise<void> {
  const id = chatMessages.conversationId;
  if (id === null || busy || chatMessages.loading) return;
  if (dir === 'older' ? !chatMessages.hasOlder : !chatMessages.hasNewer) return;
  const edge = dir === 'older' ? lowestSeq(chatMessages.items) : highestSeq(chatMessages.items);
  if (edge === null) return;
  const mine = token;
  const g = gen;
  busy = true;
  const setError = (v: boolean): void => {
    if (dir === 'older') chatMessages.olderError = v;
    else chatMessages.syncError = v;
  };
  const args =
    dir === 'older'
      ? { conversationId: id, beforeSeq: edge }
      : { conversationId: id, afterSeq: edge };
  try {
    const res = parseHistory(await getChatHost().call('im_history', args));
    if (mine !== token || g !== gen) return;
    if (!res) {
      setError(true);
      return;
    }
    const merged = mergeMessages(chatMessages.items, res.messages);
    noteOwn(res.messages);
    if (dir === 'older') {
      chatMessages.items = merged;
      chatMessages.hasOlder = res.hasOlder;
    } else {
      chatMessages.hasNewer = res.hasNewer;
      syncedRev = Math.max(syncedRev, maxRev(res.messages));
      applyTrim(merged);
      // Пока хвоста не было, дельты отбрасывались: сообщение могло прийти между ними и страницей.
      if (!res.hasNewer) void syncOpen();
    }
    setError(false);
  } catch {
    if (mine !== token || g !== gen) return;
    setError(true);
  } finally {
    if (mine === token && g === gen) busy = false;
  }
}

/** Подгружает страницу старше наименьшего seq окна. */
export function loadOlder(): Promise<void> {
  return page('older');
}

/** Дочитывает вниз от наибольшего seq окна. */
export function loadNewer(): Promise<void> {
  return page('newer');
}

/** Переход в конец: окно заменяется последней страницей. false — не удалось. */
export async function jumpToLatest(): Promise<boolean> {
  const id = chatMessages.conversationId;
  if (id === null || chatMessages.loading) return false;
  const mine = token;
  try {
    const res = parseHistory(await getChatHost().call('im_history', { conversationId: id }));
    if (mine !== token) return false;
    if (!res) {
      chatMessages.syncError = true;
      return false;
    }
    replaceWindow(res.messages, res.hasOlder, res.hasNewer);
    chatMessages.syncError = false;
    void syncOpen();
    return true;
  } catch {
    if (mine === token) chatMessages.syncError = true;
    return false;
  }
}

function requestFocus(seq: number): void {
  focusN += 1;
  chatMessages.focusReq = { seq, n: focusN };
}

/**
 * Переход к сообщению по seq (цитата ответа, RTE-06). Оригинал в окне — сразу просьба ленте
 * прокрутить и подсветить; вне окна — догрузка im_history вокруг seq, окно заменяется и только
 * потом просьба. Нет такого сообщения или сбой — false, лента не меняется.
 */
export async function jumpToMessage(conversationId: number, seq: number): Promise<boolean> {
  if (chatMessages.conversationId !== conversationId || chatMessages.loading) return false;
  if (chatMessages.items.some((m) => m.seq === seq)) {
    requestFocus(seq);
    return true;
  }
  const mine = token;
  try {
    const res = parseHistory(
      await getChatHost().call('im_history', { conversationId, aroundSeq: seq }),
    );
    if (mine !== token || !res) return false;
    if (!res.messages.some((m) => m.seq === seq)) return false;
    replaceWindow(res.messages, res.hasOlder, res.hasNewer);
    requestFocus(seq);
    void syncOpen();
    return true;
  } catch {
    return false;
  }
}

/**
 * Догружает окно до момента `atUtc` (переход к событию, Фаза 56). Страницы копятся в стороне и
 * вливаются разом: при сбое окно не меняется и ответ false. true - момент внутри окна.
 */
export async function extendToTime(atUtc: number): Promise<boolean> {
  const id = chatMessages.conversationId;
  if (id === null || chatMessages.loading || chatMessages.error) return false;
  const win = { hasOlder: chatMessages.hasOlder, hasNewer: chatMessages.hasNewer };
  const reached = (items: ImMessage[], w: { hasOlder: boolean; hasNewer: boolean }): boolean =>
    inWindow(atUtc, items[0]?.createdAtUtc ?? null, items.at(-1)?.createdAtUtc ?? null, w);
  if (reached(chatMessages.items, win)) return true;
  const older = !reached(chatMessages.items, { ...win, hasNewer: false });
  const edgeOf = older ? lowestSeq : highestSeq;
  const start = edgeOf(chatMessages.items);
  if (start === null) return false;
  const mine = token;
  const g = gen;
  let edge = start;
  let more = true;
  let got: ImMessage[] = [];
  try {
    while (
      more &&
      (got.length === 0 || !reached(got, { hasOlder: older && more, hasNewer: !older && more }))
    ) {
      const args = older
        ? { conversationId: id, beforeSeq: edge }
        : { conversationId: id, afterSeq: edge };
      const res = parseHistory(await getChatHost().call('im_history', args));
      if (mine !== token || g !== gen || !res) return false;
      got = mergeMessages(got, res.messages);
      const next = edgeOf(res.messages);
      // Пустая страница: дальше идти некуда, что бы ни говорил признак.
      more = (older ? res.hasOlder : res.hasNewer) && next !== null;
      if (next !== null) edge = next;
    }
  } catch {
    return false;
  }
  const now = edgeOf(chatMessages.items);
  // Край окна за это время обрезали или стёрли: вливание оставило бы дыру.
  if (now === null || (older ? now > start : now < start)) return false;
  const merged = mergeMessages(chatMessages.items, got);
  if (older) {
    chatMessages.items = merged;
    if (edge <= now) chatMessages.hasOlder = more;
    return true;
  }
  chatMessages.extendedSeq = Math.max(chatMessages.extendedSeq, edge);
  if (edge >= now) chatMessages.hasNewer = more;
  syncedRev = Math.max(syncedRev, maxRev(got));
  applyTrim(merged);
  if (!chatMessages.hasNewer) void syncOpen();
  return true;
}

/** Один запрос дельты; false — ответ негоден. Вызывающий проверяет токен. */
async function syncOnce(id: number, mine: number): Promise<boolean> {
  const g = gen;
  const res = await getChatHost().call('im_sync', {
    cursors: [{ conversationId: id, rev: syncedRev }],
    conversationIds: [id],
  });
  if (mine !== token) return true;
  const list = (res as { conversations?: unknown } | null)?.conversations;
  if (!Array.isArray(list)) return false;
  const entry = list.find(
    (e) => (e as { conversation?: { id?: unknown } } | null)?.conversation?.id === id,
  ) as { conversation: unknown; messages?: unknown; reload?: unknown } | undefined;
  // Комната без изменений в ответ не входит: это успех.
  if (!entry) return true;
  upsertConversation(entry.conversation);
  const msgs =
    Array.isArray(entry.messages) && entry.messages.every(isMessage) ? entry.messages : null;
  if (!msgs) return false;
  if (g !== gen) {
    // Окно заменили, пока шёл запрос: дельта к прежнему окну дала бы дыру.
    syncDirty = true;
    return true;
  }
  // Хвоста в окне нет: человек читает непрочитанное, ни дельта, ни reload окно не заменяют и новых
  // сообщений не дописывают. Изменения сообщений окна (удаление, правка, реакции) вливаются:
  // иначе удалённый текст остаётся на экране с рабочим меню (C-WR-04, D-06). Курсор не двигается.
  if (chatMessages.hasNewer) {
    const inWin = new Set(chatMessages.items.map((m) => m.id));
    const touched = msgs.filter((m) => inWin.has(m.id));
    if (touched.length > 0) chatMessages.items = mergeAccepted(touched);
    dropDeletedReply(msgs);
    return true;
  }
  if (entry.reload === true) {
    // Пустое окно при reload не заменяет локальную копию (беседа только для чтения, ADR §8).
    if (msgs.length > 0) {
      replaceWindow(msgs, (lowestSeq(msgs) ?? 1) > 1, false);
      dropDeletedReply(msgs);
    }
  } else if (msgs.length > 0) {
    syncedRev = Math.max(syncedRev, maxRev(msgs));
    applyTrim(mergeAccepted(msgs));
  }
  return true;
}

/** Дельта открытой беседы: im_sync с курсором rev и conversationIds=[id]. */
export async function syncOpen(): Promise<void> {
  const id = chatMessages.conversationId;
  // Первая загрузка не удалась: окна нет, беседу заново открывает оболочка.
  if (id === null || chatMessages.error) return;
  if (chatMessages.loading) {
    syncAfterLoad = true;
    return;
  }
  if (syncing) {
    syncDirty = true;
    return;
  }
  const mine = token;
  syncing = true;
  do {
    syncDirty = false;
    let ok: boolean;
    try {
      ok = await syncOnce(id, mine);
    } catch {
      ok = false;
    }
    if (mine !== token) return;
    chatMessages.syncError = !ok;
    // Сигнал, пришедший за время запроса, не теряется при любом исходе.
  } while (syncDirty);
  syncing = false;
}

function onFrame(frame: ImFrame): void {
  if (frame.type === 'im_changed' && frame.conversationId === chatMessages.conversationId) {
    void syncOpen();
  }
}

/**
 * Своё сообщение из ответа im_send: слияние по id и clientMsgId; курсор im_sync не двигает.
 * Хвоста в окне нет — переход в конец: иначе отправленное не видно и его шлют повторно.
 */
export function ingestLocal(message: ImMessage): void {
  if (chatMessages.conversationId !== message.conversationId || chatMessages.error) return;
  if (chatMessages.loading) {
    syncAfterLoad = true;
    return;
  }
  dropDeletedReply([message]);
  if (chatMessages.hasNewer) {
    void jumpToLatest();
    return;
  }
  const gap = message.seq > (highestSeq(chatMessages.items) ?? 0) + 1;
  applyTrim(mergeAccepted([message]));
  // Перед своим сообщением есть чужие, которых в ленте ещё нет: запросить их сразу.
  if (gap) void syncOpen();
}

/**
 * Результат im_react/im_edit/im_delete: сообщение уже есть в окне и обновляется на месте (ревью 50,
 * C-CR-01). В отличие от ingestLocal окно без хвоста не заменяется последней страницей: иначе
 * лента уезжает в конец, а курсор прочтения засчитывает неоткрытый промежуток. Сообщения вне
 * окна не добавляются, курсор im_sync не двигается, дельта не запрашивается.
 */
export function ingestUpdate(message: ImMessage): void {
  if (chatMessages.conversationId !== message.conversationId || chatMessages.error) return;
  if (chatMessages.loading) {
    syncAfterLoad = true;
    return;
  }
  dropDeletedReply([message]);
  if (!chatMessages.items.some((m) => m.id === message.id)) return;
  chatMessages.items = mergeAccepted([message]);
}

export function setAtBottom(flag: boolean): void {
  chatMessages.atBottom = flag;
}
