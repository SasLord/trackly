// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Счётчики непрочитанного в чатах заявок (Фаза 41.5 D-19, D-24; Фаза 56 D-09, D-11). Числа берутся
// ТОЛЬКО с сервера (request_chat_unread): открытие чата счётчик не трогает, он убывает, когда
// сообщение увидели и сервер принял прочтение. WS-соединение стор не открывает: его держат
// layout'ы (refcount-singleton в ws.ts).
import { onWsEvent, onWsResync } from '@trackly/transport/ws';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { pushToast } from '@trackly/kit/stores/toast.svelte';
import { requestChat } from './requestChatApi';

export const unreadStore = $state({
  byRequest: {} as Record<number, number>,
  requestsWithUnread: 0,
  loaded: false,
  /** Переписка перенесена в новый чат; пока ответа не было - false: заглушать ещё нечего. */
  migrated: false,
  /** Чат прежнего RequestChat; уходит вместе с ним (план 29). */
  activeChatRequestId: null as number | null,
  /** Заявки с отключёнными оповещениями (серверное состояние, на пользователя; D-G2/D-G3). */
  mutedIds: {} as Record<number, true>,
});

const muteInFlight = new Set<number>();

let token = 0;
let timer: ReturnType<typeof setTimeout> | null = null;

registerUserScopedReset(() => {
  token += 1;
  if (timer !== null) {
    clearTimeout(timer);
    timer = null;
  }
  unreadStore.byRequest = {};
  unreadStore.requestsWithUnread = 0;
  unreadStore.loaded = false;
  unreadStore.migrated = false;
  unreadStore.activeChatRequestId = null;
  unreadStore.mutedIds = {};
  muteInFlight.clear();
});

export function unreadFor(requestId: number): number {
  return unreadStore.byRequest[requestId] ?? 0;
}

export function isMuted(requestId: number): boolean {
  return unreadStore.mutedIds[requestId] === true;
}

function recount(): void {
  unreadStore.requestsWithUnread = Object.values(unreadStore.byRequest).filter((n) => n > 0).length;
}

export function setActiveChat(requestId: number | null): void {
  unreadStore.activeChatRequestId = requestId;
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
  const prev = isMuted(requestId);
  unreadStore.mutedIds = withMuted(requestId, muted);
  try {
    await requestChat.mute(requestId, muted);
    return true;
  } catch {
    unreadStore.mutedIds = withMuted(requestId, prev);
    pushToast('error', 'Не удалось изменить оповещения');
    return false;
  } finally {
    muteInFlight.delete(requestId);
  }
}

export async function refreshUnread(): Promise<void> {
  const mine = ++token;
  try {
    // Форму ответа проверяет requestChatApi: чужой ответ (страница вместо JSON) - ошибка.
    const res = await requestChat.unread();
    if (mine !== token) return;
    const map: Record<number, number> = {};
    const muted: Record<number, true> = {};
    if (res.migrated) {
      for (const i of res.items) {
        if (i.count > 0) map[i.requestId] = i.count;
      }
      for (const id of res.mutedRequestIds) muted[id] = true;
    }
    unreadStore.migrated = res.migrated;
    unreadStore.byRequest = map;
    recount();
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
        if (ev.scope === 'read' || ev.scope === 'mute' || ev.scope === 'events') scheduleRefresh();
        break;
      case 'request_chat_changed':
      case 'request_status_changed':
      case 'attachments_changed':
      case 'new_request':
      case 'access_changed':
      case 'request_removed':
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
