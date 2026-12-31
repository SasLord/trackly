// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Уведомитель чата (Phase 51, D-05/D-06/D-10/D-12/D-13/D-17/D-18/D-25/D-31): превращает кадры
// сервера и дельты im_sync в стопку карточек, звук и счётчик бесед. Решения «показывать ли» и
// «каким каналом» принимает политика decideNotify; здесь — курсоры, дельты, снятие и догонка.
//
// Таймеров автоскрытия в store нет: они живут в компоненте карточек и в окне уведомления
// (скрытая страница троттлится). Тексты сообщений не логируются, ошибки запросов тихие:
// повтор придёт со следующим кадром или ресинком.
import { untrack } from 'svelte';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { getChatHost } from '../host';
import { isEveryone } from '../policies/kinds';
import {
  clip,
  foldBurst,
  stackView,
  summarize,
  type AvatarAction,
  type NotifyItem,
  type NotifyKind,
  type RequestRef,
  type SummaryEvent,
} from '../policies/notifyCards';
import {
  decideNotify,
  type NotifyAttention,
  type NotifyChannel,
  type NotifyDecision,
  type NotifyEvent,
  type NotifyPrefs,
  type NotifySound,
} from '../policies/notifyPolicy';
import { previewText } from '../policies/preview';
import type { ImConversation, ImFrame, ImMessage } from '../types';
import { chatConversations, loadConversations, unreadTotal } from './conversations.svelte';
import { findConversation } from './openContext.svelte';
import {
  startChatRealtime,
  stopChatRealtime,
  subscribeFrames,
  subscribeResync,
} from './realtime.svelte';

/** Потолок числа курсоров в одном im_sync при догонке (T-51-15-02). */
export const SYNC_CURSOR_CAP = 50;

/** Карточка о своём фото одна: новая заменяет прежнюю (D-21). */
export const AVATAR_NOTICE_KEY = 'avatar';

export interface NotifierView {
  visible: NotifyItem[];
  moreCount: number;
  moreLabel: string;
  mode: NotifyPrefs['mode'];
  where: 'toast' | 'popup';
  kind: NotifyPrefs['kind'];
}

export interface NotifierSinks {
  onStack(view: NotifierView): void;
  onSystem(item: NotifyItem): void;
  onSound(kind: 'normal' | 'call'): void;
  onBadge(count: number): void;
}

export interface NotifierDeps {
  getPrefs(): NotifyPrefs;
  windowFocused(): boolean;
  sinks: NotifierSinks;
  now(): number;
  /** Своё имя: инициалы на карточке о своём фото. */
  userName?(): string | null;
}

interface Cursor {
  rev: number;
  lastSeq: number;
  /** Беседа появилась после базовой загрузки: новое — всё после курсора прочтения + «добавили». */
  fresh: boolean;
}

interface CardMeta {
  convId: number;
  seq: number;
  /** Серверный курсор прочтения беседы в момент показа: снимает карточку только его рост. */
  readBase: number;
  ids: Set<number>;
  reaction: boolean;
  /** Событие заявки: снимается своим курсором, не `seq`. */
  auditId?: number;
}

/** Что пришло в заявках за время обрыва: уже без заглушённых и выключенных поводов. */
export interface RequestSummary {
  requests: readonly RequestRef[];
}

/**
 * Часть заявок в догонке (Link; Trackly её не ставит). `begin` - источник удерживает свои сигналы;
 * `collect` - null при сбое или по истечении срока, сам не бросает; `commit` - сводка с этой частью
 * решена; `end` - всегда: удержанные сигналы отпущены.
 */
export interface RequestCatchUp {
  begin(): void;
  collect(): Promise<RequestSummary | null>;
  commit(s: RequestSummary): void;
  end(): void;
}

/** Событие догонки для сводки: seq/id нужны, чтобы пересчитать её по прочтению и удалению. */
interface CatchEvent extends SummaryEvent {
  seq: number;
  id: number;
}

const notifyState = $state({ items: [] as NotifyItem[] });

