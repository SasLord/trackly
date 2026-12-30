// События чата заявки (WsEvent) -> кадры пакета чата (Фаза 56, RESEARCH §5). Сторы чата о заявках не
// знают; `origin: 'request'` не даёт кадру перечитать список бесед раздела «Чат».
import type { ImFrame } from '@trackly/chat/types';

/** Что из request_chat_state понимают сторы чата; mute и events обновляет requestThreadStore. */
const SCOPES: ReadonlySet<unknown> = new Set(['read', 'reaction', 'draft']);

/** Поля проверяются по одному: событие пришло из сети. Не про чат заявки или битое - null. */
export function toImFrame(ev: unknown): ImFrame | null {
  if (!ev || typeof ev !== 'object') return null;
  const r = ev as Record<string, unknown>;
  const { conversationId } = r;
  if (typeof r.requestId !== 'number' || typeof conversationId !== 'number') return null;
  switch (r.type) {
    case 'request_chat_changed':
      if (typeof r.rev !== 'number') return null;
      return { type: 'im_changed', conversationId, rev: r.rev, origin: 'request' };
    case 'request_chat_state':
      if (typeof r.scope !== 'string' || !SCOPES.has(r.scope)) return null;
      return { type: 'im_state_changed', conversationId, scope: r.scope, origin: 'request' };
    case 'request_chat_typing': {
      const { userId, userName, state } = r;
      if (typeof userId !== 'number' || typeof userName !== 'string') return null;
      if (state !== 'typing' && state !== 'sticker' && state !== 'stop') return null;
      return { type: 'im_typing', conversationId, userId, userName, state, origin: 'request' };
    }
    default:
      return null;
  }
}
