// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Уведомления о чате заявки: тост и, когда окно не активно, уведомление ОС. По одному на заявку.
//
// Фаза 56 (D-10, D-11): правила те же, что в разделе «Чат», - решает decideNotify. В событии
// текста нет: сообщение берётся im_sync с проверкой доступа (T-56-27-01). Каждое событие отвечает
// только за своё изменение (`rev`), поэтому объединение не даёт лавины (T-56-27-03).
//
// Старое событие `chat_message` (Фаза 41.5) живёт до плана 29.
import { untrack } from 'svelte';
import { apiCall } from '@trackly/transport/client';
import { onWsEvent, onWsResync } from '@trackly/transport/ws';
import { DEFAULT_PREFS, normalizePrefs, type LinkPrefs } from '@trackly/link-design/prefs';
import type { NotifyItem } from '@trackly/chat/policies/notifyCards';
import {
  decideNotify,
  MAX_STACK,
  type NotifyAttention,
  type NotifyEvent,
} from '@trackly/chat/policies/notifyPolicy';
import { playNotifySound } from '@trackly/chat/soundPlayer';
import { onPrefsSignal } from '@trackly/chat/stores/conversations.svelte';
import { chatRead } from '@trackly/chat/stores/readTracker.svelte';
import type { ImConversation, ImMessage } from '@trackly/chat/types';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { authStore } from '$lib/stores/auth.svelte';
import { pushToast, removeToast, toastStore } from '@trackly/kit/stores/toast.svelte';
import type { WsEvent } from '../../../bindings-phase6';
import {
  appHasFocus,
  armPermissionPrompt,
  showSystemNotification,
} from '$lib/platform/systemNotify';
import { openRequestTarget, requestTargetHref } from '../requestTarget';
import {
  messageItem,
  reactionItem,
  requestNotifyText,
  type UnreadReaction,
} from './requestNotifyText';
import { isMuted, startUnreadRealtime, unreadStore } from './unreadStore.svelte';

/** Сообщение, о котором говорит тост. */
interface Entry {
  id: number;
  seq: number;
  rev: number;
  /** Упоминание добавлено правкой уже прочитанного: снимается просмотром, а не курсором. */
  mentionUnseen: boolean;
  item: NotifyItem;
}

interface Shown {
  toastId: string;
  /** null - тост старого чата. */
  conversationId: number | null;
  /** Курсор прочтения при показе: тост снимает только его рост. */
  readBase: number;
  sticky: boolean;
  /** Сообщения подряд, последнее - на экране. */
  entries: Entry[];
}

interface Delta {
  conversation: ImConversation;
  messages: ImMessage[];
}

const toastByRequest = new Map<number, Shown>();
/** Известный курсор прочтения беседы; назад не идёт. */
const readTo = new Map<number, number>();
/** Новые сообщения, о которых решение уже принято: объединение даёт им новые номера. */
const decided = new Set<number>();
/** Ключ реакции -> беседа. */
const reactionKeys = new Map<string, number>();
/** Кто последним менял беседу: событие реакции автора не называет. */
const lastActor = new Map<number, number | null>();
/** Очередь событий беседы: ответы применяются по порядку. */
const queues = new Map<number, Promise<void>>();
/** Идущие проверки прочтения: решение о показе их дожидается. */
const checks = new Map<number, Promise<void>>();
/** Ответы прежнего пользователя не применяются. */
let epoch = 0;
let prefs: LinkPrefs = DEFAULT_PREFS;
let prefsLoad: Promise<void> = Promise.resolve();
let prefsSeq = 0;

registerUserScopedReset(() => {
  epoch += 1;
  prefsSeq += 1;
  prefs = DEFAULT_PREFS;
  toastByRequest.clear();
  readTo.clear();
  decided.clear();
  reactionKeys.clear();
  lastActor.clear();
  queues.clear();
  checks.clear();
});

const isLive = (s: Shown): boolean => toastStore.items.some((t) => t.id === s.toastId);

/** Открытие чата заявки любым путём снимает её тост (R3-5). Тост показывается как прежде (D-G1). */
export function dismissChatToast(requestId: number): void {
  const shown = toastByRequest.get(requestId);
  if (shown === undefined) return;
  removeToast(shown.toastId);
  toastByRequest.delete(requestId);
}

