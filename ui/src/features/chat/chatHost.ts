// Хост чата для Trackly: единственный путь пакета чата к сети (apiCall) и источник id
// пользователя (D-03). Пакет чата про Tauri и auth не знает.
import { apiCall } from '@trackly/transport/client';
import { pushToast } from '@trackly/kit/stores/toast.svelte';
import { setChatHost, type ChatHost } from '@trackly/chat/host';
import { authStore } from '$lib/stores/auth.svelte';
import { openRequestTarget } from '../requests/requestTarget';

/** Вызовы чата и заявок, которые идут сами (черновик, прочтение, синхронизация, лента). */
const BACKGROUND: ReadonlySet<string> = new Set([
  'im_draft_put',
  'im_draft_list',
  'im_mark_read',
  'im_sync',
  'im_list',
  'im_history',
  'im_mention_notices',
  'im_presence_snapshot',
  'im_typing',
  'avatar_snapshot',
  'avatar_notice_take',
  // Чат заявки: отказ показывает сама вкладка.
  'request_chat_open',
  'request_chat_events',
  'request_chat_events_read',
  'request_chat_people',
  'request_chat_unread',
  // Лента и поиск заявок: отказ показывает сам список.
  'requests_feed',
  'requests_search',
]);

export function isBackgroundChatCall(name: string): boolean {
  return BACKGROUND.has(name);
}

/** Один раз из main.ts после setApiHooks. */
export function installChatHost(): void {
  const host: ChatHost = {
    call: (name, args) => apiCall(name, args as Record<string, unknown>),
    userId: () => authStore.user?.id ?? null,
    isAdmin: () => authStore.user?.role === 'admin',
    now: () => Math.floor(Date.now() / 1000),
    onUnauthorized: () => {
      authStore.user = null;
      if (typeof window !== 'undefined') window.location.hash = '#/login';
    },
  };
  // Показ пути в Проводнике/Finder есть только в десктопе: в LAN-браузере свойств нет (G-11).
  if (typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window) {
    host.openPathLabel = /mac/i.test(navigator.platform)
      ? 'Показать в Finder'
      : 'Открыть в Проводнике';
    host.openPath = (path: string) => {
      void apiCall('reveal_share_path', { path }).catch((e: unknown) => {
        // Адрес в тост и консоль не попадает: фиксированная фраза или текст валидации.
        // Текст для человека — details.message; верхний message — Display AppError с
        // техническим префиксом «validation [path]: …» (WR-01).
        const err = e as { code?: string; details?: { message?: unknown } } | null;
        const human = err?.details?.message;
        const text =
          err?.code === 'VALIDATION' && typeof human === 'string' && human
            ? human
            : 'Не удалось открыть путь';
        pushToast('error', text);
      });
    };
  } else {
    // Раздел «Чат» есть только в браузере, вместе с ним и поиск по заявкам (D-16).
    host.requestSearch = {
      open: (requestId, seq) => openRequestTarget(requestId, 'chat', seq),
    };
  }
  setChatHost(host);
}
