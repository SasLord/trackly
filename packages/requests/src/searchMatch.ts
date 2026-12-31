// Где в строке списка видно совпадение поиска. Одни правила у Trackly и Link; что из полей строка
// показывает, решает сама строка.
import type { RequestSearchField, RequestSearchHitDto } from './types';

export type RequestSearchMatch = Pick<
  RequestSearchHitDto,
  'field' | 'snippet' | 'matchStart' | 'matchLen'
>;

/** Текст вокруг совпадения; `match` пуст, если подсвечивать нечего. */
export interface MatchParts {
  before: string;
  match: string;
  after: string;
}

const FIELD_LABELS: Record<Exclude<RequestSearchField, 'subject'>, string> = {
  number: 'Номер',
  description: 'Описание',
  inventory: 'Инв. №',
  author: 'Автор',
  category: 'Категория',
  resolution: 'Итог',
};

/** Название поля с совпадением, если само поле в строке не видно. */
export function searchFieldLabel(field: RequestSearchField, requestType: string): string {
  if (field !== 'subject') return FIELD_LABELS[field];
  return requestType === 'cartridge_replace' ? 'Принтер' : 'Устройство';
}

/**
 * Совпадение внутри текста, который строка показывает и обрезает справа; `null` - его там не видно.
 * Дальнее совпадение сервер отдаёт фрагментом с «…», и началом текста он уже не будет.
 */
export function matchInShown(text: string, found: MatchParts): MatchParts | null {
  const upTo = found.before + found.match;
  if (found.match === '' || !text.startsWith(upTo)) return null;
  return { ...found, after: text.slice(upTo.length) };
}
