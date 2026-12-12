import { Extension } from '@tiptap/core';
import type { Mark as PmMark, MarkType, Node as PmNode } from '@tiptap/pm/model';
import { Plugin, PluginKey, type EditorState, type Transaction } from '@tiptap/pm/state';
import type { EditorView } from '@tiptap/pm/view';
import { linkCandidate } from '../../policies/linkPolicy';

const KEY = new PluginKey('chatLinkify');

/** Можно ли ставить ссылку в этот узел: родитель допускает метку, нет `code`, ссылки ещё нет. */
function canLink(parent: PmNode, node: PmNode, link: MarkType): boolean {
  if (!parent.type.allowsMarkType(link)) return false;
  return !node.marks.some((m: PmMark) => m.type === link || m.type.name === 'code');
}

/** Ссылки для слов текстового узла `node`, начинающегося в позиции `pos`. */
function linkWords(
  tr: Transaction,
  parent: PmNode,
  node: PmNode,
  pos: number,
  link: MarkType,
  limitEnd: number,
): void {
  if (!node.isText || node.text === undefined || !canLink(parent, node, link)) return;
  for (const m of node.text.matchAll(/\S+/gu)) {
    const start = pos + (m.index ?? 0);
    const href = linkCandidate(m[0]);
    if (href === null) continue;
    const end = start + href.length;
    if (end > limitEnd) continue;
    tr.addMark(start, end, link.create({ href }));
  }
}

/**
 * Слово, оканчивающееся в позиции `at` (курсор), превращается в ссылку, если оно допустимо.
 * Экспорт для Editor.svelte: Enter-отправку ловит handleKeyDown из editorProps, а он идёт РАНЬШЕ
 * плагинов, так что плагин ниже последнее слово перед отправкой не увидит (WR-01).
 */
export function linkWordBefore(view: EditorView, at: number): void {
  const link = view.state.schema.marks.link;
  if (link === undefined || view.composing) return;
  const $pos = view.state.doc.resolve(at);
  if (!$pos.parent.isTextblock) return;
  const before = $pos.parent.textBetween(0, $pos.parentOffset, undefined, '￼');
  const m = /\S+$/u.exec(before);
  if (m === null) return;
  const href = linkCandidate(m[0]);
  if (href === null) return;
  const start = at - m[0].length;
  const end = start + href.length;
  let ok = true;
  view.state.doc.nodesBetween(start, end, (n: PmNode) => {
    if (n.isText && !canLink($pos.parent, n, link)) ok = false;
    return ok;
  });
  if (!ok) return;
  view.dispatch(view.state.tr.addMark(start, end, link.create({ href })));
}

/**
 * Автоссылки (D-09): адрес становится ссылкой по пробелу и Enter и при вставке. Кандидат
 * принимается только через linkCandidate (isAllowedHref); локальные пути и запрещённые схемы
 * остаются текстом. Штатный autolink у SafeLink выключен.
 */
export const Linkify = Extension.create({
  name: 'linkify',

  addProseMirrorPlugins() {
    return [
      new Plugin({
        key: KEY,
        props: {
          handleTextInput(view: EditorView, from: number, to: number, text: string) {
            if (text === ' ' && from === to) linkWordBefore(view, from);
            return false;
          },
          handleKeyDown(view: EditorView, event: KeyboardEvent) {
            if (event.key !== 'Enter' || event.isComposing || event.keyCode === 229) return false;
            const sel = view.state.selection;
            if (sel.empty) linkWordBefore(view, sel.from);
            return false;
          },
        },
        appendTransaction(
          transactions: readonly Transaction[],
          _old: EditorState,
          next: EditorState,
        ) {
          if (!transactions.some((t) => t.getMeta('paste') === true)) return null;
          const link = next.schema.marks.link;
          if (link === undefined) return null;
          const tr = next.tr;
          for (const t of transactions) {
            if (t.getMeta('paste') !== true) continue;
            const maps = t.mapping.maps;
            maps.forEach((map, i) => {
              map.forEach((_a: number, _b: number, from: number, to: number) => {
                let f = from;
                let e = to;
                for (let j = i + 1; j < maps.length; j += 1) {
                  f = (maps[j] as (typeof maps)[number]).map(f, -1);
                  e = (maps[j] as (typeof maps)[number]).map(e, 1);
                }
                const lo = Math.max(0, Math.min(f, next.doc.content.size));
                const hi = Math.max(lo, Math.min(e, next.doc.content.size));
                next.doc.nodesBetween(lo, hi, (node: PmNode, pos: number, parent) => {
                  if (parent !== null) linkWords(tr, parent, node, pos, link, pos + node.nodeSize);
                  return true;
                });
              });
            });
          }
          return tr.docChanged || tr.steps.length > 0 ? tr : null;
        },
      }),
    ];
  },
});
