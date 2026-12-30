// Проверка дрейфа типов между bindings и структурными копиями в packages/*.
// Пакеты не импортируют bindings (D-17), поэтому их DTO объявлены заново; здесь
// взаимная присваиваемость. Если поле разошлось, `svelte-check` краснеет.
import type { WsEvent as BindingsWsEvent } from './bindings-phase6';
import type { WsEvent as PackageWsEvent } from '@trackly/transport/ws';

type Assert<T extends true> = T;
type Both<A, B> = [A] extends [B] ? ([B] extends [A] ? true : false) : false;
/** Имена полей сверяются отдельно: лишнее необязательное поле присваиванию не мешает. */
type Mutual<A, B> = Both<A, B> extends true ? Both<keyof A, keyof B> : false;

export type WsEventCompat = Assert<Mutual<BindingsWsEvent, PackageWsEvent>>;

// Вложения (план 17): DTO bindings <-> структурные типы packages/attachments.
import type {
  AttachmentDto as BAttachmentDto,
  AttachmentHistoryEventDto as BAttachmentHistoryEventDto,
  AttachmentLimitDto as BAttachmentLimitDto,
  AttachmentListDto as BAttachmentListDto,
  IntegrityReportDto as BIntegrityReportDto,
} from './bindings';
import type {
  AttachmentDto as PAttachmentDto,
  AttachmentHistoryEventDto as PAttachmentHistoryEventDto,
  AttachmentLimitDto as PAttachmentLimitDto,
  AttachmentListDto as PAttachmentListDto,
  IntegrityReportDto as PIntegrityReportDto,
} from '@trackly/attachments/types';

export type AttachmentDtoCompat = Assert<Mutual<BAttachmentDto, PAttachmentDto>>;
export type AttachmentListDtoCompat = Assert<Mutual<BAttachmentListDto, PAttachmentListDto>>;
export type AttachmentHistoryEventDtoCompat = Assert<
  Mutual<BAttachmentHistoryEventDto, PAttachmentHistoryEventDto>
>;
export type AttachmentLimitDtoCompat = Assert<Mutual<BAttachmentLimitDto, PAttachmentLimitDto>>;
export type IntegrityReportDtoCompat = Assert<Mutual<BIntegrityReportDto, PIntegrityReportDto>>;

// Расследование заявок (Фаза 56, план 33): DTO bindings <-> типы packages/chatmod.
import type {
  DeletedRowDto as BDeletedRowDto,
  ModLogRowDto as BModLogRowDto,
  ModRequestDto as BModRequestDto,
  ModRequestRowDto as BModRequestRowDto,
  ModRequestsListResponseDto as BModRequestsListResponseDto,
  RequestChatEventDto as BRequestChatEventDto,
} from './bindings';
import type {
  DeletedRowDto as PDeletedRowDto,
  ModLogRowDto as PModLogRowDto,
  ModRequestDto as PModRequestDto,
  ModRequestEventDto as PModRequestEventDto,
  ModRequestRowDto as PModRequestRowDto,
  ModRequestsListResponse as PModRequestsListResponse,
} from '@trackly/chatmod/modApi';

export type DeletedRowDtoCompat = Assert<Mutual<BDeletedRowDto, PDeletedRowDto>>;
export type ModLogRowDtoCompat = Assert<Mutual<BModLogRowDto, PModLogRowDto>>;
export type ModRequestDtoCompat = Assert<Mutual<BModRequestDto, PModRequestDto>>;
export type ModRequestRowDtoCompat = Assert<Mutual<BModRequestRowDto, PModRequestRowDto>>;
export type ModRequestsListCompat = Assert<
  Mutual<BModRequestsListResponseDto, PModRequestsListResponse>
>;
export type ModRequestEventDtoCompat = Assert<Mutual<BRequestChatEventDto, PModRequestEventDto>>;

// Заявки (Фаза 57, план 12): DTO bindings <-> типы packages/requests.
import type * as B from './bindings';
import type { RequestDto as Phase6RequestDto } from './bindings-phase6';
import type { UserRole } from '$lib/stores/auth.svelte';
import type * as P from '@trackly/requests/types';

/** Сервер объявляет `adSubtype` строкой, пакет - двумя значениями; остальное сверяется как есть. */
type FromServer<T> = {
  [K in keyof T]: K extends 'adSubtype'
    ? [T[K]] extends [string | null]
      ? P.RequestAdSubtype
      : T[K]
    : FromServer<T[K]>;
};

