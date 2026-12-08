// Решение «прочитано» и пакетирование отметок (D-05). Чистый TS без DOM: таймеры и отправка
// инжектируются, Node-гейт исполняет файл настоящим кодом.

/** Доля сообщения в окне просмотра, с которой оно считается показанным. */
export const READ_RATIO = 0.6;
/** Сколько мс сообщение должно удерживаться в окне просмотра. */
export const READ_DWELL_MS = 300;
/** Окно пакетирования отметок прочтения. */
export const READ_DEBOUNCE_MS = 500;
/** Через сколько повторить отметку после сетевой ошибки. */
export const READ_RETRY_MS = 5000;

/**
 * Насколько сообщение показано: доля самого сообщения или, если оно выше области ленты, доля
 * области, которую оно занимает (иначе длинное сообщение не прочитать никогда).
 */
export function shownRatio(visiblePx: number, itemPx: number, viewportPx: number): number {
  const ofItem = itemPx > 0 ? visiblePx / itemPx : 0;
  const ofViewport = viewportPx > 0 ? visiblePx / viewportPx : 0;
  return Math.min(1, Math.max(ofItem, ofViewport));
}

/** Да только при видимости >= порога, удержании >= порога, вкладке visible и окне в фокусе. */
export function readDecision(
  visibleRatio: number,
  dwellMs: number,
  visible: boolean,
  focused: boolean,
): boolean {
  return visibleRatio >= READ_RATIO && dwellMs >= READ_DWELL_MS && visible && focused;
}

/** Что отправить: максимум видимого seq, только если он больше уже отправленного. */
export function nextReadMark(maxVisibleSeq: number, sentSeq: number): number | null {
  return maxVisibleSeq > sentSeq ? maxVisibleSeq : null;
}

export interface ReadBatcherOpts {
  send: (seq: number) => Promise<void> | void;
  setTimer: (fn: () => void, ms: number) => unknown;
  clearTimer: (handle: unknown) => void;
  /** Уже известный серверу lastReadSeq беседы. */
  initialSent?: number;
  /** Повторять ли самим после этой ошибки (нет — до следующего mark или retryNow). */
  isRetryable?: (e: unknown) => boolean;
}

export interface ReadBatcher {
  /** Сообщить maxVisibleSeq; отправка — не чаще раза в READ_DEBOUNCE_MS. */
  mark(seq: number): void;
  /** Повторить неушедшее сейчас (связь вернулась). */
  retryNow(): void;
  /** Закрыть, отправив накопленное сразу (уход из беседы). */
  flush(): void;
  /** Закрыть, ничего не отправляя (смена пользователя). */
  cancel(): void;
  sent(): number;
}

export function createReadBatcher(opts: ReadBatcherOpts): ReadBatcher {
  let sent = opts.initialSent ?? 0;
  let pending = 0;
  let timer: unknown = null;
  let inFlight = false;
  let closed = false;
  /** Ждём долгий повтор после ошибки: новая отметка его обгоняет. */
  let backoff = false;

  const disarm = (): void => {
    if (timer !== null) opts.clearTimer(timer);
    timer = null;
    backoff = false;
  };

  const arm = (ms: number = READ_DEBOUNCE_MS): void => {
    if (timer !== null || inFlight || closed) return;
    if (nextReadMark(pending, sent) === null) return;
    timer = opts.setTimer(() => {
      timer = null;
      backoff = false;
      void fire();
    }, ms);
  };

  const fire = async (): Promise<void> => {
    const seq = nextReadMark(pending, sent);
    if (seq === null) return;
    inFlight = true;
    let retry = false;
    try {
      await opts.send(seq);
      sent = seq;
    } catch (e) {
      // sent не двигаем: повторит таймер, следующий mark() или retryNow().
      retry = opts.isRetryable?.(e) ?? false;
    } finally {
      inFlight = false;
    }
    if (sent < seq) {
      if (retry) {
        arm(READ_RETRY_MS);
        backoff = timer !== null;
      }
    } else if (!closed) arm();
    else if (pending > sent) void fire();
  };

  return {
    mark(seq: number): void {
      if (seq > pending) pending = seq;
      if (backoff) disarm();
      arm();
    },
    retryNow(): void {
      if (inFlight || closed) return;
      disarm();
      void fire();
    },
    flush(): void {
      closed = true;
      disarm();
      if (!inFlight) void fire();
    },
    cancel(): void {
      closed = true;
      pending = 0;
      disarm();
    },
    sent: () => sent,
  };
}
