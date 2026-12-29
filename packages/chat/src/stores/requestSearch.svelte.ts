// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Поиск по сообщениям заявок для секции «Заявки» сайдбара (Фаза 56, D-16). Устроен как
// messageSearch: пауза 250 мс, токен гонок, страницы по beforeId, доступ решает сервер. Хост без
// requestSearch (Link) запросов не шлёт. Типов ответа нет в bindings.ts: форма проверяется здесь.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';

export const REQUEST_SEARCH_DEBOUNCE_MS = 250;

export interface RequestSearchItem {
  messageId: number;
  requestId: number;
  requestType: string;
  seq: number;
  authorName?: string | null;
  createdAtUtc: number;
  snippet: string;
  matchStart: number;
  matchLen: number;
}

export const chatRequestSearch = $state({
  query: '',
  items: [] as RequestSearchItem[],
  /** Есть следующая страница, и известно, откуда её просить. */
  hasMore: false,
  /**
   * Сервер просмотрел только часть переписки и на этой части ничего не нашёл. Курсора у пустой
   * страницы нет: повтор дал бы тот же ответ, поэтому «ещё» не предлагаем, а говорим об этом.
   */
  partial: false,
  /** Запрос поставлен или в пути. */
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

export function clearRequestSearch(): void {
  token += 1;
  clearTimer();
  chatRequestSearch.query = '';
  chatRequestSearch.items = [];
  chatRequestSearch.hasMore = false;
  chatRequestSearch.partial = false;
  chatRequestSearch.loading = false;
  chatRequestSearch.loadingMore = false;
  chatRequestSearch.error = false;
  chatRequestSearch.answered = false;
}

registerUserScopedReset(clearRequestSearch);

function isItem(x: unknown): x is RequestSearchItem {
  if (!x || typeof x !== 'object') return false;
  const i = x as RequestSearchItem;
  return (
    typeof i.messageId === 'number' &&
    typeof i.requestId === 'number' &&
    typeof i.requestType === 'string' &&
    typeof i.seq === 'number' &&
    typeof i.createdAtUtc === 'number' &&
    typeof i.snippet === 'string' &&
    typeof i.matchStart === 'number' &&
    typeof i.matchLen === 'number'
  );
}

function parse(res: unknown): { items: RequestSearchItem[]; hasMore: boolean } | null {
  const r = res as { items?: unknown; hasMore?: unknown } | null;
  if (!r || !Array.isArray(r.items) || typeof r.hasMore !== 'boolean') return null;
  if (!r.items.every(isItem)) return null;
  return { items: r.items, hasMore: r.hasMore };
}

async function run(query: string, mine: number, beforeId: number | null): Promise<void> {
  const more = beforeId !== null;
  let res: ReturnType<typeof parse> = null;
  try {
    const args: Record<string, unknown> = { query };
    if (more) args.beforeId = beforeId;
    res = parse(await getChatHost().call('request_chat_search', args));
  } catch {
    // res остаётся null: сбой связи и чужая форма ответа для секции одно и то же.
  }
  if (mine !== token) return;
  chatRequestSearch.loading = false;
  chatRequestSearch.loadingMore = false;
  if (!res) {
    chatRequestSearch.error = true;
    // Находки прежнего запроса рядом с ошибкой нового выглядели бы его ответом.
    if (!more) chatRequestSearch.items = [];
    return;
  }
  const found = res.items.length > 0;
  chatRequestSearch.items = more ? [...chatRequestSearch.items, ...res.items] : res.items;
  chatRequestSearch.hasMore = res.hasMore && found;
  chatRequestSearch.partial = res.hasMore && !found;
  chatRequestSearch.answered = true;
}

/** Ставит запрос в очередь; пустой сбрасывает всё и отменяет ответ в пути. */
export function searchRequests(raw: string): void {
  const query = raw.trim();
  if (query === '' || !getChatHost().requestSearch) {
    clearRequestSearch();
    return;
  }
  token += 1;
  const mine = token;
  clearTimer();
  chatRequestSearch.query = query;
  // Прежняя выдача остаётся на экране до ответа, но «ещё» к ней уже не относится.
  chatRequestSearch.hasMore = false;
  chatRequestSearch.partial = false;
  chatRequestSearch.loading = true;
  chatRequestSearch.loadingMore = false;
  chatRequestSearch.error = false;
  chatRequestSearch.answered = false;
  timer = setTimeout(() => {
    timer = null;
    void run(query, mine, null);
  }, REQUEST_SEARCH_DEBOUNCE_MS);
}

/** «Показать ещё»: следующая страница в прошлое. */
export function loadMoreRequests(): void {
  if (chatRequestSearch.loading || chatRequestSearch.loadingMore) return;
  const last = chatRequestSearch.items[chatRequestSearch.items.length - 1];
  if (!last || !chatRequestSearch.hasMore) return;
  chatRequestSearch.loadingMore = true;
  chatRequestSearch.error = false;
  void run(chatRequestSearch.query, token, last.messageId);
}

/** «Повторить»: сорвавшаяся страница просится с того же места, показанное остаётся. */
export function retryRequestSearch(): void {
  if (chatRequestSearch.hasMore) loadMoreRequests();
  else searchRequests(chatRequestSearch.query);
}
