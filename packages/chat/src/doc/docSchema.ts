// JS-зеркало серверной схемы документа сообщения чата (Phase 47, RTE-09, D-17..D-21).
//
// ВАЖНО: это НЕ защита. Единственная граница доверия — серверная валидация
// (`trackly_core::domain::im_doc::validate_doc` и `im_link::is_allowed_href`).
// Зеркало нужно редактору (Фаза 49), чтобы клиент и сервер одинаково понимали схему,
// и сверяется с ТЕМ ЖЕ golden-файлом `scripts/fixtures/chat-doc/cases.json`
// гейтом `scripts/check-chat-doc-parity.mjs` (в `pnpm lint`).
//
// Файл самодостаточен (ни одного import): гейт грузит его через data:-URL.
// Набор «пробельных» символов задан ЯВНЫМ списком кодовых точек (не `\s`, не trim):
// у JS и Rust эти наборы различаются. Длины считаются по code point, не по `.length`.

/** Потолок сырого JSON в байтах UTF-8 (проверяется до парсинга). */
const MAX_RAW_BYTES = 262144;
/** Глубина дерева: `doc` = 1. */
const MAX_DEPTH = 12;
/** Число узлов (включая doc и text; метки не считаются). */
const MAX_NODES = 5000;
const MAX_MARKS_PER_TEXT = 8;
const MAX_MENTIONS = 100;
/** Уникальных вложений (image + attachment) в документе (D-02). */
const MAX_MEDIA = 10;
/**
 * Потолок медиа-узлов с учётом повторов image одного вложения: повтор разрешён,
 * но каждый узел — запрос превью у каждого читателя (защита от DoS). Зеркало Rust.
 */
const MAX_MEDIA_NODES = 50;
const MAX_LABEL_CHARS = 100;
const MAX_EMOJI_CHARS = 16;
const MAX_INDENT = 4;
/** Таблицы (D-06, D-24). Лимит ячеек — площадь сеток, а не число узлов ячеек. */
const MAX_TABLE_COLS = 20;
const MAX_TABLE_ROWS = 100;
const MAX_TABLE_CELLS = 500;
const MAX_TABLES = 5;
const MAX_LANG_CHARS = 20;
/** Знаков в проекции в обычный текст. */
const MAX_TEXT_CHARS = 20000;
/** Длина ссылки в code point. */
const HREF_MAX_CHARS = 2048;

export type DocResult =
  | { ok: true; plainText: string; attachmentIds: number[] }
  | { ok: false; reason: string };

type Obj = Record<string, unknown>;

class DocReject extends Error {}

function reject(reason: string): never {
  throw new DocReject(reason);
}

function isObj(v: unknown): v is Obj {
  return typeof v === 'object' && v !== null && !Array.isArray(v);
}

function has(o: Obj, k: string): boolean {
  return Object.getOwnPropertyDescriptor(o, k) !== undefined;
}

function get(o: Obj, k: string): unknown {
  return has(o, k) ? o[k] : undefined;
}

/** Длина в code point. */
function cpLen(s: string): number {
  return [...s].length;
}

/** Целое по правилам Rust-стороны: 1, 1.0 и 1e0 — целые. */
function asInt(v: unknown): number | null {
  return typeof v === 'number' && Number.isSafeInteger(v) ? v : null;
}

/** Только ASCII-lowercase (как `to_ascii_lowercase`): `toLowerCase` трогает и не-ASCII. */
function asciiLower(s: string): string {
  return s.replace(/[A-Z]/g, (c) => String.fromCharCode(c.charCodeAt(0) + 32));
}

// ---------------------------------------------------------------- ссылки (D-19)

/** Кодовая точка из явного списка запрещённых (пробельные, управляющие, bidi, BOM). */
function isForbiddenCp(u: number): boolean {
  return (
    u <= 0x20 ||
    (u >= 0x7f && u <= 0x9f) ||
    u === 0xa0 ||
    u === 0x1680 ||
    (u >= 0x2000 && u <= 0x200f) ||
    (u >= 0x2028 && u <= 0x202f) ||
    (u >= 0x205f && u <= 0x206f) ||
    u === 0x3000 ||
    u === 0xfeff
  );
}

