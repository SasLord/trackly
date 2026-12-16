// Бейдж чата: грузится независимо от открытого экрана, пока пользователь авторизован и это
// не десктоп (десктопный «Администратор» чат не получает, T-48-24-01). Счётчик ссылок:
// повторный запуск идемпотентен; realtime и список не ждут сверку (D-12).
import { isTauri } from '@trackly/transport/transport.svelte';
import { startChatConversations, unreadTotal } from '@trackly/chat/stores/conversations.svelte';
import { loadDrafts } from '@trackly/chat/stores/drafts.svelte';
import { reconcileAll } from '@trackly/chat/stores/pending.svelte';
import { authStore } from '$lib/stores/auth.svelte';
import { startBrowserNotify, stopBrowserNotify } from './chatNotify.svelte';

let refs = 0;
let stopList: (() => void) | null = null;

/** Запускает загрузку бейджа; без авторизации и на десктопе не делает ничего. */
export function startChatBadge(): void {
  if (isTauri || authStore.user === null) return;
  refs += 1;
  if (refs > 1) return;
  // Список подписан на сигналы и ресинк и вне экрана чата: иначе число замерло бы.
  stopList = startChatConversations();
  // Тосты, заголовок вкладки, уведомление браузера и звук (D-14, D-15); тот же refcount.
  startBrowserNotify();
  void (async () => {
    await loadDrafts();
    if (refs === 0) return;
    void reconcileAll();
  })();
}

export function stopChatBadge(): void {
  if (refs === 0) return;
  refs -= 1;
  if (refs > 0) return;
  stopBrowserNotify();
  stopList?.();
  stopList = null;
}

/** Число бесед с непрочитанным по политике unreadConvCount (D-23), не сумма сообщений; открытая беседа не считается. */
export function chatUnreadTotal(): number {
  return unreadTotal();
}
