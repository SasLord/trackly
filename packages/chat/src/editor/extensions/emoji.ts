import { Node, mergeAttributes } from '@tiptap/core';

export interface EmojiOptions {
  /** Адрес картинки эмодзи; подстановку делает EmojiNodeView (план 14), в схеме важны только attrs. */
  resolveUrl: (char: string) => string;
}

/** Эмодзи: inline-атом `{char}`; в текст проецируется самим символом. */
export const Emoji = Node.create<EmojiOptions>({
  name: 'emoji',
  group: 'inline',
  inline: true,
  atom: true,
  selectable: false,

  addOptions() {
    return { resolveUrl: () => '' };
  },

  addAttributes() {
    return {
      char: {
        default: '',
        parseHTML: (el: HTMLElement) => el.dataset.emoji || el.getAttribute('alt') || '',
      },
    };
  },

  parseHTML() {
    return [{ tag: 'img[data-emoji]' }, { tag: 'span[data-emoji]' }];
  },

  renderHTML({ node, HTMLAttributes }) {
    const char = (node.attrs as { char: string }).char;
    return [
      'img',
      mergeAttributes(HTMLAttributes, {
        class: 'emoji',
        'data-emoji': char,
        alt: char,
        draggable: 'false',
        src: this.options.resolveUrl(char),
      }),
    ];
  },

  renderText({ node }) {
    return (node.attrs as { char: string }).char;
  },
});
