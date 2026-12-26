// Нормализация и пределы вставляемой таблицы (Phase 54, D-08, D-10, D-11, D-24). Чистый модуль
// над абстрактными ячейками: без DOM, рун и редактора. Сервер сетку не чинит, поэтому рваную
// сетку выравнивает клиент. Проверяется гейтом check-chat-table.

import { plural } from './plural';

/** Зеркала `MAX_TABLE_*` и `MAX_TABLES` из limits.ts и im_doc.rs; равенство держит гейт. */
export const MAX_TABLE_COLS = 20;
export const MAX_TABLE_ROWS = 100;
export const MAX_TABLE_CELLS = 500;
export const MAX_TABLES = 5;

/** Грубый потолок сырого HTML: выше него буфер не разбирается вовсе. */
const HTML_MAX_CELL_TAGS = 2000;
const HTML_MAX_SPAN_SUM = 5000;
/** Сетка больше этой площади не раскладывается: матрица по присланным span не выделяется. */
const MAX_GRID_AREA = 100_000;

export interface GridCell<T = unknown> {
  colspan: number;
  rowspan: number;
  /** Нет ни текста, ни картинок, упоминаний и эмодзи. */
  empty: boolean;
  header: boolean;
  /** Содержимое источника; null — добавленная пустая ячейка. */
  data: T | null;
}

/** Строки; ячейки строки идут по возрастанию столбца, занятые объединением места пропущены. */
export type Grid<T = unknown> = GridCell<T>[][];

export interface TableMeasure {
  /** Самая широкая и самая длинная из таблиц. */
  cols: number;
  rows: number;
  /** Площадь сеток и число таблиц вместе с уже набранными в сообщении. */
  cells: number;
  tables: number;
}

interface Placed<T> {
  col: number;
  cell: GridCell<T>;
}

const filler = <T>(): GridCell<T> => ({
  colspan: 1,
  rowspan: 1,
  empty: true,
  header: false,
  data: null,
});

const spanOf = (n: number): number => (Number.isFinite(n) && n >= 1 ? Math.floor(n) : 1);

/**
 * Прямоугольная сетка: rowspan за последней строкой и colspan, налезающий на объединение сверху,
 * укорачиваются, дыры заполняются пустыми ячейками. Верная сетка возвращается без изменений.
 * null — сетка непомерна и не раскладывается.
 */
export function normalizeGrid<T>(grid: Grid<T>): Grid<T> | null {
  const height = grid.length;
  const taken: boolean[][] = grid.map(() => []);
  const placed: Placed<T>[][] = grid.map(() => []);
  let width = 0;
  let area = 0;
  for (let r = 0; r < height; r++) {
    let col = 0;
    for (const cell of grid[r]!) {
      while (taken[r]![col]) col++;
      const want = spanOf(cell.colspan);
      const rowspan = Math.min(spanOf(cell.rowspan), height - r);
      area += want * rowspan;
      if (area > MAX_GRID_AREA) return null;
      let colspan = 1;
      while (colspan < want && !taken[r]![col + colspan]) colspan++;
      for (let y = r; y < r + rowspan; y++)
        for (let x = col; x < col + colspan; x++) taken[y]![x] = true;
      placed[r]!.push({ col, cell: { ...cell, colspan, rowspan } });
      col += colspan;
      width = Math.max(width, col);
    }
  }
  if (width * height > MAX_GRID_AREA) return null;
  for (let r = 0; r < height; r++) {
    for (let c = 0; c < width; c++) {
      if (!taken[r]![c]) placed[r]!.push({ col: c, cell: filler<T>() });
    }
  }
  return placed.map((row) => row.sort((a, b) => a.col - b.col).map((p) => p.cell));
}

/**
 * Обрезка пустых крайних строк и столбцов нормализованной сетки (D-11). Объединённая ячейка с
 * содержимым укорачивается, но не исчезает; пустые внутри остаются. Целиком пустая таблица не
 * меняется: ею очищают ячейки.
 */
export function trimEmptyEdges<T>(grid: Grid<T>): Grid<T> {
  const taken: boolean[][] = grid.map(() => []);
  const all: { x: number; y: number; cell: GridCell<T> }[] = [];
  grid.forEach((row, y) => {
    let x = 0;
    for (const cell of row) {
      while (taken[y]![x]) x++;
      for (let dy = 0; dy < cell.rowspan; dy++)
        for (let dx = 0; dx < cell.colspan; dx++) taken[y + dy]![x + dx] = true;
      all.push({ x, y, cell });
      x += cell.colspan;
    }
  });
  const content = all.filter((p) => !p.cell.empty);
  if (content.length === 0) return grid;

  // Границы: каждая непустая ячейка обязана задевать оставшийся прямоугольник.
  let left = Infinity;
  let top = Infinity;
  let right = 0;
  let bottom = 0;
  for (const { x, y, cell } of content) {
    left = Math.min(left, x + cell.colspan - 1);
    top = Math.min(top, y + cell.rowspan - 1);
    right = Math.max(right, x);
    bottom = Math.max(bottom, y);
  }
  left = Math.min(left, right);
  top = Math.min(top, bottom);

  const out: Grid<T> = Array.from({ length: bottom - top + 1 }, () => []);
  // `all` идёт по строкам и столбцам; в первую строку попадают и ячейки, начатые выше неё.
  const kept = all.flatMap(({ x, y, cell }) => {
    const x0 = Math.max(x, left);
    const y0 = Math.max(y, top);
    const colspan = Math.min(x + cell.colspan, right + 1) - x0;
    const rowspan = Math.min(y + cell.rowspan, bottom + 1) - y0;
    return colspan > 0 && rowspan > 0
      ? [{ x: x0, y: y0, cell: { ...cell, colspan, rowspan } }]
      : [];
  });
  kept.sort((a, b) => a.y - b.y || a.x - b.x);
  for (const p of kept) out[p.y - top]!.push(p.cell);
  return out;
}