function hasForbidden(s: string, allowSpace: boolean): boolean {
  for (const ch of s) {
    const u = ch.codePointAt(0) ?? 0;
    if (isForbiddenCp(u) && !(allowSpace && u === 0x20)) return true;
  }
  return false;
}

function isBadAuthorityChar(ch: string): boolean {
  return (
    ch === '@' || ch === '\\' || ch === '<' || ch === '>' || ch === '"' || ch === "'" || ch === '`'
  );
}

/** Ломает ли символ HTML-атрибут в любой схеме (WR-05). Апостроф и `\` — только http(s). */
function breaksAttrCommon(ch: string): boolean {
  return ch === '"' || ch === '<' || ch === '>' || ch === '`';
}

function hasBreaksAttr(s: string, http: boolean): boolean {
  for (const ch of s) {
    if (breaksAttrCommon(ch)) return true;
    if (http && (ch === "'" || ch === '\\')) return true;
  }
  return false;
}

/** Каждый символ строки удовлетворяет `ok` (цифры без regex-литералов: D-05-гейт). */
function allChars(s: string, ok: (c: string) => boolean): boolean {
  for (const c of s) if (!ok(c)) return false;
  return true;
}

function isAsciiDigit(c: string): boolean {
  return c >= '0' && c <= '9';
}

/**
 * Числовая запись IPv4 в духе `inet_aton`: части через точку, каждая — десятичное число
 * или `0x`-hex (WR-05): `2130706433`, `0x7f000001`, `0177.0.0.1`, `0`.
 */
function isNumericIpv4Like(h: string): boolean {
  if (h === '') return false;
  return h
    .split('.')
    .every((p) =>
      p.startsWith('0x')
        ? allChars(p.slice(2), (c) => isAsciiDigit(c) || (c >= 'a' && c <= 'f'))
        : p !== '' && allChars(p, isAsciiDigit),
    );
}

/** Канонический dotted-quad: ровно 4 десятичных октета 0..255 без ведущих нулей. */
function canonicalQuad(h: string): number[] | null {
  const parts = h.split('.');
  if (parts.length !== 4) return null;
  const out: number[] = [];
  for (const p of parts) {
    if (p === '' || p.length > 3 || !allChars(p, isAsciiDigit)) return null;
    if (p.length > 1 && p.startsWith('0')) return null;
    const n = Number(p);
    if (n > 255) return null;
    out.push(n);
  }
  return out;
}

/**
 * Хост-петля, локальное устройство или неканоническая числовая запись (IN-01, WR-05):
 * `localhost*`, 127.0.0.0/8, 0.0.0.0/8, любые не-dotted-quad числовые формы IPv4,
 * IPv6-литералы (любой `:`) и `*.ipv6-literal.net`, `wsl$`, `wsl.localhost`, `tsclient`,
 * `.`/`?`; хвостовые точки срезаются. Зеркало `is_loopback_host` в im_link.rs и trackly-reveal.
 */
function isLoopbackHost(host: string): boolean {
  const h = asciiLower(host).replace(/\.+$/, '');
  if (isNumericIpv4Like(h)) {
    // Разрешена только каноническая запись вне 0.0.0.0/8 и 127.0.0.0/8.
    const q = canonicalQuad(h);
    return !(q !== null && q[0] !== 0 && q[0] !== 127);
  }
  return (
    (host !== '' && h === '') || // хост из одних точек
    h === '?' ||
    h.startsWith('localhost') ||
    h === 'wsl$' ||
    h === 'wsl.localhost' ||
    h === 'tsclient' ||
    h.includes(':') ||
    h === '[::1]' ||
    h === '[::]' ||
    h === '0.0.0.0' ||
    h.startsWith('127.') ||
    h.endsWith('.ipv6-literal.net')
  );
}

function uncAllowed(rest: string): boolean {
  const i = rest.indexOf('\\');
  if (i < 0) return false;
  const host = rest.slice(0, i);
  const resource = rest.slice(i + 1);
  if (host === '' || resource === '') return false;
  if (host === '.' || host === '?' || isLoopbackHost(host)) return false;
  if (host.includes('/')) return false;
  return !hasForbidden(host, false) && !hasForbidden(resource, true) && !hasBreaksAttr(rest, false);
}

