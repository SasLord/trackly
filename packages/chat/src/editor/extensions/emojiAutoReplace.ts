import { Extension, InputRule } from '@tiptap/core';
import { emoticonAt } from '../../policies/emojiConvert';

/**
 * Автозамена текстовых смайликов `:)` `:(` `:D` `;)` на эмодзи (D-16 б). Таблица и исключения
 * (`8)`, `1)`, `http:/`) живут в политике emoticonAt; здесь — только InputRule. Правило
 * undoable, поэтому Ctrl+Z возвращает исходный текст. Во время композиции IME TipTap правила
 * не запускает (run: view.composing), find дополнительно молчит по тому же признаку.
 */
export const EmojiAutoReplace = Extension.create({
  name: 'emojiAutoReplace',

  addInputRules() {
    const editor = this.editor;
    return [
      new InputRule({
        find: (text) => {
          if (editor.view.composing) return null;
          const hit = emoticonAt(text);
          if (!hit) return null;
          const index = text.length - hit.length;
          return { index, text: text.slice(index), data: { char: hit.item.char } };
        },
        handler: ({ state, range, match }) => {
          const char = (match.data as { char?: string } | undefined)?.char;
          const type = state.schema.nodes.emoji;
          if (!char || !type) return null;
          state.tr.replaceWith(range.from, range.to, type.create({ char }));
          return undefined;
        },
      }),
    ];
  },
});
