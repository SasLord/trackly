// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Имя файла не profileModal: на Windows и macOS оно совпало бы с ProfileModal.svelte.
// Окно «Профиль» (Фаза 55.3, UI-SPEC §6.1): одно на приложение, смонтировано в App.svelte.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { onWsEvent, onWsResync } from '@trackly/transport/ws';

export const profileModal = $state({ open: false });

/** Селектор элемента, который получит фокус после закрытия; null - прежний фокус. */
let returnTo: string | null = null;

export function openProfile(returnFocus?: string): void {
  returnTo = returnFocus ?? null;
  profileModal.open = true;
}

export function closeProfile(): void {
  profileModal.open = false;
}

export function takeReturnFocus(): string | null {
  const selector = returnTo;
  returnTo = null;
  return selector;
}

// Выход и смена пользователя: чужой профиль на экране не остаётся (T-55.3-44).
registerUserScopedReset(closeProfile);

/** Связь с сервером потеряна. В десктопе не меняется: там сервер внутри приложения. */
export const serverLink = $state({ lost: false });

export function watchServerLink(): () => void {
  const offs = [
    onWsEvent((e) => {
      if (e.type === 'ws_lost') serverLink.lost = true;
    }),
    onWsResync(() => {
      serverLink.lost = false;
    }),
  ];
  return () => {
    for (const off of offs) off();
    serverLink.lost = false;
  };
}