let deps: NotifierDeps | null = null;
let started = 0;
let offs: Array<() => void> = [];
let epoch = 0;
let baseLoaded = false;
let catchingUp = false;
/** Идущая догонка и флаг «ресинк пришёл во время неё» (U-WR-01): догонки не перекрываются. */
let catchRun: Promise<void> | null = null;
let catchAgain = false;
let lastBadge = -1;
const cursors = new Map<number, Cursor>();
const meta = new Map<string, CardMeta>();
/** Показанные сводки: ключ карточки -> события, из которых она посчитана (D-17, UI-SPEC §4.3). */
const summaries = new Map<string, { events: CatchEvent[]; requests: readonly RequestRef[] }>();
/** Ключ реакции messageId:reactorUserId:emoji -> беседа. */
const reactionKeys = new Map<string, number>();
/** Номер последнего запроса im_reactions_unread по беседе и по всем сразу (U-WR-02). */
let reactionsReq = 0;
const reactionsStarted = new Map<number | 'all', number>();
const inflight = new Set<number>();
const dirty = new Set<number>();
const pendingFrames = new Set<number>();
let seqCounter = 0;
let catchEvents: CatchEvent[] = [];
let catchSound: NotifySound = 'none';
let requestPart: RequestCatchUp | null = null;

export function setRequestCatchUp(part: RequestCatchUp | null): void {
  requestPart = part;
}

function resetState(): void {
  epoch += 1;
  baseLoaded = false;
  catchingUp = false;
  catchAgain = false;
  lastBadge = -1;
  cursors.clear();
  meta.clear();
  summaries.clear();
  reactionKeys.clear();
  reactionsStarted.clear();
  inflight.clear();
  dirty.clear();
  pendingFrames.clear();
  catchEvents = [];
  catchSound = 'none';
  notifyState.items = [];
  publish();
}

registerUserScopedReset(resetState);

/** Текущая стопка карточек (копия). */
export function getNotifyStack(): NotifyItem[] {
  return notifyState.items.slice();
}

function publish(): void {
  if (!deps) return;
  const prefs = deps.getPrefs();
  const sv = stackView(notifyState.items);
  deps.sinks.onStack({
    visible: sv.visible,
    moreCount: sv.moreCount,
    moreLabel: sv.moreLabel,
    mode: prefs.mode,
    where: deps.windowFocused() ? 'toast' : 'popup',
    kind: prefs.kind,
  });
}

function setItems(items: NotifyItem[]): void {
  notifyState.items = items;
  publish();
}

/** Снять карточку по ключу (действие окна и тоста). */
export function dismissNotify(key: string): void {
  if (!meta.has(key) && !notifyState.items.some((i) => i.key === key)) return;
  meta.delete(key);
  summaries.delete(key);
  setItems(notifyState.items.filter((i) => i.key !== key));
}

/** Снять карточки беседы; реакции остаются (их снимает просмотр реакций на сервере). */
export function removeNotifyForConversation(convId: number, withReactions = false): void {
  const gone = new Set<string>();
  for (const [key, m] of meta) {
    if (m.convId === convId && (withReactions || !m.reaction)) gone.add(key);
  }
  const sumChanged = recountSummaries((e) => e.convId === convId);
  if (gone.size === 0) {
    if (sumChanged) publish();
    return;
  }
  for (const k of gone) meta.delete(k);
  setItems(notifyState.items.filter((i) => !gone.has(i.key)));
}

/** Заявку прочитали или она стала недоступна: в сводке после обрыва её больше нет. */
export function dropFromSummaries(requestId: number): void {
  if (
    recountSummaries(
      () => false,
      (r) => r.id === requestId,
    )
  )
    publish();
}

/** Поля `summary` карточки по итогу `summarize`. */
function summaryOf(s: ReturnType<typeof summarize>, target: ImConversation | undefined) {
  return { ...s, targetTitle: convTitle(target) };
}

/**
 * Пересчёт сводок без событий и заявок, для которых `drop` истинно (прочитано, открыто, удалено);
 * пустая сводка снимается (UI-SPEC §4.3). Меняет стопку на месте; true — было изменение.
 */
