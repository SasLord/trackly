// Настройка оформления Link (направление и значок): читается через Rust после входа (D-09).
// Выбора в UI нет — это окно «Настройки» Фазы 51. Тема сюда не входит (D-10).
import { DEFAULT_PREFS, normalizePrefs, type LinkPrefs } from '@trackly/link-design/prefs';
import { linkGetPrefs } from './linkApi';

type Subscriber = (p: LinkPrefs) => void;

function createLinkPrefs() {
  let current: LinkPrefs = DEFAULT_PREFS;
  let epoch = 0;
  const subs = new Set<Subscriber>();
  const set = (p: LinkPrefs) => {
    current = p;
    subs.forEach((s) => s(p));
  };
  return {
    subscribe(fn: Subscriber) {
      fn(current);
      subs.add(fn);
      return () => {
        subs.delete(fn);
      };
    },
    /** Перечитать с сервера; устаревший ответ (после reset или нового чтения) отбрасывается. */
    async refresh(): Promise<void> {
      const my = ++epoch;
      const raw = await linkGetPrefs();
      if (my === epoch) set(normalizePrefs(raw));
    },
    /** До входа и после выхода — умолчания. */
    reset(): void {
      epoch++;
      set(DEFAULT_PREFS);
    },
  };
}

export const linkPrefs = createLinkPrefs();