function fileAllowed(rest: string): boolean {
  if (!rest.startsWith('//')) return false;
  const after = rest.slice(2);
  const slash = after.indexOf('/');
  const host = slash < 0 ? after : after.slice(0, slash);
  if (host === '' || isLoopbackHost(host)) return false;
  if (host.includes(':') || host.includes('@') || host.includes('\\')) return false;
  if (cpLen(host) === 1 && /^[A-Za-z]$/.test(host)) return false;
  return (
    !hasForbidden(host, false) &&
    !hasForbidden(after.slice(host.length), true) &&
    !hasBreaksAttr(after, false)
  );
}

function httpAllowed(rest: string): boolean {
  if (!rest.startsWith('//')) return false;
  const after = rest.slice(2);
  let end = after.length;
  for (let i = 0; i < after.length; i++) {
    const c = after[i];
    if (c === '/' || c === '?' || c === '#') {
      end = i;
      break;
    }
  }
  const authority = after.slice(0, end);
  if (authority === '') return false;
  for (const ch of authority) if (isBadAuthorityChar(ch)) return false;
  let host: string;
  if (authority.startsWith('[')) {
    const close = authority.indexOf(']');
    if (close > 1) host = authority.slice(0, close + 1);
    else return false;
  } else {
    host = authority.split(':')[0] ?? '';
  }
  if (host === '') return false;
  return !hasForbidden(rest, false) && !hasBreaksAttr(after, true);
}

function mailtoAllowed(rest: string): boolean {
  const addr = rest.split('?')[0] ?? '';
  return addr !== '' && !hasForbidden(rest, false) && !hasBreaksAttr(rest, false);
}

/** Разрешена ли ссылка по грамматике D-19. */
export function isAllowedHref(href: string): boolean {
  if (cpLen(href) > HREF_MAX_CHARS) return false;
  if (href.startsWith('\\\\')) return uncAllowed(href.slice(2));
  const colon = href.indexOf(':');
  if (colon < 0) return false;
  const scheme = asciiLower(href.slice(0, colon));
  const rest = href.slice(colon + 1);
  switch (scheme) {
    case 'http':
    case 'https':
      return httpAllowed(rest);
    case 'mailto':
      return mailtoAllowed(rest);
    case 'file':
      return fileAllowed(rest);
    default:
      return false;
  }
}

// ---------------------------------------------------------------- документ (D-17, D-21)

type Kind =
  | 'doc'
  | 'paragraph'
  | 'heading'
  | 'blockquote'
  | 'bulletList'
  | 'orderedList'
  | 'listItem'
  | 'codeBlock'
  | 'hardBreak'
  | 'text'
  | 'mention'
  | 'emoji'
  | 'image'
  | 'attachment'
  | 'table'
  | 'tableRow'
  | 'tableCell'
  | 'tableHeader';

const KINDS: readonly string[] = [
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
];

const BLOCKS: readonly Kind[] = [
  'paragraph',
  'heading',
  'blockquote',
  'bulletList',
  'orderedList',
  'codeBlock',
  'image',
  'attachment',
];
const INLINES: readonly Kind[] = ['text', 'hardBreak', 'mention', 'emoji', 'image', 'attachment'];
const LEAVES: readonly Kind[] = ['hardBreak', 'text', 'mention', 'emoji', 'image', 'attachment'];
/** Что может быть прямым ребёнком ячейки. */
const CELL_BLOCKS: readonly Kind[] = ['paragraph', 'bulletList', 'orderedList'];
/** Чего не может быть нигде в поддереве ячейки. */
const NOT_IN_CELL: readonly Kind[] = ['heading', 'blockquote', 'codeBlock', 'table', 'attachment'];
const NODE_KEYS: readonly string[] = ['type', 'attrs', 'content', 'marks', 'text'];
const PLAIN_MARKS: readonly string[] = [
  'bold',
  'italic',
  'underline',
  'strike',
  'subscript',
  'superscript',
  'code',
];

