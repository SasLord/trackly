// Вставка таблиц (Phase 54, RTE-14; D-08, D-10…D-13, D-22). В граф schema.ts не входит:
// подключается в Editor.svelte, приоритет выше `Table`, чтобы идти раньше tableEditing.
// Транзакции строятся функцией от EditorState, их исполняет гейт check-chat-table.

import { Extension } from '@tiptap/core';
import { Fragment, Slice, type Node as PmNode, type Schema } from '@tiptap/pm/model';
import { closeHistory } from '@tiptap/pm/history';
import { EditorState, Plugin, PluginKey, Selection, type Transaction } from '@tiptap/pm/state';
import { CellSelection, isInTable, tableEditing } from '@tiptap/pm/tables';
import type { EditorView } from '@tiptap/pm/view';
import { prepareGrid, refusalText, type Grid } from '../../policies/tableGrid';
import { docLimitViolation, tableStats, type LimitReason } from './limits';
import { refusedPaste } from './paste';

export type TablePastePlan =
  /** Таблиц в срезе нет или вставку ведёт редактор сам. */
  | { kind: 'pass' }
  /** Документ не меняется; `text` — для пределов таблиц, иначе причина для `limitText`. */
  | { kind: 'refuse'; reason: LimitReason; text: string | null }
  /** `second` строится на состоянии ПОСЛЕ `first`: это отдельный шаг отмены (D-13). */
  | { kind: 'apply'; first: Transaction; second: ((state: EditorState) => Transaction) | null };

const role = (node: PmNode | null): string => String(node?.type.spec['tableRole'] ?? '');
const isTable = (node: PmNode): boolean => role(node) === 'table';
const isBlankParagraph = (node: PmNode): boolean =>
  node.type.name === 'paragraph' && node.content.size === 0;

const nodesOf = (fragment: Fragment): PmNode[] => {
  const out: PmNode[] = [];
  fragment.forEach((node) => out.push(node));
  return out;
};

/** Срез из строк или ячеек: копия выделения ячеек внутри редактора. */
function isCellsSlice(slice: Slice): boolean {
  const first = role(slice.content.firstChild);
  return first === 'row' || first === 'cell' || first === 'header_cell';
}

/** Ровно одна таблица, кроме неё только пустые абзацы (так кладёт Office). */
function isPureTable(slice: Slice): boolean {
  const nodes = nodesOf(slice.content);
  return (
    nodes.filter(isTable).length === 1 && nodes.every((n) => isTable(n) || isBlankParagraph(n))
  );
}

/**
 * Текст, скопированный внутри одной ячейки, приходит из data-pm-slice завёрнутым в
 * table > row > cell: это содержимое ячейки, а не таблица.
 */
function unwrapCellText(slice: Slice): Slice {
  if (slice.openStart < 4 || slice.openEnd < 4) return slice;
  let content = slice.content;
  for (const depth of ['table', 'row', 'cell']) {
    const node: PmNode | null = content.childCount === 1 ? content.firstChild : null;
    if (node === null || !role(node).endsWith(depth)) return slice;
    content = node.content;
  }
  return new Slice(content, slice.openStart - 3, slice.openEnd - 3);
}

/** Строки или ячейки без таблицы (вставка вне таблицы) — в таблицу. */
function wrapCells(slice: Slice, schema: Schema): Slice {
  if (!isCellsSlice(slice)) return slice;
  const rows =
    role(slice.content.firstChild) === 'row'
      ? slice.content
      : Fragment.from(schema.nodes['tableRow']!.create(null, slice.content));
  return new Slice(Fragment.from(schema.nodes['table']!.create(null, rows)), 0, 0);
}

/** Нет ни текста, ни картинок, упоминаний и эмодзи. */
function isEmptyCell(cell: PmNode): boolean {
  let empty = true;
  cell.descendants((node) => {
    if (node.isText) {
      if (/\S/u.test(node.text ?? '')) empty = false;
    } else if (
      (node.isInline && node.type.name !== 'hardBreak') ||
      node.type.name === 'attachment'
    ) {
      empty = false;
    }
    return empty;
  });
  return empty;
}