function recountSummaries(
  drop: (e: CatchEvent) => boolean,
  dropRequest: (r: RequestRef) => boolean = () => false,
): boolean {
  let changed = false;
  for (const [key, was] of [...summaries]) {
    const events = was.events.filter((e) => !drop(e));
    const requests = was.requests.filter((r) => !dropRequest(r));
    if (events.length === was.events.length && requests.length === was.requests.length) continue;
    changed = true;
    const s = summarize(events, requests);
    if (s.messages === 0 && !s.requests) {
      summaries.delete(key);
      notifyState.items = notifyState.items.filter((i) => i.key !== key);
      continue;
    }
    summaries.set(key, { events, requests });
    const target = s.targetConvId === null ? undefined : convOf(s.targetConvId);
    notifyState.items = notifyState.items.map((i) =>
      i.key === key
        ? {
            ...i,
            convId: s.targetConvId ?? 0,
            convKind: target?.kind === 'dialog' ? 'dm' : 'room',
            convTitle: convTitle(target),
            count: s.messages,
            summary: summaryOf(s, target),
          }
        : i,
    );
  }
  return changed;
}

/** Серверный курсор прочтения беседы: максимум из списка и из ответа im_sync. */
function readSeqOf(id: number, fromSync?: ImConversation): number {
  return Math.max(convOf(id)?.lastReadSeq ?? 0, fromSync?.lastReadSeq ?? 0);
}

function convOf(id: number): ImConversation | undefined {
  return findConversation(id);
}

function convTitle(c: ImConversation | undefined): string {
  if (!c) return '';
  if (c.kind === 'dialog') return c.peerFullName ?? '';
  return c.title ?? c.memberNames.join(', ');
}

function isMessage(m: unknown): m is ImMessage {
  return (
    !!m &&
    typeof m === 'object' &&
    typeof (m as ImMessage).id === 'number' &&
    typeof (m as ImMessage).seq === 'number' &&
    typeof (m as ImMessage).rev === 'number'
  );
}

function myId(): number | null {
  try {
    return getChatHost().userId();
  } catch {
    return null;
  }
}

function itemKind(event: NotifyEvent, attention: NotifyAttention): NotifyKind {
  if (event === 'added') return 'added';
  if (event === 'edit_mention') return 'edit_mention';
  if (event === 'reaction') return 'reaction';
  if (attention === 'reply') return 'reply';
  if (attention === 'mention' || attention === 'all') return 'mention';
  return 'message';
}

function messageItem(event: NotifyEvent, c: ImConversation | undefined, m: ImMessage): NotifyItem {
  const att = m.attachments?.[0];
  const kind = itemKind(event, m.attention ?? null);
  return {
    key: `m:${m.id}`,
    kind,
    convId: m.conversationId,
    convKind: c?.kind === 'dialog' ? 'dm' : 'room',
    convEveryone: !!c && isEveryone(c.kind),
    convTitle: convTitle(c),
    authorName: m.authorFullName ?? 'Участник',
    authorUserId: m.authorUserId,
    text: clip(previewText(m.bodyJson, m.bodyText ?? '')),
    attachmentName: att?.name,
    isImage: att ? att.mime.startsWith('image/') : undefined,
    addedBy: kind === 'added' ? (m.authorFullName ?? undefined) : undefined,
    count: 1,
    createdAt: deps?.now() ?? 0,
  };
}

function route(item: NotifyItem, channel: NotifyChannel): void {
  if (!deps) return;
  if (channel === 'system') {
    deps.sinks.onSystem(item);
    return;
  }
  if (channel === 'none') return;
  const folded = foldBurst(notifyState.items, item);
  const last = folded[folded.length - 1];
  const wasFold = last.key !== item.key;
  // Карточка, которую заменила новая (прежний статус заявки), уходит вместе со своим учётом.
  const kept = new Set(folded.map((i) => i.key));
  for (const { key } of notifyState.items) if (!kept.has(key)) meta.delete(key);
  const prev = meta.get(last.key);
  const add = meta.get(item.key);
  if (wasFold && prev && add) {
    prev.seq = Math.max(prev.seq, add.seq);
    for (const id of add.ids) prev.ids.add(id);
    prev.auditId = add.auditId ?? prev.auditId;
    meta.delete(item.key);
  }
  setItems(folded);
}

function wantSound(sound: NotifySound): void {
  if (!deps || sound === 'none') return;
  if (catchingUp) {
    if (sound === 'call' || catchSound === 'none') catchSound = sound;
    return;
  }
  deps.sinks.onSound(sound);
}

interface RaiseArgs {
  event: NotifyEvent;
  attention: NotifyAttention;
  conv: ImConversation | undefined;
  convId: number;
  item: NotifyItem;
  seq: number;
  id: number;
  reaction: boolean;
}

