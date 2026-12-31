// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Лента заявок (Фаза 57: D-07 порядок по активности, D-08 фильтр, D-09 подгрузка всех заявок).
//
// Одновременно идёт не больше одного запроса, поэтому ответы применяются в порядке запросов.
// Событие отмечает заявку, и через 150 мс перечитываются только отмеченные. Отметка, пришедшая
// во время запроса, ждёт его конца: ответ мог быть собран до события.
// Полное перечитывание и смена фильтра идущий запрос не ждут, а отменяют: его ответ отбросит `op`.
import { untrack } from 'svelte';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { onWsEvent, onWsResync, type WsEvent } from '@trackly/transport/ws';
import { requestsFeed as fetchFeed, type RequestsFeedPage, type RequestsFeedParams } from './api';
import { isActiveStatus } from './labels';
import type { RequestFeedRowDto, RequestsFeedCursorDto, RequestsRole } from './types';

export type FeedGroup = RequestsFeedParams['group'];

/** Предел сервера и для страницы, и для `requestIds`. */
const PAGE = 50;
const COLLECT_MS = 150;

export const requestsFeed = $state({
  group: 'active' as FeedGroup,
  /** По убыванию `(activityAtUtc, id)`. */
  items: [] as RequestFeedRowDto[],
  /** Из последнего ответа; пока его не было - самая узкая. */
  role: 'employee' as RequestsRole,
  migrated: false,
  /** Первая загрузка фильтра; фоновое перечитывание сюда не попадает. */
  loading: false,
  loaded: false,
  /** Не прошла первая загрузка. Сбой фонового обновления не показывается (UI-SPEC §2.4). */
  error: false,
  loadingMore: false,
  moreError: false,
  hasMore: false,
});

/** Номер последнего начатого запроса; ответ с другим номером отбрасывается. */
let op = 0;
let busy = false;
/** Граница загруженного: последняя строка последней страницы, как её отдал сервер. */
let cursor: RequestsFeedCursorDto | null = null;
let timer: ReturnType<typeof setTimeout> | null = null;
const dirty = new Set<number>();
/** Перечитать всё загруженное, а не отдельные заявки. */
let dirtyAll = false;
/** Ждут конца идущего запроса. */
let flushWanted = false;
let moreWanted = false;
/** Убраны во время идущего запроса: его ответ их не вернёт. */
const gone = new Set<number>();
/** Изменены на месте во время идущего запроса: его ответ их не перезапишет. */
const patched = new Set<number>();
let started = 0;
let offs: Array<() => void> = [];

function stopTimer(): void {
  if (timer !== null) clearTimeout(timer);
  timer = null;
}

/** Отменяет идущий запрос и всё, что его ждало. */
function clearQueue(): void {
  op += 1;
  busy = false;
  stopTimer();
  dirty.clear();
  dirtyAll = false;
  flushWanted = false;
  moreWanted = false;
}

function clearList(): void {
  clearQueue();
  cursor = null;
  requestsFeed.items = [];
  requestsFeed.loading = false;
  requestsFeed.loaded = false;
  requestsFeed.error = false;
  requestsFeed.loadingMore = false;
  requestsFeed.moreError = false;
  requestsFeed.hasMore = false;
}

/** Пустая лента «Активных». Link зовёт сам: `resetUserScoped` вызывает только Trackly. */
export function resetRequestsFeed(): void {
  clearList();
  requestsFeed.group = 'active';
  requestsFeed.role = 'employee';
  requestsFeed.migrated = false;
}

registerUserScopedReset(resetRequestsFeed);

/** Порядок ленты: больше нуля - `a` стоит ниже `b`. */
function below(a: RequestsFeedCursorDto, b: RequestsFeedCursorDto): number {
  return b.activityAtUtc - a.activityAtUtc || b.id - a.id;
}

const keyOf = (row: RequestFeedRowDto): RequestsFeedCursorDto => ({
  activityAtUtc: row.activityAtUtc,
  id: row.request.id,
});

function setItems(rows: Iterable<RequestFeedRowDto>): void {
  requestsFeed.items = [...rows].sort((a, b) => below(keyOf(a), keyOf(b)));
}

