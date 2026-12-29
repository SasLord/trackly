// Тело черновика как документ (Phase 49, RTE-01). Без рун и DOM: проверяется гейтами
// check-chat-drafts и check-chat-send.
//
// Тело черновика в сторе — строка. Два вида: обёртка документа `{"doc":{…},"v":1}` (пишет редактор,
// ключи отсортированы, чтобы совпадать с канонической формой сервера) и прежний простой текст
// Фазы 48 (читается как есть и превращается в документ при открытии редактора). Пустой документ —
// пустая строка: на ней держится вся логика isEmpty/isOutdated/restoreText Фазы 48.

import { plainProjection } from '../doc/plainProjection';
import { textToDoc } from '../doc/textToDoc';
import { toWireDoc, type WireResult } from '../doc/wireDoc';
import { restoreText } from './draftMerge';

type Obj = Record<string, unknown>;

function isObj(v: unknown): v is Obj {
  return typeof v === 'object' && v !== null && !Array.isArray(v);
}

/** JSON с отсортированными ключами: та же строка, что у серверной канонической формы. */
export function stableStringify(v: unknown): string {
  if (Array.isArray(v)) return `[${v.map(stableStringify).join(',')}]`;
  if (isObj(v)) {
    const keys = Object.keys(v)
      .filter((k) => v[k] !== undefined)
      .sort();
    return `{${keys.map((k) => `${JSON.stringify(k)}:${stableStringify(v[k])}`).join(',')}}`;
  }
  return JSON.stringify(v);
}

/** Распарсенная обёртка документа или null, если тело — не обёртка (простой текст). */
function parseWire(body: string): { doc: Obj } | null {
  if (!body.startsWith('{')) return null;
  try {
    const v: unknown = JSON.parse(body);
    if (isObj(v) && v['v'] === 1 && isObj(v['doc']) && v['doc']['type'] === 'doc') {
      return { doc: v['doc'] };
    }
  } catch {
    // простой текст, начинающийся с «{»
  }
  return null;
}

/** Тело — документ (формат `doc`), а не простой текст. */
export function isWireBody(body: string): boolean {
  return parseWire(body) !== null;
}

/** Каноническая форма тела сервера для формата doc (порядок ключей); текст не меняется. */
export function canonBody(body: string, format: string): string {
  if (format !== 'doc') return body;
  const w = parseWire(body);
  return w ? stableStringify({ v: 1, doc: w.doc }) : body;
}

/** Документ редактора (`{type:'doc',…}`) из тела: обёртка, простой текст или пустое тело. */
export function bodyToDoc(body: string): Obj {
  const w = parseWire(body);
  if (w) return w.doc;
  if (body === '') return { type: 'doc', content: [{ type: 'paragraph' }] };
  return textToDoc(body) as unknown as Obj;
}

/** Результат превращения документа редактора в тело черновика. */
export type BodyResult = { ok: true; body: string } | { ok: false; reason: string };

/**
 * `editor.getJSON()` -> тело черновика. Пустой документ — пустое тело; отказ зеркала схемы
 * (слишком длинный и т. п.) — `ok:false`, тело в сторе не меняется.
 */
export function editorJsonToBody(json: unknown): BodyResult {
  const res = toWireDoc(json);
  if (res.ok) {
    const w = parseWire(res.wire);
    return { ok: true, body: w ? stableStringify({ v: 1, doc: w.doc }) : res.wire };
  }
  if (res.reason === 'empty_doc') return { ok: true, body: '' };
  return { ok: false, reason: res.reason };
}

/**
 * Документ без блоков `attachment` и (если задан `keep`) без картинок `image`, чьих файлов нет среди
 * готовых чипов (WR-03). Блоки `attachment` в редакторе невидимы (рисуются пустым div): они попадают
 * туда только из возвращённого тела отправки, а при отправке их заново дописывают чипы. Картинка
 * удалённого крестиком чипа ссылается на стёртый файл: сервер отверг бы каждую следующую отправку.
 */
function pruneMedia(node: Obj, keep: ReadonlySet<number> | null): Obj {
  if (!Array.isArray(node['content'])) return node;
  const content: unknown[] = [];
  for (const c of node['content'] as unknown[]) {
    if (isObj(c)) {
      if (c['type'] === 'attachment') continue;
      if (c['type'] === 'image' && keep !== null) {
        const a = c['attrs'];
        const id = isObj(a) ? a['attachmentId'] : null;
        if (typeof id !== 'number' || !keep.has(id)) continue;
      }
      content.push(pruneMedia(c, keep));
    } else {
      content.push(c);
    }
  }
  return { ...node, content };
}

/** Тело без невидимых блоков `attachment` (WR-03); простой текст — как есть. */
export function dropAttachmentBlocks(body: string): string {
  const w = parseWire(body);
  if (!w) return body;
  const r = editorJsonToBody(pruneMedia(w.doc, null));
  return r.ok ? r.body : body;
}