function raise(a: RaiseArgs): void {
  if (!deps) return;
  const prefs = deps.getPrefs();
  const focused = deps.windowFocused();
  const d: NotifyDecision = decideNotify({
    scope: 'chat',
    event: a.event,
    attention: a.attention,
    isOwn: false,
    convMuted: a.conv?.muted === true,
    convOpenAndFocused: chatConversations.openId === a.convId && focused,
    windowFocused: focused,
    catchingUp,
    prefs,
  });
  const item: NotifyItem = d.demoted ? { ...a.item, kind: 'message' } : a.item;
  if (d.summarize) {
    catchEvents.push({ convId: a.convId, muted: false, kind: item.kind, seq: a.seq, id: a.id });
    return;
  }
  present(item, d, {
    convId: a.convId,
    seq: a.seq,
    readBase: readSeqOf(a.convId),
    ids: new Set([a.id]),
    reaction: a.reaction,
  });
}

function present(item: NotifyItem, d: NotifyDecision, card: CardMeta): void {
  if (!d.show) return;
  if (d.channel !== 'system') meta.set(item.key, card);
  route(item, d.channel);
  wantSound(d.sound);
}

export interface RaiseInput {
  event: NotifyEvent;
  attention: NotifyAttention;
  muted: boolean;
  /** Место, о котором говорит карточка, на экране; активно ли окно, уведомитель знает сам. */
  open: boolean;
  /** Сообщение карточки и курсор прочтения при показе: снимает карточку только его рост. */
  message?: { id: number; readBase: number };
  /** Пришло за время обрыва: обычное идёт в сводку (`summarize`), карточку дают упоминание и ответ. */
  catchingUp?: boolean;
}

/** Решение о поводе заявки; null - уведомитель не запущен. */
export function decideRequest(input: Omit<RaiseInput, 'message'>): NotifyDecision | null {
  if (!deps) return null;
  return decideNotify({
    scope: 'request',
    event: input.event,
    attention: input.attention,
    isOwn: false,
    convMuted: input.muted,
    convOpenAndFocused: input.open && deps.windowFocused(),
    windowFocused: deps.windowFocused(),
    catchingUp: input.catchingUp === true,
    prefs: deps.getPrefs(),
  });
}

/**
 * Повод заявки (Фаза 57, D-17): решает та же политика, стопка общая с чатом. Беседы заявки в списке
 * нет, поэтому карточка несёт `request`, а `convId` у неё 0: снятие по беседам её не касается.
 */
export function raiseItem(item: NotifyItem, input: RaiseInput): void {
  const d = decideRequest(input);
  if (!deps || !d || !item.request) return;
  present(
    {
      ...item,
      kind: d.demoted ? 'message' : item.kind,
      convId: 0,
      text: clip(item.text),
      createdAt: deps.now(),
    },
    d,
    {
      convId: 0,
      seq: item.request.seq ?? 0,
      readBase: input.message?.readBase ?? 0,
      ids: new Set(input.message ? [input.message.id] : []),
      reaction: item.kind === 'reaction',
      auditId: item.request.auditId,
    },
  );
}

/**
 * Снимает карточки заявки: все либо прочитанные до `seq` (сообщения) и до `auditId` (события).
 * Реакции прочтением не снимаются.
 */
export function removeNotifyForRequest(
  requestId: number,
  read?: { seq?: number; auditId?: number },
): void {
  const isRead = (i: NotifyItem): boolean => {
    if (!read) return true;
    const m = meta.get(i.key);
    if (!m || m.reaction) return false;
    if (m.auditId !== undefined) return m.auditId <= (read.auditId ?? 0);
    const upTo = read.seq ?? 0;
    return m.seq > 0 && m.seq <= upTo && upTo > m.readBase;
  };
  const gone = new Set(
    notifyState.items.filter((i) => i.request?.id === requestId && isRead(i)).map((i) => i.key),
  );
  if (gone.size === 0) return;
  for (const k of gone) meta.delete(k);
  setItems(notifyState.items.filter((i) => !gone.has(i.key)));
}

/**
 * Администратор изменил или удалил фото вошедшего (D-20). В `meta` карточки нет, поэтому
 * прочтение бесед её не снимает. При выключенных уведомлениях не показывается вовсе.
 */