export function handleChatMessageEvent(ev: WsEvent): void {
  if (ev.type !== 'chat_message') return;
  const me = authStore.user;
  if (!me) return;
  if (ev.actorUserId !== null && ev.actorUserId === me.id) return;
  if (unreadStore.activeChatRequestId === ev.requestId) return;
  if (isMuted(ev.requestId)) return;

  const href = requestTargetHref(ev.requestId, 'chat');
  const text = `Новое сообщение в заявке №${ev.requestId} · ${ev.actorName ?? 'Участник'}`;

  const prev = toastByRequest.get(ev.requestId);
  if (!prev || !isLive(prev)) {
    const toastId = pushToast('info', text, { link: { label: 'Открыть чат', href } });
    const legacy = { conversationId: null, readBase: 0, sticky: false, entries: [] };
    toastByRequest.set(ev.requestId, { toastId, ...legacy });
  }
  // D-G1: оба канала. Уведомление ОС — когда окно не в фокусе (не document.hidden).
  if (!appHasFocus()) {
    void showSystemNotification('Trackly', text, {
      activate: () => openRequestTarget(ev.requestId, 'chat'),
      href: requestTargetHref(ev.requestId, 'chat'),
      label: `Открыть заявку №${ev.requestId}`,
    });
  }
}

/** Лента этой беседы на экране, и окно активно. */
function chatVisible(conversationId: number): boolean {
  return chatRead.conversationId === conversationId && chatRead.foreground;
}

async function loadPrefs(): Promise<void> {
  const mine = ++prefsSeq;
  try {
    const res = await apiCall<unknown>('link_prefs_get', {});
    if (mine === prefsSeq) prefs = normalizePrefs(res);
  } catch {
    // Остаются прежние настройки.
  }
}

/** Изменения беседы после `rev`; null - доступа больше нет. Сбой и чужая форма ответа - ошибка. */
async function syncChat(conversationId: number, rev: number): Promise<Delta | null> {
  const res = await apiCall<{ conversations?: Delta[] } | null>('im_sync', {
    cursors: [{ conversationId, rev }],
    conversationIds: [conversationId],
  });
  if (!Array.isArray(res?.conversations)) throw new Error('im_sync: неверный ответ');
  const delta = res.conversations.find((c) => c?.conversation?.id === conversationId);
  if (!delta) return null;
  if (!Array.isArray(delta.messages)) throw new Error('im_sync: неверный ответ');
  return delta;
}

function noteRead(conversationId: number, seq: number): void {
  readTo.set(conversationId, Math.max(readTo.get(conversationId) ?? 0, seq));
}

function show(
  requestId: number,
  conversation: ImConversation,
  event: NotifyEvent,
  attention: NotifyAttention,
  entry: Entry,
): void {
  const d = decideNotify({
    event,
    attention,
    isOwn: false,
    convMuted: conversation.muted === true,
    convOpenAndFocused: chatVisible(conversation.id),
    windowFocused: appHasFocus(),
    catchingUp: false,
    // Своего окна уведомлений у Trackly нет: вне фокуса - уведомление ОС.
    prefs: {
      enabled: prefs.notifEnabled,
      kind: 'system',
      mode: prefs.notifMode,
      sound: prefs.notifSound,
      reactions: prefs.notifReactions,
    },
  });
  if (!d.show) return;
  const prev = toastByRequest.get(requestId);
  const joins =
    entry.item.kind === 'message' && prev?.entries.at(-1)?.item.kind === 'message' && isLive(prev);
  const entries = joins ? [...prev.entries, entry] : [entry];
  const text = requestNotifyText(requestId, { ...entry.item, count: entries.length });
  const link = { label: 'Открыть чат', href: requestTargetHref(requestId, 'chat') };
  dismissChatToast(requestId);
  toastByRequest.set(requestId, {
    toastId: pushToast('info', text.toast, { sticky: d.sticky, link }),
    conversationId: conversation.id,
    readBase: readTo.get(conversation.id) ?? 0,
    sticky: d.sticky,
    entries,
  });
  trimSticky();
  if (d.channel !== 'toast') {
    void showSystemNotification(text.title, text.body, {
      activate: () => openRequestTarget(requestId, 'chat'),
      href: link.href,
      label: `Открыть заявку №${requestId}`,
    });
  }
  if (d.sound !== 'none') {
    void playNotifySound(d.sound, { enabled: prefs.notifSound, set: prefs.notifSoundSet });
  }
}

/** Незакрытые тосты не заполняют экран: на нём столько же, сколько карточек в стопке чата. */
function trimSticky(): void {
  const live = [...toastByRequest].filter(([, s]) => s.sticky && isLive(s));
  for (const [requestId] of live.slice(0, -MAX_STACK)) dismissChatToast(requestId);
}

