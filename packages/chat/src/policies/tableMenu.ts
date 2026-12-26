// Пункты меню таблицы (UI-SPEC §3, D-02, D-03, D-07; RTE-10…12). Чистая функция: состояние
// редактора читает `editor/tableActions.ts`. Идентификатор пункта — имя команды редактора.
import { MAX_TABLE_CELLS, MAX_TABLE_COLS, MAX_TABLE_ROWS } from '../editor/extensions/limits';

export type TableMenuId =
  | 'addRowBefore'
  | 'addRowAfter'
  | 'addColumnBefore'
  | 'addColumnAfter'
  | 'deleteRow'
  | 'deleteColumn'
  | 'mergeCells'
  | 'splitCell'
  | 'toggleHeaderRow'
  | 'deleteTable';

export interface TableMenuItem {
  id: TableMenuId;
  label: string;
  disabled?: boolean;
  /** Причина неактивности, видна под подписью. */
  hint?: string;
  checked?: boolean;
  danger?: boolean;
  icon?: 'trash';
  separatorBefore?: boolean;
}

export interface TableMenuCtx {
  /** Столбцов в таблице под курсором. */
  width: number;
  /** Строк в таблице под курсором. */
  height: number;
  /** Площадь сеток всех таблиц сообщения. */
  cells: number;
  /** Сколько строк и столбцов захватывает выделение (объединённая ячейка — несколько). */
  selectedRows: number;
  selectedCols: number;
  canMerge: boolean;
  canSplit: boolean;
  /** Первая строка целиком из ячеек-заголовков. */
  headerRow: boolean;
}

const TOO_MANY_CELLS = `Не больше ${MAX_TABLE_CELLS} ячеек в сообщении`;

/** Пункт с причиной неактивен; без причины — доступен. */
function item(
  id: TableMenuId,
  label: string,
  hint: string | null,
  extra: Partial<TableMenuItem> = {},
): TableMenuItem {
  return { id, label, ...(hint === null ? {} : { disabled: true, hint }), ...extra };
}

export function tableMenuItems(ctx: TableMenuCtx): TableMenuItem[] {
  // Новая строка добавляет `width` ячеек площади, новый столбец — `height`.
  const noRow =
    ctx.height >= MAX_TABLE_ROWS
      ? `Не больше ${MAX_TABLE_ROWS} строк`
      : ctx.cells + ctx.width > MAX_TABLE_CELLS
        ? TOO_MANY_CELLS
        : null;
  const noCol =
    ctx.width >= MAX_TABLE_COLS
      ? `Не больше ${MAX_TABLE_COLS} столбцов`
      : ctx.cells + ctx.height > MAX_TABLE_CELLS
        ? TOO_MANY_CELLS
        : null;
  return [
    item('addRowBefore', 'Вставить строку выше', noRow),
    item('addRowAfter', 'Вставить строку ниже', noRow),
    item('addColumnBefore', 'Вставить столбец слева', noCol),
    item('addColumnAfter', 'Вставить столбец справа', noCol),
    item(
      'deleteRow',
      ctx.selectedRows > 1 ? 'Удалить строки' : 'Удалить строку',
      ctx.selectedRows >= ctx.height ? 'Единственная строка — удалите таблицу' : null,
      { separatorBefore: true },
    ),
    item(
      'deleteColumn',
      ctx.selectedCols > 1 ? 'Удалить столбцы' : 'Удалить столбец',
      ctx.selectedCols >= ctx.width ? 'Единственный столбец — удалите таблицу' : null,
    ),
    item(
      'mergeCells',
      'Объединить ячейки',
      ctx.canMerge ? null : 'Выделите несколько соседних ячеек',
      { separatorBefore: true },
    ),
    item('splitCell', 'Разъединить ячейку', ctx.canSplit ? null : 'Ячейка не объединена'),
    item('toggleHeaderRow', 'Строка заголовков', null, {
      checked: ctx.headerRow,
      separatorBefore: true,
    }),
    item('deleteTable', 'Удалить таблицу', null, {
      danger: true,
      icon: 'trash',
      separatorBefore: true,
    }),
  ];
}