function toGrid(table: PmNode): Grid<PmNode> {
  return nodesOf(table.content).map((row) =>
    nodesOf(row.content).map((cell) => ({
      colspan: Number(cell.attrs['colspan']) || 1,
      rowspan: Number(cell.attrs['rowspan']) || 1,
      empty: isEmptyCell(cell),
      header: cell.type.name === 'tableHeader',
      data: cell,
    })),
  );
}

function fromGrid(schema: Schema, grid: Grid<PmNode>): PmNode {
  const rows = grid.map((cells) =>
    schema.nodes['tableRow']!.create(
      null,
      cells.map(({ colspan, rowspan, header, data }) => {
        const attrs = { colspan, rowspan };
        if (data !== null) return data.type.create(attrs, data.content);
        return schema.nodes[header ? 'tableHeader' : 'tableCell']!.createAndFill(attrs)!;
      }),
    ),
  );
  return schema.nodes['table']!.create(null, rows);
}

/** Площадь по присланным span: для сетки, которую не стали раскладывать. */
function spanArea(table: PmNode): number {
  let area = 0;
  table.descendants((node) => {
    if (!role(node).endsWith('cell')) return true;
    area += (Number(node.attrs['colspan']) || 1) * (Number(node.attrs['rowspan']) || 1);
    return false;
  });
  return area;
}

/** Блоки, которых в ячейке не бывает (D-09): абзацами, цитата снимается, вложение убирается. */
function cellBlocks(fragment: Fragment, schema: Schema): PmNode[] {
  const paragraph = schema.nodes['paragraph']!;
  return nodesOf(fragment).flatMap((node) => {
    switch (node.type.name) {
      case 'heading':
        return [
          paragraph.create(
            { textAlign: node.attrs['textAlign'] as unknown },
            node.content,
            node.marks,
          ),
        ];
      case 'codeBlock':
        return node.textContent
          .split('\n')
          .map((line) => paragraph.create(null, line === '' ? null : schema.text(line)));
      case 'blockquote':
        return cellBlocks(node.content, schema);
      case 'attachment':
        return [];
      default:
        // Таблицы остаются: их разворачивает план вставки.
        if (node.isLeaf || node.isTextblock || isTable(node)) return [node];
        return [node.copy(Fragment.from(cellBlocks(node.content, schema)))];
    }
  });
}

/** Открытая глубина уменьшается на число снятых цитат на этом краю. */
function openDepth(fragment: Fragment, depth: number, side: 'firstChild' | 'lastChild'): number {
  let node = fragment[side];
  let out = depth;
  for (let d = 0; d < depth && node !== null; d++, node = node[side]) {
    if (node.type.name === 'blockquote') out -= 1;
  }
  return out;
}

function cellSafe(slice: Slice): Slice {
  const first = slice.content.firstChild;
  if (first === null || isCellsSlice(slice) || isPureTable(slice)) return slice;
  const content = Fragment.from(cellBlocks(slice.content, first.type.schema));
  if (content.childCount === 0) return Slice.empty;
  return new Slice(
    content,
    openDepth(slice.content, slice.openStart, 'firstChild'),
    openDepth(slice.content, slice.openEnd, 'lastChild'),
  );
}

/**
 * Срез из буфера до вставки: сетки выровнены и обрезаны (D-10, D-11), пустые абзацы вокруг
 * одинокой таблицы сняты, в ячейку не идут недопустимые блоки. `refusal` — сетка непомерна.
 */
