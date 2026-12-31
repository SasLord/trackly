// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Открытая заявка (Фаза 57, UI-SPEC §3.2): сама заявка, состояние ремонта и история. Ответ
// применяется, только если он на последний запрос своей части: данные прежней заявки в новую
// карточку не попадают (T-57-20-03). Обновление по событиям идёт без спиннера.
import { attachments } from '@trackly/attachments/api';
import type { AttachmentHistoryEventDto } from '@trackly/attachments/types';
import type { FeedPlace } from '@trackly/chat/policies/scroll';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { repairs, requests } from '@trackly/requests/api';
import { refreshFeed, requestsFeed } from '@trackly/requests/feed.svelte';
import { getRequestsHost } from '@trackly/requests/host';
import { handleAccessEvent, selectedErrorAction } from '@trackly/requests/requestsAccess';
import type { RepairStateDto, RequestDto, RequestHistoryEntryDto } from '@trackly/requests/types';
import { parseAppError } from '@trackly/transport/errors';
import { onWsEvent, onWsResync, type WsEvent } from '@trackly/transport/ws';
import { closeRequest } from './requestsNav.svelte';

export interface RequestHistory {
  entries: RequestHistoryEntryDto[];
  files: AttachmentHistoryEventDto[];
}

const empty = () => ({
  request: null as RequestDto | null,
  /** null - не ремонт или ещё не пришло. */
  repair: null as RepairStateDto | null,
  /** Заявка не загрузилась. Сбой обновления загруженной не показывается. */
  error: false,
  history: null as RequestHistory | null,
  historyError: false,
});

export const requestCard = $state({ id: null as number | null, ...empty() });

/** Где остановились в чате открытой заявки: `place` относится к ленте `feed`. */
let chatPlace: { feed: string; place: FeedPlace } | null = null;

export function rememberChatPlace(feed: string, place: FeedPlace): void {
  chatPlace = { feed, place };
}

/** Место для ленты `feed`; у другой ленты номера сообщений свои. */
export function chatPlaceIn(feed: string): FeedPlace | null {
  return chatPlace?.feed === feed ? chatPlace.place : null;
}

const COLLECT_MS = 150;
/** Номер последнего запроса каждой части. */
const last = { request: 0, repair: 0, history: 0 };
let timer: ReturnType<typeof setTimeout> | null = null;

/** Показывает заявку; null - ничего не выбрано. Прежняя стирается сразу. */
export function showRequest(id: number | null): void {
  if (id === requestCard.id) return;
  last.request += 1;
  last.repair += 1;
  last.history += 1;
  if (timer !== null) clearTimeout(timer);
  timer = null;
  chatPlace = null;
  Object.assign(requestCard, { id, ...empty() });
  reload();
}

// Link при смене пользователя зовёт showRequest(null) сам, в resetRequests.
registerUserScopedReset(() => showRequest(null));

function close(): void {
  closeRequest();
  showRequest(null);
}

function reload(): void {
  if (requestCard.id === null) return;
  void readRequest(requestCard.id);
  void readHistory(requestCard.id);
}

async function readRequest(id: number): Promise<void> {
  const mine = ++last.request;
  try {
    const dto = await requests.get(id);
    if (mine !== last.request) return;
    requestCard.request = dto;
    requestCard.error = false;
    if (dto.requestType === 'repair') await readRepair(id);
  } catch (e) {
    if (mine !== last.request) return;
    // Пока заявку не показали, её ждёт открывший, даже если перечитать попросило событие.
    const first = requestCard.request === null;
    const {
      close: gone,
      refresh,
      toast,
    } = selectedErrorAction(parseAppError(e).code, first ? 'load' : 'ws');
    if (gone) close();
    else if (first) requestCard.error = true;
    if (refresh) void refreshFeed();
    if (toast !== null) getRequestsHost().toast('info', toast);
  }
}

async function readRepair(id: number): Promise<void> {
  const mine = ++last.repair;
  try {
    const state = await repairs.getState(id);
    if (mine === last.repair) requestCard.repair = state;
  } catch {
    // Остаётся название устройства из самой заявки; повторит следующее событие.
  }
}

async function readHistory(id: number): Promise<void> {
  const mine = ++last.history;
  try {
    const [entries, files] = await Promise.all([
      requests.getHistory(id),
      attachments.history('request', id),
    ]);
    if (mine !== last.history) return;
    requestCard.history = { entries, files };
    requestCard.historyError = false;
  } catch {
    if (mine === last.history && requestCard.history === null) requestCard.historyError = true;
  }
}

/** Ответ сервера на действие в карточке: показывается сразу, без события и нового чтения. */
export function takeRequest(request: RequestDto, repair: RepairStateDto | null): void {
  if (requestCard.id !== request.id) return;
  last.request += 1;
  last.repair += 1;
  requestCard.request = request;
  requestCard.repair = repair;
  void readHistory(request.id);
}

/** Действие не прошло: заявка на экране могла устареть. */
export async function rereadRequest(): Promise<void> {
  if (requestCard.id === null) return;
  void readHistory(requestCard.id);
  await readRequest(requestCard.id);
}

/** «Повторить» вместо карточки. */
export function retryRequest(): void {
  requestCard.error = false;
  requestCard.historyError = false;
  reload();
}

/** «Повторить» в «Истории». */
export function retryHistory(): void {
  if (requestCard.id === null) return;
  requestCard.historyError = false;
  void readHistory(requestCard.id);
}

/** Одно действие даёт несколько событий: они собираются, но окно не продлевают. */
function mark(): void {
  timer ??= setTimeout(() => {
    timer = null;
    reload();
  }, COLLECT_MS);
}

function concerns(ev: WsEvent, id: number): boolean {
  switch (ev.type) {
    case 'request_status_changed':
      return ev.requestId === id;
    case 'request_chat_state':
      return ev.requestId === id && ev.scope === 'events';
    case 'attachments_changed':
      return ev.parentKind === 'request' && ev.parentId === id;
    case 'entities_changed':
      // Место и статус устройства меняют и мимо заявки.
      return requestCard.request?.requestType === 'repair';
    default:
      return false;
  }
}

/** Подписывает карточку на события; возвращает остановку. */
export function startRequestCard(): () => void {
  const offs = [
    onWsEvent((ev) => {
      if (requestCard.id === null) return;
      if (concerns(ev, requestCard.id)) mark();
      // Список и роль перечитывает сама лента.
      void handleAccessEvent(ev, {
        selectedId: () => requestCard.id,
        role: () => requestsFeed.role,
        refreshSession: async () => {},
        refreshAll: () => {},
        reloadSelected: mark,
        close,
      });
    }),
    onWsResync(reload),
  ];
  return () => {
    for (const off of offs) off();
  };
}