export type RequestsRoleCompat = Assert<Mutual<UserRole, P.RequestsRole>>;
export type RequestAdSubtypeCompat = Assert<Mutual<Phase6RequestDto, P.RequestDto>>;
export type PaginationCompat = Assert<Mutual<FromServer<B.Pagination>, P.Pagination>>;
export type RequestDtoCompat = Assert<Mutual<FromServer<B.RequestDto>, P.RequestDto>>;
export type RequestCategoryDtoCompat = Assert<
  Mutual<FromServer<B.RequestCategoryDto>, P.RequestCategoryDto>
>;
export type RequestPrinterOptionDtoCompat = Assert<
  Mutual<FromServer<B.RequestPrinterOptionDto>, P.RequestPrinterOptionDto>
>;
export type RequestFilterCompat = Assert<Mutual<FromServer<B.RequestFilter>, P.RequestFilter>>;
export type RequestListResponseCompat = Assert<
  Mutual<FromServer<B.RequestListResponse>, P.RequestListResponse>
>;
export type RequestCreateDtoCompat = Assert<
  Mutual<FromServer<B.RequestCreateDto>, P.RequestCreateDto>
>;
export type RequestTransitionPayloadCompat = Assert<
  Mutual<FromServer<B.RequestTransitionPayload>, P.RequestTransitionPayload>
>;
export type RequestCountsDtoCompat = Assert<
  Mutual<FromServer<B.RequestCountsDto>, P.RequestCountsDto>
>;
export type RequestHistoryEntryDtoCompat = Assert<
  Mutual<FromServer<B.RequestHistoryEntryDto>, P.RequestHistoryEntryDto>
>;
export type ApproveAdRegisterDtoCompat = Assert<
  Mutual<FromServer<B.ApproveAdRegisterDto>, P.ApproveAdRegisterDto>
>;
export type RepairDeviceOptionDtoCompat = Assert<
  Mutual<FromServer<B.RepairDeviceOptionDto>, P.RepairDeviceOptionDto>
>;
export type RepairCreateDtoCompat = Assert<
  Mutual<FromServer<B.RepairCreateDto>, P.RepairCreateDto>
>;
export type RepairCreateResultDtoCompat = Assert<
  Mutual<FromServer<B.RepairCreateResultDto>, P.RepairCreateResultDto>
>;
export type RepairVisitDtoCompat = Assert<Mutual<FromServer<B.RepairVisitDto>, P.RepairVisitDto>>;
export type RepairStateDtoCompat = Assert<Mutual<FromServer<B.RepairStateDto>, P.RepairStateDto>>;
export type RepairTransitionResultDtoCompat = Assert<
  Mutual<FromServer<B.RepairTransitionResultDto>, P.RepairTransitionResultDto>
>;
export type RepairLastPlacesDtoCompat = Assert<
  Mutual<FromServer<B.RepairLastPlacesDto>, P.RepairLastPlacesDto>
>;
export type OpenRepairRefDtoCompat = Assert<
  Mutual<FromServer<B.OpenRepairRefDto>, P.OpenRepairRefDto>
>;
export type RepairMoveChoiceDtoCompat = Assert<
  Mutual<FromServer<B.RepairMoveChoiceDto>, P.RepairMoveChoiceDto>
>;
export type RepairSendDtoCompat = Assert<Mutual<FromServer<B.RepairSendDto>, P.RepairSendDto>>;
export type RepairReceiveDtoCompat = Assert<
  Mutual<FromServer<B.RepairReceiveDto>, P.RepairReceiveDto>
>;
export type RepairCompleteDtoCompat = Assert<
  Mutual<FromServer<B.RepairCompleteDto>, P.RepairCompleteDto>
>;
export type RepairCancelDtoCompat = Assert<
  Mutual<FromServer<B.RepairCancelDto>, P.RepairCancelDto>
>;
export type RepairRejectDtoCompat = Assert<
  Mutual<FromServer<B.RepairRejectDto>, P.RepairRejectDto>
>;
export type RepairAssignDeviceDtoCompat = Assert<
  Mutual<FromServer<B.RepairAssignDeviceDto>, P.RepairAssignDeviceDto>
>;
export type RepairAssignResultDtoCompat = Assert<
  Mutual<FromServer<B.RepairAssignResultDto>, P.RepairAssignResultDto>