export function raiseAvatarNotice(action: AvatarAction): void {
  if (!deps) return;
  const prefs = deps.getPrefs();
  if (!prefs.enabled) return;
  const system = !deps.windowFocused() && prefs.kind === 'system';
  const item: NotifyItem = {
    key: AVATAR_NOTICE_KEY,
    kind: 'avatar',
    convId: 0,
    convKind: 'dm',
    convTitle: '',
    authorName: deps.userName?.() ?? '',
    authorUserId: myId(),
    avatarAction: action,
    text: '',
    count: 1,
    createdAt: deps.now(),
  };
  notifyState.items = notifyState.items.filter((i) => i.key !== AVATAR_NOTICE_KEY);
  // Системное уведомление ОС гасит сама, а показ один: карточка остаётся и в стопке (UI-SPEC §8.3).
  if (system) route(item, 'system');
  route(item, 'toast');
  wantSound(prefs.sound ? 'normal' : 'none');
}

function findCardByMessage(id: number): string | null {
  for (const [key, m] of meta) if (m.ids.has(id) && !m.reaction) return key;
  return null;
}

/** Сообщение удалено или уже не повод; id сообщений у бесед и заявок общие. */
export function removeMessageCard(id: number): void {
  // Удалённое сообщение выпадает и из сводки догонки (D-13).
  if (recountSummaries((e) => e.id === id)) publish();
  const key = findCardByMessage(id);
  if (!key) return;
  const m = meta.get(key);
  if (!m) return;
  m.ids.delete(id);
  if (m.ids.size === 0) {
    dismissNotify(key);
    return;
  }
  setItems(
    notifyState.items.map((i) => (i.key === key ? { ...i, count: Math.max(1, i.count - 1) } : i)),
  );
}

export function updateCardText(id: number, text: string): void {
  const key = findCardByMessage(id);
  if (!key) return;
  setItems(notifyState.items.map((i) => (i.key === key ? { ...i, text: clip(text) } : i)));
}

/** Удалено или стёрто навсегда (purged, Фаза 52): карточка снимается, нового уведомления нет. */
function isGone(m: ImMessage): boolean {
  return m.deleted === true || m.purged === true;
}

function handleEntry(entry: unknown): void {
  const e = entry as { conversation?: ImConversation; messages?: unknown } | null;
  const conv = e?.conversation;
  if (!conv || typeof conv.id !== 'number') return;
  const cur = cursors.get(conv.id);
  if (!cur) return;
  const msgs = (Array.isArray(e?.messages) ? e.messages : []).filter(isMessage);
  const known = convOf(conv.id) ?? conv;
  const me = myId();
  let maxRev = cur.rev;
  let maxSeq = cur.lastSeq;
  if (cur.fresh) {
    // Беседа впервые видна уведомителю (новый диалог, меня добавили в комнату): новым считается
    // всё чужое после серверного курсора прочтения. История до входа уже прочитана сервером
    // (курсор ставится на строку «добавили»), сама строка «добавили» — повод всегда (U-CR-01).
    const readTo = readSeqOf(conv.id, conv);
    for (const m of [...msgs].sort((x, y) => x.seq - y.seq)) {
      maxRev = Math.max(maxRev, m.rev);
      maxSeq = Math.max(maxSeq, m.seq);
      if (isGone(m) || m.isOwn || (me !== null && m.authorUserId === me)) continue;
      const added = m.attention === 'added';
      if (!added && m.seq <= readTo) continue;
      const event: NotifyEvent = added ? 'added' : 'message';
      raise({
        event,
        attention: m.attention ?? null,
        conv: known,
        convId: conv.id,
        item: messageItem(event, known, m),
        seq: m.seq,
        id: m.id,
        reaction: false,
      });
    }
    cur.rev = Math.max(maxRev, conv.lastRev ?? 0);
    cur.lastSeq = Math.max(maxSeq, conv.lastSeq ?? 0);
    cur.fresh = false;
    return;
  }
  const baseRev = cur.rev;
  const baseSeq = cur.lastSeq;
  // Прочитанное в другом месте (браузер, RDS, другой ПК) — не повод: ни карточки, ни сводки
  // после сна (D-12/D-17/D-18, U-CR-04). Строка «добавили» сама стоит на курсоре прочтения.
  const readTo = readSeqOf(conv.id, conv);
  for (const m of [...msgs].sort((x, y) => x.seq - y.seq)) {
    maxRev = Math.max(maxRev, m.rev);
    maxSeq = Math.max(maxSeq, m.seq);
    if (m.rev <= baseRev) continue;
    if (m.isOwn || (me !== null && m.authorUserId === me)) continue;
    if (m.seq > baseSeq) {
      if (isGone(m)) continue;
      const attention = m.attention ?? null;
      if (attention !== 'added' && m.seq <= readTo) continue;
      const event: NotifyEvent = attention === 'added' ? 'added' : 'message';
      raise({
        event,
        attention,
        conv: known,
        convId: conv.id,
        item: messageItem(event, known, m),
        seq: m.seq,
        id: m.id,
        reaction: false,
      });
      continue;
    }
    if (isGone(m)) {
      removeMessageCard(m.id);
      continue;
    }
    const mentionEdit =
      (m.attention === 'mention' || m.attention === 'all') &&
      typeof m.attentionRev === 'number' &&
      m.attentionRev > baseRev;
    if (mentionEdit) {
      removeMessageCard(m.id);
      raise({
        event: 'edit_mention',
        attention: m.attention ?? null,
        conv: known,
        convId: conv.id,
        item: messageItem('edit_mention', known, m),
        seq: m.seq,
        id: m.id,
        reaction: false,
      });
    } else {
      updateCardText(m.id, previewText(m.bodyJson, m.bodyText ?? ''));
    }
  }
  cur.rev = maxRev;
  cur.lastSeq = maxSeq;
}

