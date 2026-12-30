// Настройки Link: оформление (направление ДС, значок), тема и уведомления (D-19, D-20, D-35).
// Единая нормализация: белые списки совпадают с серверными (im_ops.rs, V068, V081); сверяет гейт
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
  /** Прежнее общее поле; сервер держит его равным `notifChatReactions` (D-19). */
  notifReactions: boolean;
  // Поводы по группам «Чат» и «Заявки» (V081, D-18).
  notifChatMessages: boolean;
  notifChatMentions: boolean;
  notifChatReactions: boolean;
  notifReqMessages: boolean;
  notifReqMentions: boolean;
  notifReqReactions: boolean;
  notifReqNew: boolean;
  notifReqStatus: boolean;
  notifReqOther: boolean;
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
  notifChatMessages: true,
  notifChatMentions: true,
  notifChatReactions: true,
  notifReqMessages: true,
  notifReqMentions: true,
  notifReqReactions: true,
  notifReqNew: true,
  notifReqStatus: true,
  notifReqOther: true,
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
  // Сервер до V081 не знает групп: выбор реакций берётся из прежнего общего поля.
  const reactions = pickBool(o.notifReactions, DEFAULT_PREFS.notifReactions);
  return {
    direction: normalizeDir(typeof o.direction === 'string' ? o.direction : undefined),
    icon,
    theme: pickOf(THEMES, o.theme, DEFAULT_PREFS.theme),
    notifEnabled: pickBool(o.notifEnabled, DEFAULT_PREFS.notifEnabled),
    notifKind: pickOf(NOTIF_KINDS, o.notifKind, DEFAULT_PREFS.notifKind),
    notifMode: pickOf(NOTIF_MODES, o.notifMode, DEFAULT_PREFS.notifMode),
    notifSound: pickBool(o.notifSound, DEFAULT_PREFS.notifSound),
    notifSoundSet: pickOf(SOUND_SETS, o.notifSoundSet, DEFAULT_PREFS.notifSoundSet),
    notifReactions: reactions,
    notifChatMessages: pickBool(o.notifChatMessages, DEFAULT_PREFS.notifChatMessages),
    notifChatMentions: pickBool(o.notifChatMentions, DEFAULT_PREFS.notifChatMentions),
    notifChatReactions: pickBool(o.notifChatReactions, reactions),
    notifReqMessages: pickBool(o.notifReqMessages, DEFAULT_PREFS.notifReqMessages),
    notifReqMentions: pickBool(o.notifReqMentions, DEFAULT_PREFS.notifReqMentions),
    notifReqReactions: pickBool(o.notifReqReactions, reactions),
    notifReqNew: pickBool(o.notifReqNew, DEFAULT_PREFS.notifReqNew),
    notifReqStatus: pickBool(o.notifReqStatus, DEFAULT_PREFS.notifReqStatus),
    notifReqOther: pickBool(o.notifReqOther, DEFAULT_PREFS.notifReqOther),
  };
}
