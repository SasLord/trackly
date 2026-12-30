// Структурные типы заявок. Пакет не импортирует типы сервера (D-17): типы объявлены заново,
// а их совпадение с типами сервера проверяет ui/src/packages-compat.ts.
import type { ImConversation, ImDraft } from '@trackly/chat/types';

/** Роль пользователя; решает только видимость, права проверяет сервер. */
export type RequestsRole = 'admin' | 'manager' | 'employee';

export interface Pagination {
  offset: number;
  limit: number;
}

/** Только у `ad_register`. Сервер объявляет строку, значений два. */
export type RequestAdSubtype = 'register' | 'restore' | null;

// Заявки.

export interface RequestDto {
  id: number;
  requestType: string;
  status: string;
  requestedByUserId: number;
  assignedToUserId: number | null;
  printerDeviceId: number | null;
  cartridgeModelId: number | null;
  categoryId: number | null;
  completedCartridgeId: number | null;
  description: string | null;
  resolutionNotes: string | null;
  requesterName: string | null;
  printerName: string | null;
  printerPlace: string | null;
  createdAtUtc: number;
  updatedAtUtc: number;
  deletedAtUtc: number | null;
  version: number;
  adSubtype: RequestAdSubtype;
  categoryName: string | null;
}

export interface RequestCategoryDto {
  id: number;
  name: string;
}

export interface RequestPrinterOptionDto {
  id: number;
  name: string;
  place: string | null;
}

export interface RequestFilter {
  status: string | null;
  requestType: string | null;
  assignedToUserId: number | null;
  requestedByUserId: number | null;
}

export interface RequestListResponse {
  items: RequestDto[];
  total: number;
}

export interface RequestCreateDto {
  requestType: string;
  printerDeviceId: number | null;
  cartridgeModelId: number | null;
  categoryId: number | null;
  description: string | null;
  clientRequestId?: string | null;
}

export type RequestTransitionPayload =
  | { op: 'accept'; requestId: number; version: number; assignedToUserId: number | null }
  | { op: 'reject'; requestId: number; version: number; notes: string | null }
  | {
      op: 'complete';
      requestId: number;
      version: number;
      notes: string | null;
      linkedCartridgeId: number | null;
    };

export interface RequestCountsDto {
  all: number;
  open: number;
  inProgress: number;
  inRepair: number;
  completed: number;
  rejected: number;
  cancelled: number;
}

export interface RequestHistoryEntryDto {
  id: number;
  action: string;
  createdAtUtc: number;
  actorName: string | null;
  notes: string | null;
  relatedRequestId?: number | null;
}

export interface ApproveAdRegisterDto {
  requestId: number;
  version: number;
  role: string | null;
}

// Ремонт.

export interface RepairDeviceOptionDto {
  id: number;
  name: string;
  inventoryNo: string | null;
  typeName: string;
  place: string | null;
  inRepair: boolean;
}

export interface RepairCreateDto {
  deviceId: number | null;
  description: string;
}

export interface RepairCreateResultDto {
  request: RequestDto;
  joined: boolean;
}

export interface RepairVisitDto {
  id: number;
  requestId: number;
  deviceId: number;
  seq: number;
  servicePlaceId: number;
  servicePlacePath: string | null;
  fromPlaceId: number | null;
  fromPlacePath: string | null;
  sentAtUtc: number;
  returnedAtUtc: number | null;
  giverName: string;
  receiverName: string;
  faultDescription: string;
  returnedToPlaceId: number | null;
  returnedToPlacePath: string | null;
  receivedByName: string | null;
  worksDone: string | null;
  costKopecks: number | null;
  costDisplay: string | null;
  actNumber: string;
  scanCount: number;
  version: number;
}

export interface RepairStateDto {
  requestId: number;
  deviceId: number | null;
  deviceName: string | null;
  deviceInventoryNo: string | null;
  deviceTypeName: string | null;
  deviceStatusCode: string | null;
  deviceStatusName: string | null;
  currentPlaceId: number | null;
  currentPlacePath: string | null;
  originPlaceId: number | null;
  originPlacePath: string | null;
  moved: boolean;
  isAnchor: boolean;
  groupNested: boolean;
  groupBlockSize: number;
  suggestedReturnPlaceId: number | null;
  suggestedReturnPlacePath: string | null;
  hasOpenVisit: boolean;
  visits: RepairVisitDto[];
  canCancelRepair: boolean;
}

export interface RepairTransitionResultDto {
  request: RequestDto;
  state: RepairStateDto;
}

export interface RepairLastPlacesDto {
  movePlaceId: number | null;
  servicePlaceId: number | null;
  lastGiverName: string | null;
  lastReceivedByName: string | null;
  lastReceiverName: string | null;
  accountName: string | null;
}

export interface OpenRepairRefDto {
  deviceId: number;
  requestId: number;
}

export type RepairMoveChoiceDto = { kind: 'move'; placeId: number } | { kind: 'stay' };

export interface RepairSendDto {
  requestId: number;
  version: number;
  dateUtc: number;
  giverName: string;
  receiverName: string;
  servicePlaceId: number;
  faultDescription: string;
}

