// Очистка HTML из буфера обмена (Phase 49, D-07; таблицы — Phase 54, D-09): Word, Excel, сайты. Чистая строковая
// функция без DOM: окончательный whitelist всё равно обеспечивает схема ProseMirror при разборе
// и серверный validate_doc, а адреса решает только isAllowedHref (никакой своей логики схем).
// Проверяется гейтом check-chat-linkify-editor.

import { isAllowedHref } from '../doc/docSchema';

/** Вставка из самого редактора (копирование внутри чата): HTML уже в нашей схеме, не трогаем. */
export function isInternalPaste(html: string): boolean {
  return html.includes('data-pm-slice');
}

function decodeEntities(s: string): string {
  return s
    .replace(/&quot;/gu, '"')
    .replace(/&#0*39;|&apos;/gu, "'")
    .replace(/&lt;/gu, '<')
    .replace(/&gt;/gu, '>')
    .replace(/&amp;/gu, '&');
}

function escapeHtml(s: string): string {
  return s
    .replace(/&/gu, '&amp;')
    .replace(/"/gu, '&quot;')
    .replace(/</gu, '&lt;')
    .replace(/>/gu, '&gt;');
}

/** Комментарии (в том числе условные Word) и «нижнеуровневые» `<![if ...]>`/`<![endif]>`. */
function stripComments(h: string): string {
  return h.replace(/<!--[\s\S]*?-->/gu, '').replace(/<!\[[^\]]*\]>/gu, '');
}

/** Блоки, которых в сообщении быть не может, вместе с содержимым; пространства имён Office. */
function dropBlocks(h: string): string {
  return h
    .replace(
      /<(style|script|head|title|xml|iframe|object|embed|svg|video|audio|noscript|template|textarea|select|button)\b[\s\S]*?<\/\1\s*>/giu,
      '',
    )
    .replace(/<\/?(?:meta|link|input|base)\b[^>]*>/giu, '')
    .replace(/<\/?[a-z][\w-]*:[\w:-]+\b[^>]*>/giu, '');
}

/** Картинка из буфера не вставляется: допустимый адрес становится текстовой ссылкой. */
function imagesToLinks(h: string): string {
  return h.replace(/<img\b[^>]*>/giu, (tag) => {
    const m = /\bsrc\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/iu.exec(tag);
    const src = decodeEntities(m?.[1] ?? m?.[2] ?? m?.[3] ?? '').trim();
    if (src === '' || !isAllowedHref(src)) return '';
    return `<a href="${escapeHtml(src)}">${escapeHtml(src)}</a>`;
  });
}

const BLOCK_IN_CELL = /<\/?(?:p|div|ul|ol|li|h[1-6]|blockquote|pre|br)\b[^>]*>/giu;

/** Вложенная таблица -> по абзацу на строку, ячейки через табуляцию (в ячейке таблиц нет). */
function tableToRows(table: string): string {
  const out: string[] = [];
  for (const r of table.matchAll(/<tr\b[^>]*>([\s\S]*?)<\/tr\s*>/giu)) {
    const cells: string[] = [];
    for (const c of (r[1] ?? '').matchAll(/<t[dh]\b[^>]*>([\s\S]*?)<\/t[dh]\s*>/giu)) {
      cells.push((c[1] ?? '').replace(BLOCK_IN_CELL, ' ').replace(/\s+/gu, ' ').trim());
    }
    out.push(`<p>${cells.join('\t')}</p>`);
  }
  return out.join('');
}

/** Разворачивает вложенные таблицы изнутри наружу; внешняя остаётся. */
function flattenNested(table: string): string {
  const open = /^<table\b[^>]*>/iu.exec(table)?.[0] ?? '';
  const inner = /<table\b[^>]*>(?:(?!<table\b)[\s\S])*?<\/table\s*>/giu;
  let body = table.slice(open.length);
  for (;;) {
    const next = body.replace(inner, tableToRows);
    if (next === body) return open + body;
    body = next;
  }
}

// Строка выравнивания Excel: её условные комментарии уже сняты, а сама она осталась бы пустой.
const HIDDEN_ROW =
  /<tr\b[^>]*?\sstyle\s*=\s*(?:"[^"]*?display\s*:\s*none[^"]*"|'[^']*?display\s*:\s*none[^']*')[^>]*>[\s\S]*?<\/tr\s*>/giu;

const MAX_SPAN = 101;
/** Сколько пустых ячеек можно добавить за вставку: больше предела таблицы (500) всё равно нельзя. */
const MAX_IGNORED_CELLS = 1000;

const SPAN_ATTR = {
  colspan: /(?:^|\s)colspan\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/iu,
  rowspan: /(?:^|\s)rowspan\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/iu,
};

/** Целое значение span, зажатое в 1..101; иначе null (атрибут снимается). */
function spanValue(attrs: string, name: keyof typeof SPAN_ATTR): number | null {
  const m = SPAN_ATTR[name].exec(attrs);
  const raw = (m?.[1] ?? m?.[2] ?? m?.[3] ?? '').trim();
  if (raw === '' || /\D/u.test(raw)) return null;
  const n = Number(raw);
  return n < 1 ? null : Math.min(n, MAX_SPAN);
}

/**
 * `mso-ignore:colspan` у Excel — не объединение, а выход текста за ячейку (или свёрнутый ряд
 * пустых): ячейка с содержимым и N-1 пустых, чтобы столбцы не съехали.
 */
function expandIgnoredColspan(table: string, budget: { left: number }): string {
  return table.replace(
    /<(t[dh])\b([^>]*)>([\s\S]*?)<\/\1\s*>/giu,
    (whole, tag: string, attrs: string, inner: string) => {
      if (!/mso-ignore\s*:\s*colspan/iu.test(attrs)) return whole;
      const extra = (spanValue(attrs, 'colspan') ?? 1) - 1;
      if (extra <= 0 || extra > budget.left) return whole;
      budget.left -= extra;
      const rest = attrs.replace(SPAN_ATTR.colspan, '');
      return `<${tag}${rest}>${inner}</${tag}>${`<${tag}></${tag}>`.repeat(extra)}`;
    },
  );
}

/**
 * h1-h6, pre и цитата внутри ячейки -> абзацы. Без этого схема ProseMirror выносит такой блок
 * из ячейки и разваливает таблицу.
 */
function blocksToParagraphs(table: string): string {
  let t = table
    .replace(
      /<pre\b[^>]*>([\s\S]*?)<\/pre\s*>/giu,
      (_whole, inner: string) =>
        `<p>${inner.replace(/^\r?\n/u, '').replace(/\r?\n/gu, '<br>')}</p>`,
    )
    .replace(/<(\/?)h[1-6]\b[^>]*>/giu, '<$1p>');
  // Цитата с блоками внутри просто снимается: <p> в <p> дал бы пустые абзацы.
  const quote = /<blockquote\b[^>]*>((?:(?!<blockquote\b)[\s\S])*?)<\/blockquote\s*>/giu;
  for (;;) {
    const next = t.replace(quote, (_whole, inner: string) =>
      /<(?:p|div|ul|ol)\b/iu.test(inner) ? inner : `<p>${inner}</p>`,
    );
    if (next === t) return t;
    t = next;
  }
}

/** Одна таблица верхнего уровня: остаются table/tbody/tr/td/th, подпись уходит абзацем перед ней. */
function cleanTable(table: string, budget: { left: number }): string {
  let t = table;
  t = flattenNested(t);
  t = t.replace(HIDDEN_ROW, '');
  t = expandIgnoredColspan(t, budget);
  t = blocksToParagraphs(t);
  let captions = '';
  t = t
    .replace(/<caption\b[^>]*>([\s\S]*?)<\/caption\s*>/giu, (_whole, inner: string) => {
      captions += `<p>${inner}</p>`;
      return '';
    })
    .replace(/<colgroup\b[^>]*>[\s\S]*?<\/colgroup\s*>/giu, '')
    .replace(/<\/?(?:colgroup|col|thead|tfoot)\b[^>]*>/giu, '');
  return captions + t;
}

/** Применяет cleanTable к каждой таблице верхнего уровня; текст вне таблиц не трогается. */
function cleanTables(h: string): string {
  const budget = { left: MAX_IGNORED_CELLS };
  let out = '';
  let done = 0;
  let start = 0;
  let depth = 0;
  for (const m of h.matchAll(/<(\/?)table\b[^>]*>/giu)) {
    if (m[1] === '') {
      if (depth === 0) start = m.index;
      depth += 1;
    } else if (depth > 0) {
      depth -= 1;
      if (depth > 0) continue;
      const end = m.index + m[0].length;
      out += h.slice(done, start) + cleanTable(h.slice(start, end), budget);
      done = end;
    }
  }
  // Незакрытая таблица (обрезанный буфер) очищается до конца строки.
  if (depth > 0) return out + h.slice(done, start) + cleanTable(h.slice(start), budget);
  return out + h.slice(done);
}

// Маркер Word в начале абзаца списка: «·», «o», «§», «•» или «1.»/«1)», затем пробел/nbsp/тег.
const LIST_MARKER =
  /^(?:\s|<[^>]*>)*?(?:([·§•▪●])|(o)(?=&nbsp;|\s|<)|(\d{1,3}[.)]))(?=&nbsp;|\s|<)(?:\s|&nbsp;|<\/?(?:span|font|b|i|u)\b[^>]*>)*/iu;