interface Ctx {
  nodes: number;
  mentions: number;
  hasMedia: boolean;
  attachmentIds: number[];
  /** Вид первого появления каждого id (параллельно `attachmentIds`). */
  attachmentKinds: Kind[];
  mediaNodes: number;
  tables: number;
  /** Суммарная площадь сеток всех таблиц. */
  tableCells: number;
}

/**
 * Невидимые и bidi-управляющие символы (WR-04). Зеркало Rust `is_spoofing_char`.
 * U+200D (ZWJ) НЕ входит: он нужен составным эмодзи; его проверяет `hasSpoofing`.
 */
function isSpoofingCp(u: number): boolean {
  return (
    u === 0x061c ||
    u === 0x200b ||
    u === 0x200c ||
    u === 0x200e ||
    u === 0x200f ||
    (u >= 0x202a && u <= 0x202e) ||
    (u >= 0x2060 && u <= 0x2064) ||
    (u >= 0x2066 && u <= 0x2069) ||
    u === 0xfeff
  );
}

/** Невидимые «пустые» символы вне isSpoofingCp (GWR-04). Зеркало Rust `is_hidden_text_char`. */
function isHiddenCp(u: number): boolean {
  return (
    u === 0x3164 ||
    u === 0x115f ||
    u === 0x1160 ||
    u === 0xffa0 ||
    u === 0x180e ||
    (u >= 0x206a && u <= 0x206f) ||
    u === 0x00ad
  );
}

/** Пиктограмма для контекстной проверки ZWJ. Зеркало Rust `is_pictographic`. */
function isPictographicCp(u: number): boolean {
  return (
    (u >= 0x1f000 && u <= 0x1faff) ||
    (u >= 0x2190 && u <= 0x2bff) ||
    u === 0x00a9 ||
    u === 0x00ae ||
    u === 0x203c ||
    u === 0x2049 ||
    u === 0x2122 ||
    u === 0x2139 ||
    u === 0x3030 ||
    u === 0x303d ||
    u === 0x3297 ||
    u === 0x3299
  );
}

/** Для каждой кодовой точки: true, если это ZWJ вне пары пиктограмм (U+FE0F пропускается). */
function badZwjFlags(cps: number[]): boolean[] {
  return cps.map((u, i) => {
    if (u !== 0x200d) return false;
    let p = i - 1;
    while (p >= 0 && cps[p] === 0xfe0f) p--;
    let n = i + 1;
    while (n < cps.length && cps[n] === 0xfe0f) n++;
    return !(p >= 0 && n < cps.length && isPictographicCp(cps[p]!) && isPictographicCp(cps[n]!));
  });
}

function toCps(s: string): number[] {
  return Array.from(s, (ch) => ch.codePointAt(0) ?? 0);
}

/** Есть ли невидимые/bidi-символы или ZWJ вне пары пиктограмм (GWR-04). Зеркало `contains_spoofing`. */
export function hasSpoofing(s: string): boolean {
  const cps = toCps(s);
  if (cps.some((u) => isSpoofingCp(u) || isHiddenCp(u))) return true;
  return badZwjFlags(cps).some((b) => b);
}

/** Удалить подмену из текста. Зеркало Rust `strip_spoofing`. */
export function stripSpoofing(s: string): string {
  const cps = toCps(s);
  const bad = badZwjFlags(cps);
  return String.fromCodePoint(
    ...cps.filter((u, i) => !bad[i] && !isSpoofingCp(u) && !isHiddenCp(u)),
  );
}

/** Управляющий символ, недопустимый в тексте (табуляция и перевод строки разрешены). */
function checkText(s: string, what: string): void {
  for (const ch of s) {
    const u = ch.codePointAt(0) ?? 0;
    if ((u <= 0x1f && u !== 0x09 && u !== 0x0a) || u === 0x7f) {
      reject(`${what}: control_char`);
    }
  }
  if (hasSpoofing(s)) reject(`${what}: control_char`);
}