/** Оставляет в тосте только `entries`; текст меняется на месте, нового тоста нет. */
function redraw(requestId: number, shown: Shown, entries: Entry[]): void {
  const last = entries.at(-1);
  if (last === undefined) {
    dismissChatToast(requestId);
    return;
  }
  shown.entries = entries;
  const message = requestNotifyText(requestId, { ...last.item, count: entries.length }).toast;
  toastStore.items = toastStore.items.map((t) => (t.id === shown.toastId ? { ...t, message } : t));
}

/** Сверяет показанный тост с ответом сервера: удалённое и прочитанное уходит, правка видна. */
function reconcile(requestId: number, { conversation, messages }: Delta): void {
  noteRead(conversation.id, conversation.lastReadSeq);
  const shown = toastByRequest.get(requestId);
  if (shown?.conversationId !== conversation.id) return;
  const byId = new Map(messages.map((m) => [m.id, m]));
  const read = readTo.get(conversation.id) ?? 0;
  const next: Entry[] = [];
  for (const e of shown.entries) {
    const m = byId.get(e.id);
    if (m?.deleted === true || m?.purged === true) continue;
    if (e.item.kind === 'reaction') {
      next.push(e);
      continue;
    }
    const now =
      m && m.rev >= e.rev
        ? {
            id: e.id,
            seq: m.seq,
            rev: m.rev,
            mentionUnseen: m.mentionUnseen === true,
            item: messageItem(e.item.kind, m),
          }
        : e;
    if (now.seq <= read && read > shown.readBase) continue;
    if (e.mentionUnseen && !now.mentionUnseen) continue;
    next.push(now);
  }
  redraw(requestId, shown, next);
}

/** Повод этого события. После объединения последним идёт старое сообщение: оно не повод. */
function reasonOf(m: ImMessage, rev: number, actorUserId: number | null): NotifyEvent | null {
  if (m.isOwn || m.deleted === true || m.purged === true) return null;
  if (m.seq === rev) {
    if (m.movedFromRequestId != null || m.authorUserId !== actorUserId) return null;
    if (decided.has(m.id) || m.seq <= (readTo.get(m.conversationId) ?? 0)) return null;
    return 'message';
  }
  const mentioned = m.attention === 'mention' || m.attention === 'all';
  return mentioned && m.seq < rev && m.attentionRev === rev ? 'edit_mention' : null;
}

/** Задачи одной беседы - по очереди; сбой тихий: счётчик непрочитанного покажет новое и так. */
function enqueue(conversationId: number, task: (stale: () => boolean) => Promise<void>): void {
  const mine = epoch;
  const stale = (): boolean => mine !== epoch;
  const run = (queues.get(conversationId) ?? Promise.resolve())
    .then(() => (stale() ? undefined : task(stale)))
    .catch(() => {})
    .finally(() => {
      if (queues.get(conversationId) === run) queues.delete(conversationId);
    });
  queues.set(conversationId, run);
}

/** Всё, что нужно до решения: настройки и начатая проверка прочтения. */
async function settled(conversationId: number): Promise<void> {
  await prefsLoad;
  await checks.get(conversationId);
}

function onChanged(
  requestId: number,
  conversationId: number,
  rev: number,
  actorUserId: number | null,
): void {
  enqueue(conversationId, async (stale) => {
    const delta = await syncChat(conversationId, Math.max(0, rev - 1));
    await settled(conversationId);
    if (stale()) return;
    // Нет доступа либо переписка ушла в другую заявку: показанного сообщения здесь больше нет.
    if (!delta || (delta.messages.length === 0 && delta.conversation.readOnly)) {
      dismissChatToast(requestId);
      return;
    }
    reconcile(requestId, delta);
    for (const m of delta.messages) {
      const event = reasonOf(m, rev, actorUserId);
      if (m.seq === rev) decided.add(m.id);
      if (event === null) continue;
      const attention = m.attention ?? null;
      const kind =
        event === 'edit_mention'
          ? event
          : attention === 'reply'
            ? 'reply'
            : attention === null
              ? 'message'
              : 'mention';
      show(requestId, delta.conversation, event, attention, {
        id: m.id,
        seq: m.seq,
        rev: m.rev,
        mentionUnseen: m.mentionUnseen === true,
        item: messageItem(kind, m),
      });
    }
  });
}

