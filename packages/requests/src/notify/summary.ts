// Что изменилось в заявках за время обрыва связи (Фаза 57, D-16, D-17; UI-SPEC §9.5). Чистые правила:
// чтение, карточки и отметки - в source.
import { requestChat } from '../chat/requestChatApi';
import type { RequestUnread } from '../chat/unreadStore.svelte';
import type { RequestChatEventDto, RequestChatUnreadItemDto } from '../types';
import { SYNC_CURSOR_CAP } from '@trackly/chat/stores/notifier.svelte';
import type { NotifyEvent } from '@trackly/chat/policies/notifyPolicy';
import { isGoneOrForbidden } from '@trackly/chat/policies/sendPolicy';
import type { ImConversation, ImMessage } from '@trackly/chat/types';
import { isGoneMessage, syncChats, wholeDelta } from './messages';
import { eventReason } from './reason';

/** Столько запросов заявок идёт одновременно. */
const PARALLEL = 4;

/** Известное до обрыва. */
export interface KnownRequest {
  lastSeq: number;
  lastAuditId: number;
  mentions: number;
}

export interface RequestChange {
  item: RequestChatUnreadItemDto;
  /** Есть новые сообщения: обычные, упоминания или ответы. */
  messages: boolean;
  /** Среди нового могут быть упоминания и ответы: их надо прочитать. */
  mentions: boolean;
  events: boolean;
}

export function knownOf(rows: Readonly<Record<number, RequestUnread>>): Map<number, KnownRequest> {
  return new Map(
    Object.entries(rows).map(([id, { lastSeq, lastAuditId, mentions }]) => [
      Number(id),
      { lastSeq, lastAuditId, mentions },
    ]),
  );
}

/** Сравнивает ответ `request_chat_unread` с тем, что было известно до обрыва. */
export function requestsSince(
  before: (requestId: number) => KnownRequest,
  items: readonly RequestChatUnreadItemDto[],
): RequestChange[] {
  return items.flatMap((item) => {
    const was = before(item.requestId);
    const messages = item.lastSeq > was.lastSeq;
    const mentions = item.mentions > 0 && (messages || item.mentions > was.mentions);
    const events = item.lastAuditId > was.lastAuditId;
    return messages || mentions || events ? [{ item, messages, mentions, events }] : [];
  });
}

/** Поводы чужих непрочитанных событий с номерами от `after` (не включая) до `upTo`. */
export function newReasons(
  events: readonly RequestChatEventDto[],
  range: { after: number; upTo: number },
  who: { me: number | null; involved: boolean; staff: boolean },
): NotifyEvent[] {
  return events.flatMap((e): NotifyEvent[] => {
    if (e.auditId === null || e.auditId <= range.after || e.auditId > range.upTo) return [];
    if (who.me !== null && e.actorUserId === who.me) return [];
    const reason = eventReason(e.action);
    if (reason === 'created') return who.staff ? ['request_new'] : [];
    if (reason === 'status') return who.involved ? ['request_status'] : [];
    return ['request_event'];
  });
}

/** Ревизия, с которой сообщение стало поводом. */
export const calledAt = (m: ImMessage): number => m.attentionRev ?? m.seq;

/** Одно упоминание или ответ: после правки оно новое. */
export const callKey = (m: ImMessage): string => `${m.id}:${calledAt(m)}`;

/** Непросмотренные упоминания и ответы, появившиеся после `rev`. */
export function callsSince({ messages, conversation, rev }: ThreadNews): ImMessage[] {
  return messages.filter(
    (m) =>
      !m.isOwn &&
      !isGoneMessage(m) &&
      m.movedFromRequestId == null &&
      (m.attention === 'mention' || m.attention === 'reply' || m.attention === 'all') &&
      (m.seq > conversation.lastReadSeq || m.mentionUnseen === true) &&
      calledAt(m) > rev,
  );
}

/** Чужие непрочитанные сообщения с номерами от `after` (не включая) до `upTo`. */
export function unreadBetween(
  { messages, conversation }: ThreadNews,
  after: number,
  upTo: number,
): ImMessage[] {
  const from = Math.max(after, conversation.lastReadSeq);
  return messages.filter((m) => !m.isOwn && !isGoneMessage(m) && m.seq > from && m.seq <= upTo);
}

export interface ThreadNews {
  conversation: ImConversation;
  messages: ImMessage[];
  /** Ревизия, после которой читали. */
  rev: number;
}

export async function eachLimited<T>(
  list: readonly T[],
  run: (item: T) => Promise<void>,
): Promise<void> {
  const rest = [...list];
  const worker = async (): Promise<void> => {
    for (let next = rest.shift(); next !== undefined; next = rest.shift()) await run(next);
  };
  await Promise.all(Array.from({ length: PARALLEL }, worker));
}

/**
 * Сообщения заявок после `rev`; 0 - отметка неизвестна, читается от курсора прочтения. Итог каждой
 * заявки отдаётся сразу, null - доступа нет. Заявка, о которой `done` не позвали, не прочитана.
 */
export async function readThreads(
  asked: readonly { requestId: number; rev: number }[],
  done: (requestId: number, news: ThreadNews | null) => void,
): Promise<void> {
  const opened: { requestId: number; conversationId: number; rev: number }[] = [];
  await eachLimited(asked, async ({ requestId, rev }) => {
    try {
      const { conversation } = await requestChat.open(requestId);
      if (!conversation) done(requestId, null);
      else
        opened.push({
          requestId,
          conversationId: conversation.id,
          rev: rev || conversation.lastReadSeq,
        });
    } catch (e) {
      if (isGoneOrForbidden(e)) done(requestId, null);
    }
  });
  for (let i = 0; i < opened.length; i += SYNC_CURSOR_CAP) {
    const part = opened.slice(i, i + SYNC_CURSOR_CAP);
    const deltas = await syncChats(
      part.map(({ conversationId, rev }) => ({ conversationId, rev })),
    ).catch(() => null);
    if (deltas === null) continue;
    await eachLimited(part, async ({ requestId, conversationId, rev }) => {
      const delta = deltas.find((d) => d.conversation.id === conversationId);
      if (!delta) return done(requestId, null);
      const messages = await wholeDelta(delta, rev).catch(() => null);
      if (messages) done(requestId, { conversation: delta.conversation, messages, rev });
    });
  }
}