export function adaptSlice(
  source: Slice,
  state: EditorState,
): { slice: Slice } | { refusal: string } {
  let out = unwrapCellText(source);
  if (isCellsSlice(out)) {
    // Копию ячеек в таблице разбирает сам prosemirror-tables.
    if (isInTable(state)) return { slice: out };
    out = wrapCells(out, state.schema);
  }
  const nodes = nodesOf(out.content);
  if (nodes.some(isTable)) {
    const next: PmNode[] = [];
    for (const node of nodes) {
      if (!isTable(node)) {
        next.push(node);
        continue;
      }
      const grid = prepareGrid(toGrid(node));
      if (grid === null) {
        const cells = spanArea(node);
        return { refusal: refusalText({ cols: 0, rows: 0, tables: 0, cells }) ?? '' };
      }
      if ((grid[0]?.length ?? 0) > 0) next.push(fromGrid(state.schema, grid));
    }
    // Таблица на краю среза закрывается: сетка собрана заново целиком.
    out = new Slice(
      Fragment.from(next),
      isTable(nodes[0]!) ? 0 : out.openStart,
      isTable(nodes.at(-1)!) ? 0 : out.openEnd,
    );
    if (isPureTable(out)) out = new Slice(Fragment.from(next.filter(isTable)), 0, 0);
  }
  return { slice: isInTable(state) ? cellSafe(out) : out };
}

/** Вставка — свой шаг отмены; meta `paste` включает автоссылки, как при обычной вставке. */
function pasteStep(tr: Transaction): Transaction {
  return closeHistory(tr).setMeta('paste', true).scrollIntoView();
}

/** Всё или ничего (D-08): пределы обоих шагов проверяются до первого dispatch. */
function checked(
  first: Transaction,
  second: ((state: EditorState) => Transaction) | null,
): TablePastePlan {
  const docs = [first.doc];
  // Итоговый документ первым: причина называет его числа.
  if (second !== null) docs.unshift(second(EditorState.create({ doc: first.doc })).doc);
  for (const doc of docs) {
    const reason = docLimitViolation(doc);
    if (reason === null) continue;
    const { tables, cells } = tableStats(doc);
    const text = reason.startsWith('table')
      ? refusalText({
          cols: Math.max(0, ...tables.map((t) => t.cols)),
          rows: Math.max(0, ...tables.map((t) => t.rows)),
          cells,
          tables: tables.length,
        })
      : null;
    return { kind: 'refuse', reason, text };
  }
  return { kind: 'apply', first: pasteStep(first), second };
}

/** Таблица текстом: по абзацу на строку, ячейки через табуляцию; начертания сохраняются. */
function textRows(table: PmNode): PmNode[] {
  const { schema } = table.type;
  const inline = (node: PmNode): PmNode => {
    if (node.isText) return schema.text(node.text!.replace(/[\t\n]/gu, ' '), node.marks);
    return node.type.name === 'hardBreak' ? schema.text(' ') : node;
  };
  return nodesOf(table.content).map((row) => {
    const parts: PmNode[] = [];
    nodesOf(row.content).forEach((cell, index) => {
      if (index > 0) parts.push(schema.text('\t'));
      let started = false;
      cell.descendants((node) => {
        if (!node.isTextblock) return true;
        if (started) parts.push(schema.text(' '));
        started = true;
        node.forEach((child) => parts.push(inline(child)));
        return false;
      });
    });
    return schema.nodes['paragraph']!.create(null, Fragment.from(parts));
  });
}

/** Заполнение ячеек от курсора (D-12, D-22): штатный обработчик, но с проверкой до отправки. */
function fillCells(state: EditorState, slice: Slice): TablePastePlan {
  let built: Transaction | null = null;
  const view = {
    state,
    dispatch: (tr: Transaction) => {
      built = tr;
    },
  } as unknown as EditorView;
  const plugin = tableEditing();
  plugin.props.handlePaste?.call(plugin, view, null as never, slice);
  return built === null ? { kind: 'pass' } : checked(built, null);
}