/** Выравнивание, затем обрезка краёв: пределы считаются только по результату (D-11). */
export function prepareGrid<T>(raw: Grid<T>): Grid<T> | null {
  const grid = normalizeGrid(raw);
  return grid === null ? null : trimEmptyEdges(grid);
}

function widthOf(grid: Grid): number {
  return (grid[0] ?? []).reduce((sum, cell) => sum + cell.colspan, 0);
}

/** Размеры подготовленных сеток; `already` — таблицы, уже набранные в сообщении (D-24). */
export function measure(
  grids: (Grid | null)[],
  already: { cells: number; tables: number } = { cells: 0, tables: 0 },
): TableMeasure {
  const out = { cols: 0, rows: 0, cells: already.cells, tables: already.tables };
  for (const grid of grids) {
    if (grid === null) continue;
    const width = widthOf(grid);
    out.cols = Math.max(out.cols, width);
    out.rows = Math.max(out.rows, grid.length);
    out.cells += width * grid.length;
    out.tables += 1;
  }
  return out;
}

const tooManyCells = (n: number): string =>
  `Слишком много ячеек: в сообщении получится ${n}, можно не больше ${MAX_TABLE_CELLS}. ` +
  'Приложите таблицу файлом.';

const tooLarge = (n: number, forms: [string, string, string], max: number): string =>
  `Таблица слишком большая: ${n} ${plural(n, forms)}, можно не больше ${max}. ` +
  'Приложите её файлом.';

/** Причина отказа (UI-SPEC §6) или null; столбцы называются раньше строк. */
export function refusalText(m: TableMeasure): string | null {
  if (m.cols > MAX_TABLE_COLS)
    return tooLarge(m.cols, ['столбец', 'столбца', 'столбцов'], MAX_TABLE_COLS);
  if (m.rows > MAX_TABLE_ROWS)
    return tooLarge(m.rows, ['строка', 'строки', 'строк'], MAX_TABLE_ROWS);
  if (m.tables > MAX_TABLES)
    return (
      `Слишком много таблиц: получится ${m.tables}, в сообщении можно не больше ${MAX_TABLES}. ` +
      'Отправьте остальные отдельным сообщением.'
    );
  return m.cells > MAX_TABLE_CELLS ? tooManyCells(m.cells) : null;
}

/** Числовые ссылки в атрибутах: DOM их раскроет, поэтому раскрываем до подсчёта. */
function decodeNumeric(s: string): string {
  return s.replace(/&#(x[0-9a-f]+|\d+);?/giu, (whole, code: string) => {
    const n = /^x/iu.test(code) ? parseInt(code.slice(1), 16) : parseInt(code, 10);
    return n <= 0x10ffff ? String.fromCodePoint(n) : whole;
  });
}

// Кавычки учитываются: `>` внутри значения атрибута тег не закрывает.
const CELL_TAG = /<t[dh](?=[\s/>])(?:"[^"]*"|'[^']*'|[^"'>])*>/giu;
const ATTRIBUTE = /([^\s"'<>/=]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?/gu;
/** Span в контексте `data-pm-slice`: ProseMirror создаёт по нему ячейки напрямую. */
const CONTEXT_SPAN = /(?:"|&quot;)(?:col|row)span(?:"|&quot;)\s*:\s*(\d+(?:\.\d+)?(?:e\+?\d+)?)/giu;

/**
 * Отказ по сырому HTML ДО разбора: `computeMap` выделяет ширину на высоту, и один `colspan`
 * вешает вкладку (T-54-21). Действует и на `data-pm-slice`, который можно подделать.
 */
export function oversizedHtmlRefusal(html: string): string | null {
  let tags = 0;
  let spans = 0;
  for (const tag of html.matchAll(CELL_TAG)) {
    tags += 1;
    const size = { colspan: 1, rowspan: 1 };
    const seen = new Set<string>();
    for (const attr of tag[0].slice(3, -1).matchAll(ATTRIBUTE)) {
      const name = attr[1]!.toLowerCase();
      // Из повторных атрибутов DOM берёт первый.
      if ((name !== 'colspan' && name !== 'rowspan') || seen.has(name)) continue;
      seen.add(name);
      const value = Number(decodeNumeric(attr[2] ?? attr[3] ?? attr[4] ?? '').trim());
      if (value >= 1) size[name] = value;
    }
    spans += size.colspan * size.rowspan;
  }
  if (html.includes('data-pm-slice')) {
    for (const m of decodeNumeric(html).matchAll(CONTEXT_SPAN)) spans += Number(m[1]);
  }
  if (spans > HTML_MAX_SPAN_SUM) return tooManyCells(spans);
  return tags > HTML_MAX_CELL_TAGS ? tooManyCells(tags) : null;
}
