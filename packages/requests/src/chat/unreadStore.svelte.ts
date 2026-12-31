// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Счётчики непрочитанного в чатах заявок (Фаза 41.5 D-19, D-24; Фаза 56 D-09, D-11; Фаза 57 D-16).
// Один стор для Trackly и Link; заглушение хранит сервер, поэтому оно общее. Числа берутся
// ТОЛЬКО с сервера (request_chat_unread): открытие чата счётчик не трогает, он убывает, когда
// сообщение увидели и сервер принял прочтение. WS-соединение стор не открывает: его держат
// layout'ы (refcount-singleton в ws.ts).
import { onWsEvent, onWsResync } from '@trackly/transport/ws';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { unreadConvCount } from '@trackly/chat/policies/notifyBadge';
import { requestChat } from './requestChatApi';
import { getRequestsHost } from '../host';
import type { RequestChatUnreadItemDto } from '../types';

/** Непрочитанное одной заявки. `count` бывает 0: тогда в ней только упоминания или реакции. */
export type RequestUnread = Omit<RequestChatUnreadItemDto, 'requestId'>;

/** Значки строки заявки. */
export interface RequestBadges {
  count: number;
  mention: boolean;
  reaction: boolean;
  muted: boolean;
}

export const unreadStore = $state({
  byRequest: {} as Record<number, RequestUnread>,
  /** Заявки с непрочитанными сообщениями, в том числе заглушённые: счётчик меню Trackly. */
  requestsWithUnread: 0,
  /** Последняя запись журнала на момент ответа. */
  maxAuditId: 0,
  loaded: false,
  /** Переписка перенесена в новый чат; пока ответа не было - false: заглушать ещё нечего. */
  migrated: false,
  /** Заявки с отключёнными оповещениями (серверное состояние, на пользователя; D-G2/D-G3). */
  mutedIds: {} as Record<number, true>,
});

const muteInFlight = new Set<number>();

let token = 0;
/** Поколение пользователя: ответ прежнего ничего не меняет. */
let userEpoch = 0;
let timer: ReturnType<typeof setTimeout> | null = null;

/** Link при смене пользователя зовёт сам: `resetUserScoped` вызывает только Trackly. */
export function resetUnread(): void {
  token += 1;
  userEpoch += 1;
  if (timer !== null) {
    clearTimeout(timer);
    timer = null;
  }
  unreadStore.byRequest = {};
  unreadStore.requestsWithUnread = 0;
  unreadStore.maxAuditId = 0;
  unreadStore.loaded = false;
  unreadStore.migrated = false;
  unreadStore.mutedIds = {};
  muteInFlight.clear();
}

registerUserScopedReset(resetUnread);

export function unreadFor(requestId: number): number {
  return unreadStore.byRequest[requestId]?.count ?? 0;
}

export function isMuted(requestId: number): boolean {
  return unreadStore.mutedIds[requestId] === true;
}

export function requestBadges(requestId: number): RequestBadges {
  const row = unreadStore.byRequest[requestId];
  return {
    count: row?.count ?? 0,
    mention: (row?.mentions ?? 0) > 0,
    reaction: (row?.reactions ?? 0) > 0,
    muted: isMuted(requestId),
  };
}

/** Число заявок по правилу бесед чата; открытая сейчас на экране не считается. */
export function unreadRequestCount(openRequestId: number | null): number {
  const rows = Object.entries(unreadStore.byRequest).map(([key, row]) => ({
    id: Number(key),
    muted: isMuted(Number(key)),
    unreadCount: row.count,
    unreadMentionCount: row.mentions,
    unreadReactionCount: row.reactions,
  }));
  return unreadConvCount(rows, openRequestId);
}

function setRows(rows: Record<number, RequestUnread>): void {
  unreadStore.byRequest = rows;
  unreadStore.requestsWithUnread = Object.values(rows).filter((r) => r.count > 0).length;
}

/** Заявки больше нет: запись уходит сразу, ответ на прежний запрос её не вернёт. */
function dropRequest(requestId: number): void {
  token += 1;
  const rows = { ...unreadStore.byRequest };
  delete rows[requestId];
  setRows(rows);
  unreadStore.mutedIds = withMuted(requestId, false);
}

function withMuted(requestId: number, muted: boolean): Record<number, true> {
  const next = { ...unreadStore.mutedIds };
  if (muted) next[requestId] = true;
  else delete next[requestId];
  return next;
}

/** Оптимистично меняет «отключить оповещения» по заявке; при ошибке откатывает. */
export async function toggleMute(requestId: number, muted: boolean): Promise<boolean> {
  if (muteInFlight.has(requestId)) return false;
  muteInFlight.add(requestId);
  const mine = userEpoch;
  const prev = isMuted(requestId);
  unreadStore.mutedIds = withMuted(requestId, muted);
  try {
    await requestChat.mute(requestId, muted);
    return mine === userEpoch;
  } catch {
    if (mine !== userEpoch) return false;
    unreadStore.mutedIds = withMuted(requestId, prev);
    getRequestsHost().toast('error', 'Не удалось изменить оповещения');
    return false;
  } finally {
    if (mine === userEpoch) muteInFlight.delete(requestId);
  }
}

export async function refreshUnread(): Promise<void> {
  const mine = ++token;
  try {
    // Форму ответа проверяет requestChatApi: чужой ответ (страница вместо JSON) - ошибка.
    const res = await requestChat.unread();
    if (mine !== token) return;
    const rows: Record<number, RequestUnread> = {};
    const muted: Record<number, true> = {};
    if (res.migrated) {
      for (const { requestId, ...row } of res.items) rows[requestId] = row;
      for (const id of res.mutedRequestIds) muted[id] = true;
    }
    unreadStore.migrated = res.migrated;
    setRows(rows);
    unreadStore.maxAuditId = res.maxAuditId;
    unreadStore.mutedIds = muted;
    unreadStore.loaded = true;
  } catch {
    // Сбой сети не фатален: прежние числа остаются.
  }
}

function scheduleRefresh(): void {
  if (timer !== null) clearTimeout(timer);
  timer = setTimeout(() => {
    timer = null;
    void refreshUnread();
  }, 150);
}

export function startUnreadRealtime(): () => void {
  void refreshUnread();
  const off = onWsEvent((ev) => {
    switch (ev.type) {
      case 'request_chat_state':
        // Прочтение приходит с userId: null (его ждут и чужие галочки), своё от чужого не отличить.
        // Черновик непрочитанного не меняет.
        if (ev.scope !== 'draft') scheduleRefresh();
        break;
      case 'request_chat_changed':
      case 'request_status_changed':
      case 'attachments_changed':
      case 'new_request':
      case 'access_changed':
        scheduleRefresh();
        break;
      case 'request_removed':
        dropRequest(ev.requestId);
        scheduleRefresh();
        break;
    }
  });
  // D-08/D-09: ресинк тихо перечитывает сводку, тостов не показывает.
  const offResync = onWsResync(() => {
    void refreshUnread();
  });
  return () => {
    off();
    offResync();
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
  };
}