/** Смешанный срез в ячейке: весь текст абзацами в текущую ячейку, таблица-приёмник цела. */
function insertIntoCell(state: EditorState, slice: Slice): TablePastePlan {
  const blocks = nodesOf(slice.content).flatMap((n) => (isTable(n) ? textRows(n) : [n]));
  const tr = state.tr;
  const { selection } = state;
  if (selection instanceof CellSelection) {
    const $anchor = selection.$anchorCell;
    const end = $anchor.pos + $anchor.nodeAfter!.nodeSize - 1;
    tr.setSelection(Selection.findFrom(tr.doc.resolve(end), -1, true)!);
  }
  tr.replaceSelection(new Slice(Fragment.from(blocks), slice.openStart, slice.openEnd));
  return checked(tr, null);
}

interface Group {
  table: PmNode;
  rows: PmNode[];
}

/** Как у insertChatTable: пустой абзац верхнего уровня заменяется, иначе после блока. */
function insertBlocks(tr: Transaction, blocks: PmNode[]): void {
  const { $from, to } = tr.selection;
  const empty = $from.depth === 1 && isBlankParagraph($from.parent);
  const at = empty ? $from.before(1) : $from.depth > 0 ? $from.after(1) : to;
  const content = Fragment.from(blocks);
  if (empty) tr.replaceWith(at, $from.after(1), content);
  else tr.insert(at, content);
  tr.setSelection(Selection.findFrom(tr.doc.resolve(at + content.size), -1, true)!);
}

/** Позиции абзацев-строк; null — вставка положила их не прямо в документ. */
function findRows(doc: PmNode, groups: Group[]): { from: number; to: number }[] | null {
  const at = new Map<PmNode, number>();
  doc.forEach((node, offset) => at.set(node, offset));
  if (!groups.every((g) => g.rows.every((row) => at.has(row)))) return null;
  return groups.map(({ rows }) => ({
    from: at.get(rows[0]!)!,
    to: at.get(rows.at(-1)!)! + rows.at(-1)!.nodeSize,
  }));
}

/**
 * Строки первого шага на актуальном документе; null — их там нет. Плагины после первого шага
 * могли заменить узлы без смены текста (linkify вешает ссылку) и сдвинуть их: тогда строки ищутся
 * по тексту, из совпадений берётся ближайшее к прежнему месту (`planned`).
 */
function refindRows(
  doc: PmNode,
  groups: Group[],
  planned: { from: number; to: number }[],
): { from: number; to: number }[] | null {
  const same = findRows(doc, groups);
  if (same !== null) return same;
  const tops: { node: PmNode; from: number }[] = [];
  doc.forEach((node, from) => tops.push({ node, from }));
  const like = (a: PmNode, b: PmNode): boolean =>
    a.type === b.type && a.content.size === b.content.size && a.textContent === b.textContent;
  const out: { from: number; to: number }[] = [];
  let start = 0;
  for (const [i, { rows }] of groups.entries()) {
    const near = (k: number): number => Math.abs(tops[k]!.from - planned[i]!.from);
    let best = -1;
    for (let k = start; k + rows.length <= tops.length; k++) {
      if (!rows.every((row, j) => like(tops[k + j]!.node, row))) continue;
      if (best < 0 || near(k) < near(best)) best = k;
    }
    if (best < 0) return null;
    const last = tops[best + rows.length - 1]!;
    out.push({ from: tops[best]!.from, to: last.from + last.node.nodeSize });
    start = best + rows.length;
  }
  return out;
}

