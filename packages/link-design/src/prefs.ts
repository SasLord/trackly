// Настройки Link: оформление (направление ДС, значок), тема и уведомления (D-19, D-20, D-35).
// Единая нормализация: белые списки совпадают с серверными (im_ops.rs, V068); сверяет гейт
// check-link-prefs-mirror по общей golden-фикстуре.

import { DEFAULT_DIR, normalizeDir, type Dir } from './islandAttrs';

export { DEFAULT_DIR, normalizeDir };
export type { Dir };

export type Icon = 1 | 2 | 3;
export const DEFAULT_ICON: Icon = 3;

export const THEMES = ['system', 'light', 'dark'] as const;
export type PrefTheme = (typeof THEMES)[number];
export const NOTIF_KINDS = ['own', 'system'] as const;
export type NotifKind = (typeof NOTIF_KINDS)[number];
export const NOTIF_MODES = ['timed', 'sticky'] as const;
export type NotifMode = (typeof NOTIF_MODES)[number];

/** Набор звуков уведомлений: звонкие (умолчание), мягкие (прежние), колокольчик. */
export const SOUND_SETS = ['bright', 'soft', 'bell'] as const;
export type SoundSet = (typeof SOUND_SETS)[number];
export const DEFAULT_SOUND_SET: SoundSet = 'bright';

export interface LinkPrefs {
  direction: Dir;
  icon: Icon;
  theme: PrefTheme;
  notifEnabled: boolean;
  notifKind: NotifKind;
  notifMode: NotifMode;
  notifSound: boolean;
  notifSoundSet: SoundSet;
  notifReactions: boolean;
}

export const DEFAULT_PREFS: LinkPrefs = {
  direction: DEFAULT_DIR,
  icon: DEFAULT_ICON,
  theme: 'system',
  notifEnabled: true,
  notifKind: 'own',
  notifMode: 'sticky',
  notifSound: true,
  notifSoundSet: DEFAULT_SOUND_SET,
  notifReactions: true,
};

function pickOf<T extends string>(list: readonly T[], v: unknown, d: T): T {
  return typeof v === 'string' && (list as readonly string[]).includes(v) ? (v as T) : d;
}

function pickBool(v: unknown, d: boolean): boolean {
  return typeof v === 'boolean' ? v : d;
}

/** Неизвестное или повреждённое поле -> умолчание этого поля; остальные сохраняются. */
export function normalizePrefs(x: unknown): LinkPrefs {
  const o = typeof x === 'object' && x !== null ? (x as Record<string, unknown>) : {};
  const icon = o.icon === 1 || o.icon === 2 || o.icon === 3 ? o.icon : DEFAULT_ICON;
  return {
    direction: normalizeDir(typeof o.direction === 'string' ? o.direction : undefined),
    icon,
    theme: pickOf(THEMES, o.theme, DEFAULT_PREFS.theme),
    notifEnabled: pickBool(o.notifEnabled, DEFAULT_PREFS.notifEnabled),
    notifKind: pickOf(NOTIF_KINDS, o.notifKind, DEFAULT_PREFS.notifKind),
    notifMode: pickOf(NOTIF_MODES, o.notifMode, DEFAULT_PREFS.notifMode),
    notifSound: pickBool(o.notifSound, DEFAULT_PREFS.notifSound),
    notifSoundSet: pickOf(SOUND_SETS, o.notifSoundSet, DEFAULT_PREFS.notifSoundSet),
    notifReactions: pickBool(o.notifReactions, DEFAULT_PREFS.notifReactions),
  };
}
