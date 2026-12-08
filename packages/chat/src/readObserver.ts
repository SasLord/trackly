// DOM-адаптер видимости и фокуса для ядра прочтения (D-05). Решений о «прочитано» здесь нет:
// только факты (какое сообщение на экране и на сколько, вкладка и фокус) уходят в ReadTrackerApi.
// Без импорта Svelte и без обращения к DOM на уровне модуля: импорт безопасен в Node.
import type { ReadTrackerApi } from './stores/readTracker.svelte';

export interface ReadObserverOpts {
  /** Период пересчёта удержания, мс. */
  tickMs?: number;
  now?: () => number;
}

const THRESHOLDS = [0, 0.3, 0.6, 1];

/** Подключает наблюдение за элементами `[data-seq]` внутри `root`; возвращает отключение. */
export function attachReadObserver(
  root: HTMLElement,
  tracker: ReadTrackerApi,
  opts: ReadObserverOpts = {},
): () => void {
  const now = opts.now ?? (() => Date.now());

  const io = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        const raw = (e.target as HTMLElement).dataset.seq;
        const seq = raw === undefined ? NaN : Number(raw);
        if (!Number.isFinite(seq)) continue;
        if (e.isIntersecting && e.intersectionRatio > 0) {
          tracker.noteVisible(seq, e.intersectionRatio, now());
        } else {
          tracker.noteHidden(seq);
        }
      }
    },
    { root, threshold: THRESHOLDS },
  );

  const observe = (el: Node): void => {
    if (el instanceof HTMLElement && el.dataset.seq !== undefined) io.observe(el);
  };
  const scan = (): void => root.querySelectorAll('[data-seq]').forEach(observe);
  scan();
  // Лента подгружается и дополняется: новые узлы подключаем сами.
  const mo = new MutationObserver((records) => {
    for (const r of records) {
      r.addedNodes.forEach((n) => {
        if (!(n instanceof HTMLElement)) return;
        observe(n);
        n.querySelectorAll('[data-seq]').forEach(observe);
      });
      r.removedNodes.forEach((n) => {
        if (!(n instanceof HTMLElement)) return;
        const raw = n.dataset.seq;
        if (raw !== undefined) tracker.noteHidden(Number(raw));
      });
    }
  });
  mo.observe(root, { childList: true, subtree: true });

  const pushForeground = (): void =>
    tracker.setForeground({
      visible: document.visibilityState === 'visible',
      // hasFocus: visibilityState мало, окно может быть видимым, но не активным.
      focused: document.hasFocus(),
    });
  pushForeground();
  document.addEventListener('visibilitychange', pushForeground);
  window.addEventListener('focus', pushForeground);
  window.addEventListener('blur', pushForeground);

  const timer = setInterval(() => tracker.evaluate(now()), opts.tickMs ?? 100);

  return () => {
    io.disconnect();
    mo.disconnect();
    clearInterval(timer);
    document.removeEventListener('visibilitychange', pushForeground);
    window.removeEventListener('focus', pushForeground);
    window.removeEventListener('blur', pushForeground);
  };
}
