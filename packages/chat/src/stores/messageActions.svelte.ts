// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Действия над сообщением из контекстного меню (Фаза 50). Сейчас: удаление (MOP-02).
// Последующие планы (правка, реакции, закреп, пересылка) добавляют сюда свои вызовы.
import { getChatHost } from '../host';
import { isUnauthorized } from '../policies/sendPolicy';
import { showChatToast } from '../toast.svelte';
import type { ImMessage } from '../types';
import { ingestUpdate } from './messages.svelte';

export const DELETE_ERROR_TEXT = 'Не удалось удалить сообщение. Попробуйте ещё раз.';

/**
 * Удалить своё сообщение (im_delete). Результат сливается в ленту через ingestUpdate; WS-кадр
 * im_changed придёт остальным. true при успехе; при ошибке тост и false (модалка остаётся).
 */
export async function deleteMessage(conversationId: number, messageId: number): Promise<boolean> {
  try {
    const res = (await getChatHost().call('im_delete', { conversationId, messageId })) as ImMessage;
    if (res && typeof res === 'object' && 'id' in res) ingestUpdate(res);
    return true;
  } catch (e) {
    if (isUnauthorized(e)) getChatHost().onUnauthorized?.();
    showChatToast('error', DELETE_ERROR_TEXT);
    return false;
  }
}
