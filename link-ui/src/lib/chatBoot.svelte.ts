// Запуск списка бесед, ленты заявок и счётчиков, пока пользователь вошёл (по образцу chatBadge Trackly).
// Счётчик ссылок: повторный запуск идемпотентен.
import { startChatConversations, unreadTotal } from '@trackly/chat/stores/conversations.svelte';
import { loadDrafts } from '@trackly/chat/stores/drafts.svelte';
import { reconcileAll } from '@trackly/chat/stores/pending.svelte';
import { resetUserScoped } from '@trackly/kit/stores/userScoped.svelte';
import { closeRequestThread } from '@trackly/requests/chat/requestThreadStore.svelte';
import { startUnreadRealtime } from '@trackly/requests/chat/unreadStore.svelte';
import { startRequestsFeed } from '@trackly/requests/feed.svelte';
import { linkUserId } from './linkUser.svelte';
import { resetRequestsNav } from './requestsNav.svelte';

let refs = 0;
let stops: Array<() => void> = [];
/** Растёт с каждым запуском: ответ прежнему пользователю рассылку следующего не трогает. */
let boot = 0;

function start(): void {
  const mine = ++boot;
  stops = [startChatConversations(), startRequestsFeed(), startUnreadRealtime()];
  void (async () => {
    await loadDrafts();
    if (refs === 0 || mine !== boot) return;
    void reconcileAll();
  })();
}

function stop(): void {
  for (const off of stops) off();
  stops = [];
}

export function startChatBoot(): void {
  refs += 1;
  if (refs === 1) start();
}

export function stopChatBoot(): void {
  if (refs === 0) return;
  refs -= 1;
  if (refs > 0) return;
  stop();
}

/**
 * Смена пользователя или выход (T-57-18-01, T-57-33-02): все сторы чата, заявок и модерации забывают
 * прежнего (их сбросы стоят в общем реестре), на экране снова «Чат». Если вошёл уже следующий, его
 * беседы и заявки загружаются заново.
 */
export function resetUserData(): void {
  stop();
  closeRequestThread();
  resetUserScoped();
  resetRequestsNav();
  if (refs > 0 && linkUserId() !== null) start();
}

/** Счётчик вкладки «Чат»: число бесед, не сумма сообщений (D-23). В трей мост прибавляет заявки. */
export function chatUnreadConvs(): number {
  return unreadTotal();
}