export interface RepairReceiveDto {
  requestId: number;
  version: number;
  dateUtc: number;
  receivedByName: string;
  placeId: number;
  returnToWorkplace: boolean;
  worksDone: string | null;
  cost: string | null;
}

export interface RepairCompleteDto {
  requestId: number;
  version: number;
  placeId: number | null;
  notes: string | null;
}

export interface RepairCancelDto {
  requestId: number;
  version: number;
}

export interface RepairRejectDto {
  requestId: number;
  version: number;
  notes: string | null;
}

export interface RepairAssignDeviceDto {
  requestId: number;
  version: number;
  deviceId: number;
}

export interface RepairAssignResultDto {
  request: RequestDto | null;
  conflictRequestId: number | null;
}

export interface RepairMergeDto {
  requestId: number;
  version: number;
  deviceId: number;
}

export interface RepairMergeResultDto {
  request: RequestDto;
  targetRequestId: number;
}

export interface RepairHistoryRequestDto {
  requestId: number;
  status: string;
  description: string | null;
  createdAtUtc: number;
  requesterName: string | null;
  visits: RepairVisitDto[];
}

export interface RepairDeviceHistoryDto {
  deviceId: number;
  deviceName: string;
  inventoryNo: string | null;
  serialNo: string | null;
  typeName: string | null;
  visitCount: number;
  totalCostKopecks: number | null;
  totalCostDisplay: string | null;
  requests: RepairHistoryRequestDto[];
}

// Чат заявки.

export interface RequestChatEventFileDto {
  id: number;
  name: string;
  mime: string;
  available: boolean;
}

export interface RequestChatEventDto {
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
  attachment: RequestChatEventFileDto | null;
}

export interface RequestChatEventsDto {
  events: RequestChatEventDto[];
  readAuditId: number;
}

export type RequestChatOpenState = 'ok' | 'not_migrated';

export interface RequestChatOpenDto {
  state: RequestChatOpenState;
  conversation: ImConversation | null;
  events: RequestChatEventDto[];
  readAuditId: number;
  draft: ImDraft | null;
  mergedIntoRequestId: number | null;
}

export interface RequestChatPersonDto {
  userId: number;
  fullName: string;
  involved: boolean;
  isAuthor: boolean;
}

export interface RequestChatPeopleDto {
  items: RequestChatPersonDto[];
}

export interface RequestChatUnreadItemDto {
  requestId: number;
  count: number;
  requestType: string;
  involved: boolean;
  mentions: number;
  reactions: number;
  /** Наибольший `seq` непрочитанного чужого сообщения; 0 - нет. */
  lastSeq: number;
  /** Наибольший id непрочитанного чужого события; 0 - нет. */
  lastAuditId: number;
}

export interface RequestChatUnreadDto {
  migrated: boolean;
  /** Бывают строки с `count` 0: в них только упоминания или реакции. */
  items: RequestChatUnreadItemDto[];
  mutedRequestIds: number[];
  /** Последняя запись всего журнала: события с id не больше этого были до ответа. */
  maxAuditId: number;
}

// Лента и поиск.

export interface RequestFeedFileDto {
  name: string;
  mime: string;
}

export type RequestFeedLastKind = 'message' | 'event';

export interface RequestFeedLastDto {
  kind: RequestFeedLastKind;
  authorUserId: number | null;
  authorName: string | null;
  atUtc: number;
  bodyText: string;
  deleted: boolean;
  files: RequestFeedFileDto[];
  /** Заполнено только у события. */
  event: RequestChatEventDto | null;
}

export interface RequestFeedRowDto {
  request: RequestDto;
  activityAtUtc: number;
  last: RequestFeedLastDto | null;
  /** Непрочитанные сообщения и события вместе. */
  unread: number;
  mentions: number;
  reactions: number;
  muted: boolean;
  involved: boolean;
  draft: ImDraft | null;
}

export interface RequestsFeedCursorDto {
  activityAtUtc: number;
  id: number;
}

export interface RequestsFeedDto {
  /** Роль из БД, а не из сеанса; решает только видимость. */
  role: string;
  migrated: boolean;
  items: RequestFeedRowDto[];
  nextCursor: RequestsFeedCursorDto | null;
}

export type RequestSearchField =
  | 'number'
  | 'subject'
  | 'description'
  | 'inventory'
  | 'author'
  | 'category'
  | 'resolution';

/** `matchStart` и `matchLen` считаются в знаках Unicode `snippet`: резать через `Array.from`. */
export interface RequestSearchHitDto {
  row: RequestFeedRowDto;
  field: RequestSearchField;
  snippet: string;
  matchStart: number;
  matchLen: number;
}

export interface RequestsSearchDto {
  items: RequestSearchHitDto[];
  nextCursor: RequestsFeedCursorDto | null;
}

/** `matchStart` и `matchLen` считаются в знаках Unicode `snippet`: резать через `Array.from`. */
export interface RequestChatSearchItemDto {
  messageId: number;
  requestId: number;
  requestType: string;
  seq: number;
  authorName: string | null;
  createdAtUtc: number;
  snippet: string;
  matchStart: number;
  matchLen: number;
}

export interface RequestChatSearchResponseDto {
  items: RequestChatSearchItemDto[];
  hasMore: boolean;
}