/** Одиночный суррогат в строке: serde_json отказывает на парсинге, JSON.parse — нет. */
function hasLoneSurrogate(s: string): boolean {
  for (let i = 0; i < s.length; i++) {
    const c = s.charCodeAt(i);
    if (c >= 0xd800 && c <= 0xdbff) {
      const n = s.charCodeAt(i + 1);
      if (n >= 0xdc00 && n <= 0xdfff) i++;
      else return true;
    } else if (c >= 0xdc00 && c <= 0xdfff) {
      return true;
    }
  }
  return false;
}

/** Обход разобранного JSON: одиночные суррогаты в строках и ключах — отказ. */
function scanSurrogates(v: unknown, depth: number): void {
  if (depth > 130) reject('bad_json: слишком глубоко');
  if (typeof v === 'string') {
    if (hasLoneSurrogate(v)) reject('bad_json: lone surrogate');
  } else if (Array.isArray(v)) {
    for (const x of v) scanSurrogates(x, depth + 1);
  } else if (isObj(v)) {
    for (const k of Object.keys(v)) {
      if (hasLoneSurrogate(k)) reject('bad_json: lone surrogate');
      scanSurrogates(v[k], depth + 1);
    }
  }
}

/** attrs: объект (или отсутствует), только разрешённые ключи; null = отсутствует. */
function attrsOf(obj: Obj, allowed: readonly string[]): Map<string, unknown> {
  const out = new Map<string, unknown>();
  if (!has(obj, 'attrs')) return out;
  const a = obj['attrs'];
  if (!isObj(a)) return reject('attrs_type');
  for (const k of Object.keys(a)) {
    if (!allowed.includes(k)) reject(`unknown_attr ${k}`);
    const v = a[k];
    if (v !== null) out.set(k, v);
  }
  return out;
}

function checkAlignIndent(attrs: Map<string, unknown>): void {
  if (attrs.has('textAlign')) {
    const v = attrs.get('textAlign');
    if (v !== 'left' && v !== 'center' && v !== 'right') reject('bad_align');
  }
  if (attrs.has('indent')) {
    const i = asInt(attrs.get('indent'));
    if (i === null || i < 0 || i > MAX_INDENT) reject('bad_indent');
  }
}

function positiveId(v: unknown, what: string): number {
  const i = asInt(v);
  if (i === null || i <= 0) return reject(`bad_id ${what}`);
  return i;
}

function validateMarks(obj: Obj): void {
  if (!has(obj, 'marks')) return;
  const marks = obj['marks'];
  if (!Array.isArray(marks)) reject('marks_type');
  if (marks.length > MAX_MARKS_PER_TEXT) reject('too_many_marks');
  const seen: string[] = [];
  for (const m of marks) {
    if (!isObj(m)) return reject('mark_type');
    if (Object.keys(m).some((k) => k !== 'type' && k !== 'attrs')) reject('mark_key');
    const t = get(m, 'type');
    if (typeof t !== 'string') return reject('mark_type');
    if (seen.includes(t)) reject('mark_dup');
    if (PLAIN_MARKS.includes(t)) {
      if (has(m, 'attrs')) {
        const a = m['attrs'];
        if (!isObj(a) || Object.keys(a).length !== 0) reject('mark_attrs');
      }
    } else if (t === 'link') {
      const a = get(m, 'attrs');
      if (!isObj(a)) return reject('link_attrs');
      if (Object.keys(a).length !== 1) reject('link_attrs');
      const h = get(a, 'href');
      if (typeof h !== 'string' || !isAllowedHref(h)) reject('bad_href');
    } else {
      reject('unknown_mark');
    }
    seen.push(t);
  }
  if (seen.includes('subscript') && seen.includes('superscript')) reject('mark_conflict');
}

