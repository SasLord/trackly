// Модерация чата (фаза 52, план 06; ADM-04): типизированные обёртки над маршрутами
// chatmod_* (CHATMOD_ROUTES, crates/trackly-app/src/dto/chat_moderation.rs). Вызовы идут
// через apiCall — один код для HTTP и Tauri invoke (D-17). Типы повторяют serde-DTO
// (camelCase): specta эти маршруты не описывает, поэтому зеркало ведётся здесь.
import { apiCall } from '@trackly/transport/client';

export interface ModeStateDto {
  active: boolean;
  sinceUtc?: number | null;
  expiresAtUtc?: number | null;
  /** `browser` | `desktop`; null, когда режим выключен. */
  via?: string | null;
}

export interface ModLogListRequest {
  actionGroup?: 'all' | 'mode' | 'views' | 'deletions' | 'rooms';
  actorUserId?: number;
  conversationQuery?: string;
  beforeId?: number;
  limit?: number;
}

export interface ModLogRowDto {
  id: number;
  atUtc: number;
  actorUserId: number;
  actorName: string;
  via: string;
  actorLabel: string;
  action: string;
  secondLine?: string | null;
  conversationId?: number | null;
  conversationTitle?: string | null;
  /** Заявка беседы; у беседы другого вида и у прежнего сервера поля нет. */
  requestId?: number | null;
  requestDeleted?: boolean;
}

export interface ModLogListResponse {
  rows: ModLogRowDto[];
  nextBeforeId?: number | null;
}

export interface DeletedListRequest {
  query?: string;
  beforeId?: number;
  limit?: number;
}

export interface DeletedRowDto {
  conversationId: number;
  conversationTitle: string;
  messageId: number;
  authorName: string;
  deletedAtUtc: number;
  deletedByAdmin: boolean;
  attachmentCount: number;
  /** Заявка беседы; у беседы другого вида и у прежнего сервера поля нет. */
  requestId?: number | null;
  requestDeleted?: boolean;
}

export interface DeletedListResponse {
  rows: DeletedRowDto[];
  nextBeforeId?: number | null;
}

export interface MessageRef {
  conversationId: number;
  messageId: number;
}

export interface ModAttachmentDto {
  id: number;
  name: string;
  mime: string;
  size: number;
  unavailable?: boolean;
  removedByEdit?: boolean;
  /** Удалён из «Вложений» заявки, а не правкой; вместе с removedByEdit не бывает. */
  fileDeleted?: boolean;
}

export interface DeletedShowResponse {
  bodyJson: string;
  bodyText: string;
  attachments: ModAttachmentDto[];
}

export interface ModActionResponse {
  changed: boolean;
}

export interface ModConversationsListRequest {
  query?: string;
  offset?: number;
  limit?: number;
}

export interface ModConversationRowDto {
  id: number;
  title: string;
  /** `dialog` | `room` | `everyone` (различать через policies/kinds). */
  kind: string;
  foreign: boolean;
  archived: boolean;
  participants: string[];
  restCount: number;
  /** Только у вида «для всех»: число сотрудников (participants у него пуст). */
  memberCount?: number | null;
  lastMessageAtUtc?: number | null;
}

export interface ModConversationsListResponse {
  rows: ModConversationRowDto[];
  total: number;
}

export interface ModRequestsListRequest {
  /** Начало номера заявки или ФИО участвующего. */
  query?: string;
  offset?: number;
  limit?: number;
}

export interface ModRequestRowDto {
  conversationId: number;
  requestId: number;
  requestType: string;
  requestDeleted: boolean;
  /** Первые трое участвующих, автор заявки первым. */
  participantNames: string[];
  participantTotal: number;
  lastMessageAtUtc: number | null;
}

export interface ModRequestsListResponse {
  /** `false` - старая переписка ещё не перенесена, `rows` пуст. */
  migrated: boolean;
  rows: ModRequestRowDto[];
  total: number;
}

export interface ModParticipantDto {
  userId: number;
  name: string;
  role: string;
  active: boolean;
}

export interface ChatModMessageDto {
  id: number;
  conversationId: number;
  seq: number;
  rev: number;
  kind: string;
  authorUserId: number | null;
  authorFullName?: string | null;
  bodyJson: string;
  bodyText: string;
  createdAtUtc: number;
  editedAtUtc?: number | null;
  attachments?: ModAttachmentDto[];
  deleted?: boolean;
  deletedAtUtc?: number | null;
  deletedByAdmin?: boolean;
  deletedBody?: string | null;
}

/** Заявка открытой беседы: шапка и полоса состояния. */
export interface ModRequestDto {
  id: number;
  requestType: string;
  status: string;
  resolutionNotes: string | null;
  deleted: boolean;
  authorName: string;
  /** Где устройство сейчас; только у ремонта. */
  placePath: string | null;
  /** Место открытого захода в сервис. */
  servicePlacePath: string | null;
  mergedIntoRequestId: number | null;
}

/** Событие заявки; повторяет RequestChatEventDto. */
export interface ModRequestEventDto {
  auditId: number | null;
  action: string;
  atUtc: number;
  actorUserId: number | null;
  actorName: string | null;
  notes: string | null;
  relatedRequestId: number | null;
  placePath: string | null;
  showNotes: boolean;
  resolutionNotes: string | null;
  attachment: { id: number; name: string; mime: string; available: boolean } | null;
}

