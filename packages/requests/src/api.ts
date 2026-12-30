// Plan 06-05: Requests API wrapper — mirrors tauri commands from 06-03.
//
// Frontend args в apiCall — camelCase; tauri-specta конвертирует в snake_case Rust-аргументы.
// DTO shape — camelCase (RequestDto serde rename_all = "camelCase", S-2).

import { apiCall } from '@trackly/transport/client';
import type {
  ApproveAdRegisterDto,
  OpenRepairRefDto,
  Pagination,
  RepairAssignDeviceDto,
  RepairAssignResultDto,
  RepairCancelDto,
  RepairCompleteDto,
  RepairCreateDto,
  RepairCreateResultDto,
  RepairDeviceHistoryDto,
  RepairDeviceOptionDto,
  RepairLastPlacesDto,
  RepairMergeDto,
  RepairMergeResultDto,
  RepairMoveChoiceDto,
  RepairReceiveDto,
  RepairRejectDto,
  RepairSendDto,
  RepairStateDto,
  RepairTransitionResultDto,
  RequestCategoryDto,
  RequestCountsDto,
  RequestCreateDto,
  RequestDto,
  RequestFeedRowDto,
  RequestFilter,
  RequestHistoryEntryDto,
  RequestListResponse,
  RequestPrinterOptionDto,
  RequestTransitionPayload,
  RequestsFeedCursorDto,
  RequestsFeedDto,
  RequestsRole,
  RequestsSearchDto,
} from './types';
import { expectShape, isDraft, isEvent, isNum, isObj, listOf } from './shape';

export const requests = {
  list: (filter: RequestFilter, pagination: Pagination) =>
    apiCall<RequestListResponse>('requests_list', { filter, pagination }),

  get: (id: number) => apiCall<RequestDto>('requests_get', { id }),

  create: (payload: RequestCreateDto) => apiCall<RequestDto>('requests_create', { dto: payload }),

  transition: (payload: RequestTransitionPayload) =>
    apiCall<RequestDto>('requests_transition', { payload }),

  // GAP-12-07/A4: lifecycle management — delete (Admin/Manager, any status)
  // and self-cancel (Employee author, open status only). Backend BOLA-guard
  // (plan 12-14) is authoritative; these are thin transport wrappers.
  delete: (id: number, version: number) => apiCall<void>('requests_delete', { id, version }),

  cancel: (id: number, version: number) => apiCall<RequestDto>('requests_cancel', { id, version }),

  listCategories: () => apiCall<RequestCategoryDto[]>('requests_list_categories'),

  // D-PRN-01 (Phase 11): minimal printer options for the create-request
  // form's printer dropdown — CreateRequest-gated, not the closed
  // ReadData/ReadPrinters actions (Phase 10 BFLA fix).
  printerOptions: () => apiCall<RequestPrinterOptionDto[]>('request_printer_options'),

  statusCounts: () => apiCall<RequestCountsDto>('requests_counts'),

  getHistory: (id: number) => apiCall<RequestHistoryEntryDto[]>('requests_get_history', { id }),

  // Phase 9 Plan 05: approve an ad_register request (D-REG-02/USR-09/USR-11).
  approveAdRegister: (payload: ApproveAdRegisterDto) =>
    apiCall<RequestDto>('requests_approve_ad_register', { payload }),
};

