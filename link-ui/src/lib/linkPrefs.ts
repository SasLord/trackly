// Настройки Link (оформление, тема, уведомления) на сервере: чтение после входа,
// оптимистичная запись без кнопки «Сохранить» с откатом при ошибке (D-19, D-20, D-21).
// Ответ сервера нормализуется белым списком: normalizePrefs(raw) внутри createPrefsSync.
import { DEFAULT_PREFS, type LinkPrefs } from '@trackly/link-design/prefs';
import { createPrefsSync } from '@trackly/link-design/prefsSync';
import { onPrefsSignal } from '@trackly/chat/stores/conversations.svelte';
import { api } from './linkApi';

export interface PrefsState {
  prefs: LinkPrefs;
  /** Последняя запись не удалась и значение откатилось; сбрасывается успешным set. */
  failed: boolean;
  /** Значения пришли с сервера, а не умолчания до первого ответа. */
  loaded: boolean;
}

type Subscriber = (p: LinkPrefs) => void;
type StateSubscriber = (s: PrefsState) => void;

function createLinkPrefs() {
  let state: PrefsState = { prefs: DEFAULT_PREFS, failed: false, loaded: false };
  const subs = new Set<Subscriber>();
  const stateSubs = new Set<StateSubscriber>();

  // Очередь записей, наложение ожидающих patch'ей на подтверждённое сервером значение и
  // порядок чтений — в общем createPrefsSync (U-CR-02, U-WR-05; гейт check-link-prefs-mirror).
  const sync = createPrefsSync(
    {
      get: () => api<unknown>('link_prefs_get', {}),
      set: (patch) => api<unknown>('link_prefs_set', patch as Record<string, unknown>),
    },
    (s) => {
      state = s;
      subs.forEach((fn) => fn(state.prefs));
      stateSubs.forEach((fn) => fn(state));
    },
  );

  return {
    subscribe(fn: Subscriber) {
      fn(state.prefs);
      subs.add(fn);
      return () => {
        subs.delete(fn);
      };
    },
    /** Подписка с признаком ошибки записи. */
    subscribeState(fn: StateSubscriber) {
      fn(state);
      stateSubs.add(fn);
      return () => {
        stateSubs.delete(fn);
      };
    },
    loaded: (): boolean => state.loaded,
    refresh: (): Promise<void> => sync.refresh(),
    /** Мгновенно применяет patch, пишет на сервер; при ошибке снимает patch и ставит failed. */
    set: (patch: Partial<LinkPrefs>): Promise<void> => sync.set(patch),
    /** Сигнал scope=prefs (в т.ч. эхо своей записи): перечитать. Возвращает отписку. */
    bindSignals(): () => void {
      return onPrefsSignal(() => {
        void sync.refresh();
      });
    },
    /** До входа и после выхода — умолчания (тема «как в системе»). */
    reset(): void {
      sync.reset();
    },
  };
}

export const linkPrefs = createLinkPrefs();
