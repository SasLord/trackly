// Решение «уведомлять ли» и звук (Phase 51, D-05/D-06/D-09/D-10/D-25/D-27).
// Чистый TS без DOM и рун: потребители — Link, окно уведомления, браузерный Trackly.
// Маркеры [R-…] — якоря мутаций гейта check-chat-notify-policy.

/** Не чаще одного звука в этот интервал (D-25). */
export const SOUND_GAP_MS = 3000;
/** Сколько карточек видно в стопке (D-17). */
export const MAX_STACK = 3;

export type NotifyEvent = 'message' | 'reaction' | 'added' | 'edit_mention';
export type NotifyAttention = 'mention' | 'reply' | 'all' | 'added' | null;
export type NotifyChannel = 'toast' | 'popup' | 'system' | 'none';
export type NotifyPriority = 'normal' | 'attention' | 'reaction';
export type NotifySound = 'none' | 'normal' | 'call';

export interface NotifyPrefs {
  enabled: boolean;
  kind: 'own' | 'system';
  mode: 'timed' | 'sticky';
  sound: boolean;
  reactions: boolean;
}

export interface NotifyInput {
  event: NotifyEvent;
  attention: NotifyAttention;
  isOwn: boolean;
  convMuted: boolean;
  convOpenAndFocused: boolean;
  windowFocused: boolean;
  catchingUp: boolean;
  prefs: NotifyPrefs;
}

export interface NotifyDecision {
  show: boolean;
  channel: NotifyChannel;
  priority: NotifyPriority;
  sticky: boolean;
  sound: NotifySound;
  summarize: boolean;
}

const NONE: NotifyDecision = {
  show: false,
  channel: 'none',
  priority: 'normal',
  sticky: false,
  sound: 'none',
  summarize: false,
};

/** «Важный» повод: пробивает заглушение беседы и звучит как «меня зовут». */
export function isImportant(i: Pick<NotifyInput, 'event' | 'attention'>): boolean {
  return i.event === 'added' || i.event === 'edit_mention' || i.attention !== null;
}

export function decideNotify(i: NotifyInput): NotifyDecision {
  // [R-OWN]
  if (i.isOwn) return NONE;
  // [R-ENABLED]
  if (!i.prefs.enabled) return NONE;
  // [R-OPEN]
  if (i.convOpenAndFocused) return NONE;
  if (i.event === 'reaction') {
    // [R-REACT-MUTED]
    if (i.convMuted) return NONE;
    // [R-REACT-PREF]
    if (!i.prefs.reactions) return NONE;
    // [R-REACT-CATCHUP]
    if (i.catchingUp) return NONE;
    return {
      show: true,
      channel: channelOf(i),
      priority: 'reaction',
      sticky: i.prefs.mode === 'sticky',
      sound: 'none',
      summarize: false,
    };
  }
  const important = isImportant(i);
  // [R-MUTE]
  if (i.convMuted && !important) return NONE;
  // [R-CHANNEL]
  const channel = channelOf(i);
  const sticky = important || i.prefs.mode === 'sticky';
  const sound: NotifySound = !i.prefs.sound ? 'none' : important ? 'call' : 'normal';
  // [R-CATCHUP]
  if (i.catchingUp && !important) {
    return { ...NONE, priority: 'normal', summarize: true };
  }
  return {
    show: true,
    channel,
    priority: important ? 'attention' : 'normal',
    sticky,
    sound,
    summarize: false,
  };
}

function channelOf(i: NotifyInput): NotifyChannel {
  if (i.windowFocused) return 'toast';
  return i.prefs.kind === 'system' ? 'system' : 'popup';
}

export interface SoundState {
  lastNormalAt: number | null;
  lastCallAt: number | null;
}

/**
 * Играть ли звук сейчас. «Меня зовут» гасится только предыдущим «меня зовут» в пределах
 * интервала; обычный — любым звуком (D-25, D-27).
 */
export function nextSound(
  state: SoundState,
  want: NotifySound,
  now: number,
  gapMs: number = SOUND_GAP_MS,
): { play: boolean; state: SoundState } {
  if (want === 'none') return { play: false, state };
  const within = (t: number | null): boolean => t !== null && now - t < gapMs;
  if (want === 'call') {
    if (within(state.lastCallAt)) return { play: false, state };
    return { play: true, state: { ...state, lastCallAt: now } };
  }
  if (within(state.lastNormalAt) || within(state.lastCallAt)) return { play: false, state };
  return { play: true, state: { ...state, lastNormalAt: now } };
}
