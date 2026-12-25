// Единственный путь документа из редактора на сервер (Phase 49, RTE-01..03, GWR-03).
//
// `editor.getJSON()` TipTap отдаёт документ с «шумом» (`type: null` у списков, `target/rel/class`
// у ссылок, `indent: 0`, пустые text-узлы), который серверная схема отклоняет ЦЕЛИКОМ (D-17).
// `toWireDoc` приводит документ к серверной схеме и в конце сверяет результат зеркалом
// `validateDoc`: если зеркало отказало, документ НЕ уходит на сервер.
//
// Файл не импортирует @tiptap/*: он чистая функция над JSON и проверяется гейтом
// `scripts/check-chat-editor-schema.mjs` без редактора. Это НЕ граница доверия — граница
// остаётся серверной.

import { stripSpoofing, validateDoc } from './docSchema';

export type WireResult =
  | { ok: true; wire: string; plainText: string; attachmentIds: number[] }
  | { ok: false; reason: string };

export interface WireOptions {
  /** Файлы-чипы композера: дописываются блоками `attachment` в конец документа. */
  attachmentIds?: number[];
}

type Obj = Record<string, unknown>;

class WireReject extends Error {}

function reject(reason: string): never {
  throw new WireReject(reason);
}

function isObj(v: unknown): v is Obj {
  return typeof v === 'object' && v !== null && !Array.isArray(v);
}

/** Серверный allowed_attrs по типу узла (копия `im_doc.rs`). */
const NODE_ATTRS: Readonly<Record<string, readonly string[]>> = {
  doc: [],
  paragraph: ['textAlign', 'indent'],
  heading: ['level', 'textAlign', 'indent'],
  blockquote: [],
  bulletList: [],
  orderedList: ['start'],
  listItem: [],
  codeBlock: ['language'],
  hardBreak: [],
  text: [],
  mention: ['kind', 'userId', 'label'],
  emoji: ['char'],
  image: ['attachmentId'],
  attachment: ['attachmentId'],
  table: [],
  tableRow: [],
  // `colwidth` и `align` редактора сервер не принимает: они здесь отбрасываются.
  tableCell: ['colspan', 'rowspan'],
  tableHeader: ['colspan', 'rowspan'],
};

const LEAF_NODES: readonly string[] = [
  'hardBreak',
  'text',
  'mention',
  'emoji',
  'image',
  'attachment',
];

const PLAIN_MARKS: readonly string[] = [
  'bold',
  'italic',
  'underline',
  'strike',
  'subscript',
  'superscript',
  'code',
];

/** Оставить только разрешённые ключи; null/undefined и значения по умолчанию не пишутся. */
function pickAttrs(type: string, raw: unknown): Obj {
  const allowed = NODE_ATTRS[type] ?? [];
  const out: Obj = {};
  if (!isObj(raw)) return out;
  for (const k of allowed) {
    const v = raw[k];
    if (v === null || v === undefined) continue;
    if (k === 'indent' && v === 0) continue;
    if ((k === 'colspan' || k === 'rowspan') && v === 1) continue;
    if (k === 'textAlign' && v !== 'center' && v !== 'right') continue;
    // HTML чужого ProseMirror-редактора несёт `language` (класс подсветки, часто с заглавными) и
    // `start` = 0: зеркало отвергло бы документ целиком (WR-07). Язык в UI не используется.
    if (k === 'language') continue;
    if (k === 'start' && !(typeof v === 'number' && Number.isInteger(v) && v >= 1)) continue;
    out[k] = v;
  }
  return out;
}

/** Без управляющих символов, кроме табуляции и перевода строки: зеркало их отвергает (CR-02, `\v` из Word). */
function dropControl(s: string): string {
  let out = '';
  for (const ch of s) {
    const u = ch.codePointAt(0) ?? 0;
    if ((u <= 0x1f && u !== 0x09 && u !== 0x0a) || u === 0x7f) continue;
    out += ch;
  }
  return out;
}

function cleanText(s: string): string {
  return stripSpoofing(dropControl(s.replace(/\r\n?/g, '\n')));
}

interface Mark {
  type: string;
  attrs?: Obj;
}

function cleanMarks(raw: unknown): Mark[] {
  if (raw === undefined || raw === null) return [];
  if (!Array.isArray(raw)) return reject('marks_type');
  const out: Mark[] = [];
  for (const m of raw) {
    if (!isObj(m) || typeof m['type'] !== 'string') return reject('mark_type');
    const t = m['type'];
    if (PLAIN_MARKS.includes(t)) {
      out.push({ type: t });
    } else if (t === 'link') {
      const href = isObj(m['attrs']) ? m['attrs']['href'] : undefined;
      // Ссылка без адреса не несёт смысла: метка снимается, текст остаётся.
      if (typeof href === 'string' && href !== '') out.push({ type: 'link', attrs: { href } });
    } else {
      reject('unknown_mark');
    }
  }
  return out;
}