/**
 * Обёртка для отправки: документ тела плюс файлы-чипы блоками `attachment` (через toWireDoc).
 * Блоки и картинки вне готовых чипов из тела снимаются (WR-03): уходят только живые файлы.
 */
export function buildSendWire(body: string, attachmentIds: number[]): WireResult {
  return toWireDoc(pruneMedia(bodyToDoc(body), new Set(attachmentIds)), { attachmentIds });
}

/** Текст проекции: превью сайдбара, оптимистичная строка, счётчик. Простой текст — как есть. */
export function bodyPlain(body: string): string {
  const w = parseWire(body);
  return w ? plainProjection(JSON.stringify({ v: 1, doc: w.doc })) : body;
}

/**
 * Длина живого документа редактора для счётчика (IN-05): по проекции ОЧИЩЕННОГО документа
 * (toWireDoc снимает невидимые и управляющие символы), как её посчитает сервер. Отказ зеркала —
 * длина по сырому JSON (лучше, чем ничего: счётчик слишком длинного всё равно нужен).
 */
export function liveLength(json: unknown): number {
  const w = toWireDoc(json);
  if (w.ok) return [...w.plainText].length;
  return [...plainProjection(JSON.stringify({ v: 1, doc: json }))].length;
}

/** Длина проекции в символах (кодовые точки), как считает сервер. */
export function plainLength(body: string): number {
  return [...bodyPlain(body)].length;
}

function childrenOf(node: unknown): unknown[] {
  return isObj(node) && Array.isArray(node['content']) ? (node['content'] as unknown[]) : [];
}

function hasTable(node: unknown): boolean {
  return (isObj(node) && node['type'] === 'table') || childrenOf(node).some(hasTable);
}

/**
 * Строчное содержимое ячейки одной строкой: абзацы и пункты списков — через пробел, переносы и
 * табы внутри ячейки тоже пробелом (как в проекции). Метки, упоминания и картинки остаются.
 */
function cellInline(cell: unknown): unknown[] {
  const blocks: unknown[][] = [];
  const collect = (node: unknown): void => {
    if (!isObj(node)) return;
    if (node['type'] !== 'paragraph') {
      childrenOf(node).forEach(collect);
      return;
    }
    const inline = childrenOf(node).map((c) => {
      if (!isObj(c)) return c;
      if (c['type'] === 'hardBreak') return { type: 'text', text: ' ' };
      const text = c['text'];
      return typeof text === 'string' ? { ...c, text: text.replace(/[\n\t]/g, ' ') } : c;
    });
    if (inline.length > 0) blocks.push(inline);
  };
  collect(cell);
  return blocks.flatMap((b, i) => (i === 0 ? b : [{ type: 'text', text: ' ' }, ...b]));
}

/** Узел без таблиц: строка таблицы — абзац, ячейки через табуляцию. */
function unfoldTables(node: unknown): unknown[] {
  if (!isObj(node)) return [node];
  if (node['type'] === 'table') {
    return childrenOf(node).map((row) => ({
      type: 'paragraph',
      content: childrenOf(row).flatMap((cell, i) =>
        i === 0 ? cellInline(cell) : [{ type: 'text', text: '\t' }, ...cellInline(cell)],
      ),
    }));
  }
  if (!Array.isArray(node['content'])) return [node];
  return [{ ...node, content: childrenOf(node).flatMap(unfoldTables) }];
}

/**
 * Склейка возвращаемого неотправленного тела с набранным за это время. Два простых текста —
 * прежняя `restoreText`; если хоть одно тело документ — абзацы склеиваются в один документ.
 * Склейка сверх пределов таблиц (их число или площадь) не выбрасывает возвращённое: его таблицы
 * разворачиваются в абзацы. Прежнее тело остаётся, только если не помогло и это (длина и т. п.).
 */
export function mergeRestore(sentRaw: string, currentRaw: string): string {
  // Возвращённое тело отправки несёт чипы блоками attachment: в редакторе они невидимы и
  // неудаляемы, а чипы восстанавливаются сами (WR-03).
  const sent = dropAttachmentBlocks(sentRaw);
  const current = dropAttachmentBlocks(currentRaw);
  if (!isWireBody(sent) && !isWireBody(current)) return restoreText(sent, current);
  if (sent === current || sent === '') return current;
  if (current === '') return sent;
  const a = bodyToDoc(sent);
  const b = bodyToDoc(current);
  const join = (head: unknown[]) =>
    editorJsonToBody({ type: 'doc', content: [...head, ...childrenOf(b)] });
  const r = join(childrenOf(a));
  if (r.ok) return r.body;
  if (!childrenOf(a).some(hasTable)) return current;
  const flat = join(childrenOf(a).flatMap(unfoldTables));
  return flat.ok ? flat.body : current;
}
