// Предпочтения оформления Link: направление ДС и значок (D-35, ДС §12).

import { DEFAULT_DIR, normalizeDir, type Dir } from './islandAttrs';

export { DEFAULT_DIR };
export type { Dir };

export type Icon = 1 | 2 | 3;
export const DEFAULT_ICON: Icon = 3;

export interface LinkPrefs {
  direction: Dir;
  icon: Icon;
}

export const DEFAULT_PREFS: LinkPrefs = { direction: DEFAULT_DIR, icon: DEFAULT_ICON };

/** Неизвестное или повреждённое -> умолчания (направление A, значок 3). */
export function normalizePrefs(x: unknown): LinkPrefs {
  const o = typeof x === 'object' && x !== null ? (x as Record<string, unknown>) : {};
  const icon = o.icon === 1 || o.icon === 2 || o.icon === 3 ? o.icon : DEFAULT_ICON;
  return {
    direction: normalizeDir(typeof o.direction === 'string' ? o.direction : undefined),
    icon,
  };
}
