// Чистая политика списка выбора @ (Phase 49, RTE-05, D-21/D-22): без рун, DOM и TipTap.
// В списке — только текущие активные участники комнаты; «@все» — первой строкой и только тому,
// кто вправе (Автор или администратор: подсказка клиента, окончательно решает сервер).

export interface MentionMember {
  userId: number;
  fullName: string;
  /** Участник вышел из комнаты. */
  left?: boolean;
  /** Учётная запись отключена. */
  disabled?: boolean;
}

export type MentionItem =
  | { kind: 'all'; label: string }
  | { kind: 'user'; userId: number; label: string };

export const MENTION_LIMIT = 6;
export const MENTION_ALL_LABEL = 'все';
export const MENTION_EMPTY_TEXT = 'Нет такого участника';

/**
 * Вправе ли текущий пользователь писать «@все» (WR-09): Автор комнаты или администратор, как
 * решает сервер (`im_service.rs`, `caller_is_admin`). Подсказка клиента — граница на сервере.
 */
export function canMentionAllFor(
  members: readonly { userId: number; role?: string }[],
  me: number | null,
  isAdmin: boolean,
): boolean {
  if (isAdmin) return true;
  return me !== null && members.some((m) => m.userId === me && m.role === 'creator');
}

function norm(s: string): string {
  return s.toLowerCase().replaceAll('ё', 'е').trim();
}

/** Пункты списка @: «@все» (если можно и подходит под запрос) и до 6 участников по подстроке ФИО. */
export function filterMentionItems(
  members: readonly MentionMember[],
  query: string,
  opts: { canMentionAll: boolean },
): MentionItem[] {
  const q = norm(query);
  const items: MentionItem[] = [];
  if (opts.canMentionAll && (q === '' || MENTION_ALL_LABEL.startsWith(q)))
    items.push({ kind: 'all', label: MENTION_ALL_LABEL });
  const users: MentionItem[] = [];
  for (const m of members) {
    if (m.left === true || m.disabled === true) continue;
    if (q !== '' && !norm(m.fullName).includes(q)) continue;
    users.push({ kind: 'user', userId: m.userId, label: m.fullName });
  }
  items.push(...users.slice(0, MENTION_LIMIT));
  return items;
}
