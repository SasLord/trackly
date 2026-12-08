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
import type { ImConversation, ImFrame, ImMessage } from '../types';
import { chatConversations, upsertConversation } from './conversations.svelte';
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
  error: false,
  atBottom: true,
});

let token = 0;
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
  chatMessages.atBottom = true;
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
 * Завершается после первой загрузки (items и readSeqAtOpen заданы); при ошибке — false.
 */
export async function openConversation(id: number): Promise<boolean> {
  closeConversation();
  const mine = token;
  const summary = chatConversations.list.find((c: ImConversation) => c.id === id);
  const args: Record<string, number> = { conversationId: id };
  if (summary && summary.unreadCount > 0) args.aroundSeq = summary.lastReadSeq + 1;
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
    chatMessages.items = mergeMessages([], page.messages);
    chatMessages.hasOlder = page.hasOlder;
    chatMessages.hasNewer = page.hasNewer;
    chatMessages.readSeqAtOpen = summary
      ? summary.lastReadSeq
      : (highestSeq(chatMessages.items) ?? 0);
    chatMessages.error = false;
    chatMessages.loading = false;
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
  busy = true;
  const args =
    dir === 'older'
      ? { conversationId: id, beforeSeq: edge }
      : { conversationId: id, afterSeq: edge };
  try {
    const res = parseHistory(await getChatHost().call('im_history', args));
    if (mine !== token) return;
    if (!res) {
      chatMessages.error = true;
      return;
    }
    const merged = mergeMessages(chatMessages.items, res.messages);
    if (dir === 'older') {
      chatMessages.items = merged;
      chatMessages.hasOlder = res.hasOlder;
    } else {
      chatMessages.hasNewer = res.hasNewer;
      applyTrim(merged);
    }
    chatMessages.error = false;
  } catch {
    if (mine !== token) return;
    chatMessages.error = true;
  } finally {
    if (mine === token) busy = false;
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

/** Дельта открытой беседы: im_sync с курсором rev и conversationIds=[id]. */
export async function syncOpen(): Promise<void> {
  const id = chatMessages.conversationId;
  if (id === null) return;
  if (syncing) {
    syncDirty = true;
    return;
  }
  const mine = token;
  syncing = true;
  try {
    do {
      syncDirty = false;
      const res = await getChatHost().call('im_sync', {
        cursors: [{ conversationId: id, rev: maxRev(chatMessages.items) }],
        conversationIds: [id],
      });
      if (mine !== token) return;
      const list = (res as { conversations?: unknown } | null)?.conversations;
      if (!Array.isArray(list)) {
        chatMessages.error = true;
        return;
      }
      const entry = list.find(
        (e) => (e as { conversation?: { id?: unknown } } | null)?.conversation?.id === id,
      ) as { conversation: unknown; messages?: unknown; reload?: unknown } | undefined;
      if (!entry) return;
      upsertConversation(entry.conversation);
      const msgs =
        Array.isArray(entry.messages) && entry.messages.every(isMessage) ? entry.messages : null;
      if (!msgs) {
        chatMessages.error = true;
        return;
      }
      if (entry.reload === true) {
        // Пустое окно при reload не заменяет локальную копию (беседа только для чтения, ADR §8).
        if (msgs.length > 0) {
          chatMessages.items = mergeMessages([], msgs);
          chatMessages.hasNewer = false;
          chatMessages.hasOlder = (lowestSeq(chatMessages.items) ?? 1) > 1;
        }
      } else if (!chatMessages.hasNewer && msgs.length > 0) {
        applyTrim(mergeMessages(chatMessages.items, msgs));
      }
      chatMessages.error = false;
    } while (syncDirty);
  } catch {
    if (mine !== token) return;
    chatMessages.error = true;
  } finally {
    if (mine === token) syncing = false;
  }
}

function onFrame(frame: ImFrame): void {
  if (frame.type === 'im_changed' && frame.conversationId === chatMessages.conversationId) {
    void syncOpen();
  }
}

/** Своё сообщение из ответа im_send: слияние по id и clientMsgId; вне хвоста окна не пишется. */
export function ingestLocal(message: ImMessage): void {
  if (chatMessages.conversationId !== message.conversationId || chatMessages.hasNewer) return;
  applyTrim(mergeMessages(chatMessages.items, [message]));
}

export function setAtBottom(flag: boolean): void {
  chatMessages.atBottom = flag;
}
