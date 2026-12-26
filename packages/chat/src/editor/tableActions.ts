// Связь меню таблицы с редактором (UI-SPEC §3, RTE-10…12): что сейчас под курсором, выполнение
// пункта и куда встаёт курсор. Без DOM: проверяется гейтом check-chat-table.mjs.
import type { Editor } from '@tiptap/core';
import {
  TextSelection,
  type EditorState,
  type Selection,
  type Transaction,
} from '@tiptap/pm/state';
import {
  CellSelection,
  isInTable,
  mergeCells,
  selectedRect,
  splitCell,
  TableMap,
  type TableRect,
} from '@tiptap/pm/tables';
import type { TableMenuCtx, TableMenuId } from '../policies/tableMenu';
import { tableStats } from './extensions/limits';

/** Позиции ячеек первой строки внутри таблицы (объединённая — один раз). */
function firstRow(rect: TableRect): number[] {
  return rect.map.cellsInRect({ left: 0, top: 0, right: rect.map.width, bottom: 1 });
}

function isHeaderRow(rect: TableRect): boolean {
  return firstRow(rect).every((pos) => rect.table.nodeAt(pos)?.type.name === 'tableHeader');
}

/** Состояние для меню; `null` — курсор не в таблице. */
export function readTableContext(state: EditorState): TableMenuCtx | null {
  if (!isInTable(state)) return null;
  const rect = selectedRect(state);
  return {
    width: rect.map.width,
    height: rect.map.height,
    cells: tableStats(state.doc).cells,
    selectedRows: rect.bottom - rect.top,
    selectedCols: rect.right - rect.left,
    canMerge: mergeCells(state),
    canSplit: splitCell(state),
    headerRow: isHeaderRow(rect),
  };
}

/**
 * «Строка заголовков» (D-03). Своя правка: `toggleHeaderRow` из prosemirror-tables пропускает
 * первую ячейку, когда первый столбец целиком из заголовков, а у таблицы в одну строку или один
 * столбец это так всегда.
 */
function toggleFirstRow(ed: Editor): boolean {
  return ed.commands.command(({ state, tr }) => {
    if (!isInTable(state)) return false;
    const rect = selectedRect(state);
    const type = state.schema.nodes[isHeaderRow(rect) ? 'tableCell' : 'tableHeader']!;
    for (const pos of firstRow(rect)) {
      const at = rect.tableStart + pos;
      tr.setNodeMarkup(at, type, tr.doc.nodeAt(at)!.attrs);
    }
    return true;
  });
}

/** Курсор в ячейке, занявшей место удалённой (или в ближайшей к краю). */
function neighbour(tr: Transaction, tablePos: number, top: number, left: number): Selection {
  const map = TableMap.get(tr.doc.nodeAt(tablePos)!);
  const row = Math.min(top, map.height - 1);
  const col = Math.min(left, map.width - 1);
  const cell = tablePos + 1 + map.map[row * map.width + col]!;
  return TextSelection.near(tr.doc.resolve(cell + 1), 1);
}

/** Выполнить пункт меню над текущим выделением. Фокус в поле возвращает вызывающий. */
export function runTableAction(ed: Editor, action: TableMenuId): boolean {
  if (!isInTable(ed.state)) return false;
  if (action === 'toggleHeaderRow') return toggleFirstRow(ed);
  const rect = selectedRect(ed.state);
  const tablePos = rect.tableStart - 1;
  if (action === 'deleteRow' || action === 'deleteColumn') {
    const chain = action === 'deleteRow' ? ed.chain().deleteRow() : ed.chain().deleteColumn();
    return chain
      .command(({ tr }) => {
        tr.setSelection(neighbour(tr, tablePos, rect.top, rect.left));
        return true;
      })
      .run();
  }
  if (action === 'deleteTable') {
    return ed
      .chain()
      .deleteTable()
      .command(({ state, tr }) => {
        // Курсор — в абзац на месте таблицы; если там его нет, он появляется.
        if (tr.doc.nodeAt(tablePos)?.type.name !== 'paragraph')
          tr.insert(tablePos, state.schema.nodes.paragraph!.create());
        tr.setSelection(TextSelection.create(tr.doc, tablePos + 1));
        return true;
      })
      .run();
  }
  return ed.commands[action]();
}

/**
 * Куда поставить курсор перед меню по правому клику: `null` — выделение не трогать (щелчок внутри
 * выделенных ячеек или выделенного текста). `cellPos` — позиция ячейки под указателем,
 * `clickPos` — позиция документа под ним.
 */
export function menuSelection(
  state: EditorState,
  cellPos: number,
  clickPos: number | null,
): Selection | null {
  const end = cellPos + (state.doc.nodeAt(cellPos)?.nodeSize ?? 0);
  const at = clickPos !== null && clickPos > cellPos && clickPos < end ? clickPos : cellPos + 1;
  const sel = state.selection;
  const keep =
    sel instanceof CellSelection
      ? sel.ranges.some((r) => at >= r.$from.pos - 1 && at <= r.$to.pos + 1)
      : !sel.empty && at >= sel.from && at <= sel.to;
  if (keep) return null;
  return TextSelection.near(state.doc.resolve(at), 1);
}
