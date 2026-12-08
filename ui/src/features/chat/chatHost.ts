// Хост чата для Trackly: единственный путь пакета чата к сети (apiCall) и источник id
// пользователя (D-03). Пакет чата про Tauri и auth не знает.
import { apiCall } from '@trackly/transport/client';
import { setChatHost } from '@trackly/chat/host';
import { authStore } from '$lib/stores/auth.svelte';

/** Один раз из main.ts после setApiHooks. */
export function installChatHost(): void {
  setChatHost({
    call: (name, args) => apiCall(name, args as Record<string, unknown>),
    userId: () => authStore.user?.id ?? null,
    now: () => Math.floor(Date.now() / 1000),
    onUnauthorized: () => {
      authStore.user = null;
      if (typeof window !== 'undefined') window.location.hash = '#/login';
    },
  });
}
