// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Кто сейчас печатает в беседах (ONL-02, D-16): кадры im_typing с TTL у получателя. Порядок -
// по началу сигнала. Только память; обрыв связи и ресинк гасят всё сразу.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import type { TypingLineEntry } from '../policies/typingLine';
import type { ImFrame } from '../types';
import {
  startChatRealtime,
  stopChatRealtime,
  subscribeFrames,
  subscribeResync,
} from './realtime.svelte';

/** Строка гаснет, если за это время не пришло нового кадра. */
export const TYPING_TTL_MS = 6000;

export interface TypingEntry extends TypingLineEntry {
  userId: number;
}

export const chatTyping = $state({
  byConversation: {} as Record<number, TypingEntry[]>,
});

const timers = new Map<string, ReturnType<typeof setTimeout>>();
let started = 0;
let offs: Array<() => void> = [];

export function typingEntries(conversationId: number): TypingEntry[] {
  return chatTyping.byConversation[conversationId] ?? [];
}

function cancel(key: string): void {
  const t = timers.get(key);
  if (t !== undefined) clearTimeout(t);
  timers.delete(key);
}

function clearAll(): void {
  for (const t of timers.values()) clearTimeout(t);
  timers.clear();
  chatTyping.byConversation = {};
}

registerUserScopedReset(clearAll);

function remove(conversationId: number, userId: number): void {
  cancel(`${conversationId}:${userId}`);
  const list = chatTyping.byConversation[conversationId];
  if (!list) return;
  const next = list.filter((e) => e.userId !== userId);
  if (next.length === 0) delete chatTyping.byConversation[conversationId];
  else chatTyping.byConversation[conversationId] = next;
}

function onFrame(frame: ImFrame): void {
  if (frame.type === 'ws_lost') clearAll();
  if (frame.type !== 'im_typing') return;
  const { conversationId, userId, userName, state } = frame;
  if (state === 'stop') {
    remove(conversationId, userId);
    return;
  }
  const list = typingEntries(conversationId);
  const i = list.findIndex((e) => e.userId === userId);
  const entry: TypingEntry = { userId, userName, state };
  chatTyping.byConversation[conversationId] =
    i < 0 ? [...list, entry] : list.map((e, n) => (n === i ? entry : e));
  const key = `${conversationId}:${userId}`;
  cancel(key);
  timers.set(
    key,
    setTimeout(() => remove(conversationId, userId), TYPING_TTL_MS),
  );
}

/** Подписывается на сигналы набора (refcount); возвращает остановку. */
export function startChatTyping(): () => void {
  started += 1;
  if (started === 1) {
    startChatRealtime();
    offs = [subscribeFrames(onFrame), subscribeResync(clearAll)];
  }
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    started -= 1;
    if (started > 0) return;
    for (const off of offs) off();
    offs = [];
    stopChatRealtime();
    clearAll();
  };
}
