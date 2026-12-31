// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Поиск раздела «Заявки» (Фаза 57, D-10): заявки по данным и сообщения их чатов. Секции
// независимы: у каждой свой маршрут, номер запроса, ошибка и «Показать ещё». Общие у них только
// строка, пауза ввода и правило «Ничего не найдено». Доступ решает сервер.
//
// Пока запрос стоит, находки следуют за правами: удалённая заявка уходит сразу, после изменения
// доступа и обрыва связи показанное перечитывается без индикатора (Фаза 57, план 33).
import { MESSAGE_SEARCH_MIN } from '@trackly/chat/policies/search';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { onWsEvent, onWsResync } from '@trackly/transport/ws';
import { requestsSearch } from './api';
import { requestChat } from './chat/requestChatApi';
import { unreadStore } from './chat/unreadStore.svelte';
import { requestsFeed } from './feed.svelte';
import type { RequestChatSearchItemDto, RequestSearchHitDto, RequestsFeedCursorDto } from './types';

export type RequestSearchHit = RequestSearchHitDto;
export type RequestMessageHit = RequestChatSearchItemDto;
export type RequestSearchSection = 'requests' | 'messages';

export interface Section<T> {
  /** До ответа на новый запрос здесь остаются прежние находки. */
  items: T[];
  /** Первая страница ждёт паузы или ответа. */
  loading: boolean;
  loadingMore: boolean;
  /** Есть следующая страница, и известно, откуда её просить. */
  hasMore: boolean;
  /**
   * Сервер просмотрел только часть переписки и на этой части ничего не нашёл. Курсора у пустой
   * страницы нет: повтор дал бы тот же ответ, поэтому «ещё» не предлагаем, а говорим об этом.
   */
  partial: boolean;
  error: boolean;
  /** Первая страница текущего запроса получена. */
  answered: boolean;
  /** Секции на экране нет, и запросов она не шлёт. */
  hidden: boolean;
}

export interface RequestSearchOptions {
  /** Искать и заявки на регистрацию AD: просит только Trackly у Администратора (D-26). */
  includeAdRegister?: boolean;
}

export const REQUEST_SEARCH_DEBOUNCE_MS = 250;
/** Длиннее сервер запрос не примет; поле ввода лишнего не даёт. */
export const REQUEST_SEARCH_MAX = 200;
/** Предел сервера у обоих маршрутов. */
const PAGE = 20;

const blankSection = <T>(): Section<T> => ({
  items: [],
  loading: false,
  loadingMore: false,
  hasMore: false,
  partial: false,
  error: false,
  answered: false,
  hidden: false,
});

export const requestSearch = $state({
  query: '',
  /** Есть запрос: вместо списка заявок показываются находки. */
  active: false,
  requests: blankSection<RequestSearchHit>(),
  messages: blankSection<RequestMessageHit>(),
});

interface Page<T, C> {
  items: T[];
  /** Откуда просить следующую страницу. */
  next: C | null;
  /** На сервере осталось непросмотренное. */
  more: boolean;
}

/** Удалённые заявки: страница, собранная раньше, их не вернёт. */
const removed = new Set<number>();

/** Поведение одной секции; о другой она не знает. */
function driveSection<T, C>(
  sec: Section<T>,
  idOf: (item: T) => number,
  requestOf: (item: T) => number,
  read: (from: C | null) => Promise<Page<T, C>>,
) {
  /** Поколение запроса: ответ прежнего отбрасывается. */
  let token = 0;
  let next: C | null = null;
  /** Показанное перечитывается: «Показать ещё» ждёт конца. */
  let rereading = false;

  const alive = (item: T): boolean => !removed.has(requestOf(item));

  function setPlace({ next: from, more }: Page<T, C>): void {
    next = from;
    sec.hasMore = next !== null;
    sec.partial = more && next === null;
  }

  async function run(from: C | null): Promise<void> {
    const mine = token;
    let page: Page<T, C> | null = null;
    try {
      page = await read(from);
    } catch {
      // page остаётся null: сбой связи и чужая форма ответа для секции одно и то же.
    }
    if (mine !== token) return;
    sec.loading = false;
    sec.loadingMore = false;
    if (!page) {
      sec.error = true;
      // Находки прежнего запроса рядом с ошибкой нового выглядели бы его ответом.
      if (from === null) sec.items = [];
      return;
    }
    // Активность заявки меняется между страницами: одна и та же может прийти дважды.
    const shown = new Set(from === null ? [] : sec.items.map(idOf));
    const fresh = page.items.filter((item) => !shown.has(idOf(item)) && alive(item));
    sec.items = from === null ? fresh : [...sec.items, ...fresh];
    setPlace(page);
    sec.answered = true;
  }

  /** Перечитывает столько же, сколько показано; до ответа видно прежнее. */
  async function reread(): Promise<void> {
    // Первая страница могла быть собрана до события; о сорвавшейся человек уже знает.
    if (sec.loading) {
      token += 1;
      return run(null);
    }
    if (!sec.answered) return;
    const mine = ++token;
    rereading = true;
    const want = sec.items.length;
    const found = new Map<number, T>();
    let page: Page<T, C> | null = null;
    try {
      do {
        page = await read(page === null ? null : page.next);
        if (mine !== token) return;
        for (const item of page.items) found.set(idOf(item), item);
      } while (page.next !== null && found.size < want);
      sec.items = [...found.values()].filter(alive);
      sec.error = false;
      setPlace(page);
    } catch {
      if (mine !== token) return;
      // Повторит следующее событие или восстановление связи.
    }
    rereading = false;
    if (!sec.loadingMore) return;
    if (next === null) sec.loadingMore = false;
    else void run(next);
  }

  /** Новый запрос поставлен: прежние находки видны, но «ещё» к ним уже не относится. */
  function prepare(): void {
    token += 1;
    rereading = false;
    next = null;
    Object.assign(sec, { ...blankSection<T>(), items: sec.items, loading: true });
  }

  function loadMore(): void {
    if (sec.loading || sec.loadingMore || next === null) return;
    sec.loadingMore = true;
    sec.error = false;
    if (!rereading) void run(next);
  }

  return {
    prepare,
    reread: () => void reread(),
    dropRemoved(): void {
      if (!sec.items.every(alive)) sec.items = sec.items.filter(alive);
    },
    start: () => void run(null),
    loadMore,
    /** Сорвавшаяся страница просится с того же места, показанное остаётся. */
    retry(): void {
      if (!sec.error) return;
      if (next !== null) return loadMore();
      prepare();
      void run(null);
    },
    clear(hidden = false): void {
      token += 1;
      rereading = false;
      next = null;
      Object.assign(sec, { ...blankSection<T>(), hidden });
    },
  };
}

