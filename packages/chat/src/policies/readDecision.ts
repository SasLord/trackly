// Решение «прочитано» и пакетирование отметок (D-05). Чистый TS без DOM: таймеры и отправка
// инжектируются, Node-гейт исполняет файл настоящим кодом.

/** Доля сообщения в окне просмотра, с которой оно считается показанным. */
export const READ_RATIO = 0.6;
/** Сколько мс сообщение должно удерживаться в окне просмотра. */
export const READ_DWELL_MS = 300;
/** Окно пакетирования отметок прочтения. */
export const READ_DEBOUNCE_MS = 500;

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
}

export interface ReadBatcher {
  /** Сообщить maxVisibleSeq; отправка — не чаще раза в READ_DEBOUNCE_MS. */
  mark(seq: number): void;
  /** Отменить ожидающий таймер (закрытие беседы). */
  cancel(): void;
  sent(): number;
}

export function createReadBatcher(opts: ReadBatcherOpts): ReadBatcher {
  let sent = opts.initialSent ?? 0;
  let pending = 0;
  let timer: unknown = null;
  let inFlight = false;

  const arm = (): void => {
    if (timer !== null || inFlight) return;
    if (nextReadMark(pending, sent) === null) return;
    timer = opts.setTimer(() => {
      timer = null;
      void fire();
    }, READ_DEBOUNCE_MS);
  };

  const fire = async (): Promise<void> => {
    const seq = nextReadMark(pending, sent);
    if (seq === null) return;
    inFlight = true;
    try {
      await opts.send(seq);
      sent = seq;
    } catch {
      // sent не двигаем: следующий mark() повторит отправку.
    } finally {
      inFlight = false;
    }
    if (sent >= seq) arm();
  };

  return {
    mark(seq: number): void {
      if (seq > pending) pending = seq;
      arm();
    },
    cancel(): void {
      if (timer !== null) opts.clearTimer(timer);
      timer = null;
    },
    sent: () => sent,
  };
}
