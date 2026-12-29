// DOM-адаптер видимости и фокуса для ядра прочтения (D-05). Решений о «прочитано» здесь нет:
// только факты (какое сообщение на экране и на сколько, вкладка и фокус) уходят в ReadTrackerApi.
// Без импорта Svelte и без обращения к DOM на уровне модуля: импорт безопасен в Node.
import { READ_RATIO, shownRatio } from './policies/readDecision';
import type { ReadTrackerApi } from './stores/readTracker.svelte';

export interface ReadObserverOpts {
  /** Период пересчёта удержания, мс. */
  tickMs?: number;
  now?: () => number;
}

const THRESHOLDS = [0, 0.3, 0.6, 1];

const TARGETS = '[data-seq], [data-audit-id]';

/** Что наблюдается: сообщение или событие. Номера у них независимые, поэтому и учёт раздельный. */
interface Track {
  /** Строки на экране. */
  onScreen: Map<number, HTMLElement>;
  visible(id: number, ratio: number, nowMs: number): void;
  hidden(id: number): void;
}

/**
 * Подключает наблюдение за сообщениями `[data-seq]` и событиями `[data-audit-id]` внутри `root`;
 * возвращает отключение.
 */
export function attachReadObserver(
  root: HTMLElement,
  tracker: ReadTrackerApi,
  opts: ReadObserverOpts = {},
): () => void {
  const now = opts.now ?? (() => Date.now());
  const messages: Track = {
    onScreen: new Map(),
    visible: (seq, ratio, at) => tracker.noteVisible(seq, ratio, at),
    hidden: (seq) => tracker.noteHidden(seq),
  };
  const events: Track = {
    onScreen: new Map(),
    visible: (auditId, ratio, at) => tracker.noteEventVisible(auditId, ratio, at),
    hidden: (auditId) => tracker.noteEventHidden(auditId),
  };
  /** Чья это строка и её номер; null - не наблюдаемая. */
  const trackOf = (el: HTMLElement): { track: Track; id: number } | null => {
    const { seq, auditId } = el.dataset;
    const raw = seq ?? auditId;
    const id = raw === undefined ? NaN : Number(raw);
    return Number.isFinite(id) ? { track: seq !== undefined ? messages : events, id } : null;
  };

  const io = new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        const el = e.target as HTMLElement;
        const found = trackOf(el);
        if (!found) continue;
        const { track, id } = found;
        const h = e.intersectionRect.height;
        if (e.isIntersecting && h > 0) {
          track.onScreen.set(id, el);
          const ratio = shownRatio(h, e.boundingClientRect.height, root.clientHeight);
          track.visible(id, ratio, now());
        } else if ((track.onScreen.get(id) ?? el) === el) {
          // Не тот узел — группу перерисовали: сообщение на экране в новом узле.
          track.onScreen.delete(id);
          track.hidden(id);
        }
      }
    },
    { root, threshold: THRESHOLDS },
  );

  // Сообщение выше области ленты порогов IntersectionObserver почти не пересекает (его видимая
  // доля мала всегда): такие меряем сами на каждом пересчёте.
  const measureTall = (): void => {
    const view = root.getBoundingClientRect();
    for (const track of [messages, events]) {
      for (const [id, el] of track.onScreen) {
        const r = el.getBoundingClientRect();
        if (r.height * READ_RATIO <= view.height) continue;
        const h = Math.min(r.bottom, view.bottom) - Math.max(r.top, view.top);
        track.visible(id, shownRatio(Math.max(0, h), r.height, view.height), now());
      }
    }
  };

  const observe = (el: Node): void => {
    if (el instanceof HTMLElement && trackOf(el)) io.observe(el);
  };
  const scan = (): void => root.querySelectorAll(TARGETS).forEach(observe);
  scan();
  // Лента подгружается и дополняется: новые узлы подключаем сами.
  const mo = new MutationObserver((records) => {
    for (const r of records) {
      r.addedNodes.forEach((n) => {
        if (!(n instanceof HTMLElement)) return;
        observe(n);
        n.querySelectorAll(TARGETS).forEach(observe);
      });
      r.removedNodes.forEach((n) => {
        if (!(n instanceof HTMLElement)) return;
        // Строку переставили, а не убрали: повторно о ней IntersectionObserver не сообщит.
        if (root.contains(n)) return;
        const found = trackOf(n);
        if (!found) return;
        found.track.onScreen.delete(found.id);
        found.track.hidden(found.id);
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

  const timer = setInterval(() => {
    measureTall();
    tracker.evaluate(now());
  }, opts.tickMs ?? 100);

  return () => {
    io.disconnect();
    mo.disconnect();
    clearInterval(timer);
    document.removeEventListener('visibilitychange', pushForeground);
    window.removeEventListener('focus', pushForeground);
    window.removeEventListener('blur', pushForeground);
  };
}
