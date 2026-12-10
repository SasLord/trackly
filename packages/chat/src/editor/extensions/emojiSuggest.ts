import { Extension } from '@tiptap/core';
import { PluginKey } from '@tiptap/pm/state';
import Suggestion, { type SuggestionOptions } from '@tiptap/suggestion';
import type { EmojiItem } from '../../emoji/emojiData';
import { searchEmoji } from '../../emoji/search';
import { shouldOpenColonSuggest } from '../../policies/emojiConvert';

export interface EmojiSuggestOptions {
  /** Эмодзи вставлено из подсказки (план 11: список «частых»). */
  onUse: ((char: string) => void) | null;
  /** Окно выбора: рисует компонент редактора (план 14). */
  render: SuggestionOptions<EmojiItem, EmojiItem>['render'];
}

const EMOJI_KEY = new PluginKey('emojiSuggest');
const LIMIT = 8;

/**
 * «:» + 2 буквы открывает список эмодзи (D-16 а), поиск русский и английский. «12:30» и
 * «http:» не открывают: перед «:» обязателен пробел или начало строки, а правило «≥ 2 букв»
 * берётся из политики shouldOpenColonSuggest, без собственной копии.
 */
export const EmojiSuggest = Extension.create<EmojiSuggestOptions>({
  name: 'emojiSuggest',

  addOptions() {
    return { onUse: null, render: undefined };
  },

  addProseMirrorPlugins() {
    const { onUse, render } = this.options;
    return [
      Suggestion<EmojiItem, EmojiItem>({
        editor: this.editor,
        pluginKey: EMOJI_KEY,
        char: ':',
        allowedPrefixes: [' ', '\n'],
        minQueryLength: 2,
        allow: ({ editor, state }) => {
          if (editor.view.composing) return false;
          const { $from } = state.selection;
          const before = $from.parent.textBetween(0, $from.parentOffset, undefined, '￼');
          return shouldOpenColonSuggest(before);
        },
        items: ({ query }) => searchEmoji(query, LIMIT),
        command: ({ editor, range, props }) => {
          editor
            .chain()
            .focus()
            .insertContentAt(range, { type: 'emoji', attrs: { char: props.char } })
            .run();
          onUse?.(props.char);
        },
        render: render
          ? () => {
              const r = render();
              return {
                ...r,
                onKeyDown: (p) => {
                  if (p.view.composing || p.event.isComposing || p.event.keyCode === 229)
                    return false;
                  return r.onKeyDown ? r.onKeyDown(p) : false;
                },
              };
            }
          : undefined,
      }),
    ];
  },
});
