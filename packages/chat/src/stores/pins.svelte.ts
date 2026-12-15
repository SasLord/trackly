// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Закрепление сообщения (Фаза 50, MOP-07). im_message_pin: messageId — закрепить, null — открепить;
// ответ — плашка или null, пишется в сводку беседы. Остальным участникам плашка приходит дельтой
// im_sync (серверный pinnedMessage), системная строка «Закреплено сообщение» — обычным сообщением.
import { getChatHost } from '../host';
import { isUnauthorized } from '../policies/sendPolicy';
import { showChatToast } from '../toast.svelte';
import type { ImPinnedMessage } from '../types';
import { chatConversations } from './conversations.svelte';

export const PIN_ERROR_TEXT = 'Не удалось закрепить сообщение.';
export const UNPIN_ERROR_TEXT = 'Не удалось открепить сообщение.';

function setPinned(conversationId: number, pinned: ImPinnedMessage | null): void {
  const i = chatConversations.list.findIndex((c) => c.id === conversationId);
  if (i < 0) return;
  const next = chatConversations.list.slice();
  next[i] = { ...next[i], pinnedMessage: pinned };
  chatConversations.list = next;
}

function parsePinned(v: unknown): ImPinnedMessage | null {
  if (typeof v !== 'object' || v === null) return null;
  const o = v as Record<string, unknown>;
  if (typeof o.id !== 'number' || typeof o.seq !== 'number') return null;
  return {
    id: o.id,
    seq: o.seq,
    authorFullName: typeof o.authorFullName === 'string' ? o.authorFullName : null,
    preview: typeof o.preview === 'string' ? o.preview : '',
  };
}

async function callPin(conversationId: number, messageId: number | null): Promise<boolean> {
  try {
    const res = await getChatHost().call('im_message_pin', { conversationId, messageId });
    setPinned(conversationId, parsePinned(res));
    return true;
  } catch (e) {
    if (isUnauthorized(e)) getChatHost().onUnauthorized?.();
    showChatToast('error', messageId === null ? UNPIN_ERROR_TEXT : PIN_ERROR_TEXT);
    return false;
  }
}

/** Закрепить сообщение (заменяет прежнее, D-15). true при успехе. */
export function pinMessage(conversationId: number, messageId: number): Promise<boolean> {
  return callPin(conversationId, messageId);
}

/** Открепить сообщение беседы. true при успехе. */
export function unpinMessage(conversationId: number): Promise<boolean> {
  return callPin(conversationId, null);
}
