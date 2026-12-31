// Запуск списка бесед, ленты заявок и счётчиков, пока пользователь вошёл (по образцу chatBadge Trackly).
// Счётчик ссылок: повторный запуск идемпотентен.
import { startChatConversations, unreadTotal } from '@trackly/chat/stores/conversations.svelte';
import { loadDrafts } from '@trackly/chat/stores/drafts.svelte';
import { reconcileAll } from '@trackly/chat/stores/pending.svelte';
import { closeRequestThread } from '@trackly/requests/chat/requestThreadStore.svelte';
import { resetUnread, startUnreadRealtime } from '@trackly/requests/chat/unreadStore.svelte';
import { resetRequestNotify } from '@trackly/requests/notify/source.svelte';
import { resetRequestsFeed, startRequestsFeed } from '@trackly/requests/feed.svelte';
import { clearRequestSearch } from '@trackly/requests/search.svelte';
import { showRequest } from './requestCard.svelte';
import { resetRequestsNav } from './requestsNav.svelte';

let refs = 0;
let stopList: (() => void) | null = null;
let stopRequests: (() => void) | null = null;

function startRequests(): void {
  const stops = [startRequestsFeed(), startUnreadRealtime()];
  stopRequests = () => {
    for (const stop of stops) stop();
  };
}

export function startChatBoot(): void {
  refs += 1;
  if (refs > 1) return;
  stopList = startChatConversations();
  startRequests();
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
  stopRequests?.();
  stopRequests = null;
}

/**
 * Смена пользователя или выход (T-57-18-01): чужих заявок не остаётся, на экране снова «Чат».
 * resetUserScoped Link не зовёт. Если вошёл уже следующий, его лента загружается заново.
 */
export function resetRequests(): void {
  const running = stopRequests !== null;
  stopRequests?.();
  stopRequests = null;
  closeRequestThread();
  clearRequestSearch();
  resetRequestsFeed();
  resetUnread();
  resetRequestNotify();
  resetRequestsNav();
  showRequest(null);
  if (running) startRequests();
}

/** Счётчик вкладки «Чат»: число бесед, не сумма сообщений (D-23). В трей мост прибавляет заявки. */
export function chatUnreadConvs(): number {
  return unreadTotal();
}