async function syncConvs(ids: number[]): Promise<void> {
  const mine = epoch;
  const res = await getChatHost().call('im_sync', {
    cursors: ids.map((id) => ({ conversationId: id, rev: cursors.get(id)?.rev ?? 0 })),
    conversationIds: ids,
  });
  if (mine !== epoch) return;
  const list = (res as { conversations?: unknown } | null)?.conversations;
  if (!Array.isArray(list)) return;
  for (const entry of list) handleEntry(entry);
  // Курсор прочтения мог уйти вперёд, пока шёл запрос: список после этого может не меняться.
  sweep();
}

async function syncOne(id: number): Promise<void> {
  if (inflight.has(id)) {
    dirty.add(id);
    return;
  }
  inflight.add(id);
  const mine = epoch;
  try {
    do {
      dirty.delete(id);
      await syncConvs([id]);
      if (mine !== epoch) return;
    } while (dirty.has(id));
  } catch {
    // Тихо: повтор по следующему кадру или ресинку.
  } finally {
    inflight.delete(id);
  }
}

function onFrame(frame: ImFrame): void {
  // О заявках уведомляет свой источник (Link: @trackly/requests/notify/source, Trackly:
  // chatNotifications): здесь реакция дала бы вторую карточку.
  if (frame.origin === 'request') return;
  if (!baseLoaded) return;
  if (frame.type === 'im_changed') {
    const id = frame.conversationId;
    if (!cursors.has(id)) return;
    if (catchingUp) {
      pendingFrames.add(id);
      return;
    }
    if (chatConversations.openId === id && deps?.windowFocused()) return;
    void syncOne(id);
    return;
  }
  if (frame.type !== 'im_state_changed') return;
  if (frame.scope === 'reaction' && frame.conversationId !== null) {
    void loadReactions(frame.conversationId, false);
  }
}

/** Ответ запроса `req` по беседе `cid` устарел: после него ушёл запрос, покрывающий беседу. */
function reactionsStale(req: number, cid: number): boolean {
  return Math.max(reactionsStarted.get(cid) ?? 0, reactionsStarted.get('all') ?? 0) > req;
}

