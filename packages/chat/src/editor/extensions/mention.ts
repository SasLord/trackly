import { Node, mergeAttributes } from '@tiptap/core';

export interface MentionOptions {
  /** Комната ли (в личном чате подсказка @все не показывается — подключает план 10). */
  isRoom: boolean;
}

/** Упоминание: inline-атом `{kind:'user'|'all', userId, label}`; у `all` userId нет. */
export const Mention = Node.create<MentionOptions>({
  name: 'mention',
  group: 'inline',
  inline: true,
  atom: true,
  selectable: true,

  addOptions() {
    return { isRoom: false };
  },

  addAttributes() {
    return {
      kind: {
        default: 'user',
        parseHTML: (el: HTMLElement) => (el.dataset.kind === 'all' ? 'all' : 'user'),
      },
      userId: {
        default: null,
        parseHTML: (el: HTMLElement) => {
          const n = Number.parseInt(el.dataset.userId ?? '', 10);
          return Number.isFinite(n) && n > 0 ? n : null;
        },
      },
      label: {
        default: '',
        parseHTML: (el: HTMLElement) => el.dataset.label ?? '',
      },
    };
  },

  parseHTML() {
    return [{ tag: 'span[data-mention]' }];
  },

  renderHTML({ node, HTMLAttributes }) {
    const a = node.attrs as { kind: string; userId: number | null; label: string };
    const data: Record<string, string> = {
      'data-mention': '',
      'data-kind': a.kind,
      'data-label': a.label,
    };
    if (a.kind !== 'all' && a.userId != null) data['data-user-id'] = String(a.userId);
    return ['span', mergeAttributes({ class: 'mention' }, HTMLAttributes, data), `@${a.label}`];
  },

  renderText({ node }) {
    return `@${(node.attrs as { label: string }).label}`;
  },
});
