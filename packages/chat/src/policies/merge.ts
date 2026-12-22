// Слияние окна ленты (ADR 0003 §6-§7, D-06). Чистый TS: только данные, исполняется Node-гейтом.
import type { ImMessage } from '../types';

/** Потолок ленты открытой беседы (T-48-16-03). */
export const FEED_CEILING = 500;

/**
 * Объединение по id с сортировкой по seq. При совпадении id побеждает больший rev (равный —
 * входящее). Входящее с clientMsgId вытесняет временную запись с тем же clientMsgId и другим id:
 * эхо, пришедшее раньше ответа im_send, не создаёт дубля.
 *
 * Стёртое навсегда (purged, Фаза 52, D-10): надгробие удаляет запись по id и не вставляется; это
 * ЕДИНСТВЕННОЕ место, где purged превращается в удаление строки. Результат не зависит от порядка
 * внутри `incoming`: любая версия того же id в пачке, в т.ч. устаревшая, отбрасывается. Старый
 * сервер поле не присылает: отсутствие purged = false.
 */
export function mergeMessages(existing: ImMessage[], incoming: ImMessage[]): ImMessage[] {
  const byId = new Map<number, ImMessage>();
  for (const m of existing) byId.set(m.id, m);
  const purged = new Set<number>();
  for (const m of incoming) if (m.purged === true) purged.add(m.id);
  for (const id of purged) byId.delete(id);
  for (const m of incoming) {
    if (purged.has(m.id)) continue;
    if (m.clientMsgId) {
      for (const [id, e] of byId) {
        if (e.clientMsgId === m.clientMsgId && id !== m.id) byId.delete(id);
      }
    }
    const prev = byId.get(m.id);
    if (!prev || m.rev >= prev.rev) byId.set(m.id, m);
  }
  return [...byId.values()].sort((a, b) => a.seq - b.seq || a.id - b.id);
}

/** Потолок: у низа самые старые обрезаются (hasOlder станет true), вне низа окно не трогаем. */
export function trimToCeiling(
  items: ImMessage[],
  ceiling: number,
  atBottom: boolean,
): { items: ImMessage[]; trimmedOlder: boolean } {
  if (!atBottom || items.length <= ceiling) return { items, trimmedOlder: false };
  return { items: items.slice(items.length - ceiling), trimmedOlder: true };
}

/** Наибольший rev окна: курсор im_sync. */
export function maxRev(items: ImMessage[]): number {
  let r = 0;
  for (const m of items) if (m.rev > r) r = m.rev;
  return r;
}

/** Наименьший seq (курсор beforeSeq) или null для пустого окна. */
export function lowestSeq(items: ImMessage[]): number | null {
  let r: number | null = null;
  for (const m of items) if (r === null || m.seq < r) r = m.seq;
  return r;
}

/** Наибольший seq (курсор afterSeq) или null для пустого окна. */
export function highestSeq(items: ImMessage[]): number | null {
  let r: number | null = null;
  for (const m of items) if (r === null || m.seq > r) r = m.seq;
  return r;
}