let includeAdRegister = false;
let timer: ReturnType<typeof setTimeout> | null = null;
let offs: Array<() => void> = [];

const sections = {
  requests: driveSection<RequestSearchHit, RequestsFeedCursorDto>(
    requestSearch.requests,
    (hit) => hit.row.request.id,
    (hit) => hit.row.request.id,
    async (cursor) => {
      const res = await requestsSearch({
        query: requestSearch.query,
        limit: PAGE,
        ...(cursor && { cursor }),
        ...(includeAdRegister && { includeAdRegister }),
      });
      return { items: res.items, next: res.nextCursor, more: res.nextCursor !== null };
    },
  ),
  messages: driveSection<RequestMessageHit, number>(
    requestSearch.messages,
    (hit) => hit.messageId,
    (hit) => hit.requestId,
    async (beforeId) => {
      const res = await requestChat.search({
        query: requestSearch.query,
        limit: PAGE,
        ...(beforeId !== null && { beforeId }),
      });
      const last = res.items.at(-1);
      return {
        items: res.items,
        next: res.hasMore && last ? last.messageId : null,
        more: res.hasMore,
      };
    },
  ),
};

/**
 * Переписка точно не перенесена. Перенос необратим, поэтому верим любому «перенесена»; пока ответа
 * нет ни у ленты, ни у непрочитанного, ищем: до переноса сервер отвечает пустым списком.
 */
function notMigrated(): boolean {
  if (requestsFeed.migrated || unreadStore.migrated) return false;
  return requestsFeed.loaded || unreadStore.loaded;
}

function stopTimer(): void {
  if (timer !== null) clearTimeout(timer);
  timer = null;
}

function rereadHits(): void {
  // Запрос ещё ждёт паузы ввода: он и так уйдёт после события.
  if (timer !== null) return;
  sections.requests.reread();
  sections.messages.reread();
}

/** Слушает сокет, только пока стоит запрос. */
function follow(): void {
  if (offs.length > 0) return;
  offs = [
    onWsEvent((ev) => {
      if (ev.type === 'access_changed') rereadHits();
      if (ev.type !== 'request_removed') return;
      removed.add(ev.requestId);
      sections.requests.dropRemoved();
      sections.messages.dropRemoved();
    }),
    onWsResync(rereadHits),
  ];
}

export function clearRequestSearch(): void {
  stopTimer();
  for (const off of offs) off();
  offs = [];
  removed.clear();
  includeAdRegister = false;
  requestSearch.query = '';
  requestSearch.active = false;
  sections.requests.clear();
  sections.messages.clear();
}

registerUserScopedReset(clearRequestSearch);

/** Ставит запрос в очередь; пустой сбрасывает всё и отменяет ответ в пути. */
export function searchRequests(raw: string, opts: RequestSearchOptions = {}): void {
  const query = raw.trim();
  if (query === '') {
    clearRequestSearch();
    return;
  }
  stopTimer();
  includeAdRegister = opts.includeAdRegister === true;
  requestSearch.query = query;
  requestSearch.active = true;
  follow();
  const inMessages = [...query].length >= MESSAGE_SEARCH_MIN && !notMigrated();
  sections.requests.prepare();
  if (inMessages) sections.messages.prepare();
  else sections.messages.clear(true);
  timer = setTimeout(() => {
    timer = null;
    sections.requests.start();
    if (inMessages) sections.messages.start();
  }, REQUEST_SEARCH_DEBOUNCE_MS);
}

/** «Показать ещё» секции. */
export function loadMoreHits(section: RequestSearchSection): void {
  sections[section].loadMore();
}

/** «Повторить» секции: без паузы, строку человек уже ввёл. */
export function retrySearch(section: RequestSearchSection): void {
  sections[section].retry();
}

const isEmpty = (sec: Section<unknown>): boolean =>
  sec.hidden || (sec.answered && !sec.error && !sec.partial && sec.items.length === 0);

/** «Ничего не найдено»: обе секции ответили и пусты. Частичный просмотр - ещё не «ничего». */
export function nothingFound(): boolean {
  return requestSearch.active && isEmpty(requestSearch.requests) && isEmpty(requestSearch.messages);
}
