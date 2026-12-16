// Хост чата Link: все вызовы идут через link_api (Rust-прокси), webview сети не касается (S4).
import { get } from 'svelte/store';
import { setApiHooks, setApiTransport } from '@trackly/transport/client';
import { setChatHost, type ChatHost } from '@trackly/chat/host';
import { setAttachmentsHost } from '@trackly/attachments/host';
import { api, revealPath } from './linkApi';
import { linkStore } from './linkState';
import { initSounds } from './sounds';

/** id пользователя из состояния Link; вне connected/offline-с-пользователем — null. */
function currentUserId(): number | null {
  const st = get(linkStore).state;
  return st.kind === 'connected' ? st.user.id : null;
}

let installed = false;

/** Один раз при первом входе: транспорт, хост чата, хост вложений, звуки. */
export function installLinkChatHost(): void {
  if (installed) return;
  installed = true;
  setApiTransport((name, args) => api(name, args));
  setApiHooks({
    // Потеря сессии: состояние Link перечитывается, экран входа выбирает screenFor; без тоста.
    onUnauthorized: () => {
      void linkStore.refresh();
    },
  });
  const isWindows = typeof navigator !== 'undefined' && /win/i.test(navigator.userAgent);
  const host: ChatHost = {
    call: (name, args) => api(name, args as Record<string, unknown>),
    userId: currentUserId,
    now: () => Math.floor(Date.now() / 1000),
    onUnauthorized: () => {
      void linkStore.refresh();
    },
    openPath: (path: string) => {
      void revealPath(path).catch(() => {});
    },
    openPathLabel: isWindows ? 'Открыть в Проводнике' : 'Показать в папке',
  };
  setChatHost(host);
  setAttachmentsHost({
    currentUser: () => {
      const id = currentUserId();
      return id === null ? null : { id, role: 'employee' };
    },
    uploadCommand: 'link_upload',
  });
  initSounds();
}
