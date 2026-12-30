// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Чат открытой заявки (Фаза 56, D-02, D-20, D-26): сводка беседы, события, черновик и состояние
// экрана. Источник - request_chat_open; ленту, прочтение и черновик дальше ведут сторы пакета чата,
// сюда приходят их кадры из WsEvent. Открыта одна заявка: события остальных её не меняют.
//
// Ответы упорядочены: `session` отбрасывает прежнюю заявку и прежнего пользователя (T-56-26-02),
// номера запросов - ответ, который обогнал более поздний.
import { tick } from 'svelte';
import { onWsEvent, onWsResync, type WsEvent } from '@trackly/transport/ws';
import { pushToast } from '@trackly/kit/stores/toast.svelte';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { isGoneOrForbidden } from '@trackly/chat/policies/sendPolicy';
import { isEditing } from '@trackly/chat/stores/edit.svelte';
import { openContext } from '@trackly/chat/stores/openContext.svelte';
import { injectFrame } from '@trackly/chat/stores/realtime.svelte';
import type { ImConversation, ImDraft } from '@trackly/chat/types';
import type { RequestChatEventDto } from '../../../bindings';
import { eventCode } from '@trackly/requests/chat/eventPresentation';
import { requestChat, type RequestChatOpened } from '@trackly/requests/chat/requestChatApi';
import { toImFrame } from '@trackly/requests/chat/requestChatFrames';

/** Серия сигналов (прочтение, реакции, черновик) - одно перечитывание. */
export const RELOAD_DELAY_MS = 300;
const EDIT_LOST = 'Правка не сохранена.';

export type RequestThreadPhase = 'loading' | 'ready' | 'not_migrated' | 'denied' | 'error';

const closed = () => ({
  requestId: null as number | null,
  phase: 'loading' as RequestThreadPhase,
  /** Живая сводка. */
  conversation: null as ImConversation | null,
  /** Сводка на момент открытия ленты: курсор разделителя «Новое». */
  summary: null as ImConversation | null,
  draft: null as ImDraft | null,
  events: [] as RequestChatEventDto[],
  readAuditId: 0,
  mergedIntoRequestId: null as number | null,
});

export const requestThread = $state({
  ...closed(),
  /** Растёт, когда ленту надо открыть заново: после объединения номера сообщений другие. Не
   *  сбрасывается: по нему же видно, к какой ленте относится просьба перейти к сообщению. */
  epoch: 0,
});

let session = 0;
let asked = 0;
/** Номера запросов, чьи ответы уже применены. */
let summaryDone = 0;
let eventsDone = 0;
/** Доступ мог пропасть: до удачного ответа переписку на экране не оставлять при сбое. */
let mustConfirm = false;
/** Сводка, с которой лента откроется заново, когда закончится правка сообщения. */
let waiting: ImConversation | null = null;
let timer: ReturnType<typeof setTimeout> | null = null;
let offs: Array<() => void> = [];

function clear(): void {
  session += 1;
  summaryDone = asked;
  eventsDone = asked;
  mustConfirm = false;
  waiting = null;
  if (timer !== null) clearTimeout(timer);
  timer = null;
  Object.assign(requestThread, closed());
}

registerUserScopedReset(clear);

/** Убирает переписку с экрана (T-56-26-01); заявка остаётся открытой. */
function blank(phase: 'loading' | 'denied' | 'error'): void {
  const { requestId, conversation } = requestThread;
  waiting = null;
  // Вместе с перепиской уходит и поле ввода с правкой. Тосты чата живут в ней же, поэтому тост приложения.
  if (conversation !== null && isEditing(conversation.id)) pushToast('info', EDIT_LOST);
  Object.assign(requestThread, closed(), { requestId, phase });
}

/** Открывает чат заявки; прежний закрывается. */
export function openRequestThread(requestId: number): void {
  closeRequestThread();
  requestThread.requestId = requestId;
  offs = [onWsEvent(onEvent), onWsResync(() => void reloadSummary())];
  void reloadSummary();
}

export function closeRequestThread(): void {
  for (const off of offs) off();
  offs = [];
  clear();
}

/** «Повторить» после неудачной загрузки. */
export function retryRequestThread(): void {
  if (requestThread.phase !== 'error') return;
  blank('loading');
  void reloadSummary();
}

/** Просмотрены события заявки. Функция помнит свою: последний вызов приходит уже при уходе из неё. */
export function eventsReader(requestId: number): (upToAuditId: number) => Promise<void> {
  return async (upToAuditId) => {
    await requestChat.eventsRead(requestId, upToAuditId);
  };
}

/** Сколько раз заявку объединяли: по нему видно, что номера сообщений сменились. */
function mergesIn(events: readonly RequestChatEventDto[]): number {
  return events.filter((e) => /^repair_merge/.test(eventCode(e.action))).length;
}

/** Сторы чата могли узнать о прочтении раньше, чем пришёл этот ответ: курсор назад не идёт. */
function withKnownRead(next: ImConversation): ImConversation {
  const cur = openContext.conversation;
  if (cur?.id !== next.id || cur.lastReadSeq <= next.lastReadSeq) return next;
  return {
    ...next,
    lastReadSeq: cur.lastReadSeq,
    unreadCount: cur.unreadCount,
    unreadMentionCount: cur.unreadMentionCount,
  };
}