async function loadReactions(convId: number | null, silent: boolean): Promise<void> {
  const mine = epoch;
  const req = ++reactionsReq;
  reactionsStarted.set(convId ?? 'all', req);
  try {
    const res = await getChatHost().call(
      'im_reactions_unread',
      convId === null ? {} : { conversationId: convId },
    );
    if (mine !== epoch) return;
    const items = (res as { items?: unknown } | null)?.items;
    if (!Array.isArray(items)) return;
    const me = myId();
    const seen = new Set<string>();
    for (const r of items as Array<{
      messageId: number;
      conversationId: number;
      seq: number;
      reactorUserId: number;
      reactorFullName: string;
      emoji: string;
      messagePreview: string;
    }>) {
      if (typeof r?.messageId !== 'number') continue;
      const key = `${r.messageId}:${r.reactorUserId}:${r.emoji}`;
      seen.add(key);
      // Устаревший снимок не добавляет то, что более свежий ответ уже снял.
      if (reactionsStale(req, r.conversationId)) continue;
      if (reactionKeys.has(key)) continue;
      reactionKeys.set(key, r.conversationId);
      if (silent || (me !== null && r.reactorUserId === me)) continue;
      const c = convOf(r.conversationId);
      raise({
        event: 'reaction',
        attention: null,
        conv: c,
        convId: r.conversationId,
        item: {
          key: `r:${key}`,
          kind: 'reaction',
          convId: r.conversationId,
          convKind: c?.kind === 'dialog' ? 'dm' : 'room',
          convEveryone: !!c && isEveryone(c.kind),
          convTitle: convTitle(c),
          authorName: r.reactorFullName,
          authorUserId: r.reactorUserId,
          text: clip(r.messagePreview ?? ''),
          emoji: r.emoji,
          count: 1,
          createdAt: deps?.now() ?? 0,
        },
        seq: r.seq,
        id: r.messageId,
        reaction: true,
      });
    }
    for (const [key, cid] of [...reactionKeys]) {
      if (seen.has(key)) continue;
      if (convId !== null && cid !== convId) continue;
      // Устаревший снимок не снимает то, что добавил более свежий ответ (иначе следующий кадр
      // показал бы ту же реакцию второй раз).
      if (reactionsStale(req, cid)) continue;
      reactionKeys.delete(key);
      dismissNotify(`r:${key}`);
    }
  } catch {
    // Тихо.
  }
}

function emitSummary(requests: readonly RequestRef[]): void {
  if (!deps) return;
  const s = summarize(catchEvents, requests);
  if (s.messages === 0 && !s.requests) return;
  const target = s.targetConvId === null ? undefined : convOf(s.targetConvId);
  const item: NotifyItem = {
    key: `s:${++seqCounter}`,
    kind: 'summary',
    convId: s.targetConvId ?? 0,
    convKind: target?.kind === 'dialog' ? 'dm' : 'room',
    convTitle: convTitle(target),
    authorName: '',
    text: '',
    count: s.messages,
    createdAt: deps.now(),
    summary: summaryOf(s, target),
  };
  const focused = deps.windowFocused();
  const prefs = deps.getPrefs();
  const channel: NotifyChannel = focused ? 'toast' : prefs.kind === 'system' ? 'system' : 'popup';
  // Системное уведомление в стопку не попадает: пересчитывать нечего (U-IN-02).
  if (channel !== 'system') summaries.set(item.key, { events: catchEvents.slice(), requests });
  route(item, channel);
  if (prefs.sound && catchSound !== 'call') catchSound = 'normal';
}

/**
 * Ресинк (переподключение, сон): одна догонка за раз. Ресинк во время идущей догонки не
 * запускает вторую параллельно, а повторяет её после завершения — иначе finally первой снял бы
 * catchingUp и catchEvents у второй, и её сообщения пошли бы шквалом карточек мимо сводки.
 */
function requestCatchUp(): Promise<void> {
  if (catchRun) {
    catchAgain = true;
    return catchRun;
  }
  const run = (async () => {
    try {
      do {
        catchAgain = false;
        await catchUp();
      } while (catchAgain && deps);
    } finally {
      catchRun = null;
    }
  })();
  catchRun = run;
  return run;
}

