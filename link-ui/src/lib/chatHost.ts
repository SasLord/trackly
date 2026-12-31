// Хост чата Link: все вызовы идут через link_api (Rust-прокси), webview сети не касается (S4).
import { setApiHooks, setApiTransport } from '@trackly/transport/client';
import { setChatHost, type ChatHost } from '@trackly/chat/host';
import { setAvatarHost } from '@trackly/chat/avatar/host';
import { showChatToast } from '@trackly/chat/toast.svelte';
import { noteServerOff, setModToast } from '@trackly/chatmod/modeStore.svelte';
import { setAttachmentsHost } from '@trackly/attachments/host';
import { requestsFeed } from '@trackly/requests/feed.svelte';
import { linkAvatarHost } from './avatarHost';
import { api, openUrl, revealPath, saveAttachmentNative } from './linkApi';
import { linkStore } from './linkState';
import { linkUserId, startLinkUser } from './linkUser.svelte';
import { moderation, onModerationForbidden } from './moderation.svelte';
import { installLinkRequestsHost } from './requestsHost';
import { initSounds } from './sounds';

/** id пользователя Link: реактивный и не теряется в offline (U-WR-11). */
function currentUserId(): number | null {
  return linkUserId();
}

let installed = false;

/** Один раз при первом входе: транспорт, хост чата, хосты аватарок, заявок и вложений, звуки. */
export function installLinkChatHost(): void {
  if (installed) return;
  installed = true;
  startLinkUser();
  setApiTransport((name, args) => api(name, args));
  // Тосты пакета модерации идут в стопку чата Link.
  setModToast(showChatToast);
  setApiHooks({
    // Потеря сессии: состояние Link перечитывается, экран входа выбирает screenFor; без тоста.
    onUnauthorized: () => {
      void linkStore.refresh();
    },
    // 409: режим выключен на сервере (не «нет прав», действие не повторяется).
    onInvestigationOff: () => {
      noteServerOff();
    },
    // Ролевой 403 только модерации: отказы чата обрабатывает сам чат.
    onForbidden: (_err, name) => {
      if (name.startsWith('chatmod_')) onModerationForbidden();
    },
  });
  const isWindows = typeof navigator !== 'undefined' && /win/i.test(navigator.userAgent);
  const host: ChatHost = {
    call: (name, args) => api(name, args as Record<string, unknown>),
    userId: currentUserId,
    isLink: true,
    // can_moderate - серверное право ModerateChat, оно есть только у роли admin.
    isAdmin: () => moderation.canModerate,
    now: () => Math.floor(Date.now() / 1000),
    onUnauthorized: () => {
      void linkStore.refresh();
    },
    // Без этого клик по ссылке теряется: webview Link новых вкладок не открывает.
    openExternal: (url: string) => {
      // Адрес в тост не попадает: в ссылке могут быть токены.
      void openUrl(url).catch(() => showChatToast('error', 'Не удалось открыть ссылку'));
    },
    openPath: (path: string) => {
      void revealPath(path).catch(() => {});
    },
    openPathLabel: isWindows ? 'Открыть в Проводнике' : 'Показать в папке',
  };
  setChatHost(host);
  setAvatarHost(linkAvatarHost);
  installLinkRequestsHost();
  setAttachmentsHost({
    currentUser: () => {
      const id = currentUserId();
      return id === null ? null : { id, role: requestsFeed.role };
    },
    uploadCommand: 'link_upload',
    // «Скачать»: у webview Link нет плагинов dialog/fs — диалог и запись в Rust, сразу на диск.
    saveById: (id, name) => saveAttachmentNative(id, name),
  });
  initSounds();
}
