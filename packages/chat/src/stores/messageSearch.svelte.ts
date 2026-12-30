// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Поиск по сообщениям для секции «Сообщения» сайдбара (MOP-08, D-27..D-29). Запрос уходит через
// 250 мс после последнего ввода; видимость результатов решает сервер, клиент ничего не фильтрует.
// Страница — 20 (размер задаёт сервер); «Показать ещё» передаёт beforeId последнего элемента.
// Ответ принимается, только если он последний и в той же сессии пользователя (токен гонок).
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import type { ImSearchItem } from '../types';

export const MESSAGE_SEARCH_DEBOUNCE_MS = 250;

export const chatMessageSearch = $state({
  query: '',
  items: [] as ImSearchItem[],
  /** Есть следующая страница, и известно, откуда её просить. */
  hasMore: false,
  /**
   * Сервер просмотрел только часть переписки и на этой части ничего не нашёл. Курсора у пустой
   * страницы нет: повтор дал бы тот же ответ, поэтому «ещё» не предлагаем, а говорим об этом.
   */
  partial: false,
  /** Запрос поставлен или в пути: «Ничего не найдено» до ответа не показываем. */
  loading: false,
  loadingMore: false,
  error: false,
  /** Первый ответ на текущий запрос получен. */
  answered: false,
});

let token = 0;
let timer: ReturnType<typeof setTimeout> | null = null;

function clearTimer(): void {
  if (timer !== null) {
    clearTimeout(timer);
    timer = null;
  }
}

function clearAll(): void {
  token += 1;
  clearTimer();
  chatMessageSearch.query = '';
  chatMessageSearch.items = [];
  chatMessageSearch.hasMore = false;
  chatMessageSearch.partial = false;
  chatMessageSearch.loading = false;
  chatMessageSearch.loadingMore = false;
  chatMessageSearch.error = false;
  chatMessageSearch.answered = false;
}

registerUserScopedReset(clearAll);

function isItem(x: unknown): x is ImSearchItem {
  if (!x || typeof x !== 'object') return false;
  const i = x as ImSearchItem;
  return (
    typeof i.messageId === 'number' &&
    typeof i.conversationId === 'number' &&
    typeof i.seq === 'number' &&
    typeof i.snippet === 'string' &&
    typeof i.matchStart === 'number' &&
    typeof i.matchLen === 'number'
  );
}

function parse(res: unknown): { items: ImSearchItem[]; hasMore: boolean } | null {
  const r = res as { items?: unknown; hasMore?: unknown } | null;
  if (!r || !Array.isArray(r.items) || typeof r.hasMore !== 'boolean') return null;
  if (!r.items.every(isItem)) return null;
  return { items: r.items, hasMore: r.hasMore };
}

async function run(query: string, mine: number, beforeId: number | null): Promise<void> {
  const more = beforeId !== null;
  try {
    const args: Record<string, unknown> = { query };
    if (more) args.beforeId = beforeId;
    const res = parse(await getChatHost().call('im_search', args));
    if (mine !== token) return;
    if (!res) {
      chatMessageSearch.error = true;
    } else {
      const found = res.items.length > 0;
      chatMessageSearch.items = more ? [...chatMessageSearch.items, ...res.items] : res.items;
      chatMessageSearch.hasMore = res.hasMore && found;
      chatMessageSearch.partial = res.hasMore && !found;
      chatMessageSearch.error = false;
      chatMessageSearch.answered = true;
    }
  } catch {
    if (mine !== token) return;
    chatMessageSearch.error = true;
  }
  chatMessageSearch.loading = false;
  chatMessageSearch.loadingMore = false;
}

/** Ставит запрос в очередь; пустой сбрасывает всё и отменяет ответ в пути. */
export function searchMessages(raw: string): void {
  const query = raw.trim();
  if (query === '') {
    clearAll();
    return;
  }
  token += 1;
  const mine = token;
  clearTimer();
  chatMessageSearch.query = query;
  // Прежняя выдача остаётся на экране до ответа, но «ещё» к ней уже не относится (C-WR-06).
  chatMessageSearch.hasMore = false;
  chatMessageSearch.partial = false;
  chatMessageSearch.loading = true;
  chatMessageSearch.loadingMore = false;
  chatMessageSearch.error = false;
  chatMessageSearch.answered = false;
  timer = setTimeout(() => {
    timer = null;
    void run(query, mine, null);
  }, MESSAGE_SEARCH_DEBOUNCE_MS);
}

/** «Показать ещё»: следующая страница в прошлое. */
export function loadMoreMessages(): void {
  // Новый запрос ждёт паузы или ответа: курсор старой выдачи дал бы разрыв или дубли (C-WR-06).
  if (chatMessageSearch.loading || timer !== null) return;
  const last = chatMessageSearch.items[chatMessageSearch.items.length - 1];
  if (!last || !chatMessageSearch.hasMore || chatMessageSearch.loadingMore) return;
  chatMessageSearch.loadingMore = true;
  void run(chatMessageSearch.query, token, last.messageId);
}

/**
 * Удалённые сообщения уходят из результатов (ревью 50, C-WR-05, D-06): иначе сниппет с текстом
 * удалённого остаётся в сайдбаре до следующего ввода. Зовёт лента при удалении.
 */
export function forgetDeletedHits(messageIds: readonly number[]): void {
  if (messageIds.length === 0) return;
  const gone = new Set(messageIds);
  if (!chatMessageSearch.items.some((i) => gone.has(i.messageId))) return;
  chatMessageSearch.items = chatMessageSearch.items.filter((i) => !gone.has(i.messageId));
  // Находок не осталось - не осталось и курсора для «ещё», хотя старое не просмотрено.
  if (chatMessageSearch.items.length === 0 && chatMessageSearch.hasMore) {
    chatMessageSearch.hasMore = false;
    chatMessageSearch.partial = true;
  }
}

export function clearMessageSearch(): void {
  clearAll();
}