/** Вставка вне таблицы: сначала текст строками, потом замена этих строк таблицами (D-13). */
function insertOutside(state: EditorState, slice: Slice): TablePastePlan {
  const groups: Group[] = [];
  const blocks = nodesOf(slice.content).flatMap((node) => {
    if (!isTable(node)) return [node];
    const rows = textRows(node);
    groups.push({ table: node, rows });
    return rows;
  });
  // Кроме таблиц ничего нет — вставка блоком; пустые абзацы вокруг не нужны.
  const onlyTables = nodesOf(slice.content).every((n) => isTable(n) || isBlankParagraph(n));
  const alone = onlyTables ? groups.flatMap((g) => g.rows) : blocks;

  const start = (): Transaction => {
    const tr = state.tr;
    if (!tr.selection.empty) tr.deleteSelection();
    return tr;
  };
  let tr = start();
  let ranges: { from: number; to: number }[] | null = null;
  if (!onlyTables && tr.selection.$from.depth === 1) {
    tr.replaceSelection(new Slice(Fragment.from(blocks), slice.openStart, slice.openEnd));
    ranges = findRows(tr.doc, groups);
    if (ranges === null) tr = start();
  }
  if (ranges === null) {
    // Из списка и цитаты таблица выходит за блок верхнего уровня.
    insertBlocks(tr, alone);
    ranges = findRows(tr.doc, groups);
  }
  if (ranges === null) return { kind: 'pass' };

  const planned = ranges;
  return checked(tr, (current) => {
    const next = current.tr;
    // Ревью 54, WR-04: позиции берутся с актуального документа, а не с `first`.
    const places = refindRows(current.doc, groups, planned);
    if (places === null) return next;
    const cursor = current.selection.from;
    const inside = places.findIndex((r) => cursor > r.from && cursor < r.to);
    for (let i = places.length - 1; i >= 0; i--) {
      next.replaceWith(places[i]!.from, places[i]!.to, groups[i]!.table);
    }
    if (inside >= 0) {
      const end = next.mapping.map(places[inside]!.from, -1) + groups[inside]!.table.nodeSize;
      next.setSelection(Selection.findFrom(next.doc.resolve(end - 1), -1, true)!);
    }
    return next;
  });
}

/** Что сделать с приведённым (`adaptSlice`) срезом. */
export function planTablePaste(state: EditorState, slice: Slice): TablePastePlan {
  const hasTable = nodesOf(slice.content).some(isTable);
  if (isInTable(state)) {
    if (isCellsSlice(slice) || isPureTable(slice)) return fillCells(state, slice);
    return hasTable ? insertIntoCell(state, slice) : { kind: 'pass' };
  }
  return hasTable ? insertOutside(state, slice) : { kind: 'pass' };
}

export interface TablePasteOptions {
  /** Отказ по пределу таблиц (UI-SPEC §6). */
  onRefuse: ((text: string) => void) | null;
  /** Прочие лимиты документа: depth, nodes, cellContent. */
  onLimit: ((reason: LimitReason) => void) | null;
}

export const TablePaste = Extension.create<TablePasteOptions>({
  name: 'chatTablePaste',
  priority: 200,

  addOptions() {
    return { onRefuse: null, onLimit: null };
  },

  addProseMirrorPlugins() {
    const { onRefuse, onLimit } = this.options;
    return [
      new Plugin({
        key: new PluginKey('chatTablePaste'),
        props: {
          transformPasted(slice: Slice, view: EditorView): Slice {
            const adapted = adaptSlice(slice, view.state);
            if ('slice' in adapted) return adapted.slice;
            refusedPaste.add(view);
            onRefuse?.(adapted.refusal);
            return Slice.empty;
          },
          handlePaste(view: EditorView, _event: unknown, slice: Slice): boolean {
            // Отказ уже объявлен: пустой срез не должен стереть выделенное.
            if (refusedPaste.delete(view)) return true;
            const plan = planTablePaste(view.state, slice);
            if (plan.kind === 'pass') return false;
            if (plan.kind === 'refuse') {
              if (plan.text !== null) onRefuse?.(plan.text);
              else onLimit?.(plan.reason);
              return true;
            }
            const before = view.state.doc;
            view.dispatch(plan.first);
            // Отклонённый filterTransaction первый шаг: второго нет, чужие абзацы не трогаем.
            // Сравнение с `first.doc` не годится: linkify меняет документ и после принятого шага.
            if (plan.second !== null && view.state.doc !== before) {
              view.dispatch(pasteStep(plan.second(view.state)));
            }
            return true;
          },
        },
      }),
    ];
  },
});
