// Время жизни карточки уведомления и пауза (Phase 51, UI-SPEC §4.2, ALR-06).
// Чистый TS: без DOM и таймеров, часы подаются аргументом.

import type { NotifyKind } from './notifyCards';

export const LIFE_MS = 6000;

/** Повод, который висит до закрытия даже в режиме «скрывать через 6 секунд». */
const HOLD_KINDS: readonly NotifyKind[] = ['mention', 'reply', 'edit_mention', 'added', 'avatar'];

/** Время жизни в мс; null — до закрытия. */
export function lifeMs(item: { kind: NotifyKind }, mode: 'timed' | 'sticky'): number | null {
  if (mode === 'sticky') return null;
  if (HOLD_KINDS.includes(item.kind)) return null;
  return LIFE_MS;
}

export interface Countdown {
  start(): void;
  pause(): void;
  resume(): void;
  remaining(): number | null;
  expired(): boolean;
}

/** Обратный отсчёт с паузой: пауза замораживает остаток, повторная пауза безопасна. */
export function createCountdown(opts: { ms: number | null; now: () => number }): Countdown {
  const { ms, now } = opts;
  let left = ms ?? 0;
  let t0 = 0;
  let running = false;

  const rest = (): number => {
    const live = running ? now() - t0 : 0;
    return Math.max(0, left - live);
  };

  return {
    start() {
      if (running) return;
      t0 = now();
      running = true;
    },
    pause() {
      if (!running) return;
      left = rest();
      running = false;
    },
    resume() {
      if (running) return;
      t0 = now();
      running = true;
    },
    remaining() {
      return ms === null ? null : rest();
    },
    expired() {
      return ms !== null && rest() <= 0;
    },
  };
}