>;
export type RepairMergeDtoCompat = Assert<Mutual<FromServer<B.RepairMergeDto>, P.RepairMergeDto>>;
export type RepairMergeResultDtoCompat = Assert<
  Mutual<FromServer<B.RepairMergeResultDto>, P.RepairMergeResultDto>
>;
export type RepairHistoryRequestDtoCompat = Assert<
  Mutual<FromServer<B.RepairHistoryRequestDto>, P.RepairHistoryRequestDto>
>;
export type RepairDeviceHistoryDtoCompat = Assert<
  Mutual<FromServer<B.RepairDeviceHistoryDto>, P.RepairDeviceHistoryDto>
>;
export type RequestChatEventFileDtoCompat = Assert<
  Mutual<FromServer<B.RequestChatEventFileDto>, P.RequestChatEventFileDto>
>;
export type RequestChatEventDtoCompat = Assert<
  Mutual<FromServer<B.RequestChatEventDto>, P.RequestChatEventDto>
>;
export type RequestChatEventsDtoCompat = Assert<
  Mutual<FromServer<B.RequestChatEventsDto>, P.RequestChatEventsDto>
>;
export type RequestChatOpenStateCompat = Assert<
  Mutual<FromServer<B.RequestChatOpenState>, P.RequestChatOpenState>
>;
// Беседа берётся из пакета чата: там часть полей обязательна, у сервера они с умолчанием.
export type RequestChatOpenDtoCompat = Assert<
  Mutual<Omit<B.RequestChatOpenDto, 'conversation'>, Omit<P.RequestChatOpenDto, 'conversation'>>
>;
export type RequestChatConversationCompat = Assert<
  Mutual<
    Required<NonNullable<B.RequestChatOpenDto['conversation']>>,
    Required<NonNullable<P.RequestChatOpenDto['conversation']>>
  >
>;
export type RequestChatPersonDtoCompat = Assert<
  Mutual<FromServer<B.RequestChatPersonDto>, P.RequestChatPersonDto>
>;
export type RequestChatPeopleDtoCompat = Assert<
  Mutual<FromServer<B.RequestChatPeopleDto>, P.RequestChatPeopleDto>
>;
export type RequestChatUnreadItemDtoCompat = Assert<
  Mutual<FromServer<B.RequestChatUnreadItemDto>, P.RequestChatUnreadItemDto>
>;
export type RequestChatUnreadDtoCompat = Assert<
  Mutual<FromServer<B.RequestChatUnreadDto>, P.RequestChatUnreadDto>
>;
export type RequestFeedFileDtoCompat = Assert<
  Mutual<FromServer<B.RequestFeedFileDto>, P.RequestFeedFileDto>
>;
export type RequestFeedLastKindCompat = Assert<
  Mutual<FromServer<B.RequestFeedLastKind>, P.RequestFeedLastKind>
>;
export type RequestFeedLastDtoCompat = Assert<
  Mutual<FromServer<B.RequestFeedLastDto>, P.RequestFeedLastDto>
>;
export type RequestFeedRowDtoCompat = Assert<
  Mutual<FromServer<B.RequestFeedRowDto>, P.RequestFeedRowDto>
>;
export type RequestsFeedCursorDtoCompat = Assert<
  Mutual<FromServer<B.RequestsFeedCursorDto>, P.RequestsFeedCursorDto>
>;
export type RequestsFeedDtoCompat = Assert<
  Mutual<FromServer<B.RequestsFeedDto>, P.RequestsFeedDto>
>;
export type RequestSearchFieldCompat = Assert<
  Mutual<FromServer<B.RequestSearchField>, P.RequestSearchField>
>;
export type RequestSearchHitDtoCompat = Assert<
  Mutual<FromServer<B.RequestSearchHitDto>, P.RequestSearchHitDto>
>;
export type RequestsSearchDtoCompat = Assert<
  Mutual<FromServer<B.RequestsSearchDto>, P.RequestsSearchDto>
>;
export type RequestChatSearchItemDtoCompat = Assert<
  Mutual<FromServer<B.RequestChatSearchItemDto>, P.RequestChatSearchItemDto>
>;
export type RequestChatSearchResponseDtoCompat = Assert<
  Mutual<FromServer<B.RequestChatSearchResponseDto>, P.RequestChatSearchResponseDto>
>;
