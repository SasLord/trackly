import '@trackly/design/global.scss';
import '@trackly/link-design/global.scss';
import './features/profile/lkBridge.scss';
import { mount } from 'svelte';
import App from './App.svelte';
import { initTheme } from '@trackly/kit/stores/theme.svelte';
import { pushToast } from '@trackly/kit/stores/toast.svelte';
import { setApiHooks } from '@trackly/transport/client';
import { setAttachmentsHost } from '@trackly/attachments/host';
import { authStore } from '$lib/stores/auth.svelte';
import { setSoundUrls } from '@trackly/chat/soundPlayer';
import { SOUND_URLS } from '@trackly/chat/soundAssets';
import { installChatHost, isBackgroundChatCall } from './features/chat/chatHost';
import { installAvatarHost } from './features/profile/avatarHost';
import { installRequestsHost } from './features/requests/requestsHost';
import { noteServerOff, resetOnForbidden, setModToast } from '@trackly/chatmod/modeStore.svelte';

// Реакции на 401/403 транспорта живут здесь (пакет transport не знает auth и тосты).
// Регистрация строго до mount: первый же apiCall уже должен их видеть.
setApiHooks({
  onUnauthorized: () => {
    authStore.user = null;
    if (typeof window !== 'undefined') window.location.hash = '#/login';
  },
  // 409 INVESTIGATION_OFF (фаза 52): режим расследования выключен — не «нет прав».
  // Ветка стоит ДО onForbidden и общий тост не показывает (гейт check-chat-moderation, M2).
  onInvestigationOff: () => {
    noteServerOff();
  },
  onForbidden: (_err, name) => {
    // Фоновые вызовы чата человек не запускал: отказ обрабатывает сам чат.
    if (isBackgroundChatCall(name)) return;
    // Фаза 55: отказ чтения заявки обрабатывает карточка (закрывается сама).
    if (name === 'requests_get') return;
    // Ролевой 403 на модерации (администратора понизили): режим и чужие данные сбрасываются.
    if (name.startsWith('chatmod_')) resetOnForbidden();
    pushToast('error', 'Недостаточно прав для этого действия');
  },
});

// Хост чата: единственный путь пакета чата к API; после setApiHooks, до mount.
installChatHost();
installAvatarHost();
// Хост заявок: роль, тост и переход для пакета @trackly/requests.
installRequestsHost();

// Тосты модерации: пакет chatmod не знает kit-тостов Trackly, показ внедряется здесь (до mount).
setModToast(pushToast);

// Звуки уведомлений чата: файлы собирает vite, URL отдаём плееру пакета (D-26).
setSoundUrls(SOUND_URLS);

// Права вложений читаются из auth через хост (пакет attachments не знает auth).
// Регистрация строго до mount; чтение authStore.user остаётся реактивным.
setAttachmentsHost({
  currentUser: () => {
    const u = authStore.user;
    return u ? { id: u.id, role: u.role } : null;
  },
  // Окно Trackly копирует файл на диск само; в браузере такой команды нет.
  saveById:
    '__TAURI_INTERNALS__' in window
      ? async (id) => {
          const { invoke } = await import('@tauri-apps/api/core');
          return invoke<'saved' | 'cancelled'>('attachments_save', { id });
        }
      : undefined,
});

// Apply theme before mount to avoid a flash — must run before Svelte renders.
initTheme();

const target = document.getElementById('app');
if (!target) {
  throw new Error('Элемент #app не найден в index.html');
}

const app = mount(App, { target });

export default app;