function isValidLanguage(s: string): boolean {
  return cpLen(s) <= MAX_LANG_CHARS && /^[a-z0-9+#.-]*$/.test(s);
}

function isKind(t: string): t is Kind {
  return KINDS.includes(t);
}

/** `colspan`/`rowspan` уже проверенной ячейки; отсутствие и `null` = 1. */
function spanOf(cell: unknown, key: string): number {
  const attrs = isObj(cell) ? get(cell, 'attrs') : undefined;
  const v = isObj(attrs) ? asInt(get(attrs, key)) : null;
  return v ?? 1;
}

/**
 * Строки таблицы складываются в полный прямоугольник без наложений; площадь идёт в
 * `ctx.tableCells`. Зеркало Rust `check_grid`: занятость — битовые маски, число строк и
 * диапазоны span уже проверены.
 */
function checkGrid(rows: unknown[], ctx: Ctx): void {
  const occupied = new Array<number>(rows.length).fill(0);
  rows.forEach((row, r) => {
    const content = isObj(row) ? get(row, 'content') : undefined;
    let c = 0;
    for (const cell of Array.isArray(content) ? content : []) {
      const cs = spanOf(cell, 'colspan');
      const rs = spanOf(cell, 'rowspan');
      while (c < MAX_TABLE_COLS && (occupied[r]! & (1 << c)) !== 0) c++;
      if (c + cs > MAX_TABLE_COLS) reject('table_too_wide');
      if (r + rs > rows.length) reject('table_rowspan');
      const mask = ((1 << cs) - 1) << c;
      for (let y = r; y < r + rs; y++) {
        if ((occupied[y]! & mask) !== 0) reject('table_overlap');
        occupied[y] = occupied[y]! | mask;
      }
      c += cs;
    }
  });
  const full = occupied[0]!;
  if (full === 0 || (full & (full + 1)) !== 0) reject('table_ragged');
  if (occupied.some((m) => m !== full)) reject('table_ragged');
  let width = 0;
  for (let m = full; m !== 0; m >>>= 1) width++;
  ctx.tableCells += width * rows.length;
  if (ctx.tableCells > MAX_TABLE_CELLS) reject('table_too_many_cells');
}

/** Обойти узел; вернуть вид и проекцию в обычный текст. `inCell` — внутри ячейки. */
function walk(v: unknown, depth: number, inCell: boolean, ctx: Ctx): { kind: Kind; text: string } {
  if (depth > MAX_DEPTH) reject('too_deep');
  ctx.nodes += 1;
  if (ctx.nodes > MAX_NODES) reject('too_many_nodes');
  if (!isObj(v)) return reject('node_type');
  if (Object.keys(v).some((k) => !NODE_KEYS.includes(k))) reject('node_key');
  const typeName = get(v, 'type');
  if (typeof typeName !== 'string') return reject('node_type');
  if (!isKind(typeName)) return reject('unknown_node');
  const kind: Kind = typeName;
  if (kind !== 'text' && (has(v, 'text') || has(v, 'marks'))) reject('node_key');
  if (inCell && NOT_IN_CELL.includes(kind)) reject('bad_child');

  let allowedAttrs: readonly string[] = [];
  switch (kind) {
    case 'paragraph':
      allowedAttrs = ['textAlign', 'indent'];
      break;
    case 'heading':
      allowedAttrs = ['level', 'textAlign', 'indent'];
      break;
    case 'orderedList':
      allowedAttrs = ['start'];
      break;
    case 'codeBlock':
      allowedAttrs = ['language'];
      break;
    case 'mention':
      allowedAttrs = ['kind', 'userId', 'label'];
      break;
    case 'emoji':
      allowedAttrs = ['char'];
      break;
    case 'image':
    case 'attachment':
      allowedAttrs = ['attachmentId'];
      break;
    case 'tableCell':
    case 'tableHeader':
      allowedAttrs = ['colspan', 'rowspan'];
      break;
    default:
      break;
  }
  const attrs = attrsOf(v, allowedAttrs);

  const isLeaf = LEAVES.includes(kind);
  if (isLeaf && has(v, 'content')) reject('leaf_content');
  let children: unknown[] = [];
  if (!isLeaf && has(v, 'content')) {
    const c = v['content'];
    if (!Array.isArray(c)) reject('content_type');
    children = c;
  }

  switch (kind) {
    case 'doc':
      if (depth !== 1) reject('doc_nested');
      break;
    case 'paragraph':
      checkAlignIndent(attrs);
      break;
    case 'heading': {
      checkAlignIndent(attrs);
      const l = asInt(attrs.get('level'));
      if (l === null || l < 1 || l > 6) reject('bad_level');
      break;
    }
    case 'orderedList':
      if (attrs.has('start')) {
        const s = asInt(attrs.get('start'));
        if (s === null || s < 1) reject('bad_start');
      }
      break;
    case 'codeBlock':
      if (attrs.has('language')) {
        const l = attrs.get('language');
        if (typeof l !== 'string' || !isValidLanguage(l)) reject('bad_language');
      }
      break;
    case 'table':
      if (children.length === 0) reject('empty_content');
      if (children.length > MAX_TABLE_ROWS) reject('table_too_many_rows');
      if (ctx.tables >= MAX_TABLES) reject('too_many_tables');
      ctx.tables += 1;
      break;
    case 'tableCell':
    case 'tableHeader':
      if (attrs.has('colspan')) {
        const n = asInt(attrs.get('colspan'));
        if (n === null || n < 1 || n > MAX_TABLE_COLS) reject('bad_colspan');
      }
      if (attrs.has('rowspan')) {
        const n = asInt(attrs.get('rowspan'));
        if (n === null || n < 1 || n > MAX_TABLE_ROWS) reject('bad_rowspan');
      }
      break;
    case 'mention': {
      const label = attrs.get('label');
      if (typeof label !== 'string' || cpLen(label) > MAX_LABEL_CHARS) return reject('bad_label');
      checkText(label, 'label');
      const mk = attrs.get('kind');
      if (mk === 'all') {
        if (attrs.has('userId')) reject('mention_all_id');
      } else if (mk === 'user') {
        if (!attrs.has('userId')) reject('mention_user_id');
        positiveId(attrs.get('userId'), 'userId');
      } else {
        reject('bad_mention_kind');
      }
      if (ctx.mentions >= MAX_MENTIONS) reject('too_many_mentions');
      ctx.mentions += 1;
      return { kind, text: `@${label}` };
    }
    case 'emoji': {
      const ch = attrs.get('char');
      if (typeof ch !== 'string' || ch === '' || cpLen(ch) > MAX_EMOJI_CHARS) {
        return reject('bad_emoji');
      }
      for (const c of ch) {
        const u = c.codePointAt(0) ?? 0;
        if (
          c === '<' ||
          c === '>' ||
          c === '&' ||
          c === '"' ||
          c === "'" ||
          u < 0x20 ||
          u === 0x7f
        ) {
          reject('bad_emoji');
        }
      }
      if (hasSpoofing(ch)) reject('bad_emoji');
      return { kind, text: ch };
    }
    case 'image':
    case 'attachment':
      if (!attrs.has('attachmentId')) reject('bad_id');
      {
        const id = positiveId(attrs.get('attachmentId'), 'attachmentId');
        const seen = ctx.attachmentIds.indexOf(id);
        if (seen >= 0 && !(kind === 'image' && ctx.attachmentKinds[seen] === 'image')) {
          reject('dup_attachment');
        }
        if (ctx.mediaNodes >= MAX_MEDIA_NODES) reject('too_many_media');
        if (seen < 0) {
          if (ctx.attachmentIds.length >= MAX_MEDIA) reject('too_many_media');
          ctx.attachmentIds.push(id);
          ctx.attachmentKinds.push(kind);
        }
        ctx.mediaNodes += 1;
      }
      ctx.hasMedia = true;
      return { kind, text: '' };
    case 'hardBreak':
      return { kind, text: '\n' };
    case 'text': {
      const t = get(v, 'text');
      if (typeof t !== 'string') return reject('bad_text');
      if (t === '') reject('empty_text');
      checkText(t, 'text');
      validateMarks(v);
      return { kind, text: t };
    }
    default:
      break;
  }

  // Контейнеры: проверить состав детей и собрать проекцию.
  const parts: string[] = [];
  const childInCell = inCell || kind === 'tableCell' || kind === 'tableHeader';
  for (const child of children) {
    const r = walk(child, depth + 1, childInCell, ctx);
    let allowed = false;
    switch (kind) {
      case 'doc':
        // Таблица — только прямой ребёнок doc, поэтому в BLOCKS её нет.
        allowed = BLOCKS.includes(r.kind) || r.kind === 'table';
        break;
      case 'table':
        allowed = r.kind === 'tableRow';
        break;
      case 'tableRow':
        allowed = r.kind === 'tableCell' || r.kind === 'tableHeader';
        break;
      case 'tableCell':
      case 'tableHeader':
        allowed = CELL_BLOCKS.includes(r.kind);
        break;
      case 'blockquote':
      case 'listItem':
        allowed = BLOCKS.includes(r.kind);
        break;
      case 'paragraph':
      case 'heading':
        allowed = INLINES.includes(r.kind);
        break;
      case 'bulletList':
      case 'orderedList':
        allowed = r.kind === 'listItem';
        break;
      case 'codeBlock':
        allowed = r.kind === 'text';
        break;
      default:
        break;
    }
    if (!allowed) reject('bad_child');
    parts.push(r.text);
  }
  switch (kind) {
    case 'doc':
    case 'blockquote':
    case 'bulletList':
    case 'orderedList':
    case 'listItem':
    case 'tableCell':
    case 'tableHeader':
      if (children.length === 0) reject('empty_content');
      break;
    case 'table':
      checkGrid(children, ctx);
      break;
    case 'codeBlock': {
      if (children.length > 1) reject('bad_child');
      const first = children[0];
      if (isObj(first)) {
        const m = get(first, 'marks');
        if (Array.isArray(m) && m.length > 0) reject('bad_child');
      }
      break;
    }
    default:
      break;
  }
  let joined: string;
  if (kind === 'paragraph' || kind === 'heading' || kind === 'codeBlock') joined = parts.join('');
  else if (kind === 'tableRow') joined = parts.join('\t');
  else if (kind === 'tableCell' || kind === 'tableHeader') {
    joined = parts.join('\n').replace(/[\n\t]/g, ' ');
  } else joined = parts.join('\n');
  return { kind, text: joined };
}

/** Длина строки в байтах UTF-8 (без глобального TextEncoder). */
function utf8Len(s: string): number {
  let n = 0;
  for (const ch of s) {
    const u = ch.codePointAt(0) ?? 0;
    n += u < 0x80 ? 1 : u < 0x800 ? 2 : u < 0x10000 ? 3 : 4;
  }
  return n;
}

function run(raw: string): { text: string; attachmentIds: number[] } {
  if (utf8Len(raw) > MAX_RAW_BYTES) reject('too_large');
  let value: unknown;
  try {
    value = JSON.parse(raw);
  } catch {
    return reject('bad_json');
  }
  scanSurrogates(value, 0);
  if (!isObj(value)) return reject('wrapper');
  const keys = Object.keys(value);
  if (keys.length !== 2 || !has(value, 'v') || !has(value, 'doc')) reject('wrapper');
  if (asInt(value['v']) !== 1) reject('wrapper');
  const doc = value['doc'];
  if (!isObj(doc) || get(doc, 'type') !== 'doc') reject('wrapper');
  const ctx: Ctx = {
    nodes: 0,
    mentions: 0,
    hasMedia: false,
    attachmentIds: [],
    attachmentKinds: [],
    mediaNodes: 0,
    tables: 0,
    tableCells: 0,
  };
  const { text } = walk(doc, 1, false, ctx);
  if (cpLen(text) > MAX_TEXT_CHARS) reject('too_long');
  let blank = true;
  for (const ch of text) {
    if (ch !== ' ' && ch !== '\n' && ch !== '\t') {
      blank = false;
      break;
    }
  }
  // Пустая таблица — содержимое: у неё есть видимая сетка.
  if (blank && !ctx.hasMedia && ctx.tables === 0) reject('empty_doc');
  return { text, attachmentIds: ctx.attachmentIds };
}

/**
 * Проверить документ сообщения. `raw` — JSON-строка обёртки `{"v":1,"doc":{…}}`.
 * Отказ целиком, без «вычистки» (D-17). Зеркало серверной `validate_doc`, не защита.
 */
export function validateDoc(raw: string): DocResult {
  try {
    const r = run(raw);
    return { ok: true, plainText: r.text, attachmentIds: r.attachmentIds };
  } catch (e) {
    if (e instanceof DocReject) return { ok: false, reason: e.message };
    // Любая иная ошибка (например, переполнение стека на патологическом вводе) — отказ.
    return { ok: false, reason: 'internal' };
  }
}
