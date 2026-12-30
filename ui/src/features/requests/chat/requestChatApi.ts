// Операции чата заявки request_chat_* (Фаза 56). Форма ответа проверяется здесь: чужой ответ с кодом
// 200 (страница вместо JSON, старый сервер) обязан стать ошибкой, а не пустым чатом (T-56-26-03).
import { apiCall } from '@trackly/transport/client';
import type { ThreadPerson } from '@trackly/chat/policies/mentionList';
import type { ImConversation, ImDraft } from '@trackly/chat/types';
import type {
  RequestChatEventDto,
  RequestChatEventsDto,
  RequestChatOpenDto,
  RequestChatPeopleDto,
  RequestChatUnreadDto,
} from '@trackly/requests/types';

/** Ответ request_chat_open с типами пакета чата. */
export type RequestChatOpened = Omit<RequestChatOpenDto, 'conversation' | 'draft'> & {
  conversation: ImConversation | null;
  draft: ImDraft | null;
};

type Obj = Record<string, unknown>;

const isObj = (v: unknown): v is Obj => v !== null && typeof v === 'object';
const listOf = (v: unknown, ok: (x: Obj) => boolean): boolean =>
  Array.isArray(v) && v.every((x) => isObj(x) && ok(x));
const isNum = (v: unknown): v is number => typeof v === 'number';

const isEvents = (v: unknown): v is RequestChatEventDto[] =>
  listOf(v, (e) => typeof e.action === 'string' && isNum(e.atUtc));

const isConversation = (v: unknown): v is ImConversation =>
  isObj(v) && isNum(v.id) && isNum(v.lastReadSeq) && isNum(v.unreadCount);

const isDraft = (v: unknown): v is ImDraft =>
  isObj(v) && isNum(v.conversationId) && typeof v.body === 'string' && isNum(v.updatedAtUtc);

function isOpened(v: unknown): v is RequestChatOpened {
  if (!isObj(v) || !isEvents(v.events) || !isNum(v.readAuditId)) return false;
  if (v.state === 'not_migrated') return true;
  return (
    v.state === 'ok' && isConversation(v.conversation) && (v.draft == null || isDraft(v.draft))
  );
}

async function checked<T>(
  name: string,
  args: Record<string, unknown>,
  ok: (v: unknown) => v is T,
): Promise<T> {
  const res = await apiCall<unknown>(name, args);
  if (!ok(res)) throw new Error(`${name}: неверный ответ`);
  return res;
}

export const requestChat = {
  open: (requestId: number) => checked('request_chat_open', { requestId }, isOpened),
  events: (requestId: number) =>
    checked(
      'request_chat_events',
      { requestId },
      (v): v is RequestChatEventsDto => isObj(v) && isEvents(v.events) && isNum(v.readAuditId),
    ),
  /** До переноса переписки отвечает 404: в состоянии not_migrated не звать. */
  eventsRead: (requestId: number, upToAuditId: number) =>
    apiCall<null>('request_chat_events_read', { requestId, upToAuditId }),
  unread: () =>
    checked(
      'request_chat_unread',
      {},
      (v): v is RequestChatUnreadDto =>
        isObj(v) &&
        typeof v.migrated === 'boolean' &&
        listOf(v.items, (i) => isNum(i.requestId) && isNum(i.count)) &&
        Array.isArray(v.mutedRequestIds) &&
        v.mutedRequestIds.every(isNum),
    ),
  /** Люди для «@» в порядке сервера; участвующие в заявке - группа 0. */
  people: async (requestId: number): Promise<ThreadPerson[]> => {
    const { items } = await checked(
      'request_chat_people',
      { requestId },
      (v): v is RequestChatPeopleDto =>
        isObj(v) && listOf(v.items, (p) => isNum(p.userId) && typeof p.fullName === 'string'),
    );
    return items.map((p) => ({
      userId: p.userId,
      fullName: p.fullName,
      group: p.involved ? 0 : 1,
    }));
  },
  /** До переноса переписки отвечает 404: в состоянии not_migrated не звать. */
  mute: (requestId: number, muted: boolean) =>
    apiCall<null>('request_chat_mute', { requestId, muted }),
};
