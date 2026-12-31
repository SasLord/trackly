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
  RequestChatSearchResponseDto,
  RequestChatUnreadDto,
  RequestChatUnreadItemDto,
} from '../types';
import { expectShape, isDraft, isEvent, isNum, isObj, listOf } from '../shape';

/** Ответ request_chat_open с типами пакета чата. */
export type RequestChatOpened = Omit<RequestChatOpenDto, 'conversation' | 'draft'> & {
  conversation: ImConversation | null;
  draft: ImDraft | null;
};

const isEvents = (v: unknown): v is RequestChatEventDto[] => Array.isArray(v) && v.every(isEvent);

const isConversation = (v: unknown): v is ImConversation =>
  isObj(v) && isNum(v.id) && isNum(v.lastReadSeq) && isNum(v.unreadCount);

function isOpened(v: unknown): v is RequestChatOpened {
  if (!isObj(v) || !isEvents(v.events) || !isNum(v.readAuditId)) return false;
  if (v.state === 'not_migrated') return true;
  return (
    v.state === 'ok' && isConversation(v.conversation) && (v.draft == null || isDraft(v.draft))
  );
}

/** Поля фазы 57: старый сервер их не шлёт. */
const ITEM_DEFAULTS = {
  requestType: '',
  involved: false,
  mentions: 0,
  reactions: 0,
  lastSeq: 0,
  lastAuditId: 0,
};

type UnreadItem = Pick<RequestChatUnreadItemDto, 'requestId' | 'count'> &
  Partial<RequestChatUnreadItemDto>;
type UnreadAnswer = Pick<RequestChatUnreadDto, 'migrated' | 'mutedRequestIds'> & {
  items: UnreadItem[];
  maxAuditId?: number;
};

const isUnread = (v: unknown): v is UnreadAnswer =>
  isObj(v) &&
  typeof v.migrated === 'boolean' &&
  listOf(
    v.items,
    (i) =>
      isNum(i.requestId) &&
      isNum(i.count) &&
      Object.entries(ITEM_DEFAULTS).every(
        ([key, zero]) => i[key] === undefined || typeof i[key] === typeof zero,
      ),
  ) &&
  Array.isArray(v.mutedRequestIds) &&
  v.mutedRequestIds.every(isNum) &&
  (v.maxAuditId === undefined || isNum(v.maxAuditId));

const isStr = (v: unknown): v is string => typeof v === 'string';

const isFound = (v: unknown): v is RequestChatSearchResponseDto =>
  isObj(v) &&
  typeof v.hasMore === 'boolean' &&
  listOf(
    v.items,
    (i) =>
      isNum(i.messageId) &&
      isNum(i.requestId) &&
      isStr(i.requestType) &&
      isNum(i.seq) &&
      (i.authorName === null || isStr(i.authorName)) &&
      isNum(i.createdAtUtc) &&
      isStr(i.snippet) &&
      isNum(i.matchStart) &&
      isNum(i.matchLen),
  );

export interface RequestChatSearchParams {
  query: string;
  /** `messageId` последнего показанного: вернуть более старые. */
  beforeId?: number;
  /** От 1 до 20. */
  limit?: number;
}

async function checked<T>(
  name: string,
  args: Record<string, unknown>,
  ok: (v: unknown) => v is T,
): Promise<T> {
  return expectShape(name, await apiCall<unknown>(name, args), ok);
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
  unread: async (): Promise<RequestChatUnreadDto> => {
    const res = await checked('request_chat_unread', {}, isUnread);
    return {
      ...res,
      items: res.items.map((i) => ({ ...ITEM_DEFAULTS, ...i })),
      maxAuditId: res.maxAuditId ?? 0,
    };
  },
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
  /** Поиск по сообщениям доступных заявок; до переноса переписки ответ пустой. */
  search: (params: RequestChatSearchParams): Promise<RequestChatSearchResponseDto> =>
    checked('request_chat_search', { ...params }, isFound),
  /** До переноса переписки отвечает 404: в состоянии not_migrated не звать. */
  mute: (requestId: number, muted: boolean) =>
    apiCall<null>('request_chat_mute', { requestId, muted }),
};
