// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// События открытой ветки (Фаза 56, D-04, D-06, D-09): список, курсор прочитанного и цель перехода из
// полосы состояния. Данные кладёт тот, кто открывает ветку: setThreadEvents ДО startTracking (иначе
// событие не попадёт под разделитель «Новое»), clearThreadEvents при закрытии. Прочтение по видимости
// считает readTracker.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import type { ThreadEvent } from '../policies/threadModels';
import { chatMessages, extendToTime } from './messages.svelte';

export const threadEvents = $state({
  conversationId: null as number | null,
  /** В порядке сервера: по времени, затем по id. */
  items: [] as ThreadEvent[],
  /** До какого auditId прочитано по данным сервера. */
  readAuditId: 0,
  /** Просьба ленте показать событие; n растёт на каждую. */
  focusReq: null as { key: string; n: number } | null,
});

let focusN = 0;

export function clearThreadEvents(): void {
  threadEvents.conversationId = null;
  threadEvents.items = [];
  threadEvents.readAuditId = 0;
  threadEvents.focusReq = null;
}

registerUserScopedReset(clearThreadEvents);

/** Новый список той же беседы заменяет прежний; курсор назад не идёт (ответы приходят вразнобой). */
export function setThreadEvents(
  conversationId: number,
  items: ThreadEvent[],
  readAuditId: number,
): void {
  if (threadEvents.conversationId !== conversationId) clearThreadEvents();
  threadEvents.conversationId = conversationId;
  threadEvents.items = items;
  threadEvents.readAuditId = Math.max(threadEvents.readAuditId, readAuditId);
}

/** События беседы; у беседы без событий - пустой список. */
export function eventsOf(conversationId: number | null): ThreadEvent[] {
  return conversationId !== null && threadEvents.conversationId === conversationId
    ? threadEvents.items
    : [];
}

/**
 * Переход к событию (UI-SPEC §3.3): лента ставит его в середину, подсвечивает и отдаёт ему фокус. Вне
 * окна - сначала догрузка. false - события нет или загрузка не удалась: лента остаётся на месте.
 */
export async function jumpToEvent(key: string): Promise<boolean> {
  const id = chatMessages.conversationId;
  const event = eventsOf(id).find((e) => e.key === key);
  // Без auditId строку в ленте не найти; полоса состояния на такие события не ведёт.
  if (!event || event.auditId === null) return false;
  if (!(await extendToTime(event.atUtc))) return false;
  if (threadEvents.conversationId !== id) return false;
  focusN += 1;
  threadEvents.focusReq = { key, n: focusN };
  return true;
}
