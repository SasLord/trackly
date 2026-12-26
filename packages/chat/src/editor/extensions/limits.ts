import { Extension } from '@tiptap/core';
import type { Node as PmNode } from '@tiptap/pm/model';
import { Plugin, PluginKey, type Transaction } from '@tiptap/pm/state';
import { TableMap } from '@tiptap/pm/tables';

/** Зеркало `MAX_DEPTH` из crates/trackly-core/src/domain/im_doc.rs: глубина дерева, `doc` = 1. */
export const MAX_DEPTH = 12;
/** Зеркало `MAX_NODES` из im_doc.rs: узлы, включая `doc` и text-узлы (метки не считаются). */
export const MAX_NODES = 5000;

/** Зеркала `MAX_TABLE_*` и `MAX_TABLES` из im_doc.rs (D-06, D-24). */
export const MAX_TABLE_COLS = 20;
export const MAX_TABLE_ROWS = 100;
/** Площадь сеток всех таблиц сообщения (строки на столбцы после раскладки). */
export const MAX_TABLE_CELLS = 500;
export const MAX_TABLES = 5;

/** Узлы, которых сервер не принимает нигде внутри ячейки (зеркало `walk` из im_doc.rs). */
const NOT_IN_CELL = new Set(['heading', 'blockquote', 'codeBlock', 'table', 'attachment']);

export type LimitReason =
  | 'depth'
  | 'nodes'
  | 'tableCols'
  | 'tableRows'
  | 'tableCells'
  | 'tables'
  | 'cellContent';

export interface TableSize {
  cols: number;
  rows: number;
}

export interface TableStats {
  /** По одной записи на таблицу документа. */
  tables: TableSize[];
  /** Суммарная площадь сеток. */
  cells: number;
}

function tableSize(table: PmNode): TableSize {
  let widest = 0;
  table.forEach((row) => {
    let width = 0;
    row.forEach((cell) => {
      width += Number(cell.attrs['colspan']) || 1;
    });
    widest = Math.max(widest, width);
  });
  // Заведомо непомерную сетку не раскладываем: `TableMap` выделяет массив ширина на высоту,
  // а `colspan` из вставки ничем не ограничен.
  if (widest > MAX_TABLE_COLS || table.childCount > MAX_TABLE_ROWS)
    return { cols: widest, rows: table.childCount };
  const map = TableMap.get(table);
  return { cols: map.width, rows: map.height };
}

/** Размеры таблиц документа так, как их посчитает сервер. */
export function tableStats(doc: PmNode): TableStats {
  const tables: TableSize[] = [];
  let cells = 0;
  doc.descendants((node) => {
    if (node.type.name !== 'table') return true;
    const size = tableSize(node);
    tables.push(size);
    cells += size.cols * size.rows;
    return true;
  });
  return { tables, cells };
}

/** Какой лимит документа нарушен (сервер всё равно отклонит такой документ целиком). */
export function docLimitViolation(doc: PmNode): LimitReason | null {
  let nodes = 0;
  let badCell = false;
  const depthOf = (n: PmNode, depth: number, inCell: boolean): number => {
    nodes += 1;
    const name = n.type.name;
    if (inCell && NOT_IN_CELL.has(name)) badCell = true;
    const childInCell = inCell || name === 'tableCell' || name === 'tableHeader';
    let max = depth;
    n.forEach((child) => {
      max = Math.max(max, depthOf(child, depth + 1, childInCell));
    });
    return max;
  };
  if (depthOf(doc, 1, false) > MAX_DEPTH) return 'depth';
  if (nodes > MAX_NODES) return 'nodes';
  if (badCell) return 'cellContent';
  const { tables, cells } = tableStats(doc);
  if (tables.length > MAX_TABLES) return 'tables';
  if (tables.some((t) => t.rows > MAX_TABLE_ROWS)) return 'tableRows';
  if (tables.some((t) => t.cols > MAX_TABLE_COLS)) return 'tableCols';
  return cells > MAX_TABLE_CELLS ? 'tableCells' : null;
}

export interface LimitsOptions {
  /** Подсказка «Слишком много вложенности» и т. п.; вызывается при отклонении транзакции. */
  onLimit: ((reason: LimitReason) => void) | null;
}

/**
 * Редактор не производит документ глубже 12 уровней, больше 5000 узлов (T-49-09-5) или с таблицей
 * за пределами D-06: такая транзакция отклоняется (в том числе вставка), документ остаётся прежним.
 */
export const Limits = Extension.create<LimitsOptions>({
  name: 'chatLimits',

  addOptions() {
    return { onLimit: null };
  },

  addProseMirrorPlugins() {
    const onLimit = this.options.onLimit;
    return [
      new Plugin({
        key: new PluginKey('chatLimits'),
        filterTransaction(tr: Transaction): boolean {
          if (!tr.docChanged) return true;
          const reason = docLimitViolation(tr.doc);
          if (reason === null) return true;
          onLimit?.(reason);
          return false;
        },
      }),
    ];
  },
});
