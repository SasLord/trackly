// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Список бесед и суммарный счётчик непрочитанного. Числа даёт сервер (im_list.unreadCount),
// клиент ничего не считает локально. Сигнал im_changed перечитывает сводку независимо от rev
// (ADR 0003 §7, условие клиента Фазы 47): сравнение с известной rev отбросило бы сигнал
// отключения собеседника.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import type { ImConversation, ImFrame } from '../types';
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
});

function isConversation(c: unknown): c is ImConversation {
  return (
    !!c &&
    typeof c === 'object' &&
    typeof (c as ImConversation).id === 'number' &&
    typeof (c as ImConversation).unreadCount === 'number'
  );
}

/** Сумма unreadCount с сервера; открытая беседа не мигает бейджем. */
export function unreadTotal(): number {
  let sum = 0;
  for (const c of chatConversations.list) {
    if (c.id === chatConversations.openId) continue;
    sum += c.unreadCount;
  }
  return sum;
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

/** Применяет свежую сводку из ответа действия (im_mark_read, im_pin...) без перечитывания. */
export function upsertConversation(dto: unknown): void {
  if (!isConversation(dto)) return;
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
  if (frame.type === 'im_changed') {
    scheduleRefresh();
    return;
  }
  switch (frame.scope) {
    case 'read':
    case 'list':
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
