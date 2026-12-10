// DTO мессенджера im_* (camelCase, зеркало crates/trackly-app/src/dto/im.rs).
// Написаны вручную: specta для IM нет (D-02 Фазы 43).

export interface ImLastMessage {
  kind: string;
  authorUserId: number | null;
  bodyText: string;
  createdAtUtc: number;
  authorFullName?: string | null;
}

export interface ImConversation {
  id: number;
  /** `dialog` | `room`. */
  kind: string;
  title: string | null;
  lastSeq: number;
  lastReadSeq: number;
  readOnly: boolean;
  leftSeq: number | null;
  /** `creator` | `member`; подпись «Автор» рисует клиент. */
  myRole?: string | null;
  archived?: boolean;
  /** `left` | `archived` | `peer_disabled`. */
  readOnlyReason?: string | null;
  pinnedAtUtc?: number | null;
  peerUserId?: number | null;
  peerFullName?: string | null;
  lastMessage?: ImLastMessage | null;
  unreadCount: number;
  peerLastReadSeq?: number | null;
  memberNames: string[];
}

export interface ImMessage {
  id: number;
  conversationId: number;
  seq: number;
  rev: number;
  kind: string;
  authorUserId: number | null;
  clientMsgId: string | null;
  isOwn: boolean;
  bodyJson: string;
  bodyText: string;
  createdAtUtc: number;
  replyToId?: number | null;
  authorFullName?: string | null;
  /** Цитата ответа, собранная сервером по окну читателя (RTE-06). */
  replyTo?: ImReplyTo | null;
  /** Живые вложения сообщения. */
  attachments?: ImMessageAttachment[];
}

export interface ImReplyTo {
  id: number;
  seq: number;
  /** false: оригинал до окна читателя; автор и текст не отдаются. */
  available: boolean;
  authorFullName: string | null;
  preview: string | null;
}

export interface ImMessageAttachment {
  id: number;
  name: string;
  mime: string;
  size: number;
  hasThumb: boolean;
}

export interface ImDraft {
  conversationId: number;
  body: string;
  format: string;
  updatedAtUtc: number;
}

export interface ImPerson {
  userId: number;
  fullName: string;
}

export interface ImHistoryResponse {
  messages: ImMessage[];
  hasOlder: boolean;
  hasNewer: boolean;
}

/** Оформление Link: направление A | B | V, значок 1..3. */
export interface LinkPrefs {
  direction: string;
  icon: number;
}

export interface ImChangedFrame {
  type: 'im_changed';
  conversationId: number;
  rev: number;
}

export interface ImStateChangedFrame {
  type: 'im_state_changed';
  conversationId: number | null;
  scope: string;
}

export type ImFrame = ImChangedFrame | ImStateChangedFrame;