function applyOpened(res: RequestChatOpened, n: number): void {
  const wasReady = requestThread.phase === 'ready';
  const merged = wasReady && mergesIn(res.events) !== mergesIn(requestThread.events);
  if (n > eventsDone) {
    eventsDone = n;
    requestThread.events = res.events;
    requestThread.readAuditId = res.readAuditId;
  }
  requestThread.mergedIntoRequestId = res.mergedIntoRequestId ?? null;
  const conversation = res.state === 'ok' ? res.conversation : null;
  if (conversation === null) {
    requestThread.conversation = null;
    requestThread.summary = null;
    requestThread.draft = null;
    requestThread.phase = 'not_migrated';
    return;
  }
  // Закрытие стирает черновик на сервере, но убирает его с экрана и предупреждает сама ветка:
  // пустой черновик, пришедший раньше, забрал бы текст молча (DSN-12).
  if (!wasReady || !conversation.readOnly) requestThread.draft = res.draft ?? null;
  requestThread.conversation = wasReady && !merged ? withKnownRead(conversation) : conversation;
  if (!wasReady) requestThread.summary = conversation;
  requestThread.phase = 'ready';
  if (waiting !== null) waiting = conversation;
  if (merged) void reopen(conversation);
}

/**
 * После объединения лента открывается заново, но сначала прежняя ветка узнаёт о закрытии заявки.
 * Правка сообщения новую ленту не пережила бы, поэтому открытие ждёт её конца (resumeReopen). Новое
 * тем временем приходит дельтой, а сохранению перенос не мешает: id сообщения прежний.
 */
async function reopen(summary: ImConversation): Promise<void> {
  const mine = session;
  await tick();
  if (mine !== session || requestThread.phase !== 'ready') return;
  if (isEditing(summary.id)) {
    waiting = summary;
    return;
  }
  waiting = null;
  requestThread.summary = summary;
  requestThread.epoch += 1;
}

/** Правку сохранили или отменили: отложенное открытие ленты. */
export function resumeReopen(): void {
  if (waiting !== null) void reopen(waiting);
}

/** Перечитывает всё: сводку, события, черновик. */
export async function reloadSummary(): Promise<void> {
  const id = requestThread.requestId;
  if (id === null) return;
  const mine = session;
  const n = ++asked;
  try {
    const res = await requestChat.open(id);
    if (mine !== session || n < summaryDone) return;
    summaryDone = n;
    mustConfirm = false;
    applyOpened(res, n);
  } catch (e) {
    if (mine !== session || n < summaryDone) return;
    if (isGoneOrForbidden(e)) {
      summaryDone = n;
      blank('denied');
      return;
    }
    // Нет связи: показанное остаётся, повтор - по ресинку или следующему событию.
    const { phase } = requestThread;
    if (mustConfirm || (phase !== 'ready' && phase !== 'not_migrated')) blank('error');
  }
}

/** Перечитывает только события: вложения и курсор прочитанного. */
export async function reloadEvents(): Promise<void> {
  const id = requestThread.requestId;
  if (id === null) return;
  const mine = session;
  const n = ++asked;
  try {
    const res = await requestChat.events(id);
    if (mine !== session || n < eventsDone) return;
    const { phase, events } = requestThread;
    if (phase !== 'ready' && phase !== 'not_migrated') return;
    if (mergesIn(res.events) !== mergesIn(events)) {
      void reloadSummary();
      return;
    }
    eventsDone = n;
    requestThread.events = res.events;
    requestThread.readAuditId = res.readAuditId;
  } catch (e) {
    if (mine === session && n >= eventsDone && isGoneOrForbidden(e)) blank('denied');
  }
}

function scheduleReload(): void {
  timer ??= setTimeout(() => {
    timer = null;
    void reloadSummary();
  }, RELOAD_DELAY_MS);
}

function inject(ev: WsEvent): void {
  const frame = toImFrame(ev);
  if (frame === null || !('conversationId' in frame)) return;
  if (frame.conversationId === requestThread.conversation?.id) injectFrame(frame);
}

function onEvent(ev: WsEvent): void {
  if (ev.type === 'access_changed') {
    mustConfirm = true;
    void reloadSummary();
    return;
  }
  const id = requestThread.requestId;
  if (ev.type === 'attachments_changed') {
    if (ev.parentKind === 'request' && ev.parentId === id) void reloadEvents();
    return;
  }
  if (!('requestId' in ev) || ev.requestId !== id) return;
  switch (ev.type) {
    case 'request_removed':
      asked += 1;
      summaryDone = asked;
      eventsDone = asked;
      blank('denied');
      break;
    case 'request_status_changed':
      void reloadSummary();
      break;
    case 'request_chat_changed':
    case 'request_chat_typing':
      inject(ev);
      break;
    case 'request_chat_state':
      inject(ev);
      if (ev.scope === 'events') void reloadEvents();
      else scheduleReload();
      break;
  }
}
