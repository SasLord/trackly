// Узлы документа, которых этот клиент не знает (RTE-16, D-16). Чистые функции без рун и DOM:
// проверяются гейтом check-chat-edit. Такой узел не пропадает молча: DocView показывает его текст
// и плашку об обновлении, а сообщение нельзя открыть на правку (редактор узел бы выбросил).

import { plainProjection } from '../doc/plainProjection';

type Obj = Record<string, unknown>;

/** Типы, которые умеет рисовать DocView. Гейт сверяет список с KINDS схемы документа. */
const KNOWN: ReadonlySet<string> = new Set([
  'doc',
  'paragraph',
  'heading',
  'blockquote',
  'bulletList',
  'orderedList',
  'listItem',
  'codeBlock',
  'hardBreak',
  'text',
  'mention',
  'emoji',
  'image',
  'attachment',
  'table',
  'tableRow',
  'tableCell',
  'tableHeader',
]);

/** Узлы, дети которых строчные; у остальных дети блочные. */
const INLINE_PARENTS: ReadonlySet<string> = new Set(['paragraph', 'heading', 'codeBlock']);

function isObj(v: unknown): v is Obj {
  return typeof v === 'object' && v !== null && !Array.isArray(v);
}

function typeOf(n: Obj): string {
  return typeof n['type'] === 'string' ? (n['type'] as string) : '';
}

function kids(n: Obj): Obj[] {
  return Array.isArray(n['content']) ? (n['content'] as unknown[]).filter(isObj) : [];
}

/** Есть ли в поддереве неизвестный узел (блочный или строчный). */
export function hasUnknownNode(doc: unknown): boolean {
  if (!isObj(doc)) return false;
  return !KNOWN.has(typeOf(doc)) || kids(doc).some(hasUnknownNode);
}

/** Первый по порядку документа неизвестный блочный узел; null — блочных нет. */
export function firstUnknownBlock(doc: Obj): Obj | null {
  const inline = INLINE_PARENTS.has(typeOf(doc));
  for (const c of kids(doc)) {
    if (!KNOWN.has(typeOf(c))) {
      if (!inline) return c;
      continue;
    }
    const found = firstUnknownBlock(c);
    if (found) return found;
  }
  return null;
}

/**
 * Внутренний текст неизвестного узла. Блочный — проекция в обычный текст (дети с новой строки),
 * строчный — всё в одну строку. Пустая строка — показывать нечего, останется только плашка.
 */
export function unknownText(node: Obj, block: boolean): string {
  const own = typeof node['text'] === 'string' ? (node['text'] as string) : '';
  const content = kids(node);
  if (content.length === 0) return own;
  if (!block) return content.map((c) => unknownText(c, false)).join('');
  return plainProjection(JSON.stringify({ doc: node }));
}
