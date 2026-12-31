// Разбор сообщений и реакций чата заявки для уведомлений (Фаза 56, D-10, D-11; Фаза 57, D-14).
// Одни правила у Trackly (chatNotifications) и Link (source). Каждое событие отвечает только за своё
// изменение `rev`, поэтому объединение заявок не даёт лавины (T-56-27-03).
import { apiCall } from '@trackly/transport/client';
import type { NotifyItem, NotifyKind } from '@trackly/chat/policies/notifyCards';
import type { NotifyAttention, NotifyEvent } from '@trackly/chat/policies/notifyPolicy';
import type { ImConversation, ImMessage } from '@trackly/chat/types';
import { reactionItem, type UnreadReaction } from '../chat/requestNotifyText';

export interface ChatDelta {
  conversation: ImConversation;
  messages: ImMessage[];
  /** Изменений слишком много: пришла только последняя страница. */
  reload?: boolean;
}

export interface ChatCursor {
  conversationId: number;
  rev: number;
}

/** Изменения бесед после `rev`; недоступной в ответе нет. Сбой и чужая форма ответа - ошибка. */
export async function syncChats(cursors: readonly ChatCursor[]): Promise<ChatDelta[]> {
  const ids = cursors.map((c) => c.conversationId);
  const res = await apiCall<{ conversations?: ChatDelta[] } | null>('im_sync', {
    cursors,
    conversationIds: ids,
  });
  if (!Array.isArray(res?.conversations)) throw new Error('im_sync: неверный ответ');
  const deltas = res.conversations.filter((c) => ids.includes(c?.conversation?.id));
  if (!deltas.every((d) => Array.isArray(d.messages))) throw new Error('im_sync: неверный ответ');
  return deltas;
}

/** Изменения одной беседы; null - доступа больше нет. */
export async function syncChat(conversationId: number, rev: number): Promise<ChatDelta | null> {
  return (await syncChats([{ conversationId, rev }]))[0] ?? null;
}

const HISTORY_PAGE = 100;

/** Сообщения `delta`, а если пришла только последняя страница - ещё и прежние до `rev`. */
export async function wholeDelta(delta: ChatDelta, rev: number): Promise<ImMessage[]> {
  let all = delta.messages;
  while (delta.reload && all.length > 0 && all[0]!.seq > rev + 1) {
    const page = await apiCall<{ messages?: ImMessage[] } | null>('im_history', {
      conversationId: delta.conversation.id,
      beforeSeq: all[0]!.seq,
      limit: HISTORY_PAGE,
    });
    if (!Array.isArray(page?.messages)) throw new Error('im_history: неверный ответ');
    const older = page.messages.filter((m) => m.seq < all[0]!.seq);
    if (older.length === 0) break;
    all = [...older, ...all];
  }
  return all;
}

/** Удалено или стёрто навсегда. */
export function isGoneMessage(m: ImMessage | undefined): boolean {
  return m?.deleted === true || m?.purged === true;
}

/** Событие «беседа изменилась до `rev`». */
export interface ChangeSignal {
  rev: number;
  actorUserId: number | null;
}

/** Повод этого события. После объединения последним идёт старое сообщение: оно не повод. */
export function messageReason(
  m: ImMessage,
  { rev, actorUserId }: ChangeSignal,
  known: { decided: boolean; readTo: number },
): NotifyEvent | null {
  if (m.isOwn || isGoneMessage(m)) return null;
  if (m.seq === rev) {
    if (m.movedFromRequestId != null || m.authorUserId !== actorUserId) return null;
    if (known.decided || m.seq <= known.readTo) return null;
    return 'message';
  }
  const mentioned = m.attention === 'mention' || m.attention === 'all';
  return mentioned && m.seq < rev && m.attentionRev === rev ? 'edit_mention' : null;
}

export function messageKind(event: NotifyEvent, attention: NotifyAttention): NotifyKind {
  if (event === 'edit_mention') return event;
  if (attention === 'reply') return 'reply';
  return attention === null ? 'message' : 'mention';
}

export interface ReactionCard {
  r: UnreadReaction;
  item: NotifyItem;
}

export function reactionCards(
  conversationId: number,
  items: readonly UnreadReaction[],
): ReactionCard[] {
  return items.map((r) => ({ r, item: reactionItem(conversationId, r) }));
}

/**
 * Новые реакции: их поставил сделавший изменение `actorUserId` и на сообщениях из `delta`. Прежние
 * непрочитанные молчат; снятие присылает то же событие, но сообщение в `delta` тогда другое.
 */
export function freshReactions(
  cards: readonly ReactionCard[],
  actorUserId: number | null,
  delta: ChatDelta,
  known: { has(key: string): boolean },
): ReactionCard[] {
  const touched = new Set(delta.messages.map((m) => m.id));
  return cards.filter(
    ({ r, item }) =>
      r.reactorUserId === actorUserId && touched.has(r.messageId) && !known.has(item.key),
  );
}
