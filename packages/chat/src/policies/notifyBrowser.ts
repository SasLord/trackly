// Решения браузерных уведомлений Trackly (Phase 51, D-14/D-15/D-16): заголовок вкладки и
// допуск к Notification API. Чистый TS: к globalThis обращается только browserEnv() и только
// внутри вызова, поэтому модуль проверяется в Node.
// Маркеры [B-…] — якоря мутаций гейта check-chat-browser-notify.

/** Предел числа в заголовке вкладки: дальше «99+». */
export const TAB_COUNT_CAP = 99;

/** Заголовок вкладки: «(3) Trackly»; при нуле — база без числа. База не хардкодится. */
export function tabTitle(base: string, convs: number): string {
  if (!(convs > 0)) return base;
  const shown = convs > TAB_COUNT_CAP ? `${TAB_COUNT_CAP}+` : String(Math.floor(convs));
  return `(${shown}) ${base}`;
}

export interface BrowserEnv {
  /** В окружении есть Notification API. */
  supported: boolean;
  /** Безопасный контекст (HTTPS или localhost). */
  secure: boolean;
  permission: 'granted' | 'denied' | 'default' | 'unknown';
  /** Вкладка в фокусе по document.hasFocus() (document.hidden не годится: D-16). */
  focused: boolean;
}

/** Показывать ли уведомление браузера: только безопасный контекст, разрешение и вкладка без фокуса. */
export function browserNotifyAllowed(env: BrowserEnv): boolean {
  // [B-SUPPORTED]
  if (!env.supported) return false;
  // [B-SECURE]
  if (!env.secure) return false;
  // [B-PERMISSION]
  if (env.permission !== 'granted') return false;
  // [B-FOCUS]
  return env.focused === false;
}

/** Срез окружения; в Node (нет DOM) безопасные умолчания: ничего не поддерживается. */
export function browserEnv(): BrowserEnv {
  const g = globalThis as {
    Notification?: { permission?: string };
    isSecureContext?: boolean;
    document?: { hasFocus?: () => boolean };
  };
  const N = g.Notification;
  const supported = typeof N === 'function' || (typeof N === 'object' && N !== null);
  const perm = supported ? N?.permission : undefined;
  const permission =
    perm === 'granted' || perm === 'denied' || perm === 'default' ? perm : ('unknown' as const);
  const focused = typeof g.document?.hasFocus === 'function' ? g.document.hasFocus() : false;
  return { supported, secure: g.isSecureContext === true, permission, focused };
}