async function catchUp(): Promise<void> {
  if (!deps) return;
  const mine = epoch;
  // Первое соединение - не обрыв: сравнивать не с чем, как и у бесед.
  const part = baseLoaded ? requestPart : null;
  catchEvents = [];
  catchSound = 'none';
  catchingUp = true; // [N-CATCH]
  try {
    part?.begin();
    const collected = part?.collect() ?? null;
    await loadConversations();
    if (mine !== epoch || !baseLoaded) return;
    const ids: number[] = [];
    for (const c of chatConversations.list) {
      const cur = cursors.get(c.id);
      if (!cur) {
        cursors.set(c.id, { rev: 0, lastSeq: 0, fresh: true });
        ids.push(c.id);
      } else if ((c.lastRev ?? 0) > cur.rev) ids.push(c.id);
    }
    for (let i = 0; i < ids.length; i += SYNC_CURSOR_CAP) {
      try {
        await syncConvs(ids.slice(i, i + SYNC_CURSOR_CAP));
      } catch {
        // Тихо: оставшееся придёт следующим кадром.
      }
      if (mine !== epoch) return;
    }
    await loadReactions(null, true);
    if (mine !== epoch) return;
    // Список бесед не пришёл: сводки нет, заявки войдут в следующую.
    const extra = collected && !chatConversations.error ? await collected : null;
    if (mine !== epoch) return;
    emitSummary(extra?.requests ?? []);
    if (extra) part?.commit(extra);
    sweep();
  } catch {
    // Тихо.
  } finally {
    catchingUp = false;
    const sound = catchSound;
    catchSound = 'none';
    catchEvents = [];
    part?.end();
    if (mine === epoch) {
      if (sound !== 'none') deps?.sinks.onSound(sound);
      const again = [...pendingFrames];
      pendingFrames.clear();
      for (const id of again) void syncOne(id);
    }
  }
}

function baseline(): void {
  cursors.clear();
  for (const c of chatConversations.list) {
    cursors.set(c.id, { rev: c.lastRev ?? 0, lastSeq: c.lastSeq, fresh: false });
  }
  baseLoaded = true;
  void loadReactions(null, true);
}

/** Реакция на изменение списка бесед: курсоры, снятие карточек, счётчик. */
function onListChanged(): void {
  if (!deps) return;
  if (!chatConversations.loaded) return;
  if (!baseLoaded) {
    baseline();
  } else if (!catchingUp) {
    const fresh: number[] = [];
    for (const c of chatConversations.list) {
      const cur = cursors.get(c.id);
      if (!cur) {
        cursors.set(c.id, { rev: 0, lastSeq: 0, fresh: true });
        fresh.push(c.id);
      } else if (chatConversations.openId === c.id && deps.windowFocused() && !inflight.has(c.id)) {
        // Открытую беседу ведёт лента: курсор уведомителя идёт за списком, иначе при закрытии
        // прочитанное показалось бы заново.
        cur.rev = Math.max(cur.rev, c.lastRev ?? 0);
        cur.lastSeq = Math.max(cur.lastSeq, c.lastSeq);
      }
    }
    for (const id of fresh) void syncOne(id);
  }
  sweep();
  const total = unreadTotal();
  if (total !== lastBadge) {
    lastBadge = total;
    deps.sinks.onBadge(total);
  }
}

/** Снятие по серверному курсору прочтения и по открытой беседе в фокусе (D-12, D-18). */
function sweep(): void {
  if (!deps) return;
  const focused = deps.windowFocused();
  const openId = chatConversations.openId;
  const gone = new Set<string>();
  for (const [key, m] of meta) {
    if (m.reaction) continue;
    const c = convOf(m.convId);
    if (c && m.seq <= c.lastReadSeq && c.lastReadSeq > m.readBase) gone.add(key);
    else if (focused && openId !== null && m.convId === openId) gone.add(key);
  }
  const sumChanged = recountSummaries((e) => {
    const c = convOf(e.convId);
    if (!c) return true;
    return e.seq <= c.lastReadSeq || (focused && openId !== null && e.convId === openId);
  });
  if (gone.size === 0) {
    if (sumChanged) publish();
    return;
  }
  for (const k of gone) meta.delete(k);
  setItems(notifyState.items.filter((i) => !gone.has(i.key)));
}

/** Запускает уведомитель (refcount, повтор идемпотентен); возвращает остановку. */
export function startNotifier(d: NotifierDeps): () => void {
  started += 1;
  if (started === 1) {
    deps = d;
    startChatRealtime();
    const stopRoot = $effect.root(() => {
      $effect(() => {
        // Зависимости эффекта: список, загрузка и открытая беседа; остальное без подписки.
        void chatConversations.list;
        void chatConversations.loaded;
        void chatConversations.openId;
        untrack(onListChanged);
      });
    });
    offs = [
      subscribeFrames(onFrame),
      subscribeResync(() => {
        void requestCatchUp();
      }),
      stopRoot,
      stopChatRealtime,
    ];
  }
  let stopped = false;
  return () => {
    if (stopped) return;
    stopped = true;
    started -= 1;
    if (started > 0) return;
    for (const off of offs) off();
    offs = [];
    deps = null;
    resetState();
  };
}
