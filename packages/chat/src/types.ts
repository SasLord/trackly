// DTO мессенджера im_* (camelCase, зеркало crates/trackly-app/src/dto/im.rs).
// Написаны вручную: specta для IM нет (D-02 Фазы 43).

export interface ImLastMessage {
  kind: string;
  authorUserId: number | null;
  bodyText: string;
  createdAtUtc: number;
  authorFullName?: string | null;
  /** Вложения последнего сообщения без текста (D-06); иначе превью берётся из bodyText. */
  media?: { mime: string; name: string }[];
  /** Последнее сообщение удалено (D-06): превью «Сообщение удалено» курсивом, текста нет. */
  deleted?: boolean;
}

/** Закреплённое сообщение беседы для плашки над лентой. */
export interface ImPinnedMessage {
  id: number;
  seq: number;
  authorFullName: string | null;
  preview: string;
}

export interface ImConversation {
  id: number;
  /** `dialog` | `room` | `everyone` | `request` (различать через policies/kinds). */
  kind: string;
  title: string | null;
  lastSeq: number;
  lastReadSeq: number;
  readOnly: boolean;
  leftSeq: number | null;
  /** `creator` | `member`; подпись «Автор» рисует клиент. */
  myRole?: string | null;
  archived?: boolean;
  /** `left` | `archived` | `peer_disabled` | `request_closed`. */
  readOnlyReason?: string | null;
  pinnedAtUtc?: number | null;
  peerUserId?: number | null;
  peerFullName?: string | null;
  lastMessage?: ImLastMessage | null;
  unreadCount: number;
  /** Непрочитанные обращения к читателю (упоминание, @все, ответ); считается и в заглушённой (D-04). */
  unreadMentionCount?: number;
  /** Сообщения с непрочитанными реакциями читателя; не зависит от «Уведомлять о реакциях» и заглушения (D-31). */
  unreadReactionCount?: number;
  /** Максимальная rev окна беседы — стартовый курсор im_sync. */
  lastRev?: number;
  /** До какого seq прочитал собеседник; в заявке — другая сторона. */
  peerLastReadSeq?: number | null;
  /** У вида `everyone` пуст: состав не списком, число - в `memberCount`. */
  memberNames: string[];
  /** Число участников комнаты «для всех»; у остальных видов поля нет. */
  memberCount?: number | null;
  /** Закреплённое сообщение беседы (план закрепа); null/нет — не закреплено. */
  pinnedMessage?: ImPinnedMessage | null;
  /** Беседа заглушена самим пользователем (бессрочно, Phase 51 D-01). */
  muted?: boolean;
  /** Номер заявки; только у вида `request`. */
  requestId?: number | null;
  /** Может ли читатель закреплять сообщения; у вида `request` решает сервер, у остальных поле не читается. */
  canPin?: boolean;
}

/** Агрегат реакций на сообщение: `mine` — ставил ли её читатель. */
export interface ImReaction {
  emoji: string;
  count: number;
  mine: boolean;
}

/** Метка пересланного сообщения: исходный автор. */
export interface ImForwardedFrom {
  authorUserId: number | null;
  authorName: string;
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
  /** Время правки (UTC, с); метка «изменено» рисуется по нему, не по rev > seq. */
  editedAtUtc?: number | null;
  /** Сообщение удалено (D-06): тело пусто, клиент рисует «Сообщение удалено» по этому полю. */
  deleted?: boolean;
  /** Стёрто навсегда (Фаза 52): надгробие дельты, у него же `deleted` true; mergeMessages удаляет такую строку из ленты без следа (D-10). Старый сервер поле не шлёт = false. */
  purged?: boolean;
  /** Чужая лента (Фаза 52, D-04): когда удалили; поле только у сообщений режима расследования. */
  deletedAtUtc?: number | null;
  /** Чужая лента: удалил администратор (подпись «удалил администратор»). */
  deletedByAdmin?: boolean;
  /** Чужая лента: тело удалённого сообщения (документ JSON); у живых и в обычной ленте нет. */
  deletedBody?: string | null;
  reactions?: ImReaction[];
  forwardedFrom?: ImForwardedFrom | null;
  /** Повод внимания читателя: mention | reply | all | added (считает сервер). */
  attention?: 'mention' | 'reply' | 'all' | 'added' | null;
  /** Ревизия, на которой повод появился. */
  attentionRev?: number | null;
  /** Упоминание добавлено правкой прочитанного сообщения и ещё не снято (считает сервер). */
  mentionUnseen?: boolean;
  /** «из заявки №N»: сообщение пришло при объединении заявок. */
  movedFromRequestId?: number | null;
  /** Своё сообщение заявки прочитано другой стороной, хотя `peerLastReadSeq` до него не дошёл. */
  readByOther?: boolean;
}

export interface ImReplyTo {
  id: number;
  seq: number;
  /** false: оригинал до окна читателя; автор и текст не отдаются. */
  available: boolean;
  authorFullName: string | null;
  preview: string | null;
  /** Оригинал удалён (D-04): «Сообщение удалено», перехода нет. */
  deleted?: boolean;
}

