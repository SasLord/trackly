// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Ядро прочтения (CHT-07/CHT-08, D-05/D-06/D-07): решает, какие сообщения прочитаны, и пакетно
// шлёт im_mark_read. DOM-адаптер (readObserver.ts) только сообщает факты видимости и фокуса.
// Вызывающий из $effect оборачивает вызовы в untrack. startTracking вызывается ПОСЛЕ
// `await openConversation(id)`: нужны items и readSeqAtOpen. Собственные сообщения тоже
// отмечаются видимыми, поэтому курсор автора двигается чтением, а не отправкой.
import { isNetworkFailure } from '@trackly/transport/sendWithRetry';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import { buildFeed, firstUnreadSeq } from '../policies/feed';
import { highestSeq } from '../policies/merge';
import { READ_RATIO, createReadBatcher, readDecision } from '../policies/readDecision';
import type { ReadBatcher } from '../policies/readDecision';
import { chatConversations, upsertConversation } from './conversations.svelte';
import { chatMessages } from './messages.svelte';
import { subscribeResync } from './realtime.svelte';

export const chatRead = $state({
  conversationId: null as number | null,
  /** seq первого непрочитанного на момент открытия: разделитель «Новые сообщения» (D-06). */
  dividerSeq: null as number | null,
  maxVisibleSeq: 0,
  sentSeq: 0,
  /** Вкладка на переднем плане И окно в фокусе (по умолчанию нет: ложных «прочитано» не бывает). */
  foreground: false,
});

export interface ReadTrackerApi {
  noteVisible(seq: number, ratio: number, nowMs: number): void;
  noteHidden(seq: number): void;
  evaluate(nowMs: number): void;
  setForeground(state: { visible: boolean; focused: boolean }): void;
}

interface Candidate {
  ratio: number;
  /** Момент, с которого сообщение непрерывно на экране при переднем плане; null — не отсчитывается. */
  since: number | null;
}

let candidates = new Map<number, Candidate>();
/**
 * Подтверждённо просмотренные seq, всё ещё на экране, с последней долей. IntersectionObserver
 * не сообщает повторно об элементе, который не уходил с экрана, поэтому реакцию, пришедшую на уже
 * просмотренное видимое сообщение, гасит повторное предложение отсюда (D-08, U-WR-03).
 */
let seenOnScreen = new Map<number, number>();
let batcher: ReadBatcher | null = null;
let visibleFlag = false;
let focusedFlag = false;
/** Что сообщает DOM-адаптер; visibleFlag/focusedFlag — то же с учётом скрытой оболочки. */
let windowState = { visible: false, focused: false };
/** Чат скрыт другим экраном приложения: окно активно, но ленты пользователь не видит. */
let chatHidden = false;
/** Старший seq ленты на момент ухода в фон; null — вкладка на переднем плане. */
let seenAtHide: number | null = null;
/** Поколение отслеживания беседы. */
let session = 0;
/** Поколение пользователя: ответ прежнего пользователя не применяется. */
let userEpoch = 0;
let offResync: (() => void) | null = null;
let confirmedListener: ((seqs: number[]) => void) | null = null;

/** Слушатель подтверждённо просмотренных seq (реакции гасятся тем же правилом, D-08). */
export function setConfirmedListener(fn: ((seqs: number[]) => void) | null): void {
  confirmedListener = fn;
}

/** flush — уход из беседы: прочитанное уходит сразу; иначе (смена пользователя) отбрасывается. */
function reset(flush: boolean): void {
  session += 1;
  if (flush) batcher?.flush();
  else batcher?.cancel();
  batcher = null;
  offResync?.();
  offResync = null;
  candidates = new Map();
  seenOnScreen = new Map();
  seenAtHide = null;
  chatRead.conversationId = null;
  chatRead.dividerSeq = null;
  chatRead.maxVisibleSeq = 0;
  chatRead.sentSeq = 0;
}

registerUserScopedReset(() => {
  userEpoch += 1;
  reset(false);
  windowState = { visible: false, focused: false };
  visibleFlag = false;
  focusedFlag = false;
  chatRead.foreground = false;
});

function feedFor(conversationId: number) {
  const kind = chatConversations.list.find((c) => c.id === conversationId)?.kind ?? 'dialog';
  const host = getChatHost();
  return buildFeed(chatMessages.items, { meId: host.userId() ?? 0, nowSec: host.now(), kind });
}

