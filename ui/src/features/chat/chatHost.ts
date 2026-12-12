// Хост чата для Trackly: единственный путь пакета чата к сети (apiCall) и источник id
// пользователя (D-03). Пакет чата про Tauri и auth не знает.
import { apiCall } from '@trackly/transport/client';
import { setChatHost } from '@trackly/chat/host';
import { authStore } from '$lib/stores/auth.svelte';

/** Вызовы чата, которые идут сами (сохранение черновика, прочтение, синхронизация). */
const BACKGROUND: ReadonlySet<string> = new Set([
  'im_draft_put',
  'im_draft_list',
  'im_mark_read',
  'im_sync',
  'im_list',
  'im_history',
]);

export function isBackgroundChatCall(name: string): boolean {
  return BACKGROUND.has(name);
}

/** Один раз из main.ts после setApiHooks. */
export function installChatHost(): void {
  setChatHost({
    call: (name, args) => apiCall(name, args as Record<string, unknown>),
    userId: () => authStore.user?.id ?? null,
    isAdmin: () => authStore.user?.role === 'admin',
    now: () => Math.floor(Date.now() / 1000),
    onUnauthorized: () => {
      authStore.user = null;
      if (typeof window !== 'undefined') window.location.hash = '#/login';
    },
  });
}
