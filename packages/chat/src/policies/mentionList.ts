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
  | { kind: 'user'; userId: number; label: string }
  /** Подпись группы: видна в списке, но не выбирается. */
  | { kind: 'group'; group: 0 | 1; label: string };

/** Человек из внешнего источника; группа 0 показывается первой. */
export interface ThreadPerson {
  userId: number;
  fullName: string;
  group: 0 | 1;
}

/** Внешний источник людей для «@»: беседа без списка участников чата (D-12). */
export interface PeopleSource {
  /** null - не удалось, остаётся прежний список. Порядок внутри группы задаёт источник. */
  load(): Promise<ThreadPerson[] | null>;
  emptyText: string;
  /** Подписи групп 0 и 1. */
  groups: [string, string];
}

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

/**
 * Пункты списка @ из внешнего источника: группа 0, затем группа 1, всего до 6 человек, каждая
 * непустая группа со своей подписью. Себя в списке нет, «@все» здесь не бывает.
 */
export function filterPeopleItems(
  people: readonly ThreadPerson[],
  query: string,
  meId: number | null,
  groups: readonly [string, string],
): MentionItem[] {
  const q = norm(query);
  const found = people.filter(
    (p) => p.userId !== meId && (q === '' || norm(p.fullName).includes(q)),
  );
  const items: MentionItem[] = [];
  let left = MENTION_LIMIT;
  for (const group of [0, 1] as const) {
    const part = found.filter((p) => p.group === group).slice(0, left);
    if (part.length === 0) continue;
    left -= part.length;
    items.push({ kind: 'group', group, label: groups[group] });
    for (const p of part) items.push({ kind: 'user', userId: p.userId, label: p.fullName });
  }
  return items;
}

/**
 * Ближайший выбираемый пункт, начиная с `from`, в направлении `step`; по краям список замкнут.
 * Подписи групп пропускаются. Выбирать нечего - 0.
 */
export function pickableIndex(items: readonly MentionItem[], from: number, step: 1 | -1): number {
  const n = items.length;
  for (let k = 0; k < n; k += 1) {
    const i = (((from + step * k) % n) + n) % n;
    if (items[i]?.kind !== 'group') return i;
  }
  return 0;
}

export interface MentionSection {
  /** Подпись группы; null - строки без группы. */
  label: string | null;
  /** index - место пункта в исходном списке. */
  rows: { item: Exclude<MentionItem, { kind: 'group' }>; index: number }[];
}

/** Список, разложенный по группам для показа. */
export function mentionSections(items: readonly MentionItem[]): MentionSection[] {
  const out: MentionSection[] = [];
  items.forEach((item, index) => {
    if (item.kind === 'group') {
      out.push({ label: item.label, rows: [] });
      return;
    }
    if (out.length === 0) out.push({ label: null, rows: [] });
    out[out.length - 1]!.rows.push({ item, index });
  });
  return out;
}