/** Начинает отслеживание открытой беседы; разделитель фиксируется по readSeqAtOpen. */
export function startTracking(conversationId: number, readSeqAtOpen: number): void {
  reset(true);
  const mine = session;
  const user = userEpoch;
  chatRead.conversationId = conversationId;
  chatRead.sentSeq = readSeqAtOpen;
  chatRead.maxVisibleSeq = readSeqAtOpen;
  chatRead.dividerSeq = firstUnreadSeq(feedFor(conversationId), readSeqAtOpen);
  batcher = createReadBatcher({
    initialSent: readSeqAtOpen,
    setTimer: (fn, ms) => setTimeout(fn, ms),
    clearTimer: (h) => clearTimeout(h as ReturnType<typeof setTimeout>),
    isRetryable: isNetworkFailure,
    send: async (seq) => {
      const res = await getChatHost().call('im_mark_read', { conversationId, upToSeq: seq });
      if (user !== userEpoch) return;
      if (mine !== session) {
        // Беседу уже покинули: счётчик гасим, но убранную из списка не возвращаем.
        if (chatConversations.list.some((c) => c.id === conversationId)) upsertConversation(res);
        return;
      }
      chatRead.sentSeq = Math.max(chatRead.sentSeq, seq);
      upsertConversation(res);
    },
  });
  offResync = subscribeResync(() => batcher?.retryNow());
  // Открыта в фоне: возврат переставит разделитель, если до того придут чужие сообщения.
  if (!chatRead.foreground) seenAtHide = highestSeq(chatMessages.items) ?? readSeqAtOpen;
}

export function stopTracking(): void {
  reset(true);
}

export function noteVisible(seq: number, ratio: number, nowMs: number): void {
  if (chatRead.conversationId === null) return;
  const prev = candidates.get(seq);
  let since = prev?.since ?? null;
  if (ratio < READ_RATIO) {
    since = null;
    seenOnScreen.delete(seq);
  } else if (since === null && chatRead.foreground) since = nowMs;
  candidates.set(seq, { ratio, since });
}

export function noteHidden(seq: number): void {
  candidates.delete(seq);
  seenOnScreen.delete(seq);
}

/** Переводит созревшие кандидаты в прочитанные и передаёт максимум пакетировщику. */
export function evaluate(nowMs: number): void {
  if (chatRead.conversationId === null || batcher === null) return;
  let max = chatRead.maxVisibleSeq;
  const confirmed: number[] = [];
  for (const [seq, c] of candidates) {
    if (c.since === null && c.ratio >= READ_RATIO && chatRead.foreground) c.since = nowMs;
    const dwell = c.since === null ? 0 : nowMs - c.since;
    if (readDecision(c.ratio, dwell, visibleFlag, focusedFlag)) {
      if (seq > max) max = seq;
      confirmed.push(seq);
      seenOnScreen.set(seq, c.ratio);
      candidates.delete(seq);
    }
  }
  if (confirmed.length > 0) confirmedListener?.(confirmed);
  if (max > chatRead.maxVisibleSeq) {
    chatRead.maxVisibleSeq = max;
    batcher.mark(max);
  }
}

/**
 * Снова предложить к просмотру seq, уже подтверждённые и не уходившие с экрана (например, на
 * сообщение пришла реакция). Они проходят обычное решение — удержание при переднем плане — и
 * доходят до слушателя подтверждений. Чужая беседа и то, чего на экране нет, игнорируются.
 */
export function reofferSeen(conversationId: number, seqs: Iterable<number>): void {
  if (chatRead.conversationId !== conversationId) return;
  for (const seq of seqs) {
    const ratio = seenOnScreen.get(seq);
    if (ratio === undefined || candidates.has(seq)) continue;
    candidates.set(seq, { ratio, since: null });
  }
}

/** Вкладка и фокус: любое изменение обнуляет удержание; возврат из фона переставляет разделитель. */
export function setForeground(state: { visible: boolean; focused: boolean }): void {
  windowState = { visible: state.visible, focused: state.focused };
  applyForeground();
}

/**
 * Чат скрыт или снова показан внутри приложения (экран «Модерация» в Link, D-25). Для прочтения
 * скрытый чат равен окну в фоне: атрибут hidden не виден ни фокусу, ни visibilityState.
 */
export function setReadHidden(hidden: boolean): void {
  if (hidden === chatHidden) return;
  chatHidden = hidden;
  applyForeground();
}

function applyForeground(): void {
  const was = chatRead.foreground;
  visibleFlag = windowState.visible && !chatHidden;
  focusedFlag = windowState.focused && !chatHidden;
  const now = visibleFlag && focusedFlag;
  chatRead.foreground = now;
  for (const c of candidates.values()) c.since = null;
  const id = chatRead.conversationId;
  if (id === null) return;
  if (was && !now) {
    seenAtHide = highestSeq(chatMessages.items) ?? chatRead.maxVisibleSeq;
    return;
  }
  if (!was && now && seenAtHide !== null) {
    const hidAt = seenAtHide;
    seenAtHide = null;
    const hasNew = chatMessages.items.some((m) => m.seq > hidAt && m.kind === 'text' && !m.isOwn);
    if (hasNew) {
      const cursor = Math.max(chatRead.maxVisibleSeq, chatRead.sentSeq);
      chatRead.dividerSeq = firstUnreadSeq(feedFor(id), cursor);
    }
  }
}

export const readTrackerApi: ReadTrackerApi = { noteVisible, noteHidden, evaluate, setForeground };
