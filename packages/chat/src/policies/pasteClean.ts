// Очистка HTML из буфера обмена (Phase 49, D-07): Word, Outlook, сайты. Чистая строковая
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

/** Таблица -> по абзацу на строку, ячейки через табуляцию. */
function tablesToRows(h: string): string {
  const rows = (table: string): string => {
    const out: string[] = [];
    for (const r of table.matchAll(/<tr\b[^>]*>([\s\S]*?)<\/tr\s*>/giu)) {
      const cells: string[] = [];
      for (const c of (r[1] ?? '').matchAll(/<t[dh]\b[^>]*>([\s\S]*?)<\/t[dh]\s*>/giu)) {
        cells.push((c[1] ?? '').replace(BLOCK_IN_CELL, ' ').replace(/\s+/gu, ' ').trim());
      }
      out.push(`<p>${cells.join('\t')}</p>`);
    }
    return out.join('');
  };
  return h
    .replace(/<table\b[\s\S]*?<\/table\s*>/giu, rows)
    .replace(/<\/?(?:table|tbody|thead|tfoot|colgroup|col|caption|tr|td|th)\b[^>]*>/giu, '');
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

/** Все атрибуты отбрасываются; у `<a>` остаётся только href, прошедший isAllowedHref. */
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
      return `<${tag}>`;
    })
    .replace(/<\/([a-z][\w-]*)\s*>/giu, (_whole, name: string) => `</${name.toLowerCase()}>`);
}

/**
 * HTML буфера обмена -> HTML только из разрешённых элементов без атрибутов (кроме href).
 * Порядок важен: картинки превращаются в ссылки ДО снятия атрибутов, абзацы списков и таблицы —
 * до удаления классов.
 */
export function cleanPastedHtml(html: string): string {
  let h = html;
  h = stripComments(h);
  h = dropBlocks(h);
  h = imagesToLinks(h);
  h = tablesToRows(h);
  h = listParagraphs(h);
  h = stripAttributes(h);
  return h;
}
