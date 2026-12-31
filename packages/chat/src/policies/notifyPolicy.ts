// Решение «уведомлять ли» и звук (Phase 51, D-05/D-06/D-09/D-10/D-25/D-27).
// Поводы заявок и выключатели по группам «Чат» и «Заявки» - Фаза 57, D-16/D-18.
// Чистый TS без DOM и рун: потребители — Link, окно уведомления, браузерный Trackly.
// Маркеры [R-…] — якоря мутаций гейта check-chat-notify-policy.

/** Не чаще одного звука в этот интервал (D-25). */
export const SOUND_GAP_MS = 3000;
/** Сколько карточек видно в стопке (D-17). */
export const MAX_STACK = 3;

export type NotifyScope = 'chat' | 'request';
export type NotifyEvent =
  | 'message'
  | 'reaction'
  | 'added'
  | 'edit_mention'
  | 'request_new'
  | 'request_status'
  | 'request_event';
export type NotifyAttention = 'mention' | 'reply' | 'all' | 'added' | null;
export type NotifyChannel = 'toast' | 'popup' | 'system' | 'none';
export type NotifyPriority = 'normal' | 'attention' | 'reaction';
export type NotifySound = 'none' | 'normal' | 'call';

/** Выключатели поводов, общие для чата и чата заявки. */
export interface ChatReasons {
  messages: boolean;
  mentions: boolean;
  reactions: boolean;
}

export interface RequestReasons extends ChatReasons {
  created: boolean;
  status: boolean;
  other: boolean;
}

export interface NotifyPrefs {
  enabled: boolean;
  kind: 'own' | 'system';
  mode: 'timed' | 'sticky';
  sound: boolean;
  chat: ChatReasons;
  requests: RequestReasons;
}

export interface NotifyInput {
  scope: NotifyScope;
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
  /** «Упоминания» выключены: карточка показывается как обычное сообщение (D-18). */
  demoted: boolean;
}

const NONE: NotifyDecision = {
  show: false,
  channel: 'none',
  priority: 'normal',
  sticky: false,
  sound: 'none',
  summarize: false,
  demoted: false,
};

/** «Важный» повод: пробивает заглушение беседы и звучит как «меня зовут». */
export function isImportant(i: Pick<NotifyInput, 'event' | 'attention'>): boolean {
  // [R-REQ-PLAIN] События заявки не «зовут»: заглушение гасит и итог (D-16).
  if (isRequestEvent(i.event)) return false;
  return i.event === 'added' || i.event === 'edit_mention' || i.attention !== null;
}

function isRequestEvent(e: NotifyEvent): boolean {
  return e === 'request_new' || e === 'request_status' || e === 'request_event';
}

/** Упоминание, ответ или правка с упоминанием; «добавили в комнату» сюда не входит. */
function isMention(i: NotifyInput): boolean {
  if (i.event === 'edit_mention') return true;
  return i.event === 'message' && i.attention !== null && i.attention !== 'added';
}

/** Включён ли повод. «Вас добавили в комнату» выключателя не имеет. */
function reasonOn(i: NotifyInput, important: boolean): boolean {
  switch (i.event) {
    case 'request_new':
      return i.prefs.requests.created;
    case 'request_status':
      return i.prefs.requests.status;
    case 'request_event':
      return i.prefs.requests.other;
    default:
      return important || reasonsOf(i).messages;
  }
}

function reasonsOf(i: NotifyInput): ChatReasons {
  return i.scope === 'request' ? i.prefs.requests : i.prefs.chat;
}

export function decideNotify(i: NotifyInput): NotifyDecision {
  // [R-OWN]
  if (i.isOwn) return NONE;
  // [R-ENABLED]
  if (!i.prefs.enabled) return NONE;
  // [R-NEW] Новая заявка не зависит ни от открытой заявки, ни от заглушения.
  const isNew = i.event === 'request_new';
  // [R-OPEN]
  if (i.convOpenAndFocused && !isNew) return NONE;
  if (i.event === 'reaction') {
    // [R-REACT-MUTED]
    if (i.convMuted) return NONE;
    // [R-REACT-PREF]
    if (!reasonsOf(i).reactions) return NONE;
    // [R-REACT-CATCHUP]
    if (i.catchingUp) return NONE;
    return {
      show: true,
      channel: channelOf(i),
      priority: 'reaction',
      sticky: i.prefs.mode === 'sticky',
      sound: 'none',
      summarize: false,
      demoted: false,
    };
  }
  // [R-DEMOTE] «Упоминания» выключены: дальше это обычное сообщение.
  const demoted = isMention(i) && !reasonsOf(i).mentions;
  const important = !demoted && isImportant(i);
  // [R-MUTE]
  if (i.convMuted && !important && !isNew) return NONE;
  // [R-REASON]
  if (!reasonOn(i, important)) return NONE;
  // [R-CHANNEL]
  const channel = channelOf(i);
  const sticky = important || i.prefs.mode === 'sticky';
  const sound: NotifySound = !i.prefs.sound ? 'none' : important ? 'call' : 'normal';
  // [R-CATCHUP]
  if (i.catchingUp && !important) {
    return { ...NONE, summarize: true, demoted };
  }
  return {
    show: true,
    channel,
    priority: important ? 'attention' : 'normal',
    sticky,
    sound,
    summarize: false,
    demoted,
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
