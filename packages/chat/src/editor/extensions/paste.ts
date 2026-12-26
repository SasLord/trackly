import { Extension } from '@tiptap/core';
import { Fragment, Slice, type Node as PmNode } from '@tiptap/pm/model';
import type { ResolvedPos } from '@tiptap/pm/model';
import { Plugin, PluginKey } from '@tiptap/pm/state';
import type { EditorView } from '@tiptap/pm/view';
import { cleanPastedHtml, isInternalPaste } from '../../policies/pasteClean';
import { oversizedHtmlRefusal } from '../../policies/tableGrid';

/**
 * Редакторы, чья текущая вставка отклонена по пределу: handlePaste (tablePaste.ts) обязан её
 * поглотить, иначе пустой срез заменит выделенное. Метка снимается следующей вставкой.
 */
export const refusedPaste = new WeakSet<EditorView>();

export interface PasteOptions {
  onRefuse: ((text: string) => void) | null;
}

/**
 * Вставка (D-07). HTML из Word/Outlook/сайта очищается чистой функцией cleanPastedHtml, потом
 * схема ProseMirror оставляет только разрешённое (заголовки, метки, списки, цитата, безопасные
 * ссылки); результат при отправке проходит ту же проверку, что на сервере. Копирование внутри
 * самого редактора (`data-pm-slice`) не трогается.
 *
 * Ctrl+Shift+V: ProseMirror сам берёт text/plain (preferPlain) и вызывает clipboardTextParser —
 * форматирования нет. Картинки и файлы из буфера здесь не обрабатываются (план 12/14).
 */
export const Paste = Extension.create<PasteOptions>({
  name: 'chatPaste',

  addOptions() {
    return { onRefuse: null };
  },

  addProseMirrorPlugins() {
    const { onRefuse } = this.options;
    const forget = (view: EditorView): boolean => {
      refusedPaste.delete(view);
      return false;
    };
    return [
      new Plugin({
        key: new PluginKey('chatPaste'),
        props: {
          handleDOMEvents: { paste: forget, drop: forget },
          transformPastedHTML(html: string, view: EditorView): string {
            // Непомерную таблицу не разбираем вовсе, в том числе из data-pm-slice (T-54-21).
            const refusal = oversizedHtmlRefusal(html);
            if (refusal !== null) {
              refusedPaste.add(view);
              onRefuse?.(refusal);
              return '';
            }
            return isInternalPaste(html) ? html : cleanPastedHtml(html);
          },
          clipboardTextParser(text: string, $context: ResolvedPos): Slice {
            return textToSlice(text, $context);
          },
        },
      }),
    ];
  },
});

/** Текст -> срез: пустая строка делит абзацы, одиночный перенос — hardBreak. */
export function textToSlice(text: string, $context: ResolvedPos): Slice {
  const schema = $context.doc.type.schema;
  const para = schema.nodes.paragraph;
  const br = schema.nodes.hardBreak;
  if (para === undefined) return Slice.empty;

  const blocks = text
    .replace(/\r\n?/gu, '\n')
    .split(/\n{2,}/u)
    .filter((b) => b !== '');
  const nodes: PmNode[] = blocks.map((b) => {
    const parts: PmNode[] = [];
    b.split('\n').forEach((line, i) => {
      if (i > 0 && br !== undefined) parts.push(br.create());
      if (line !== '') parts.push(schema.text(line));
    });
    return para.create(null, parts);
  });
  return nodes.length === 0 ? Slice.empty : new Slice(Fragment.from(nodes), 1, 1);
}
