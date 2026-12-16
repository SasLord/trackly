// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// «Информация о сообщении» (Фаза 50, MOP-05). Состояние модалки и вызов im_message_info.
// Список читавших и реакции приходят с сервера целиком; клиент ничего не вычисляет (D-24).
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import { isUnauthorized } from '../policies/sendPolicy';
import type { ImMessage, ImMessageInfo } from '../types';

export const INFO_ERROR_TEXT = 'Не удалось загрузить информацию.';

export const infoState = $state({
  open: false,
  message: null as ImMessage | null,
  loading: false,
  error: false,
  info: null as ImMessageInfo | null,
});

let token = 0;

function reset(): void {
  token += 1;
  infoState.open = false;
  infoState.message = null;
  infoState.loading = false;
  infoState.error = false;
  infoState.info = null;
}

registerUserScopedReset(reset);

async function load(m: ImMessage, mine: number): Promise<void> {
  infoState.loading = true;
  infoState.error = false;
  try {
    const res = await getChatHost().call('im_message_info', {
      conversationId: m.conversationId,
      messageId: m.id,
    });
    if (mine !== token) return;
    if (typeof res !== 'object' || res === null) throw new Error('bad im_message_info response');
    infoState.info = res as ImMessageInfo;
  } catch (e) {
    if (mine !== token) return;
    if (isUnauthorized(e)) getChatHost().onUnauthorized?.();
    infoState.error = true;
  } finally {
    if (mine === token) infoState.loading = false;
  }
}

/** Открыть «Информацию»; у удалённого сообщения не открывается. */
export function openInfo(m: ImMessage): Promise<void> {
  if (m.deleted === true || m.kind === 'deleted') return Promise.resolve();
  reset();
  infoState.message = m;
  infoState.open = true;
  return load(m, token);
}

/** «Повторить» после ошибки. */
export function retryInfo(): Promise<void> {
  const m = infoState.message;
  return m ? load(m, token) : Promise.resolve();
}

/** Сообщение удалено: «Информация» о нём закрывается (ревью 50, C-WR-05, D-06). */
export function closeInfoIfDeleted(messageIds: readonly number[]): void {
  const m = infoState.message;
  if (m !== null && messageIds.includes(m.id)) reset();
}

export function closeInfo(): void {
  reset();
}
