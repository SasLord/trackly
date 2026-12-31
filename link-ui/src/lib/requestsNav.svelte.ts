// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Что сейчас на экране Link: «Чат», «Заявки» или «Модерация» (Фаза 57, D-04, D-15). «Модерация»
// накрывает обе вкладки и вкладку не меняет, поэтому возврат из неё ведёт туда, откуда пришли (DSN-15).
import { setTab, tabStore, type RequestTab } from '@trackly/requests/chat/tabStore.svelte';
import { leaveModeration, moderationScreenOpen } from './moderation.svelte';

export type LinkTab = 'chat' | 'requests';

/** Место в чате заявки. `n` новый у каждого перехода: повторный к тому же месту тоже срабатывает. */
export interface RequestJump {
  seq?: number;
  auditId?: number;
  n: number;
}

export interface OpenRequestOpts {
  /** Без вкладки открывается последняя открытая (D-04). */
  tab?: RequestTab;
  /** Сообщение или событие, на котором открыть ленту; без `tab` ведёт на «Чат». */
  seq?: number;
  auditId?: number;
  /** Перевести фокус в карточку: открыли не из списка, и нажатой кнопки на экране уже нет. */
  focus?: boolean;
}

export const requestsNav = $state({
  tab: 'chat' as LinkTab,
  requestId: null as number | null,
  jump: null as RequestJump | null,
  /** Растёт с каждой просьбой о фокусе. */
  focusAsked: 0,
});

let jumps = 0;

/** Показывает вкладку; открытая «Модерация» закрывается. */
export function showTab(tab: LinkTab): void {
  leaveModeration();
  requestsNav.tab = tab;
}

/** Вкладка на экране; на «Модерации» не выбрана ни одна. */
export function currentTab(): LinkTab | null {
  return moderationScreenOpen() ? null : requestsNav.tab;
}

export function openRequest(id: number, { tab, seq, auditId, focus }: OpenRequestOpts = {}): void {
  const toPlace = seq !== undefined || auditId !== undefined;
  const target = tab ?? (toPlace ? 'chat' : undefined);
  if (target !== undefined) setTab(target);
  requestsNav.requestId = id;
  requestsNav.jump = toPlace ? { seq, auditId, n: ++jumps } : null;
  if (focus) requestsNav.focusAsked += 1;
  showTab('requests');
}

export function closeRequest(): void {
  requestsNav.requestId = null;
  requestsNav.jump = null;
}

/** Переход `n` исполнен или больше не нужен: при возвращении на «Чат» он не повторится. */
export function dropJump(n: number): void {
  if (requestsNav.jump?.n === n) requestsNav.jump = null;
}

/** Карточка заявки на экране и её вкладка; null - на экране не она. */
export function openedRequest(): { requestId: number; tab: RequestTab } | null {
  const { requestId } = requestsNav;
  if (requestId === null || currentTab() !== 'requests') return null;
  return { requestId, tab: tabStore.active };
}

/** Чат заявки на экране: ему нужна живая лента, а прочтение идёт только в нём. */
export function requestThreadVisible(): boolean {
  return openedRequest()?.tab === 'chat';
}

/** Вход всегда начинается с «Чата» и без открытой заявки. */
export function resetRequestsNav(): void {
  closeRequest();
  requestsNav.tab = 'chat';
}
