import { Extension, type CommandProps } from '@tiptap/core';
import type { Node as PmNode } from '@tiptap/pm/model';

/** Верхняя граница отступа; совпадает с `MAX_INDENT` в crates/trackly-core/src/domain/im_doc.rs. */
export const MAX_INDENT = 4;

declare module '@tiptap/core' {
  interface Commands<ReturnType> {
    indent: {
      indent: () => ReturnType;
      outdent: () => ReturnType;
    };
  }
}

const TYPES = ['paragraph', 'heading'];

function clamp(n: number): number {
  return Math.min(MAX_INDENT, Math.max(0, n));
}

/**
 * Отступ абзаца и заголовка 0..4; в списках Tab/Shift+Tab остаются вложенностью, в таблице
 * переходят по ячейкам (D-04).
 */
export const Indent = Extension.create({
  name: 'indent',

  addGlobalAttributes() {
    return [
      {
        types: TYPES,
        attributes: {
          indent: {
            default: 0,
            parseHTML: (el: HTMLElement) =>
              clamp(Number.parseInt(el.dataset.indent ?? '0', 10) || 0),
            renderHTML: (attrs: Record<string, unknown>) => {
              const n = typeof attrs.indent === 'number' ? attrs.indent : 0;
              return n > 0 ? { 'data-indent': String(n) } : {};
            },
          },
        },
      },
    ];
  },

  addCommands() {
    const shift =
      (delta: number) =>
      () =>
      ({ state, tr, dispatch }: CommandProps): boolean => {
        let changed = false;
        state.doc.nodesBetween(
          state.selection.from,
          state.selection.to,
          (node: PmNode, pos: number) => {
            if (!TYPES.includes(node.type.name)) return true;
            const cur = typeof node.attrs.indent === 'number' ? node.attrs.indent : 0;
            const next = clamp(cur + delta);
            if (next !== cur) {
              tr.setNodeMarkup(pos, undefined, { ...node.attrs, indent: next });
              changed = true;
            }
            return false;
          },
        );
        if (changed && dispatch) dispatch(tr);
        return changed;
      };
    return {
      indent: shift(1),
      outdent: shift(-1),
    };
  },

  addKeyboardShortcuts() {
    return {
      Tab: () => {
        if (this.editor.isActive('table')) return false;
        if (this.editor.isActive('listItem')) return false;
        this.editor.commands.indent();
        return true;
      },
      'Shift-Tab': () => {
        if (this.editor.isActive('table')) return false;
        if (this.editor.isActive('listItem')) return false;
        this.editor.commands.outdent();
        return true;
      },
    };
  },
});
