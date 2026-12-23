// .svelte.ts — руны. Список «по 50» для таблиц «Модерации» в Link (фаза 52, план 47; D-25,
// UI-SPEC §2 «Общее для четырёх таблиц», §13.4, §13.8).
//
// Поиск с задержкой 250 мс, курсор (beforeId или offset — решает вызывающий), поколение запросов
// (устаревший ответ отбрасывается), перечитывание при входе, после действия, по ресинку WS и по
// сигналу moderation.reload. Без связи запросы не отправляются, загруженные строки остаются.
// Вызывать только при инициализации компонента.
import { onDestroy, onMount, untrack } from 'svelte';
import { onWsResync } from '@trackly/transport/ws';
import { registerClear } from '@trackly/chatmod/modeStore.svelte';
import { moderation } from './moderation.svelte';

const SEARCH_DELAY_MS = 250;
const PAGE_SIZE = 50;
/** Потолок сервера на одно перечитывание. */
const MAX_LIMIT = 200;

export interface Page<T> {
  rows: T[];
  /** Курсор следующей страницы; null — строк больше нет. */
  next: number | null;
}

export interface PagedListOptions<T> {
  request: (cursor: number | null, limit: number) => Promise<Page<T>>;
  keyOf: (row: T) => string | number;
  /** Принятые строки (устаревшие ответы сюда не попадают). */
  onRows?: (rows: T[]) => void;
  /** Строки содержат чужое: стираются при очистке стора режима. */
  foreignRows?: boolean;
}

export function createPagedList<T>(opts: PagedListOptions<T>) {
  let rows = $state<T[]>([]);
  let next = $state<number | null>(null);
  let loading = $state(true);
  let firstError = $state(false);
  let loadingMore = $state(false);
  let moreError = $state(false);

  let seq = 0;
  let timer: ReturnType<typeof setTimeout> | undefined;

  async function load(how: { skeleton: boolean }): Promise<void> {
    if (moderation.offline) return;
    const my = ++seq;
    // Фоновое перечитывание берёт столько же строк, сколько уже показано.
    const limit = how.skeleton ? PAGE_SIZE : Math.min(MAX_LIMIT, Math.max(PAGE_SIZE, rows.length));
    if (how.skeleton) {
      rows = [];
      next = null;
    }
    if (how.skeleton || firstError) loading = true;
    firstError = false;
    moreError = false;
    loadingMore = false;
    try {
      const page = await opts.request(null, limit);
      if (my !== seq) return;
      rows = page.rows;
      next = page.next;
      opts.onRows?.(page.rows);
    } catch {
      if (my !== seq) return;
      if (rows.length === 0) firstError = true;
    } finally {
      if (my === seq) loading = false;
    }
  }

  async function loadMore(): Promise<void> {
    if (moderation.offline || timer !== undefined) return;
    if (loading || loadingMore || moreError || firstError || next === null) return;
    const my = ++seq;
    loadingMore = true;
    try {
      const page = await opts.request(next, PAGE_SIZE);
      if (my !== seq) return;
      const have = new Set(rows.map(opts.keyOf));
      rows = [...rows, ...page.rows.filter((r) => !have.has(opts.keyOf(r)))];
      next = page.next;
      opts.onRows?.(page.rows);
    } catch {
      if (my !== seq) return;
      moreError = true;
    } finally {
      if (my === seq) loadingMore = false;
    }
  }

  function stopTimer(): void {
    if (timer !== undefined) clearTimeout(timer);
    timer = undefined;
  }

  /** Фоновое перечитывание: после действия, по ресинку и по сигналу reload. */
  const refresh = () => untrack(() => load({ skeleton: false }));

  let seen = moderation.reload;
  $effect(() => {
    const now = moderation.reload;
    if (now === seen) return;
    seen = now;
    void refresh();
  });

  onMount(() => {
    void load({ skeleton: true });
  });
  const offResync = onWsResync(() => {
    void refresh();
  });
  // Очищенный список — это «загрузка», а не «пусто»: пустое состояние говорит только сервер.
  const offClear = opts.foreignRows
    ? registerClear(() => {
        seq++;
        stopTimer();
        rows = [];
        next = null;
        loading = true;
        firstError = false;
        loadingMore = false;
        moreError = false;
      })
    : undefined;
  onDestroy(() => {
    offResync();
    offClear?.();
    stopTimer();
    seq++;
  });

  return {
    get rows() {
      return rows;
    },
    get loading() {
      return loading;
    },
    get firstError() {
      return firstError;
    },
    get loadingMore() {
      return loadingMore;
    },
    get moreError() {
      return moreError;
    },
    get hasMore() {
      return next !== null;
    },
    /** Запрос или поиск изменился: перечитать с начала через 250 мс. */
    search(): void {
      stopTimer();
      timer = setTimeout(() => {
        timer = undefined;
        void load({ skeleton: true });
      }, SEARCH_DELAY_MS);
    },
    /** Фильтр или «Повторить»: перечитать с начала сразу. */
    reset(): void {
      stopTimer();
      void load({ skeleton: true });
    },
    refresh,
    loadMore,
    retryMore(): void {
      moreError = false;
      void loadMore();
    },
    remove(key: string | number): void {
      rows = rows.filter((r) => opts.keyOf(r) !== key);
    },
  };
}

export type PagedList<T> = ReturnType<typeof createPagedList<T>>;
