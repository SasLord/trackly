import type { Editor } from '@tiptap/core';
import { MAX_INDENT } from './extensions/indent';
import { MAX_TABLE_CELLS, MAX_TABLES, tableStats } from './extensions/limits';

/** Кнопки, у которых есть состояние «нажата» (активный формат под курсором). */
export const PRESSABLE = new Set([
  'bold',
  'italic',
  'underline',
  'strike',
  'superscript',
  'subscript',
  'bulletList',
  'orderedList',
  'blockquote',
  'link',
  'code',
  'codeBlock',
]);

export interface ToolbarState {
  active: Record<string, boolean>;
  disabled: Record<string, boolean>;
  /** Причина неактивности (title кнопки или пункта); есть только у «объяснимо» неактивных. */
  reason: Record<string, string>;
  /** Ячеек во всех таблицах сообщения: по нему сетка гасит лишние размеры. */
  tableCells: number;
  /** 0 — обычный текст, 1..6 — заголовок. */
  heading: number;
  align: 'left' | 'center' | 'right';
}

export const EMPTY_STATE: ToolbarState = {
  active: {},
  disabled: {},
  reason: {},
  tableCells: 0,
  heading: 0,
  align: 'left',
};

/** Кнопки и пункты, чей результат в ячейке сервер отклонит (D-09). */
const NOT_IN_CELL: [string, string][] = [
  ['blockquote', 'Цитата'],
  ['codeBlock', 'Блок кода'],
  ...[1, 2, 3, 4, 5, 6].map((l): [string, string] => [`h${l}`, `Заголовок ${l}`]),
];

/** Курсор или любой конец выделения (в том числе выделения ячеек) внутри таблицы. */
function touchesTable(ed: Editor): boolean {
  const { $from, $to } = ed.state.selection;
  return [$from, $to].some(($pos) => {
    for (let d = $pos.depth; d > 0; d -= 1) if ($pos.node(d).type.name === 'table') return true;
    return false;
  });
}

/** Почему новую таблицу вставить нельзя (UI-SPEC §1.1); null — можно. */
function tableBlockReason(inTable: boolean, tables: number, cells: number): string | null {
  if (inTable) return 'Таблица внутри таблицы не вставляется';
  if (tables >= MAX_TABLES) return `Не больше ${MAX_TABLES} таблиц в сообщении`;
  // Минимальная таблица — 1×2: заголовок и одна строка.
  if (cells + 2 > MAX_TABLE_CELLS) return `Не больше ${MAX_TABLE_CELLS} ячеек в сообщении`;
  return null;
}

/** Снимок состояния панели по редактору: что нажато и что недоступно (границы отступа 0..4). */
export function readToolbarState(ed: Editor | null): ToolbarState {
  if (!ed || ed.isDestroyed) return EMPTY_STATE;
  const active: Record<string, boolean> = {};
  for (const id of PRESSABLE) active[id] = ed.isActive(id);
  let heading = 0;
  for (let l = 1; l <= 6; l += 1) if (ed.isActive('heading', { level: l })) heading = l;
  let align: ToolbarState['align'] = 'left';
  if (ed.isActive({ textAlign: 'center' })) align = 'center';
  else if (ed.isActive({ textAlign: 'right' })) align = 'right';
  const disabled: Record<string, boolean> = {};
  if (ed.isActive('listItem')) {
    disabled.indent = !ed.can().sinkListItem('listItem');
    disabled.outdent = !ed.can().liftListItem('listItem');
  } else {
    const raw = ed.state.selection.$from.parent.attrs.indent;
    const level = typeof raw === 'number' ? raw : 0;
    disabled.indent = level >= MAX_INDENT;
    disabled.outdent = level <= 0;
  }
  const reason: Record<string, string> = {};
  const inTable = touchesTable(ed);
  const stats = tableStats(ed.state.doc);
  const why = tableBlockReason(inTable, stats.tables.length, stats.cells);
  if (why !== null) reason.table = why;
  if (inTable) {
    for (const [id, label] of NOT_IN_CELL) reason[id] = `${label} — в ячейке таблицы недоступно`;
  }
  for (const id of Object.keys(reason)) disabled[id] = true;
  return { active, disabled, reason, tableCells: stats.cells, heading, align };
}

/** Выполнить команду панели или плавающего меню; фокус возвращается в поле. */
export function runToolbarCommand(ed: Editor | null, id: string, onLink: () => void): void {
  if (!ed || ed.isDestroyed) return;
  const c = ed.chain().focus();
  switch (id) {
    case 'bold':
      c.toggleBold().run();
      return;
    case 'italic':
      c.toggleItalic().run();
      return;
    case 'underline':
      c.toggleUnderline().run();
      return;
    case 'strike':
      c.toggleStrike().run();
      return;
    // Верхний и нижний индекс взаимоисключающие: парный снимается явно.
    case 'superscript':
      c.unsetSubscript().toggleSuperscript().run();
      return;
    case 'subscript':
      c.unsetSuperscript().toggleSubscript().run();
      return;
    case 'bulletList':
      c.toggleBulletList().run();
      return;
    case 'orderedList':
      c.toggleOrderedList().run();
      return;
    case 'blockquote':
      c.toggleBlockquote().run();
      return;
    case 'indent':
      if (ed.isActive('listItem')) c.sinkListItem('listItem').run();
      else c.indent().run();
      return;
    case 'outdent':
      if (ed.isActive('listItem')) c.liftListItem('listItem').run();
      else c.outdent().run();
      return;
    case 'link':
      onLink();
      return;
    case 'code':
      c.toggleCode().run();
      return;
    case 'codeBlock':
      c.toggleCodeBlock().run();
      return;
    case 'align:left':
    case 'align:center':
    case 'align:right':
      c.setTextAlign(id.slice('align:'.length)).run();
      return;
    default:
      if (id === 'h0') c.setParagraph().run();
      else if (/^h[1-6]$/.test(id))
        c.setHeading({ level: Number(id.slice(1)) as 1 | 2 | 3 | 4 | 5 | 6 }).run();
  }
}