/** Абзацы MsoListParagraph / mso-list -> элементы списка (без вложенности, best effort). */
function listParagraphs(h: string): string {
  const items = h.replace(
    /<p\b([^>]*(?:MsoListParagraph|mso-list)[^>]*)>([\s\S]*?)<\/p\s*>/giu,
    (whole, _attrs: string, inner: string) => {
      const m = LIST_MARKER.exec(inner);
      if (m === null) return whole;
      const kind = m[3] === undefined ? 'u' : 'o';
      return `<li data-k="${kind}">${inner.slice(m[0].length)}</li>`;
    },
  );
  return items
    .replace(/(?:<li data-k="u">[\s\S]*?<\/li>\s*)+/gu, (run) => `<ul>${run}</ul>`)
    .replace(/(?:<li data-k="o">[\s\S]*?<\/li>\s*)+/gu, (run) => `<ol>${run}</ol>`)
    .replace(/ data-k="[uo]"/gu, '');
}

/**
 * Все атрибуты отбрасываются; у `<a>` остаётся только href, прошедший isAllowedHref, у `<td>` и
 * `<th>` — только colspan и rowspan.
 */
function stripAttributes(h: string): string {
  return h
    .replace(/<\/?font\b[^>]*>/giu, '')
    .replace(/<([a-z][\w-]*)\b([^>]*?)(\/?)>/giu, (_whole, name: string, attrs: string) => {
      const tag = name.toLowerCase();
      if (tag === 'a') {
        const m = /\bhref\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))/iu.exec(attrs);
        const href = decodeEntities(m?.[1] ?? m?.[2] ?? m?.[3] ?? '').trim();
        return href !== '' && isAllowedHref(href) ? `<a href="${escapeHtml(href)}">` : '<a>';
      }
      if (tag === 'td' || tag === 'th') {
        let spans = '';
        for (const key of ['colspan', 'rowspan'] as const) {
          const n = spanValue(attrs, key);
          if (n !== null) spans += ` ${key}="${n}"`;
        }
        return `<${tag}${spans}>`;
      }
      return `<${tag}>`;
    })
    .replace(/<\/([a-z][\w-]*)\s*>/giu, (_whole, name: string) => `</${name.toLowerCase()}>`);
}

/**
 * HTML буфера обмена -> HTML только из разрешённых элементов без атрибутов (кроме href и span
 * ячеек). Порядок важен: картинки превращаются в ссылки ДО снятия атрибутов, абзацы списков и
 * таблицы (скрытые строки, mso-ignore) — до удаления классов и стилей.
 */
export function cleanPastedHtml(html: string): string {
  let h = html;
  h = stripComments(h);
  h = dropBlocks(h);
  h = imagesToLinks(h);
  h = listParagraphs(h);
  h = cleanTables(h);
  h = stripAttributes(h);
  return h;
}
