// Содержимое буфера для пункта «Копировать таблицу» (RTE-15, D-18, D-23, UI-SPEC §5.2).
// Чистая функция без DOM: HTML собирается из фиксированного набора тегов, все значения из
// документа экранируются (T-54-13), формулы получают апостроф (T-54-12).
import { plainProjection } from '../doc/plainProjection';

type Obj = Record<string, unknown>;

export interface TableClipboard {
  /** Чистый `<table>` без стилей (`text/html`). */
  html: string;
  /** Ячейки через табуляцию, строки через `\n` (`text/plain`). */
  text: string;
}

// Начало значения, которое табличный редактор исполнит как формулу (D-23). Ведущие пробелы и
// кавычки не защищают: HTML схлопывает пробелы, а вставка текста снимает кавычки поля.
const FORMULA = /^(?:[\t\r]|[\s"]*[=+\-@])/;

const isObj = (v: unknown): v is Obj => typeof v === 'object' && v !== null && !Array.isArray(v);

const kids = (n: unknown): Obj[] =>
  isObj(n) && Array.isArray(n['content']) ? n['content'].filter(isObj) : [];

function span(cell: Obj, name: 'colspan' | 'rowspan'): number {
  const attrs = cell['attrs'];
  const v = isObj(attrs) ? attrs[name] : null;
  return typeof v === 'number' && Number.isFinite(v) ? Math.min(100, Math.max(1, v | 0)) : 1;
}

/** Значение ячейки одной строкой, с апострофом перед формулой. */
function cellValue(cell: Obj): string {
  const raw = kids(cell)
    .map((block) => plainProjection(JSON.stringify({ v: 1, doc: block })))
    .join('\n');
  const safe = FORMULA.test(raw) ? `'${raw}` : raw;
  return safe.replace(/[\r\n\t]/g, ' ');
}

const ENTITIES: Record<string, string> = {
  '&': '&amp;',
  '<': '&lt;',
  '>': '&gt;',
  '"': '&quot;',
  "'": '&#39;',
};

const escapeHtml = (s: string): string => s.replace(/[&<>"']/g, (ch) => ENTITIES[ch] ?? ch);

/** HTML и TSV таблицы. Раскладка объединённых ячеек та же, что на сервере: «первая свободная». */
export function tableClipboard(tableNode: unknown): TableClipboard {
  const rows = kids(tableNode);
  const grid: string[][] = rows.map(() => []);
  const taken: (Set<number> | undefined)[] = [];
  let width = 0;
  let html = '';

  rows.forEach((row, r) => {
    html += '<tr>';
    let col = 0;
    for (const cell of row['type'] === 'tableRow' ? kids(row) : [row]) {
      const colspan = span(cell, 'colspan');
      const rowspan = Math.min(span(cell, 'rowspan'), rows.length - r);
      while (taken[r]?.has(col)) col += 1;
      for (let y = r; y < r + rowspan; y += 1) {
        const set = (taken[y] ??= new Set<number>());
        for (let x = col; x < col + colspan; x += 1) set.add(x);
      }
      const value = cellValue(cell);
      (grid[r] as string[])[col] = value;
      col += colspan;
      width = Math.max(width, col);

      const tag = cell['type'] === 'tableHeader' ? 'th' : 'td';
      const merge =
        (colspan > 1 ? ` colspan="${colspan}"` : '') + (rowspan > 1 ? ` rowspan="${rowspan}"` : '');
      const body = escapeHtml(value);
      html += `<${tag}${merge}>${body}</${tag}>`;
    }
    html += '</tr>';
  });

  const text = grid
    .map((line) => Array.from({ length: width }, (_, x) => line[x] ?? '').join('\t'))
    .join('\n');
  return { html: `<table><tbody>${html}</tbody></table>`, text };
}
