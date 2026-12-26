// Таблицы редактора (Phase 54, RTE-10, RTE-15). Схема строго внутри серверной (`im_doc.rs`):
// `table` только прямым ребёнком `doc`, у ячейки только `colspan` и `rowspan`, ширины столбцов
// не меняются. Движок правки таблиц — `prosemirror-tables` (через `@tiptap/pm/tables`).

import { Extension, Node, type CommandProps } from '@tiptap/core';
import { Table, TableCell, TableHeader, TableRow } from '@tiptap/extension-table';
import type { Node as PmNode, Schema } from '@tiptap/pm/model';
import { TextSelection } from '@tiptap/pm/state';

declare module '@tiptap/core' {
  interface Commands<ReturnType> {
    chatTable: {
      /** Новая таблица с первой строкой-заголовком (D-03); внутри таблицы не выполняется. */
      insertChatTable: (size: { cols: number; rows: number }) => ReturnType;
    };
  }
}

/** Корень документа: `table` не входит в группу `block`, поэтому разрешена только здесь. */
const Doc = Node.create({ name: 'doc', topNode: true, content: '(block | table)+' });

const ChatTable = Table.extend({
  group: '',
  addKeyboardShortcuts() {
    return {
      ...this.parent?.(),
      // В первой ячейке идти некуда: нажатие всё равно поглощается, иначе фокус уйдёт из поля,
      // а список в ячейке потеряет вложенность.
      'Shift-Tab': () => {
        if (!this.editor.isActive('table')) return false;
        this.editor.commands.goToPreviousCell();
        return true;
      },
    };
  },
}).configure({ resizable: false, cellMinWidth: 80 });

/** В ячейке только то, что принимает сервер; `colwidth` и `align` из атрибутов убраны. */
const cellConfig = {
  content: '(paragraph | bulletList | orderedList)+',
  addAttributes(this: { parent?: () => Record<string, unknown> }) {
    const parent = this.parent?.() ?? {};
    return { colspan: parent.colspan, rowspan: parent.rowspan };
  },
};

function buildTable(schema: Schema, cols: number, rows: number): PmNode {
  const content = Array.from({ length: rows }, (_, r) => {
    const type = schema.nodes[r === 0 ? 'tableHeader' : 'tableCell']!;
    const cells = Array.from({ length: cols }, () => type.createAndFill()!);
    return schema.nodes.tableRow!.create(null, cells);
  });
  return schema.nodes.table!.create(null, content);
}

/**
 * Своя вставка вместо штатного `insertTable`: пустой абзац верхнего уровня заменяется, иначе
 * таблица встаёт после блока верхнего уровня, в котором стоит курсор (штатная команда при курсоре
 * в списке ставит её перед списком).
 */
const ChatTableCommands = Extension.create({
  name: 'chatTableCommands',

  addCommands() {
    return {
      insertChatTable:
        ({ cols, rows }: { cols: number; rows: number }) =>
        ({ state, tr, dispatch }: CommandProps): boolean => {
          const { $from, to } = tr.selection;
          if (cols < 1 || rows < 1) return false;
          for (let d = $from.depth; d > 0; d--) {
            if ($from.node(d).type.name === 'table') return false;
          }
          if (!dispatch) return true;
          const table = buildTable(state.schema, cols, rows);
          const empty =
            $from.depth === 1 &&
            $from.parent.type.name === 'paragraph' &&
            $from.parent.content.size === 0;
          // Глубина 0 — выделен блок-атом или «курсор в промежутке»: таблица встаёт после него.
          const at = empty ? $from.before(1) : $from.depth > 0 ? $from.after(1) : to;
          if (empty) tr.replaceWith(at, $from.after(1), table);
          else tr.insert(at, table);
          // +4: table > tableRow > ячейка > paragraph.
          tr.setSelection(TextSelection.create(tr.doc, at + 4)).scrollIntoView();
          return true;
        },
    };
  },
});

export const tableExtensions = [
  Doc,
  ChatTable,
  TableRow,
  TableHeader.extend(cellConfig),
  TableCell.extend(cellConfig),
  ChatTableCommands,
];
