// Адаптер Trackly для пакета заявок: роль и id из сессии, тост kit, переход роутером (D-01).
import { pushToast } from '@trackly/kit/stores/toast.svelte';
import { tabStore } from '@trackly/requests/chat/tabStore.svelte';
import { setRequestsHost } from '@trackly/requests/host';
import { authStore } from '$lib/stores/auth.svelte';
import { openRequestTarget } from './requestTarget';

/** Один раз из main.ts, до mount. */
export function installRequestsHost(): void {
  setRequestsHost({
    userId: () => authStore.user?.id ?? null,
    role: () => authStore.user?.role ?? 'employee',
    toast: (kind, text) => {
      pushToast(kind, text);
    },
    openRequest: (id, tab, seq) => openRequestTarget(id, tab ?? tabStore.active, seq),
  });
}
