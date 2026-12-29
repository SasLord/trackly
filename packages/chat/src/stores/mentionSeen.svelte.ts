// .svelte.ts extension REQUIRED — Svelte 5 runes (общий каркас сбросов, как у reactionSeen).
//
// Упоминание, добавленное правкой прочитанного сообщения (R-WR-04, D-18): сервер помечает такое
// сообщение полем mentionUnseen и держит счётчик обращений. Когда сообщение подтверждённо
// просмотрено (то же решение, что и прочтение: readTracker сообщает seq через
// setConfirmedListener, второго наблюдателя нет), клиент один раз сообщает im_mentions_seen.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import { scheduleRefresh } from './conversations.svelte';
import { chatMessages } from './messages.svelte';
import { isOutsideList } from './openContext.svelte';
import { chatRead } from './readTracker.svelte';

/** Поколение беседы/пользователя: ответ прежнего не влияет на очередь. */
let session = 0;
/** Беседа, для которой ведётся учёт отправленного. */
let trackedConversation: number | null = null;
/** Уже отправленные состояния (id:rev): повтор по тому же состоянию не шлём. */
const sent = new Set<string>();

function reset(): void {
  session += 1;
  trackedConversation = null;
  sent.clear();
}

registerUserScopedReset(reset);

/** Сообщения с этими seq подтверждённо просмотрены: упоминания от правки в них гасятся. */
export function noteMentionConfirmed(seqs: readonly number[]): void {
  const conversationId = chatRead.conversationId;
  if (conversationId === null || seqs.length === 0) return;
  if (trackedConversation !== conversationId) {
    reset();
    trackedConversation = conversationId;
  }
  const seen = new Set(seqs);
  const keys: string[] = [];
  for (const m of chatMessages.items) {
    if (m.mentionUnseen !== true || !seen.has(m.seq)) continue;
    const key = `${m.id}:${m.rev}`;
    if (sent.has(key)) continue;
    keys.push(key);
  }
  if (keys.length === 0) return;
  for (const k of keys) sent.add(k);
  const mine = session;
  // Открытой вне списка беседы в im_list нет; решается до запроса: к ответу её могут уже закрыть.
  const refresh = !isOutsideList(conversationId);
  getChatHost()
    .call('im_mentions_seen', { conversationId })
    .then(
      () => {
        // Счётчик обращений изменился: сводка бесед перечитывается (как у реакций).
        if (refresh && mine === session) scheduleRefresh();
      },
      () => {
        if (mine !== session) return;
        // Безопасный повтор: следующее подтверждение отправит снова.
        for (const k of keys) sent.delete(k);
      },
    );
}
