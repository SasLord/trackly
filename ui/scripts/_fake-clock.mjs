// [_fake-clock] Подменные часы для поведенческих гейтов: setTimeout/clearTimeout/Date.now.
// Ставить после import() тестируемых модулей: они берут глобальные функции в момент вызова.

export function installFakeClock() {
  let now = 1_000_000;
  let seq = 0;
  const timers = new Map();
  globalThis.setTimeout = (fn, ms = 0) => {
    timers.set(++seq, { fn, at: now + ms });
    return seq;
  };
  globalThis.clearTimeout = (id) => {
    timers.delete(id);
  };
  Date.now = () => now;
  const flush = async () => {
    for (let i = 0; i < 30; i++) await null;
  };
  return {
    flush,
    /** Двигает время, выполняя таймеры по порядку срабатывания. */
    async advance(ms) {
      const end = now + ms;
      for (;;) {
        await flush();
        let best = null;
        for (const [id, t] of timers)
          if (t.at <= end && (!best || t.at < best[1].at)) best = [id, t];
        if (!best) break;
        timers.delete(best[0]);
        now = best[1].at;
        best[1].fn();
      }
      now = end;
      await flush();
    },
  };
}