function inGroup(row: RequestFeedRowDto): boolean {
  if (row.request.requestType === 'ad_register') return false;
  if (requestsFeed.group === 'all') return true;
  return isActiveStatus(row.request.status) === (requestsFeed.group === 'active');
}

/** Строка за границей придёт со своей страницей: раньше неё она скрыла бы пропуск. */
const beyondLoaded = (row: RequestFeedRowDto): boolean =>
  cursor !== null && below(keyOf(row), cursor) > 0;

function begin(): number {
  busy = true;
  gone.clear();
  patched.clear();
  return ++op;
}

/** Запрос закончен: начать то, что его ждало. */
function finish(): void {
  busy = false;
  if (moreWanted) void readMore();
  else if (flushWanted) flush();
}

function takeMeta(page: RequestsFeedPage): void {
  requestsFeed.role = page.role;
  requestsFeed.migrated = page.migrated;
}

function setCursor(next: RequestsFeedCursorDto | null): void {
  cursor = next;
  requestsFeed.hasMore = next !== null;
}

/** Кладёт строки ответа поверх `into`; более поздний ответ главнее. */
function merge(into: Map<number, RequestFeedRowDto>, rows: RequestFeedRowDto[]): void {
  for (const row of rows) {
    const id = row.request.id;
    if (gone.has(id) || !inGroup(row)) into.delete(id);
    else into.set(id, (patched.has(id) && feedRow(id)) || row);
  }
}

const byId = (): Map<number, RequestFeedRowDto> =>
  new Map(requestsFeed.items.map((row) => [row.request.id, row]));

async function readFirst(): Promise<void> {
  clearList();
  requestsFeed.loading = true;
  const mine = begin();
  try {
    const page = await fetchFeed({ group: requestsFeed.group, limit: PAGE });
    if (mine !== op) return;
    takeMeta(page);
    const rows = new Map<number, RequestFeedRowDto>();
    merge(rows, page.items);
    setItems(rows.values());
    setCursor(page.nextCursor);
    requestsFeed.loaded = true;
  } catch {
    if (mine !== op) return;
    requestsFeed.error = true;
  }
  requestsFeed.loading = false;
  finish();
}

/** Перечитывает столько же, сколько загружено; до конца чтения список прежний. */
async function readAll(): Promise<void> {
  // Подгрузка, которую отменяет перечитывание, продолжится после него.
  if (requestsFeed.loadingMore) moreWanted = true;
  stopTimer();
  dirty.clear();
  dirtyAll = false;
  flushWanted = false;
  const mine = begin();
  const want = Math.max(PAGE, requestsFeed.items.length);
  const rows = new Map<number, RequestFeedRowDto>();
  let next: RequestsFeedCursorDto | null = null;
  try {
    do {
      const page: RequestsFeedPage = await fetchFeed({
        group: requestsFeed.group,
        cursor: next,
        // Ровно столько, сколько было: иначе каждый ресинк удлинял бы список до полной порции.
        limit: Math.min(PAGE, want - rows.size),
      });
      if (mine !== op) return;
      takeMeta(page);
      merge(rows, page.items);
      next = page.nextCursor;
    } while (next !== null && rows.size < want);
    // Ещё раз: строку первой страницы могли убрать или изменить, пока читались следующие.
    merge(rows, [...rows.values()]);
    setItems(rows.values());
    setCursor(next);
    requestsFeed.moreError = false;
  } catch {
    if (mine !== op) return;
    // Повторит следующее событие или ресинк.
    dirtyAll = true;
  }
  finish();
}

async function readMore(): Promise<void> {
  moreWanted = false;
  if (cursor === null) {
    requestsFeed.loadingMore = false;
    if (flushWanted) flush();
    return;
  }
  requestsFeed.loadingMore = true;
  const mine = begin();
  try {
    const page = await fetchFeed({ group: requestsFeed.group, cursor, limit: PAGE });
    if (mine !== op) return;
    takeMeta(page);
    const rows = byId();
    merge(rows, page.items);
    setItems(rows.values());
    setCursor(page.nextCursor);
  } catch {
    if (mine !== op) return;
    requestsFeed.moreError = true;
  }
  requestsFeed.loadingMore = false;
  finish();
}

