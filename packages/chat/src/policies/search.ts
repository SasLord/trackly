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

/** Порог поиска по сообщениям: секция «Сообщения» появляется от 2 знаков запроса (D-27). */
export const MESSAGE_SEARCH_MIN = 2;

export function messageSearchEnabled(rawQuery: string): boolean {
  return [...normalizeQuery(rawQuery)].length >= MESSAGE_SEARCH_MIN;
}

/**
 * Режет сниппет на три части по позиции совпадения. Индексы сервера — в знаках (кодовых точках),
 * не в единицах UTF-16. Кривые индексы — весь текст как «до», без подсветки.
 */
export function splitSnippet(
  snippet: string,
  matchStart: number,
  matchLen: number,
): { before: string; match: string; after: string } {
  const chars = Array.from(snippet);
  const ok =
    Number.isInteger(matchStart) &&
    Number.isInteger(matchLen) &&
    matchStart >= 0 &&
    matchLen > 0 &&
    matchStart + matchLen <= chars.length;
  if (!ok) return { before: snippet, match: '', after: '' };
  return {
    before: chars.slice(0, matchStart).join(''),
    match: chars.slice(matchStart, matchStart + matchLen).join(''),
    after: chars.slice(matchStart + matchLen).join(''),
  };
}
