// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Присутствие пользователей (ONL-01): начальное состояние - POST im_presence_snapshot, дальше
// кадры im_presence и im_presence_batch. Пользователя нет в записи - состояние неизвестно, кружка нет (не offline).
// Только память. Обрыв связи (DSN-05): кружки держатся 30 с, потом скрываются до нового снимка.
import type { PresenceState } from '@trackly/link-design/presence';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import type { ImFrame, ImPresenceFrame } from '../types';
import {
  startChatRealtime,
  stopChatRealtime,
  subscribeFrames,
  subscribeResync,
} from './realtime.svelte';

/** Столько кружки живут после обрыва своего соединения. */
export const PRESENCE_LOST_GRACE_MS = 30_000;
/**
 * Паузы повтора снимка после отказа (WR-02): ресинк бывает только после обрыва или Lagged,
 * без повтора кружки не вернулись бы при живой связи. Дальше последней паузы не растёт.
 */
export const SNAPSHOT_RETRY_MS = [2000, 5000, 15_000];

export const chatPresence = $state({
  byUser: {} as Record<number, PresenceState>,
});

let started = 0;
let offs: Array<() => void> = [];
/** Токен гонок: применяется ответ только последнего запроса. */
let token = 0;
/** Кадры, пришедшие пока снимок в пути. */
let buffer: ImPresenceFrame[] | null = null;
let lostTimer: ReturnType<typeof setTimeout> | null = null;
/** Связь обрывалась, а нового снимка ещё не было. */
let stale = false;
let retryTimer: ReturnType<typeof setTimeout> | null = null;
/** Отказов подряд: индекс паузы в SNAPSHOT_RETRY_MS. */
let retryAttempt = 0;

export function presenceOf(userId: number): PresenceState | null {
  return chatPresence.byUser[userId] ?? null;
}

function apply(target: Record<number, PresenceState>, frame: ImPresenceFrame): void {
  if (frame.state === null) delete target[frame.userId];
  else target[frame.userId] = frame.state;
}

function cancelLost(): void {
  if (lostTimer !== null) clearTimeout(lostTimer);
  lostTimer = null;
}

function cancelRetry(): void {
  if (retryTimer !== null) clearTimeout(retryTimer);
  retryTimer = null;
}

function clearState(): void {
  token += 1;
  buffer = null;
  stale = false;
  cancelLost();
  cancelRetry();
  retryAttempt = 0;
  chatPresence.byUser = {};
}

registerUserScopedReset(clearState);

/** Отсутствие маршрута у старого сервера: повтор бесполезен, ждём ресинка. */
function isMissingRoute(e: unknown): boolean {
  const code = (e as { code?: unknown } | null)?.code;
  return code === 'HTTP_404' || code === 'NOT_FOUND';
}

/**
 * Заменяет состояние снимком; отказ глотается. Повтор - по паузам SNAPSHOT_RETRY_MS (WR-02),
 * кроме 404 старого сервера; новый снимок, обрыв и остановка отменяют повтор.
 */
async function loadSnapshot(): Promise<void> {
  cancelRetry();
  const mine = ++token;
  const pending: ImPresenceFrame[] = [];
  buffer = pending;
  let users: Array<{ userId?: unknown; state?: unknown } | null> | null = null;
  let retry = true;
  try {
    const res = await getChatHost().call('im_presence_snapshot', {});
    const raw = (res as { users?: unknown } | null)?.users;
    if (Array.isArray(raw)) users = raw;
  } catch (e) {
    retry = !isMissingRoute(e);
  }
  if (mine !== token) return;
  buffer = null;
  if (users === null && retry) {
    const delay = SNAPSHOT_RETRY_MS[Math.min(retryAttempt, SNAPSHOT_RETRY_MS.length - 1)];
    retryAttempt += 1;
    retryTimer = setTimeout(() => {
      retryTimer = null;
      void loadSnapshot();
    }, delay);
  }
  if (users !== null) retryAttempt = 0;
  // Без снимка прежнее состояние годится, только если связь не обрывалась.
  if (users === null && !stale) return;
  const next: Record<number, PresenceState> = {};
  for (const u of users ?? []) {
    const s = u?.state;
    if (typeof u?.userId !== 'number') continue;
    if (s === 'online' || s === 'away' || s === 'offline') next[u.userId] = s;
  }
  for (const f of pending) apply(next, f);
  stale = false;
  chatPresence.byUser = next;
}

function onFrame(frame: ImFrame): void {
  if (frame.type === 'im_presence') {
    apply(chatPresence.byUser, frame);
    buffer?.push(frame);
    return;
  }
  if (frame.type === 'im_presence_batch') {
    // Пачка массового тика (WR-01) - та же серия im_presence по порядку.
    for (const u of frame.users) {
      const one: ImPresenceFrame = { type: 'im_presence', userId: u.userId, state: u.state };
      apply(chatPresence.byUser, one);
      buffer?.push(one);
    }
    return;
  }
  if (frame.type !== 'ws_lost') return;
  stale = true;
  // Снимок, начатый до обрыва, уже не годится; повтор ждёт ресинка после переподключения.
  token += 1;
  buffer = null;
  cancelRetry();
  retryAttempt = 0;
  if (lostTimer !== null) return;
  lostTimer = setTimeout(() => {
    lostTimer = null;
    chatPresence.byUser = {};
  }, PRESENCE_LOST_GRACE_MS);
}

function onResync(): void {
  cancelLost();
  void loadSnapshot();
}

/** Запускает снимок и подписки (refcount); возвращает остановку. */
export function startChatPresence(): () => void {
  started += 1;
  if (started === 1) {
    startChatRealtime();
    offs = [subscribeFrames(onFrame), subscribeResync(onResync)];
  }
  void loadSnapshot();
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    started -= 1;
    if (started > 0) return;
    for (const off of offs) off();
    offs = [];
    stopChatRealtime();
    clearState();
  };
}
