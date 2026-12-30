// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Кто сейчас держит ленту (Фаза 57, T-57-10-01). Сторы пакета знают одну открытую беседу, а в Link
// рядом живут раздел «Чат» (shell) и чат заявки (request). Новый владелец открывает свою беседу
// только после того, как прежний закрыл свою и вызвал releaseThread.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';

export type ThreadOwner = 'shell' | 'request';

export const threadOwner = $state({
  current: null as ThreadOwner | null,
});

interface Waiting {
  owner: ThreadOwner;
  promise: Promise<boolean>;
  settle: (granted: boolean) => void;
}

/** Владельцев двое, поэтому ждать может только один. */
let waiting: Waiting | null = null;

function settle(granted: boolean): void {
  const w = waiting;
  waiting = null;
  w?.settle(granted);
}

/**
 * Взять ленту. Свободная достаётся сразу (`threadOwner.current` меняется до возврата), чужая - после
 * releaseThread. true - лента наша; false - ожидание снято своим же releaseThread или сменой
 * пользователя, открывать нельзя.
 */
export function takeThread(owner: ThreadOwner): Promise<boolean> {
  if (threadOwner.current === null) threadOwner.current = owner;
  if (threadOwner.current === owner) return Promise.resolve(true);
  if (waiting !== null) return waiting.promise;
  let done: (granted: boolean) => void = () => {};
  const promise = new Promise<boolean>((resolve) => (done = resolve));
  waiting = { owner, promise, settle: done };
  return promise;
}

/** Отдать ленту или перестать её ждать. Вызывать ПОСЛЕ закрытия своей сессии. */
export function releaseThread(owner: ThreadOwner): void {
  if (waiting?.owner === owner) settle(false);
  if (threadOwner.current !== owner) return;
  threadOwner.current = waiting?.owner ?? null;
  settle(true);
}

registerUserScopedReset(() => {
  settle(false);
  threadOwner.current = null;
});