/** Phase 41.4: ремонтные заявки. Имена команд как в specta_export.rs. */
export const repairs = {
  deviceOptions: () => apiCall<RepairDeviceOptionDto[]>('repairs_device_options'),

  create: (dto: RepairCreateDto) => apiCall<RepairCreateResultDto>('repairs_create', { dto }),

  getState: (requestId: number) => apiCall<RepairStateDto>('repairs_get_state', { requestId }),

  lastPlaces: () => apiCall<RepairLastPlacesDto>('repairs_last_places'),

  openForDevices: (deviceIds: number[]) =>
    apiCall<OpenRepairRefDto[]>('repairs_open_for_devices', { deviceIds }),

  accept: (requestId: number, version: number, choice: RepairMoveChoiceDto) =>
    apiCall<RepairTransitionResultDto>('repairs_accept', { requestId, version, choice }),

  moveToStorage: (requestId: number, version: number, placeId: number) =>
    apiCall<RepairTransitionResultDto>('repairs_move_to_storage', { requestId, version, placeId }),

  send: (dto: RepairSendDto) => apiCall<RepairTransitionResultDto>('repairs_send', { dto }),

  receive: (dto: RepairReceiveDto) =>
    apiCall<RepairTransitionResultDto>('repairs_receive', { dto }),

  complete: (dto: RepairCompleteDto) =>
    apiCall<RepairTransitionResultDto>('repairs_complete', { dto }),

  cancelRepair: (dto: RepairCancelDto) =>
    apiCall<RepairTransitionResultDto>('repairs_cancel_repair', { dto }),

  reject: (dto: RepairRejectDto) => apiCall<RepairTransitionResultDto>('repairs_reject', { dto }),

  cancelByAuthor: (dto: RepairCancelDto) =>
    apiCall<RepairTransitionResultDto>('repairs_cancel_by_author', { dto }),

  assignDevice: (dto: RepairAssignDeviceDto) =>
    apiCall<RepairAssignResultDto>('repairs_assign_device', { dto }),

  mergeIntoOpen: (dto: RepairMergeDto) =>
    apiCall<RepairMergeResultDto>('repairs_merge_into_open', { dto }),

  linkScans: (visitId: number, attachmentIds: number[]) =>
    apiCall<RepairStateDto>('repairs_link_scans', { visitId, attachmentIds }),

  /** HTML акта для браузерной печати (text/html по LAN, строка в Tauri). */
  renderAct: (visitId: number) => apiCall<string>('repairs_render_act', { visitId }),

  /** История ремонтов устройства: заявки, заходы, итог, счётчик (кнопка «Ремонты»). */
  deviceHistory: (deviceId: number) =>
    apiCall<RepairDeviceHistoryDto>('repairs_device_history', { deviceId }),

  /** HTML полного отчёта о ремонтах устройства для печати. */
  renderDeviceReport: (deviceId: number) =>
    apiCall<string>('repairs_render_device_report', { deviceId }),
};

/** Лента заявок; роль - из БД, решает только видимость. */
export type RequestsFeedPage = Omit<RequestsFeedDto, 'role'> & { role: RequestsRole };

export interface RequestsFeedParams {
  group: 'active' | 'closed' | 'all';
  cursor?: RequestsFeedCursorDto | null;
  /** От 1 до 50. */
  limit?: number;
  /** Не больше 50; с ними группа, курсор и `limit` не действуют. */
  requestIds?: number[];
}

export interface RequestsSearchParams {
  query: string;
  cursor?: RequestsFeedCursorDto | null;
  /** От 1 до 20. */
  limit?: number;
  /** Действует только у Администратора. */
  includeAdRegister?: boolean;
}

const isStr = (v: unknown): v is string => typeof v === 'string';
const isBool = (v: unknown): v is boolean => typeof v === 'boolean';

const isCursor = (v: unknown): boolean =>
  v === null || (isObj(v) && isNum(v.activityAtUtc) && isNum(v.id));

const isLast = (v: unknown): boolean =>
  v === null ||
  (isObj(v) &&
    isNum(v.atUtc) &&
    isStr(v.bodyText) &&
    isBool(v.deleted) &&
    listOf(v.files, (f) => isStr(f.name) && isStr(f.mime)) &&
    (v.kind === 'event' ? isEvent(v.event) : v.kind === 'message'));

const isRow = (v: unknown): v is RequestFeedRowDto =>
  isObj(v) &&
  isObj(v.request) &&
  isNum(v.request.id) &&
  isStr(v.request.requestType) &&
  isStr(v.request.status) &&
  isNum(v.activityAtUtc) &&
  isLast(v.last) &&
  isNum(v.unread) &&
  isNum(v.mentions) &&
  isNum(v.reactions) &&
  isBool(v.muted) &&
  isBool(v.involved) &&
  (v.draft === null || isDraft(v.draft));

const isFeed = (v: unknown): v is RequestsFeedPage =>
  isObj(v) &&
  (v.role === 'admin' || v.role === 'manager' || v.role === 'employee') &&
  isBool(v.migrated) &&
  listOf(v.items, isRow) &&
  isCursor(v.nextCursor);

const isSearch = (v: unknown): v is RequestsSearchDto =>
  isObj(v) &&
  listOf(
    v.items,
    (h) =>
      isRow(h.row) &&
      isStr(h.field) &&
      isStr(h.snippet) &&
      isNum(h.matchStart) &&
      isNum(h.matchLen),
  ) &&
  isCursor(v.nextCursor);

export const requestsFeed = async (params: RequestsFeedParams): Promise<RequestsFeedPage> =>
  expectShape('requests_feed', await apiCall<unknown>('requests_feed', { ...params }), isFeed);

export const requestsSearch = async (params: RequestsSearchParams): Promise<RequestsSearchDto> =>
  expectShape(
    'requests_search',
    await apiCall<unknown>('requests_search', { ...params }),
    isSearch,
  );
