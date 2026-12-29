// Лента беседы: плоский список элементов (UI-SPEC §7.1-§7.5, D-06). Чистый TS: только данные,
// тексты не рендерятся; Node-гейт исполняет файл настоящим кодом. Время локальное.
import type { ImMessage } from '../types';
import { dayKey, sameDay, sameGroup } from './dates';
import { isRequest } from './kinds';
import { isUnreadEvent } from './threadEvents';
import type { ThreadEvent } from './threadModels';

export interface FeedDay {
  type: 'day';
  key: string;
  dayKey: string;
  tsSec: number;
}
export interface FeedNew {
  type: 'new';
  key: 'new';
}
export interface FeedGroup {
  type: 'group';
  key: string;
  firstId: number;
  lastId: number;
  authorUserId: number | null;
  authorFullName: string | null;
  isOwn: boolean;
  /** Подпись автора над группой: у всех, включая свои и диалог (UI-SPEC §7.1). */
  showAuthor: boolean;
  messages: ImMessage[];
  /** Вторая половина группы, разрезанной разделителем «Новые сообщения». */
  continued: boolean;
  /** Заявка, из которой сообщения группы пришли при объединении: «из заявки №N» (D-29). */
  movedFromRequestId: number | null;
}
export interface FeedSystem {
  type: 'system';
  key: string;
  message: ImMessage;
}
/** Событие ленты; вставляет mergeEvents (policies/threadEvents). */
export interface FeedEvent {
  type: 'event';
  key: string;
  event: ThreadEvent;
}
export type FeedItem = FeedDay | FeedNew | FeedGroup | FeedSystem | FeedEvent;

export interface FeedOpts {
  meId: number;
  nowSec: number;
  /** Вид беседы (policies/kinds). */
  kind: string;
}

/** Сообщения, которые входят в группы автора; остальные виды — системные строки. */
function isAuthored(m: ImMessage): boolean {
  return m.kind === 'text' || m.kind === 'deleted';
}

function isUnreadForeign(m: ImMessage, lastReadSeq: number): boolean {
  return m.seq > lastReadSeq && m.kind === 'text' && !m.isOwn;
}

function newGroup(m: ImMessage, continued: boolean): FeedGroup {
  return {
    type: 'group',
    key: `grp:${m.id}`,
    firstId: m.id,
    lastId: m.id,
    authorUserId: m.authorUserId,
    authorFullName: m.authorFullName ?? null,
    isOwn: m.isOwn,
    showAuthor: true,
    messages: [m],
    continued,
    movedFromRequestId: m.movedFromRequestId ?? null,
  };
}

/** Лента без разделителя «Новые сообщения». `messages` — по возрастанию seq. */
export function buildFeed(messages: ImMessage[], _opts: FeedOpts): FeedItem[] {
  const out: FeedItem[] = [];
  let cur: FeedGroup | null = null;
  let prev: ImMessage | null = null;
  for (const m of messages) {
    if (prev === null || !sameDay(prev.createdAtUtc, m.createdAtUtc)) {
      out.push({
        type: 'day',
        // Дата может повториться (часы сервера переводили назад): ключ — с id сообщения.
        key: `day:${dayKey(m.createdAtUtc)}:${m.id}`,
        dayKey: dayKey(m.createdAtUtc),
        tsSec: m.createdAtUtc,
      });
      cur = null;
    }
    if (!isAuthored(m)) {
      out.push({ type: 'system', key: `sys:${m.id}`, message: m });
      cur = null;
    } else if (
      cur !== null &&
      prev !== null &&
      cur.authorUserId === m.authorUserId &&
      cur.isOwn === m.isOwn &&
      cur.movedFromRequestId === (m.movedFromRequestId ?? null) &&
      sameGroup(prev.createdAtUtc, m.createdAtUtc)
    ) {
      cur.messages.push(m);
      cur.lastId = m.id;
    } else {
      cur = newGroup(m, false);
      out.push(cur);
    }
    prev = m;
  }
  return out;
}

/** seq первого непрочитанного чужого текстового сообщения или null («К непрочитанным»). */
export function firstUnreadSeq(items: FeedItem[], lastReadSeq: number): number | null {
  for (const it of items) {
    if (it.type !== 'group') continue;
    for (const m of it.messages) if (isUnreadForeign(m, lastReadSeq)) return m.seq;
  }
  return null;
}

/**
 * Вставляет разделитель перед первым непрочитанным; группу при необходимости режет надвое.
 * `readAuditId` - до какого события прочитано; null - события разделителя не дают.
 */
export function placeNewDivider(
  items: FeedItem[],
  lastReadSeq: number,
  readAuditId: number | null = null,
): FeedItem[] {
  const out: FeedItem[] = [];
  let done = false;
  for (const it of items) {
    if (!done && it.type === 'event' && readAuditId !== null) {
      done = isUnreadEvent(it.event, readAuditId);
      if (done) out.push({ type: 'new', key: 'new' });
    }
    if (done || it.type !== 'group') {
      out.push(it);
      continue;
    }
    const at = it.messages.findIndex((m) => isUnreadForeign(m, lastReadSeq));
    if (at < 0) {
      out.push(it);
      continue;
    }
    done = true;
    if (at === 0) {
      out.push({ type: 'new', key: 'new' }, it);
      continue;
    }
    const head = it.messages.slice(0, at);
    const tail = it.messages.slice(at);
    out.push({ ...it, messages: head, lastId: head[head.length - 1].id });
    out.push({ type: 'new', key: 'new' });
    out.push({
      ...it,
      key: `grp:${tail[0].id}`,
      firstId: tail[0].id,
      messages: tail,
      continued: true,
    });
  }
  return out;
}

/** Снимает разделитель и склеивает разрезанные им группы обратно. */
export function stripNewDivider(items: FeedItem[]): FeedItem[] {
  const out: FeedItem[] = [];
  for (const it of items) {
    if (it.type === 'new') continue;
    const last = out[out.length - 1];
    if (it.type === 'group' && it.continued && last && last.type === 'group') {
      out[out.length - 1] = {
        ...last,
        messages: [...last.messages, ...it.messages],
        lastId: it.lastId,
      };
      continue;
    }
    out.push(it);
  }
  return out;
}

/** Возврат во вкладку: прежний разделитель убирается, ставится заново по новому lastReadSeq. */
export function repositionNewDivider(items: FeedItem[], lastReadSeqAtReturn: number): FeedItem[] {
  return placeNewDivider(stripNewDivider(items), lastReadSeqAtReturn);
}

export interface TickConv {
  kind: string;
  peerLastReadSeq?: number | null;
}

/**
 * Статус своего сообщения: в диалоге и заявке `sent` (✓) или `read` (✓✓); в комнате и у чужих — null.
 * В заявке `peerLastReadSeq` — прочтение другой стороной; `readByOther` дополняет его выше этого
 * курсора (Phase 56, D-08).
 */
export function ownTick(msg: ImMessage, conv: TickConv): 'sent' | 'read' | null {
  const request = isRequest(conv.kind);
  if (!msg.isOwn || msg.kind !== 'text') return null;
  if (conv.kind !== 'dialog' && !request) return null;
  if (request && msg.readByOther === true) return 'read';
  return msg.seq <= (conv.peerLastReadSeq ?? 0) ? 'read' : 'sent';
}
