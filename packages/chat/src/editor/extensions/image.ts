import { Node, mergeAttributes } from '@tiptap/core';

declare module '@tiptap/core' {
  interface Commands<ReturnType> {
    attachmentImage: {
      insertAttachmentImage: (attachmentId: number) => ReturnType;
    };
  }
}

/**
 * Картинка в тексте: ссылается ТОЛЬКО на вложение (`attachmentId`), внешний адрес в схему не
 * попадает (D-05): правила разбора для произвольного `<img src>` нет намеренно. Разбирается лишь
 * собственная разметка редактора `img[data-attachment-id]` (внутреннее копирование).
 */
export const AttachmentImage = Node.create({
  name: 'image',
  group: 'inline',
  inline: true,
  atom: true,
  draggable: true,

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
    return [{ tag: 'img[data-attachment-id]' }];
  },

  renderHTML({ node, HTMLAttributes }) {
    const id = (node.attrs as { attachmentId: number | null }).attachmentId;
    return [
      'img',
      mergeAttributes(HTMLAttributes, { 'data-attachment-id': String(id ?? ''), alt: '' }),
    ];
  },

  renderText() {
    return '';
  },

  addCommands() {
    return {
      insertAttachmentImage:
        (attachmentId: number) =>
        ({ commands }) =>
          commands.insertContent({ type: this.name, attrs: { attachmentId } }),
    };
  },
});
