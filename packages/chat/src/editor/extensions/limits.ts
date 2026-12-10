import { Extension } from '@tiptap/core';
import type { Node as PmNode } from '@tiptap/pm/model';
import { Plugin, PluginKey, type Transaction } from '@tiptap/pm/state';

/** Зеркало `MAX_DEPTH` из crates/trackly-core/src/domain/im_doc.rs: глубина дерева, `doc` = 1. */
export const MAX_DEPTH = 12;
/** Зеркало `MAX_NODES` из im_doc.rs: узлы, включая `doc` и text-узлы (метки не считаются). */
export const MAX_NODES = 5000;

export type LimitReason = 'depth' | 'nodes';

/** Какой лимит документа нарушен (сервер всё равно отклонит такой документ целиком). */
export function docLimitViolation(doc: PmNode): LimitReason | null {
  let nodes = 0;
  const depthOf = (n: PmNode, depth: number): number => {
    nodes += 1;
    let max = depth;
    n.forEach((child) => {
      max = Math.max(max, depthOf(child, depth + 1));
    });
    return max;
  };
  if (depthOf(doc, 1) > MAX_DEPTH) return 'depth';
  return nodes > MAX_NODES ? 'nodes' : null;
}

export interface LimitsOptions {
  /** Подсказка «Слишком много вложенности» и т. п.; вызывается при отклонении транзакции. */
  onLimit: ((reason: LimitReason) => void) | null;
}

/**
 * Редактор не производит документ глубже 12 уровней или больше 5000 узлов (T-49-09-5):
 * такая транзакция отклоняется (в том числе вставка), документ остаётся прежним.
 */
export const Limits = Extension.create<LimitsOptions>({
  name: 'chatLimits',

  addOptions() {
    return { onLimit: null };
  },

  addProseMirrorPlugins() {
    const onLimit = this.options.onLimit;
    return [
      new Plugin({
        key: new PluginKey('chatLimits'),
        filterTransaction(tr: Transaction): boolean {
          if (!tr.docChanged) return true;
          const reason = docLimitViolation(tr.doc);
          if (reason === null) return true;
          onLimit?.(reason);
          return false;
        },
      }),
    ];
  },
});
