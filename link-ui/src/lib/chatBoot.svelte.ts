// Запуск списка бесед и счётчика, пока пользователь вошёл (по образцу chatBadge Trackly).
// Счётчик ссылок: повторный запуск идемпотентен.
import { startChatConversations, unreadTotal } from '@trackly/chat/stores/conversations.svelte';
import { loadDrafts } from '@trackly/chat/stores/drafts.svelte';
import { reconcileAll } from '@trackly/chat/stores/pending.svelte';

let refs = 0;
let stopList: (() => void) | null = null;

export function startChatBoot(): void {
  refs += 1;
  if (refs > 1) return;
  stopList = startChatConversations();
  void (async () => {
    await loadDrafts();
    if (refs === 0) return;
    void reconcileAll();
  })();
}

export function stopChatBoot(): void {
  if (refs === 0) return;
  refs -= 1;
  if (refs > 0) return;
  stopList?.();
  stopList = null;
}

/** Число бесед с непрочитанным (D-23), не сумма сообщений. */
export function chatUnreadConvs(): number {
  return unreadTotal();
}
