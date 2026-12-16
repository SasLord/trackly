import '@trackly/design/global.scss';
import '@trackly/link-design/global.scss';
import { mount } from 'svelte';
import App from './App.svelte';
import { initTheme } from '@trackly/kit/stores/theme.svelte';
import { pushToast } from '@trackly/kit/stores/toast.svelte';
import { setApiHooks } from '@trackly/transport/client';
import { setAttachmentsHost } from '@trackly/attachments/host';
import { authStore } from '$lib/stores/auth.svelte';
import { setSoundUrls } from '@trackly/chat/soundPlayer';
import normalSoundUrl from '@trackly/chat/sounds/message.wav?url';
import callSoundUrl from '@trackly/chat/sounds/mention.wav?url';
import { installChatHost, isBackgroundChatCall } from './features/chat/chatHost';

// Реакции на 401/403 транспорта живут здесь (пакет transport не знает auth и тосты).
// Регистрация строго до mount: первый же apiCall уже должен их видеть.
setApiHooks({
  onUnauthorized: () => {
    authStore.user = null;
    if (typeof window !== 'undefined') window.location.hash = '#/login';
  },
  onForbidden: (_err, name) => {
    // Фоновые вызовы чата человек не запускал: отказ обрабатывает сам чат.
    if (isBackgroundChatCall(name)) return;
    pushToast('error', 'Недостаточно прав для этого действия');
  },
});

// Хост чата: единственный путь пакета чата к API; после setApiHooks, до mount.
installChatHost();

// Звуки уведомлений чата: файлы собирает vite, URL отдаём плееру пакета (D-26).
setSoundUrls({ normal: normalSoundUrl, call: callSoundUrl });

// Права вложений читаются из auth через хост (пакет attachments не знает auth).
// Регистрация строго до mount; чтение authStore.user остаётся реактивным.
setAttachmentsHost({
  currentUser: () => {
    const u = authStore.user;
    return u ? { id: u.id, role: u.role } : null;
  },
});

// Apply theme before mount to avoid a flash — must run before Svelte renders.
initTheme();

const target = document.getElementById('app');
if (!target) {
  throw new Error('Элемент #app не найден в index.html');
}

const app = mount(App, { target });

export default app;
