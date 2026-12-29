// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Список бесед и суммарный счётчик непрочитанного. Числа даёт сервер (im_list.unreadCount),
// клиент ничего не считает локально. Сигнал im_changed перечитывает сводку независимо от rev
// (ADR 0003 §7, условие клиента Фазы 47): сравнение с известной rev отбросило бы сигнал
// отключения собеседника.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import { isRequest } from '../policies/kinds';
import { unreadConvCount, type NotifyConvLike } from '../policies/notifyBadge';
import { showChatToast } from '../toast.svelte';
import type { ImConversation, ImFrame } from '../types';
import {
  findConversation,
  openContext,
  patchConversation,
  setOpenContext,
} from './openContext.svelte';
import {
  startChatRealtime,
  stopChatRealtime,
  subscribeFrames,
  subscribeResync,
} from './realtime.svelte';

/** Окно схлопывания серии сигналов. */
export const REFRESH_DEBOUNCE_MS = 500;
/** Предел ожидания: частые сигналы не откладывают перечитывание бесконечно. */
export const REFRESH_MAX_WAIT_MS = 2000;

export const chatConversations = $state({
  list: [] as ImConversation[],
  loaded: false,
  error: false,
  /** Открытая и читаемая беседа: в суммарный счётчик не входит, пока открыта. */
  openId: null as number | null,
});

let token = 0;
let timer: ReturnType<typeof setTimeout> | null = null;
/** Момент первого сигнала серии, мс. */
let waitingSince = 0;
let started = 0;
let offs: Array<() => void> = [];
const draftHandlers = new Set<() => void>();
const prefsHandlers = new Set<() => void>();

registerUserScopedReset(() => {
  token += 1;
  if (timer !== null) {
    clearTimeout(timer);
    timer = null;
  }
  chatConversations.list = [];
  chatConversations.loaded = false;
  chatConversations.error = false;
  chatConversations.openId = null;
  requestMutes.clear();
});

function isConversation(c: unknown): c is ImConversation {
  return (
    !!c &&
    typeof c === 'object' &&
    typeof (c as ImConversation).id === 'number' &&
    typeof (c as ImConversation).unreadCount === 'number'
  );
}

/**
 * Число бесед с непрочитанным по политике unreadConvCount (D-23), не сумма сообщений;
 * открытая беседа не считается.
 */
export function unreadTotal(): number {
  return unreadConvCount(chatConversations.list.map(toNotifyConv), chatConversations.openId);
}

function toNotifyConv(c: ImConversation): NotifyConvLike {
  return {
    id: c.id,
    muted: c.muted === true,
    unreadCount: c.unreadCount,
    unreadMentionCount: c.unreadMentionCount ?? 0,
    unreadReactionCount: c.unreadReactionCount ?? 0,
  };
}

/** Открытая беседа исключается из суммарного счётчика; unreadCount беседы не меняется. */
export function setOpenConversation(id: number | null): void {
  chatConversations.openId = id;
}

/** Перечитывает im_list. Ответ другой формы или устаревший список не затирает. */
export async function loadConversations(): Promise<void> {
  const mine = ++token;
  try {
    const res = await getChatHost().call('im_list', {});
    if (mine !== token) return;
    const conv = (res as { conversations?: unknown } | null)?.conversations;
    if (!Array.isArray(conv) || !conv.every(isConversation)) return;
    // Беседа, которой нет в ответе (скрытая), пропадает: слияния со старым списком нет.
    chatConversations.list = conv;
    chatConversations.loaded = true;
    chatConversations.error = false;
  } catch {
    if (mine !== token) return;
    chatConversations.error = true;
  }
}

/** Отложенное перечитывание (серия сигналов — один запрос). */
export function scheduleRefresh(): void {
  const now = Date.now();
  if (timer === null) waitingSince = now;
  else clearTimeout(timer);
  const left = Math.max(0, waitingSince + REFRESH_MAX_WAIT_MS - now);
  timer = setTimeout(
    () => {
      timer = null;
      void loadConversations();
    },
    Math.min(REFRESH_DEBOUNCE_MS, left),
  );
}

/**
 * Убирает беседу сразу после выхода из неё. Ответ im_list, начатый раньше, ещё содержит строку:
 * он отбрасывается, список перечитается.
 */
export function removeConversation(id: number): void {
  chatConversations.list = chatConversations.list.filter((c) => c.id !== id);
  token += 1;
  scheduleRefresh();
}

/**
 * Применяет свежую сводку из ответа действия (im_mark_read, im_pin...) без перечитывания.
 * Заявка в список не попадает: её сводка обновляет только открытую вне списка беседу.
 */
export function upsertConversation(dto: unknown): void {
  if (!isConversation(dto)) return;
  if (isRequest(dto.kind)) {
    if (openContext.conversation?.id === dto.id) setOpenContext(dto);
    return;
  }
  const i = chatConversations.list.findIndex((c) => c.id === dto.id);
  if (i < 0) {
    chatConversations.list = [dto, ...chatConversations.list];
    // im_list, начатый раньше, новой беседы не знает: его ответ отбрасывается, список перечитается.
    token += 1;
    scheduleRefresh();
  } else {
    const next = chatConversations.list.slice();
    next[i] = dto;
    chatConversations.list = next;
  }
}

export const MUTE_ERROR_TEXT = 'Не удалось изменить уведомления беседы. Повторите попытку.';

