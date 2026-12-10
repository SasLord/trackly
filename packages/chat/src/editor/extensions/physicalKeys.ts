import { Extension } from '@tiptap/core';
import { Plugin, PluginKey } from '@tiptap/pm/state';
import type { EditorView } from '@tiptap/pm/view';
import { physicalShortcut } from '../../policies/composerKeys';

export interface PhysicalKeysOptions {
  /** Ctrl/Cmd+K: поповер ссылки открывает компонент редактора (план 15). */
  onLinkShortcut: (() => void) | null;
}

/**
 * Горячие клавиши по физической клавише (D-11): на кириллической раскладке keymap
 * ProseMirror/TipTap (он смотрит на `event.key`) молчит, поэтому Ctrl+B/I/U/K/Z/Y ловятся здесь
 * по `event.code`. Логика выбора — чистая physicalShortcut (проверена гейтом check-chat-send):
 * она же отсекает композицию IME, keyCode 229 и ASCII-раскладку (её обработает штатный keymap).
 */
export const PhysicalKeys = Extension.create<PhysicalKeysOptions>({
  name: 'physicalKeys',

  addOptions() {
    return { onLinkShortcut: null };
  },

  addProseMirrorPlugins() {
    const editor = this.editor;
    const onLink = this.options.onLinkShortcut;
    return [
      new Plugin({
        key: new PluginKey('physicalKeys'),
        props: {
          handleKeyDown(view: EditorView, event: KeyboardEvent): boolean {
            if (view.composing) return false;
            const action = physicalShortcut(event);
            if (action === null) return false;
            const chain = editor.chain().focus();
            switch (action) {
              case 'bold':
                chain.toggleBold().run();
                break;
              case 'italic':
                chain.toggleItalic().run();
                break;
              case 'underline':
                chain.toggleUnderline().run();
                break;
              case 'link':
                onLink?.();
                break;
              case 'undo':
                chain.undo().run();
                break;
              case 'redo':
                chain.redo().run();
                break;
            }
            event.preventDefault();
            return true;
          },
        },
      }),
    ];
  },
});