/** Реакции: о новой известно, кто её поставил; прежние непрочитанные молчат. */
function onReaction(requestId: number, conversationId: number): void {
  const actor = lastActor.get(conversationId) ?? null;
  lastActor.delete(conversationId);
  enqueue(conversationId, async (stale) => {
    const [delta, res] = await Promise.all([
      syncChat(conversationId, Number.MAX_SAFE_INTEGER),
      apiCall<{ items?: UnreadReaction[] } | null>('im_reactions_unread', { conversationId }),
    ]);
    await settled(conversationId);
    if (stale() || !Array.isArray(res?.items)) return;
    if (!delta) {
      dismissChatToast(requestId);
      return;
    }
    const items = res.items.map((r) => ({ r, item: reactionItem(conversationId, r) }));
    const present = new Set(items.map((x) => x.item.key));
    for (const [key, conv] of [...reactionKeys]) {
      if (conv === conversationId && !present.has(key)) reactionKeys.delete(key);
    }
    const shown = toastByRequest.get(requestId);
    const last = shown?.entries.at(-1)?.item;
    if (last?.kind === 'reaction' && !present.has(last.key)) dismissChatToast(requestId);
    const fresh = items.filter(
      ({ r, item }) => r.reactorUserId === actor && !reactionKeys.has(item.key),
    );
    for (const { item } of fresh) reactionKeys.set(item.key, conversationId);
    const newest = fresh.at(-1);
    if (!newest) return;
    show(requestId, delta.conversation, 'reaction', null, {
      id: newest.r.messageId,
      seq: newest.r.seq,
      rev: delta.conversation.lastSeq,
      mentionUnseen: false,
      item: newest.item,
    });
  });
}

/** Перечитывает показанное: прочтение, удаление, правка, доступ. Идёт мимо очереди. */
function recheck(requestId: number, conversationId: number): void {
  const mine = epoch;
  const shown = toastByRequest.get(requestId);
  const known = shown?.conversationId === conversationId ? shown.entries : [];
  const rev = Math.min(Number.MAX_SAFE_INTEGER, ...known.map((e) => e.rev - 1));
  const run = syncChat(conversationId, Math.max(0, rev))
    .then((delta) => {
      if (mine !== epoch) return;
      if (delta) reconcile(requestId, delta);
      else dismissChatToast(requestId);
    })
    .catch(() => {})
    .finally(() => {
      if (checks.get(conversationId) === run) checks.delete(conversationId);
    });
  checks.set(conversationId, run);
}

function recheckAll(): void {
  for (const [requestId, { conversationId }] of [...toastByRequest]) {
    if (conversationId !== null) recheck(requestId, conversationId);
  }
}

export function handleRequestChatEvent(ev: WsEvent): void {
  if (!authStore.user) return;
  switch (ev.type) {
    case 'request_chat_changed':
      lastActor.set(ev.conversationId, ev.actorUserId);
      onChanged(ev.requestId, ev.conversationId, ev.rev, ev.actorUserId);
      break;
    case 'request_chat_state':
      if (ev.scope === 'reaction') onReaction(ev.requestId, ev.conversationId);
      // Чьё прочтение, событие не говорит: курсор сверяет recheck. Без тоста сверять нечего.
      else if (
        ev.scope === 'read' &&
        (toastByRequest.has(ev.requestId) || queues.has(ev.conversationId))
      )
        recheck(ev.requestId, ev.conversationId);
      break;
    case 'request_removed':
      dismissChatToast(ev.requestId);
      break;
    case 'access_changed':
      recheckAll();
      break;
  }
}

export function startChatRealtime(): () => void {
  const stopUnread = startUnreadRealtime();
  const refreshPrefs = (): void => {
    prefsLoad = loadPrefs();
  };
  refreshPrefs();
  const off = onWsEvent((ev) => {
    handleChatMessageEvent(ev);
    handleRequestChatEvent(ev);
  });
  // Ресинк тихий: новых тостов не даёт, только сверяет показанные.
  const offResync = onWsResync(() => {
    refreshPrefs();
    recheckAll();
  });
  const offPrefs = onPrefsSignal(refreshPrefs);
  // Чат открыли, или окно с ним стало активным: тост заявки больше не нужен (R3-5).
  const stopOpen = $effect.root(() => {
    $effect(() => {
      const { conversationId } = chatRead;
      if (conversationId === null || !chatVisible(conversationId)) return;
      for (const [requestId, shown] of [...toastByRequest]) {
        if (shown.conversationId === conversationId) untrack(() => dismissChatToast(requestId));
      }
    });
  });
  const disarm = armPermissionPrompt();
  return () => {
    disarm();
    stopOpen();
    offPrefs();
    offResync();
    off();
    stopUnread();
  };
}