export interface ModConversationOpenResponse {
  conversation: ModConversationRowDto;
  participants: ModParticipantDto[];
  messages: ChatModMessageDto[];
  hasMore: boolean;
  /** Только у беседы заявки. */
  request?: ModRequestDto | null;
  /** События заявки в порядке сервера; у других бесед пусто. */
  events?: ModRequestEventDto[];
}

export interface ModHistoryRequest {
  conversationId: number;
  beforeSeq?: number;
  limit?: number;
}

export interface ModHistoryResponse {
  messages: ChatModMessageDto[];
  hasMore: boolean;
}

export interface ModReadRowDto {
  userId: number;
  name: string;
  readAtUtc?: number | null;
}

export interface ModMessageInfoResponse {
  messageId: number;
  authorName: string;
  createdAtUtc: number;
  editedAtUtc?: number | null;
  reads: ModReadRowDto[];
}

export interface ModRevisionDto {
  atUtc: number;
  original: boolean;
  bodyJson: string;
  bodyText: string;
  attachments: ModAttachmentDto[];
}

export interface ModRevisionsResponse {
  revisions: ModRevisionDto[];
}

export interface ModFileDownloadLogRequest {
  conversationId: number;
  messageId: number;
  attachmentId: number;
}

export interface ModRoomsListRequest {
  query?: string;
  /** `active` | `archived`; без поля - все комнаты. */
  state?: 'active' | 'archived';
  offset?: number;
  limit?: number;
}

export interface ModRoomRowDto {
  conversationId: number;
  title: string;
  /** `room` | `everyone`. */
  kind: string;
  authorName?: string | null;
  noAuthor: boolean;
  activeMembers: number;
  archived: boolean;
}

export interface ModRoomsListResponse {
  rows: ModRoomRowDto[];
  total: number;
}

export interface ModPersonDto {
  userId: number;
  name: string;
  isMember: boolean;
}

export interface ModPeopleSearchResponse {
  people: ModPersonDto[];
}

/** Имена маршрутов — контракт CHATMOD_ROUTES; сверять с Rust при правке. */
export const modApi = {
  modeGet: () => apiCall<ModeStateDto>('chatmod_mode_get', {}),
  modeSet: (enabled: boolean) => apiCall<ModeStateDto>('chatmod_mode_set', { enabled }),
  logList: (req: ModLogListRequest = {}) =>
    apiCall<ModLogListResponse>('chatmod_log_list', { ...req }),
  deletedList: (req: DeletedListRequest = {}) =>
    apiCall<DeletedListResponse>('chatmod_deleted_list', { ...req }),
  deletedShow: (ref: MessageRef) =>
    apiCall<DeletedShowResponse>('chatmod_deleted_show', { ...ref }),
  messagePurge: (ref: MessageRef) =>
    apiCall<ModActionResponse>('chatmod_message_purge', { ...ref }),
  messageDelete: (ref: MessageRef) =>
    apiCall<ModActionResponse>('chatmod_message_delete', { ...ref }),
  conversationsList: (req: ModConversationsListRequest = {}) =>
    apiCall<ModConversationsListResponse>('chatmod_conversations_list', { ...req }),
  /** Только в Trackly: прокси Link этот маршрут не пропускает (DSN-15). */
  requestsList: (req: ModRequestsListRequest = {}) =>
    apiCall<ModRequestsListResponse>('chatmod_requests_list', { ...req }),
  conversationOpen: (conversationId: number) =>
    apiCall<ModConversationOpenResponse>('chatmod_conversation_open', { conversationId }),
  history: (req: ModHistoryRequest) => apiCall<ModHistoryResponse>('chatmod_history', { ...req }),
  messageInfo: (ref: MessageRef) =>
    apiCall<ModMessageInfoResponse>('chatmod_message_info', { ...ref }),
  revisions: (ref: MessageRef) => apiCall<ModRevisionsResponse>('chatmod_revisions', { ...ref }),
  fileDownloadLog: (req: ModFileDownloadLogRequest) =>
    apiCall<null>('chatmod_file_download_log', { ...req }),
  roomsList: (req: ModRoomsListRequest = {}) =>
    apiCall<ModRoomsListResponse>('chatmod_rooms_list', { ...req }),
  peopleSearch: (conversationId: number, query: string) =>
    apiCall<ModPeopleSearchResponse>('chatmod_people_search', { conversationId, query }),
  authorAssign: (conversationId: number, authorUserId: number) =>
    apiCall<null>('chatmod_author_assign', { conversationId, authorUserId }),
  roomArchive: (conversationId: number) =>
    apiCall<null>('chatmod_room_archive', { conversationId }),
  roomOpenToAll: (conversationId: number) =>
    apiCall<null>('chatmod_room_open_to_all', { conversationId }),
  roomUnarchive: (conversationId: number, authorUserId?: number) =>
    apiCall<null>('chatmod_room_unarchive', {
      conversationId,
      ...(authorUserId === undefined ? {} : { authorUserId }),
    }),
};
