// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Реакции на сообщения (Фаза 50, MOP-03). im_react — идемпотентный set (present=true/false);
// ответ — сообщение с обновлёнными реакциями, вливается через ingestUpdate. Лимит трёх реакций
// сервер держит сам (молча снимает старейшую, D-14): тоста об этом нет. Счётчик «Часто
// используемых» увеличивает сервер при реакции, поэтому im_emoji_use здесь не зовётся (D-12):
// список обновляется локально и затем перечитывается.
import { getChatHost } from '../host';
import { isUnauthorized } from '../policies/sendPolicy';
import { bumpRecent } from '../policies/emojiRecent';
import { showChatToast } from '../toast.svelte';
import type { ImMessage } from '../types';
import { chatEmojiRecent, loadEmojiRecent } from './emojiRecent.svelte';
import { ingestUpdate } from './messages.svelte';

export const REACT_ERROR_TEXT = 'Не удалось поставить реакцию.';

/** Поставить (present=true) или снять (false) реакцию. true при успехе. */
export async function react(
  conversationId: number,
  messageId: number,
  emoji: string,
  present: boolean,
): Promise<boolean> {
  try {
    const res = (await getChatHost().call('im_react', {
      conversationId,
      messageId,
      emoji,
      present,
    })) as ImMessage;
    if (res && typeof res === 'object' && 'id' in res) ingestUpdate(res);
    if (present) {
      chatEmojiRecent.items = bumpRecent(chatEmojiRecent.items, emoji);
      void loadEmojiRecent();
    }
    return true;
  } catch (e) {
    if (isUnauthorized(e)) getChatHost().onUnauthorized?.();
    showChatToast('error', REACT_ERROR_TEXT);
    return false;
  }
}
