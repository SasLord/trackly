// Настройки Link (оформление, тема, уведомления) на сервере: чтение после входа,
// оптимистичная запись без кнопки «Сохранить» с откатом при ошибке (D-19, D-20, D-21).
import { DEFAULT_PREFS, normalizePrefs, type LinkPrefs } from '@trackly/link-design/prefs';
import { onPrefsSignal } from '@trackly/chat/stores/conversations.svelte';
import { api } from './linkApi';

export interface PrefsState {
  prefs: LinkPrefs;
  /** Последняя запись не удалась и значение откатилось; сбрасывается успешным set. */
  failed: boolean;
}

type Subscriber = (p: LinkPrefs) => void;
type StateSubscriber = (s: PrefsState) => void;

function createLinkPrefs() {
  let current: LinkPrefs = DEFAULT_PREFS;
  let failed = false;
  let epoch = 0;
  // Очередь записей: параллельные set идут по порядку, последний побеждает.
  let queue: Promise<void> = Promise.resolve();
  const subs = new Set<Subscriber>();
  const stateSubs = new Set<StateSubscriber>();

  const emit = () => {
    subs.forEach((s) => s(current));
    stateSubs.forEach((s) => s({ prefs: current, failed }));
  };
  const apply = (p: LinkPrefs, f = failed) => {
    current = p;
    failed = f;
    emit();
  };

  async function refresh(): Promise<void> {
    const my = ++epoch;
    try {
      const raw = await api<unknown>('link_prefs_get', {});
      if (my === epoch) apply(normalizePrefs(raw));
    } catch {
      // сеть недоступна: остаётся прежнее значение
    }
  }

  return {
    subscribe(fn: Subscriber) {
      fn(current);
      subs.add(fn);
      return () => {
        subs.delete(fn);
      };
    },
    /** Подписка с признаком ошибки записи. */
    subscribeState(fn: StateSubscriber) {
      fn({ prefs: current, failed });
      stateSubs.add(fn);
      return () => {
        stateSubs.delete(fn);
      };
    },
    refresh,
    /** Мгновенно применяет patch, пишет на сервер; при ошибке откатывает и ставит failed. */
    set(patch: Partial<LinkPrefs>): Promise<void> {
      const my = epoch;
      const previous = current;
      apply(normalizePrefs({ ...current, ...patch }));
      const job = queue.then(async () => {
        if (my !== epoch) return; // reset между вызовом и записью
        try {
          const reply = await api<unknown>('link_prefs_set', patch as Record<string, unknown>);
          if (my === epoch) apply(normalizePrefs(reply), false);
        } catch {
          if (my === epoch) apply(previous, true);
        }
      });
      queue = job;
      return job;
    },
    /** Сигнал scope=prefs: перечитать. Возвращает отписку. */
    bindSignals(): () => void {
      return onPrefsSignal(() => {
        void refresh();
      });
    },
    /** До входа и после выхода — умолчания (тема «как в системе»). */
    reset(): void {
      epoch++;
      queue = Promise.resolve();
      apply(DEFAULT_PREFS, false);
    },
  };
}

export const linkPrefs = createLinkPrefs();
