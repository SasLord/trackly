// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Выбранный ответ по беседам (RTE-06, D-19). Живёт в памяти: черновик ответа между сеансами
// не хранится. Сброс при смене пользователя; ответ одной беседы не затирает ответ другой.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { replyLabel, type ReplySource, type ReplyTarget } from '../policies/replyPolicy';

export const chatReply = $state({
  byConversation: {} as Record<number, ReplyTarget | null>,
});

registerUserScopedReset(() => {
  chatReply.byConversation = {};
});

/** Выбрать сообщение для ответа в беседе. */
export function setReply(conversationId: number, m: ReplySource): void {
  const { author, snippet } = replyLabel(m);
  chatReply.byConversation[conversationId] = { id: m.id, seq: m.seq, author, snippet };
}

/** Снять ответ беседы. */
export function clearReply(conversationId: number): void {
  chatReply.byConversation[conversationId] = null;
}

/** Текущий выбор ответа беседы (снимок для возврата при отказе доставки, WR-05). */
export function currentReply(conversationId: number): ReplyTarget | null {
  return chatReply.byConversation[conversationId] ?? null;
}

/** Вернуть ответ, снятый отправкой, если в беседе за это время не выбрали другой (WR-05). */
export function restoreReply(conversationId: number, target: ReplyTarget): void {
  if (currentReplyId(conversationId) !== null) return;
  chatReply.byConversation[conversationId] = target;
}

/** id оригинала для im_send; null — обычное сообщение. */
export function currentReplyId(conversationId: number): number | null {
  return chatReply.byConversation[conversationId]?.id ?? null;
}