function marksKey(marks: Mark[] | undefined): string {
  if (!marks || marks.length === 0) return '';
  return JSON.stringify(
    [...marks].sort((a, b) => (a.type < b.type ? -1 : a.type > b.type ? 1 : 0)),
  );
}

interface WNode {
  type: string;
  attrs?: Obj;
  content?: WNode[];
  marks?: Mark[];
  text?: string;
}

interface Seen {
  media: number[];
}

function cleanNode(v: unknown, seen: Seen): WNode | null {
  if (!isObj(v)) return reject('node_type');
  const type = v['type'];
  if (typeof type !== 'string') return reject('node_type');
  if (!(type in NODE_ATTRS)) return reject('unknown_node');

  if (type === 'text') {
    const raw = v['text'];
    if (typeof raw !== 'string') return reject('bad_text');
    const text = cleanText(raw);
    if (text === '') return null;
    const node: WNode = { type: 'text', text };
    const marks = cleanMarks(v['marks']);
    if (marks.length > 0) node.marks = marks;
    return node;
  }

  const node: WNode = { type };
  const attrs = pickAttrs(type, v['attrs']);
  if (type === 'mention' && typeof attrs['label'] === 'string') {
    attrs['label'] = cleanText(attrs['label']);
  }
  if (type === 'emoji' && typeof attrs['char'] === 'string') {
    attrs['char'] = cleanText(attrs['char']);
  }
  if ((type === 'image' || type === 'attachment') && typeof attrs['attachmentId'] === 'number') {
    // G-12: копия картинки внутри поля (Ctrl+C/Ctrl+V) — легитимный повтор image с тем же id,
    // его принимает серверная схема. Здесь id лишь запоминается, чтобы чипы не дописались вторым блоком.
    if (!seen.media.includes(attrs['attachmentId'])) seen.media.push(attrs['attachmentId']);
  }
  if (Object.keys(attrs).length > 0) node.attrs = attrs;

  if (!LEAF_NODES.includes(type)) {
    const rawContent = v['content'];
    if (rawContent !== undefined && rawContent !== null && !Array.isArray(rawContent)) {
      return reject('content_type');
    }
    const children: WNode[] = [];
    for (const c of rawContent ?? []) {
      const n = cleanNode(c, seen);
      if (n) children.push(n);
    }
    const merged = mergeText(children);
    if (merged.length > 0) node.content = merged;
  }
  return node;
}

/** Слить соседние text-узлы с одинаковым набором меток. */
function mergeText(nodes: WNode[]): WNode[] {
  const out: WNode[] = [];
  for (const n of nodes) {
    const prev = out[out.length - 1];
    if (
      prev &&
      prev.type === 'text' &&
      n.type === 'text' &&
      marksKey(prev.marks) === marksKey(n.marks)
    ) {
      prev.text = (prev.text ?? '') + (n.text ?? '');
    } else {
      out.push(n);
    }
  }
  return out;
}

/**
 * Срезать пустые абзацы после последней таблицы: редактор сам дописывает абзац за таблицей,
 * чтобы из неё можно было выйти курсором, и без среза открытие на правку меняло бы документ
 * (D-19). Абзацы после другого содержимого не трогаются.
 */
function trimAfterTable(content: WNode[]): void {
  let end = content.length;
  while (end > 0 && content[end - 1]!.type === 'paragraph' && !content[end - 1]!.content) end--;
  if (end > 0 && content[end - 1]!.type === 'table') content.length = end;
}

/** Привести документ редактора к серверной схеме и проверить зеркалом. */
export function toWireDoc(json: unknown, opts: WireOptions = {}): WireResult {
  try {
    if (!isObj(json) || json['type'] !== 'doc') return { ok: false, reason: 'wrapper' };
    const seen: Seen = { media: [] };
    const doc = cleanNode(json, seen);
    if (!doc) return { ok: false, reason: 'wrapper' };
    const content = doc.content ?? [];
    trimAfterTable(content);
    for (const id of opts.attachmentIds ?? []) {
      if (seen.media.includes(id)) continue;
      seen.media.push(id);
      content.push({ type: 'attachment', attrs: { attachmentId: id } });
    }
    if (content.length > 0) doc.content = content;
    const wire = JSON.stringify({ v: 1, doc });
    const res = validateDoc(wire);
    if (!res.ok) return { ok: false, reason: res.reason };
    return { ok: true, wire, plainText: res.plainText, attachmentIds: res.attachmentIds };
  } catch (e) {
    if (e instanceof WireReject) return { ok: false, reason: e.message };
    return { ok: false, reason: 'internal' };
  }
}
