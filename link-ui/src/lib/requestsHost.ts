// Адаптер пакета заявок в Link (Фаза 57, D-01).
import { showChatToast } from '@trackly/chat/toast.svelte';
import { requestsFeed } from '@trackly/requests/feed.svelte';
import { setRequestsHost } from '@trackly/requests/host';
import { linkUserId } from './linkUser.svelte';
import { openRequest } from './requestsNav.svelte';

export function installLinkRequestsHost(): void {
  setRequestsHost({
    userId: linkUserId,
    // Роль приходит с лентой; она решает только видимость, права проверяет сервер.
    role: () => requestsFeed.role,
    // Стопка чата знает только «ошибку» и «сообщение».
    toast: (kind, text) => showChatToast(kind === 'error' ? 'error' : 'info', text),
    openRequest: (id, tab, seq) => openRequest(id, { tab, seq, focus: true }),
  });
}