async function readDirty(): Promise<void> {
  const ids = [...dirty].slice(0, PAGE);
  for (const id of ids) dirty.delete(id);
  const mine = begin();
  try {
    const page = await fetchFeed({ group: requestsFeed.group, requestIds: ids });
    if (mine !== op) return;
    takeMeta(page);
    const found = new Map<number, RequestFeedRowDto>();
    merge(found, page.items);
    const rows = byId();
    for (const id of ids) {
      const row = found.get(id);
      if (row && !beyondLoaded(row)) rows.set(id, row);
      else rows.delete(id);
    }
    setItems(rows.values());
    // Остаток сверх предела; у отметок, чьё окно ещё идёт, свой таймер.
    if (dirty.size > 0 && timer === null) flushWanted = true;
  } catch {
    if (mine !== op) return;
    // Остаются отмеченными: перечитает следующее событие или ресинк.
    for (const id of ids) dirty.add(id);
  }
  finish();
}

function flush(): void {
  if (busy) {
    flushWanted = true;
    return;
  }
  flushWanted = false;
  // После ошибки первой загрузки обновлять нечего: её повторят «Повторить» или ресинк.
  if (!requestsFeed.loaded) dirty.clear();
  else if (dirtyAll) void readAll();
  else if (dirty.size > 0) void readDirty();
}

/** Окно не продлевается: частые события не откладывают чтение бесконечно. */
function schedule(): void {
  timer ??= setTimeout(() => {
    timer = null;
    flush();
  }, COLLECT_MS);
}

function mark(id: number): void {
  dirty.add(id);
  schedule();
}

function drop(id: number): void {
  requestsFeed.items = requestsFeed.items.filter((row) => row.request.id !== id);
  dirty.delete(id);
  if (busy) gone.add(id);
}

function handleEvent(ev: WsEvent): void {
  switch (ev.type) {
    case 'new_request':
      if (ev.requestType !== 'ad_register') mark(ev.requestId);
      break;
    case 'request_status_changed':
    case 'request_chat_changed':
    case 'request_chat_state':
      mark(ev.requestId);
      break;
    case 'attachments_changed':
      if (ev.parentKind === 'request') mark(ev.parentId);
      break;
    case 'request_removed':
      drop(ev.requestId);
      break;
    case 'access_changed':
      dirtyAll = true;
      schedule();
      break;
  }
}

/** Подписывает и загружает ленту; возвращает остановку. Список после остановки сохраняется. */
export function startRequestsFeed(): () => void {
  started += 1;
  if (started === 1) {
    offs = [onWsEvent(handleEvent), onWsResync(() => void refreshFeed())];
    // Запуск из $effect не должен подписывать его на состояние ленты.
    untrack(() => void refreshFeed());
  }
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    started -= 1;
    if (started > 0) return;
    for (const off of offs) off();
    offs = [];
    stopTimer();
  };
}

export function setFeedGroup(group: FeedGroup): void {
  if (group === requestsFeed.group) return;
  requestsFeed.group = group;
  void readFirst();
}

/** Следующая порция. После ошибки подгрузки ждёт `retryFeed`. */
export function loadMoreFeed(): void {
  if (!requestsFeed.hasMore || requestsFeed.loadingMore || requestsFeed.moreError) return;
  if (busy) {
    requestsFeed.loadingMore = true;
    moreWanted = true;
  } else void readMore();
}

/** «Повторить»: первая загрузка или подгрузка, смотря что не прошло. */
export function retryFeed(): void {
  if (requestsFeed.error) void readFirst();
  else if (requestsFeed.moreError) {
    requestsFeed.moreError = false;
    loadMoreFeed();
  }
}

/** Тихо перечитывает загруженное; если первой загрузки ещё не было - начинает её. */
export function refreshFeed(): Promise<void> {
  return requestsFeed.loaded ? readAll() : readFirst();
}

export function feedRow(id: number): RequestFeedRowDto | undefined {
  return requestsFeed.items.find((row) => row.request.id === id);
}

/** Меняет строку до ответа сервера (заглушение, черновик). Строки нет - ничего не делает. */
export function patchFeedRow(id: number, part: Partial<RequestFeedRowDto>): void {
  const row = feedRow(id);
  if (!row) return;
  setItems(requestsFeed.items.map((r) => (r === row ? { ...r, ...part } : r)));
  if (!busy) return;
  patched.add(id);
  mark(id);
}