export interface ImMessageAttachment {
  id: number;
  name: string;
  mime: string;
  size: number;
  hasThumb: boolean;
  /** Файл удалён из «Вложений» заявки (D-19). У стёртого навсегда имя и тип пустые. */
  deleted?: boolean;
}

export interface ImDraft {
  conversationId: number;
  body: string;
  format: string;
  updatedAtUtc: number;
}

/** «Часто используемые» эмодзи пользователя (D-18): по убыванию частоты. */
export interface ImEmojiRecent {
  items: string[];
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

/** Запросы и ответы маршрутов операций над сообщениями (зеркало dto/im.rs, Фаза 50). */
export interface ImEditRequest {
  conversationId: number;
  messageId: number;
  text?: string;
  doc?: string;
}

export interface ImDeleteRequest {
  conversationId: number;
  messageId: number;
}

/** Идемпотентная установка реакции (`present`), не переключатель. */
export interface ImReactRequest {
  conversationId: number;
  messageId: number;
  emoji: string;
  present: boolean;
}

/** Закрепление сообщения беседы; без messageId — открепить. */
export interface ImMessagePinRequest {
  conversationId: number;
  messageId?: number | null;
}

export interface ImForwardTarget {
  conversationId: number;
  clientMsgId: string;
}

export interface ImForwardRequest {
  sourceConversationId: number;
  messageId: number;
  targets: ImForwardTarget[];
}

export interface ImForwardResult {
  conversationId: number;
  ok: boolean;
  replay?: boolean;
  message?: ImMessage | null;
  error?: string | null;
}

export interface ImForwardResponse {
  results: ImForwardResult[];
}

export interface ImMessageInfoRequest {
  conversationId: number;
  messageId: number;
}

export interface ImInfoPerson {
  userId: number;
  fullName: string;
}

export interface ImInfoReader extends ImInfoPerson {
  readAtUtc?: number | null;
  /** Время прочтения восстановить нельзя (бэкфилл, D-31). */
  timeUnknown?: boolean;
  /** Общая учётная запись десктопов: «Администратор (десктоп)». */
  isDesktopAdmin?: boolean;
}

export interface ImInfoReaction {
  emoji: string;
  users: ImInfoPerson[];
}

export interface ImMessageInfo {
  readers?: ImInfoReader[];
  unread?: ImInfoPerson[];
  reactions?: ImInfoReaction[];
  peerReadAtUtc?: number | null;
  peerReadTimeUnknown?: boolean;
  readersMore?: boolean;
  unreadMore?: boolean;
  /** Вышедший участник: данные заморожены на момент выхода. */
  frozen?: boolean;
  /** Чьё прочтение даёт ✓✓; только у своего сообщения в заявке. */
  legend?: 'employee' | 'specialist' | 'specialistParty' | null;
}

export interface ImSearchRequest {
  query: string;
  beforeId?: number | null;
}

export interface ImSearchItem {
  messageId: number;
  conversationId: number;
  seq: number;
  createdAtUtc: number;
  authorFullName?: string | null;
  conversationTitle?: string | null;
  snippet: string;
  matchStart: number;
  matchLen: number;
}

export interface ImSearchResponse {
  items: ImSearchItem[];
  hasMore: boolean;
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

/** Присутствие пользователя (Фаза 55.2); state null - состояние неизвестно, кружка нет. */
export interface ImPresenceFrame {
  type: 'im_presence';
  userId: number;
  state: 'online' | 'away' | 'offline' | null;
}

/** Массовый тик присутствия одним кадром (WR-01 ревью 55.2): применяется как серия im_presence. */
export interface ImPresenceBatchFrame {
  type: 'im_presence_batch';
  users: Array<{ userId: number; state: ImPresenceFrame['state'] }>;
}

/** Сигнал набора (Фаза 55.2, D-14..D-17); себе сервер его не шлёт. */
export interface ImTypingFrame {
  type: 'im_typing';
  conversationId: number;
  userId: number;
  userName: string;
  state: 'typing' | 'sticker' | 'stop';
}

/** Служебный кадр самого клиента: связь оборвана (DSN-05). */
export interface ImWsLostFrame {
  type: 'ws_lost';
}

export type ImFrame = (
  | ImChangedFrame
  | ImStateChangedFrame
  | ImPresenceFrame
  | ImPresenceBatchFrame
  | ImTypingFrame
  | ImWsLostFrame
) & {
  /** Кадр чата заявки (injectFrame). Из сети поле не принимается: parseImFrame его не переносит. */
  origin?: 'request';
};

/** Чип файла черновика сообщения (фаза 49-12). */
export interface DraftFileChip {
  /** Локальный ключ: стабилен от выбора файла до удаления. */
  key: string;
  /** id вложения на сервере; null, пока файл грузится или отклонён. */
  attachmentId: number | null;
  name: string;
  size: number;
  mime: string;
  state: 'uploading' | 'ready' | 'error';
  /** 0..1; транспорт не отдаёт долю байтов, поэтому 0 пока грузится и 1 по готовности. */
  progress: number;
  errorText: string;
  hasThumb: boolean;
  /** Файл сообщения уже удалён из «Вложений» заявки: чип правки «Файл удалён». */
  deleted?: boolean;
}
