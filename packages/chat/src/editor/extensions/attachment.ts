import { Node, mergeAttributes } from '@tiptap/core';

/**
 * Чип файла: блочный атом `{attachmentId}`. Пользователь его в поле ввода не видит (чипы рисует
 * отдельный UI плана 12); узел нужен схеме и `toWireDoc`.
 */
export const Attachment = Node.create({
  name: 'attachment',
  group: 'block',
  atom: true,
  selectable: true,

  addAttributes() {
    return {
      attachmentId: {
        default: null,
        parseHTML: (el: HTMLElement) => {
          const n = Number.parseInt(el.dataset.attachmentId ?? '', 10);
          return Number.isFinite(n) && n > 0 ? n : null;
        },
      },
    };
  },

  parseHTML() {
    return [{ tag: 'div[data-attachment]' }];
  },

  renderHTML({ node, HTMLAttributes }) {
    const id = (node.attrs as { attachmentId: number | null }).attachmentId;
    return [
      'div',
      mergeAttributes(HTMLAttributes, {
        'data-attachment': '',
        'data-attachment-id': String(id ?? ''),
      }),
    ];
  },

  renderText() {
    return '';
  },
});