/** Номер последнего запроса im_mute по беседе: ответ и откат применяет только последний (U-WR-04). */
const muteReq = new Map<number, number>();
let muteSeq = 0;

/**
 * Заглушение беседы: значение меняется оптимистично; при ошибке сервера откатывается и
 * показывается тост. Ответ im_mute (сводка беседы) применяется, иначе список перечитывается.
 * Ответ или ошибка более раннего запроса (быстрое «заглушить → включить») не трогают значение,
 * выставленное более поздним; откат пишет прежнее значение, только если в списке всё ещё наше
 * оптимистичное (его не перезаписало перечитывание scope=mute), и сверяется с сервером.
 * Заявка заглушается своей операцией, список при этом не перечитывается.
 */
export async function setConversationMuted(id: number, muted: boolean): Promise<void> {
  const known = findConversation(id);
  if (known && isRequest(known.kind)) return setRequestMuted(known, muted);
  const req = ++muteSeq;
  muteReq.set(id, req);
  const latest = () => muteReq.get(id) === req;
  const i = chatConversations.list.findIndex((c) => c.id === id);
  const prev = i < 0 ? undefined : chatConversations.list[i].muted;
  if (i >= 0) {
    const next = chatConversations.list.slice();
    next[i] = { ...next[i], muted };
    chatConversations.list = next;
  }
  try {
    const res = await getChatHost().call('im_mute', { conversationId: id, muted });
    const dto = (res as { conversation?: unknown } | null)?.conversation ?? res;
    if (latest() && isConversation(dto)) upsertConversation(dto);
    else scheduleRefresh();
  } catch {
    const j = chatConversations.list.findIndex((c) => c.id === id);
    if (latest() && j >= 0 && chatConversations.list[j].muted === muted) {
      const next = chatConversations.list.slice();
      next[j] = { ...next[j], muted: prev };
      chatConversations.list = next;
    }
    scheduleRefresh();
    showChatToast('error', MUTE_ERROR_TEXT);
  }
}

interface RequestMute {
  /** Последнее значение, выбранное пользователем. */
  value: boolean;
  /** Что сохранено на сервере: значение до серии нажатий, затем из последнего удачного запроса. */
  base: boolean | undefined;
  baseReq: number;
  pending: number;
}

/** Незавершённые заглушения заявок по id беседы. */
const requestMutes = new Map<number, RequestMute>();

/**
 * Заглушение заявки (request_chat_mute, ответ пустой). Перечитать, как im_list, здесь нечего,
 * поэтому после серии нажатий остаётся значение последнего удачного запроса, а не последнего
 * нажатого.
 */
async function setRequestMuted(conv: ImConversation, muted: boolean): Promise<void> {
  const { id, requestId } = conv;
  const req = ++muteSeq;
  const entry = requestMutes.get(id) ?? { value: muted, base: conv.muted, baseReq: 0, pending: 0 };
  requestMutes.set(id, entry);
  entry.value = muted;
  entry.pending += 1;
  patchConversation(id, { muted });
  let failed = false;
  try {
    await getChatHost().call('request_chat_mute', { requestId, muted });
    if (req > entry.baseReq) {
      entry.base = muted;
      entry.baseReq = req;
    }
  } catch {
    failed = true;
  }
  // Пользователь сменился: ни значения, ни тоста.
  if (requestMutes.get(id) !== entry) return;
  entry.pending -= 1;
  if (entry.pending === 0) {
    requestMutes.delete(id);
    // Без удачных запросов откатывается только своё значение, а не пришедшее с сервера.
    if (entry.baseReq > 0 || findConversation(id)?.muted === entry.value) {
      patchConversation(id, { muted: entry.base });
    }
  }
  if (failed) showChatToast('error', MUTE_ERROR_TEXT);
}

/** Подписчик сигнала prefs (оформление); возвращает отписку. */
export function onPrefsSignal(handler: () => void): () => void {
  prefsHandlers.add(handler);
  return () => {
    prefsHandlers.delete(handler);
  };
}

/** Подписчик сигнала draft (черновики; подписывается drafts.svelte.ts, обратного импорта нет); возвращает отписку. */
export function onDraftSignal(handler: () => void): () => void {
  draftHandlers.add(handler);
  return () => {
    draftHandlers.delete(handler);
  };
}

function handleFrame(frame: ImFrame): void {
  // Заявок в списке нет: перечитывать im_list из-за них не нужно (T-56-40-02).
  if (frame.origin === 'request') return;
  if (frame.type === 'im_changed') {
    scheduleRefresh();
    return;
  }
  // Набор, присутствие и обрыв связи список не перечитывают.
  if (frame.type !== 'im_state_changed') return;
  switch (frame.scope) {
    case 'read':
    case 'list':
    case 'mute':
    case 'reaction':
      scheduleRefresh();
      break;
    case 'draft':
      for (const h of [...draftHandlers]) h();
      break;
    case 'prefs':
      for (const h of [...prefsHandlers]) h();
      break;
  }
}

/** Запускает загрузку и подписки (refcount); возвращает остановку. */
export function startChatConversations(): () => void {
  started += 1;
  if (started === 1) {
    startChatRealtime();
    offs = [subscribeFrames(handleFrame), subscribeResync(() => void loadConversations())];
  }
  void loadConversations();
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    started -= 1;
    if (started > 0) return;
    for (const off of offs) off();
    offs = [];
    stopChatRealtime();
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
  };
}
