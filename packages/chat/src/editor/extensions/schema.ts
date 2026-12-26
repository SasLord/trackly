import type { Extensions } from '@tiptap/core';
import OrderedList from '@tiptap/extension-ordered-list';
import Subscript from '@tiptap/extension-subscript';
import Superscript from '@tiptap/extension-superscript';
import TextAlign from '@tiptap/extension-text-align';
import StarterKit from '@tiptap/starter-kit';
import { Attachment } from './attachment';
import { Emoji } from './emoji';
import { AttachmentImage } from './image';
import { Indent } from './indent';
import { Mention } from './mention';
import { SafeLink } from './safeLink';
import { tableExtensions } from './table';

/** Нумерованный список: из атрибутов остаётся только `start` (серверная схема). */
const SafeOrderedList = OrderedList.extend({
  addAttributes() {
    return { start: { default: 1 } };
  },
});

/**
 * Набор расширений редактора, схема которого строго внутри серверной (`im_doc.rs`).
 * Подсветки синтаксиса нет (D-10): `language` у codeBlock остаётся в схеме, в UI не выбирается.
 * Гейт check-chat-editor-schema (часть B) доказывает «схема редактора ⊆ схема сервера».
 */
export function buildExtensions(opts: { isRoom: boolean }): Extensions {
  return [
    StarterKit.configure({
      document: false,
      heading: { levels: [1, 2, 3, 4, 5, 6] },
      horizontalRule: false,
      link: false,
      orderedList: false,
    }),
    SafeOrderedList,
    ...tableExtensions,
    SafeLink,
    TextAlign.configure({
      types: ['paragraph', 'heading'],
      alignments: ['left', 'center', 'right'],
    }),
    Subscript.extend({ excludes: 'subscript superscript' }),
    Superscript.extend({ excludes: 'subscript superscript' }),
    Indent,
    Mention.configure({ isRoom: opts.isRoom }),
    Emoji,
    AttachmentImage,
    Attachment,
  ];
}
