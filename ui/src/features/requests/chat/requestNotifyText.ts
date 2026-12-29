// Тексты уведомлений о чате заявки (Фаза 56, UI-SPEC §9.2). Подписи поводов и начало текста те же,
// что у карточек раздела «Чат» (cardModel). Только строки, без разметки (T-56-27-02).
import {
  cardModel,
  clip,
  type NotifyItem,
  type NotifyKind,
} from '@trackly/chat/policies/notifyCards';
import { previewText } from '@trackly/chat/policies/preview';
import type { ImMessage } from '@trackly/chat/types';

export interface RequestNotifyText {
  /** Заголовок уведомления ОС. */
  title: string;
  /** Тело уведомления ОС. */
  body: string;
  /** Весь текст тоста. */
  toast: string;
}

/** Непрочитанная реакция на своё сообщение (ответ im_reactions_unread). */
export interface UnreadReaction {
  messageId: number;
  seq: number;
  reactorUserId: number;
  reactorFullName: string;
  emoji: string;
  messagePreview: string;
}

const base = { convKind: 'dm', convTitle: '', count: 1, createdAt: 0 } as const;

export function messageItem(kind: NotifyKind, m: ImMessage): NotifyItem {
  const file = m.attachments?.[0];
  return {
    ...base,
    key: `m:${m.id}`,
    kind,
    convId: m.conversationId,
    authorName: m.authorFullName || 'Участник',
    text: previewText(m.bodyJson, m.bodyText ?? ''),
    attachmentName: file?.name,
    isImage: file?.mime.startsWith('image/'),
  };
}

export function reactionItem(conversationId: number, r: UnreadReaction): NotifyItem {
  return {
    ...base,
    key: `r:${r.messageId}:${r.reactorUserId}:${r.emoji}`,
    kind: 'reaction',
    convId: conversationId,
    authorName: r.reactorFullName || 'Участник',
    text: r.messagePreview,
    emoji: r.emoji,
  };
}

export function requestNotifyText(requestId: number, item: NotifyItem): RequestNotifyText {
  const card = cardModel(item);
  // У карточки реакции обрезается вся строка вместе с кавычкой; здесь - только цитата.
  const text = item.kind === 'reaction' ? `${item.emoji} на «${clip(item.text)}»` : card.text;
  const title = `Заявка №${requestId}`;
  const said = text ? `${item.authorName}: ${text}` : item.authorName;
  const body = card.label ? `${card.label} · ${said}` : said;
  return { title, body, toast: `${title} · ${body}` };
}
