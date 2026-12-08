// Поиск по беседам и людям в сайдбаре (UI-SPEC §6.2.2). Чистые функции без импортов.

export interface SearchConv {
  id: number;
  kind: string;
  title: string | null;
  peerUserId?: number | null;
  peerFullName?: string | null;
  memberNames: string[];
}

export interface SearchPerson {
  userId: number;
  fullName: string;
}

/** Нижний регистр, «ё» -> «е», обрезка пробелов. */
export function normalizeQuery(raw: string): string {
  return raw.trim().toLowerCase().replaceAll('ё', 'е');
}

function hay(s: string | null | undefined): string {
  return (s ?? '').toLowerCase().replaceAll('ё', 'е');
}

/** Беседы, где запрос встречается в названии, имени собеседника или имени участника комнаты. */
export function searchConversations<T extends SearchConv>(rawQuery: string, convs: T[]): T[] {
  const q = normalizeQuery(rawQuery);
  if (q === '') return convs;
  return convs.filter(
    (c) =>
      hay(c.title).includes(q) ||
      hay(c.peerFullName).includes(q) ||
      c.memberNames.some((n) => hay(n).includes(q)),
  );
}

/** Найдена ли беседа-диалог с этим человеком (кнопка «Открыть диалог» вместо «Начать»). */
export function findExistingDialog<T extends SearchConv>(peerId: number, convs: T[]): T | null {
  return convs.find((c) => c.kind === 'dialog' && c.peerUserId === peerId) ?? null;
}

/** Секция «Люди»: только те, с кем ещё нет диалога, без себя. */
export function peopleForSearch(
  rawQuery: string,
  people: SearchPerson[],
  convs: SearchConv[],
  meId: number | null,
): SearchPerson[] {
  const q = normalizeQuery(rawQuery);
  return people.filter(
    (p) =>
      p.userId !== meId &&
      findExistingDialog(p.userId, convs) === null &&
      (q === '' || hay(p.fullName).includes(q)),
  );
}
