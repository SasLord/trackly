// Политика реакций (Фаза 50, MOP-03, D-11..D-14). Чистые функции без рун и DOM: проверяются
// гейтом check-chat-reactions. Лимит «три реакции на пользователя и сообщение» держит сервер
// (молча снимает старейшую, D-14); клиент его не считает и показывает то, что пришло в дельте.
import type { ImReaction } from '../types';

/** Стартовый набор облачка, пока «Часто используемых» меньше шести (D-12). */
export const STARTER_EMOJI: readonly string[] = ['👍', '❤️', '😂', '😮', '😢', '🙏'];

/** Сколько эмодзи показывает облачко. */
export const POPOVER_SIZE = 6;

/** Ключ сравнения: вариационный селектор (U+FE0F) не отличает ❤ от ❤️. */
function key(s: string): string {
  return s.replace(/️/g, '');
}

/** Шесть эмодзи облачка: первые из «Часто используемых», добор стартовым набором без повторов. */
export function popoverEmojis(recent: readonly string[]): string[] {
  const out: string[] = [];
  const seen = new Set<string>();
  for (const c of [...recent, ...STARTER_EMOJI]) {
    const k = key(c);
    if (seen.has(k)) continue;
    seen.add(k);
    out.push(c);
    if (out.length === POPOVER_SIZE) break;
  }
  return out;
}

/** Щелчок по чипу: чужая реакция присоединяется, своя снимается (идемпотентный set на сервере). */
export function chipAction(chip: Pick<ImReaction, 'mine'>): { present: boolean } {
  return { present: !chip.mine };
}

/** Мой ли выбор среди чипов: подсветка в облачке. */
export function isMine(reactions: readonly ImReaction[] | undefined, emoji: string): boolean {
  const k = key(emoji);
  return (reactions ?? []).some((r) => r.mine && key(r.emoji) === k);
}

export interface ReactCtx {
  /** Беседа только для чтения (D-11). */
  readOnly: boolean;
  deleted: boolean;
  kind: string;
  pending: boolean;
}

/** Можно ли реагировать: живое отправленное текстовое сообщение в беседе, где можно писать. */
export function canReact(ctx: ReactCtx): boolean {
  return !ctx.readOnly && !ctx.deleted && !ctx.pending && ctx.kind === 'text';
}
