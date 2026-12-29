// Слияние событий с лентой сообщений (Фаза 56, D-05, D-06; UI-SPEC §2.1, §4). Чистый TS: только
// данные, Node-гейт check-thread-events исполняет файл настоящим кодом. Время локальное.
import type { ImMessage } from '../types';
import { dayKey } from './dates';
import type { FeedGroup, FeedItem } from './feed';
import type { ThreadEvent } from './threadModels';

export interface FeedWindow {
  /** Выше загруженного окна есть ещё сообщения. */
  hasOlder: boolean;
  /** Ниже загруженного окна есть ещё сообщения. */
  hasNewer: boolean;
}

/**
 * Попадает ли момент в загруженное окно. За его краями между событиями стояли бы ещё не
 * загруженные сообщения. Без сообщений окна нет: видно всё.
 */
export function inWindow(
  atUtc: number,
  firstAtUtc: number | null,
  lastAtUtc: number | null,
  win: FeedWindow,
): boolean {
  if (win.hasOlder && firstAtUtc !== null && atUtc < firstAtUtc) return false;
  if (win.hasNewer && lastAtUtc !== null && atUtc > lastAtUtc) return false;
  return true;
}

/** Чужое непрочитанное событие. Без auditId курсором не охвачено и непрочитанным не бывает. */
export function isUnreadEvent(e: ThreadEvent, readAuditId: number): boolean {
  return e.auditId !== null && e.auditId > readAuditId && !e.own;
}

/** auditId первого по ленте чужого непрочитанного события или null. */
export function firstUnreadAuditId(
  events: readonly ThreadEvent[],
  readAuditId: number,
): number | null {
  return events.find((e) => isUnreadEvent(e, readAuditId))?.auditId ?? null;
}

function messagesOf(it: FeedItem): ImMessage[] {
  if (it.type === 'group') return it.messages;
  return it.type === 'system' ? [it.message] : [];
}

/** Часть группы, разорванной событием: у каждой своя подпись автора. */
function part(g: FeedGroup, messages: ImMessage[]): FeedGroup {
  const firstId = messages[0].id;
  return {
    ...g,
    key: `grp:${firstId}`,
    firstId,
    lastId: messages[messages.length - 1].id,
    messages,
  };
}

/**
 * Вставляет события в готовую ленту (`buildFeed`, до разделителя «Новое»). `events` - в порядке
 * сервера: по времени, затем по id. При равном времени событие раньше сообщения; событие
 * разрывает группу; разделители дня общие.
 */
export function mergeEvents(
  items: FeedItem[],
  events: readonly ThreadEvent[],
  win: FeedWindow,
): FeedItem[] {
  const all = items.flatMap(messagesOf);
  const first = all[0]?.createdAtUtc ?? null;
  const last = all[all.length - 1]?.createdAtUtc ?? null;
  const queue = events.filter((e) => inWindow(e.atUtc, first, last, win));
  if (queue.length === 0) return items;

  const out: FeedItem[] = [];
  const used = new Set<string>();
  let day: string | null = null;
  let next = 0;

  const openDay = (tsSec: number, id: string): void => {
    const d = dayKey(tsSec);
    if (d === day) return;
    day = d;
    out.push({ type: 'day', key: `day:${d}:${id}`, dayKey: d, tsSec });
  };
  /** События не позже `untilSec` (null - все оставшиеся). true - хотя бы одно вставлено. */
  const pushEvents = (untilSec: number | null): boolean => {
    const from = next;
    while (next < queue.length && (untilSec === null || queue[next].atUtc <= untilSec)) {
      const event = queue[next];
      next += 1;
      // Ключ в {#each} обязан быть единственным: повтор уронил бы всю ленту.
      let key = event.key;
      for (let n = 2; used.has(key); n += 1) key = `${event.key}#${n}`;
      used.add(key);
      openDay(event.atUtc, key);
      out.push({ type: 'event', key, event });
    }
    return next > from;
  };

  for (const it of items) {
    if (it.type === 'group') {
      let run: ImMessage[] = [];
      for (const m of it.messages) {
        const at = out.length;
        if (pushEvents(m.createdAtUtc) && run.length > 0) {
          out.splice(at, 0, part(it, run));
          run = [];
        }
        if (run.length === 0) openDay(m.createdAtUtc, String(m.id));
        run.push(m);
      }
      out.push(run.length === it.messages.length ? it : part(it, run));
    } else if (it.type === 'system') {
      pushEvents(it.message.createdAtUtc);
      openDay(it.message.createdAtUtc, String(it.message.id));
      out.push(it);
    } else if (it.type !== 'day') {
      // Дни ставятся заново: день мог начаться с события.
      out.push(it);
    }
  }
  pushEvents(null);
  return out;
}
