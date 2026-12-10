import { Extension } from '@tiptap/core';
import { Fragment, Slice, type Node as PMNode, type Schema } from '@tiptap/pm/model';
import { Plugin, PluginKey, type Transaction } from '@tiptap/pm/state';
import type { EditorView } from '@tiptap/pm/view';
import { convertSystemEmoji } from '../../policies/emojiConvert';

const KEY = new PluginKey('emojiSystem');
/** Метка собственных транзакций плагина: повторно их не обрабатываем (нет цикла). */
const OWN = 'emojiSystemOwn';
/** Метка «обойти текстовый блок с курсором» после окончания композиции. */
const SWEEP = 'emojiSystemSweep';

interface Hit {
  from: number;
  to: number;
  char: string;
}

function inCode(parent: PMNode, node: PMNode): boolean {
  return parent.type.spec.code === true || node.marks.some((m) => m.type.spec.code === true);
}

/** Эмодзи из набора внутри одного текстового узла (D-16 в); остальное остаётся текстом (D-17). */
function hitsInText(text: string, base: number): Hit[] {
  const out: Hit[] = [];
  let pos = 0;
  for (const seg of convertSystemEmoji(text)) {
    if (seg.type === 'emoji') {
      const len = rawLength(text, pos);
      out.push({ from: base + pos, to: base + pos + len, char: seg.value });
      pos += len;
    } else {
      pos += seg.value.length;
    }
  }
  return out;
}

/**
 * Длина исходного фрагмента, ставшего эмодзи: символ набора нормализован (без FE0F), а в тексте
 * мог стоять вариант с FE0F, поэтому длину считаем по самому тексту, повторяя разбор кластера.
 */
function rawLength(text: string, at: number): number {
  const re =
    /\p{Extended_Pictographic}(?:️|[\u{1F3FB}-\u{1F3FF}])*(?:‍\p{Extended_Pictographic}(?:️|[\u{1F3FB}-\u{1F3FF}])*)*/uy;
  re.lastIndex = at;
  const m = re.exec(text);
  return m ? m[0].length : 0;
}

/** Заменить эмодзи из набора в диапазоне [start, end] узлами `emoji`. */
function collectHits(doc: PMNode, start: number, end: number): Hit[] {
  const hits: Hit[] = [];
  doc.nodesBetween(Math.max(0, start), Math.min(doc.content.size, end), (node, pos, parent) => {
    if (!node.isText || !parent || inCode(parent, node)) return;
    hits.push(...hitsInText(node.text ?? '', pos));
  });
  return hits;
}

function changedRanges(trs: readonly Transaction[]): { from: number; to: number }[] {
  let ranges: { from: number; to: number }[] = [];
  for (const tr of trs) {
    ranges = ranges.map((r) => ({ from: tr.mapping.map(r.from, -1), to: tr.mapping.map(r.to, 1) }));
    tr.mapping.maps.forEach((map, i) => {
      const rest = tr.mapping.slice(i + 1);
      map.forEach((_a, _b, newStart, newEnd) => {
        ranges.push({ from: rest.map(newStart, -1), to: rest.map(newEnd, 1) });
      });
    });
  }
  return ranges;
}

/** Срез буфера обмена: эмодзи из набора в текстовых узлах становятся узлами `emoji`. */
function convertFragment(fragment: Fragment, schema: Schema, inCodeBlock: boolean): Fragment {
  const emojiType = schema.nodes.emoji;
  if (!emojiType) return fragment;
  const out: PMNode[] = [];
  fragment.forEach((node) => {
    if (node.isText) {
      const code = inCodeBlock || node.marks.some((m) => m.type.spec.code === true);
      const text = node.text ?? '';
      if (code) {
        out.push(node);
        return;
      }
      let pos = 0;
      for (const seg of convertSystemEmoji(text)) {
        if (seg.type === 'emoji') {
          out.push(emojiType.create({ char: seg.value }, null, node.marks));
          pos += rawLength(text, pos);
        } else {
          out.push(schema.text(seg.value, node.marks));
          pos += seg.value.length;
        }
      }
    } else if (node.content.size > 0) {
      out.push(node.copy(convertFragment(node.content, schema, node.type.spec.code === true)));
    } else {
      out.push(node);
    }
  });
  return Fragment.fromArray(out);
}

/**
 * Эмодзи, введённые системно (клавиатура, Win+., вставка), становятся узлами Twemoji, если есть
 * в наборе (D-16 в). Флаги, оттенки кожи, ZWJ-последовательности и редкие символы остаются
 * текстом (D-17). IME: пока идёт композиция (view.composing, keyCode 229, isComposing)
 * ничего не меняется; после compositionend обходится текстовый блок с курсором.
 */
export const EmojiSystem = Extension.create({
  name: 'emojiSystem',

  addProseMirrorPlugins() {
    const editor = this.editor;
    let imeKey = false;
    let timer: ReturnType<typeof setTimeout> | null = null;

    const scheduleSweep = (view: EditorView): void => {
      if (timer !== null) clearTimeout(timer);
      timer = setTimeout(() => {
        timer = null;
        if (view.isDestroyed || view.composing) return;
        imeKey = false;
        view.dispatch(view.state.tr.setMeta(SWEEP, true));
      }, 0);
    };

    return [
      new Plugin({
        key: KEY,
        props: {
          transformPasted(slice: Slice, view: EditorView): Slice {
            const content = convertFragment(slice.content, view.state.schema, false);
            return new Slice(content, slice.openStart, slice.openEnd);
          },
          handleKeyDown(_view: EditorView, event: KeyboardEvent): boolean {
            imeKey = event.isComposing || event.keyCode === 229;
            return false;
          },
          handleDOMEvents: {
            compositionend: (view: EditorView) => {
              scheduleSweep(view);
              return false;
            },
          },
        },
        view() {
          return {
            destroy() {
              if (timer !== null) clearTimeout(timer);
            },
          };
        },
        appendTransaction(trs, _old, newState) {
          if (trs.some((t) => t.getMeta(OWN) === true)) return null;
          const view = editor.view;
          if (view.composing) return null;
          const sweep = trs.some((t) => t.getMeta(SWEEP) === true);
          if (!sweep && imeKey) {
            if (trs.some((t) => t.docChanged)) scheduleSweep(view);
            return null;
          }
          let ranges: { from: number; to: number }[];
          if (sweep) {
            const { $from } = newState.selection;
            ranges = [{ from: $from.start(), to: $from.end() }];
          } else {
            if (!trs.some((t) => t.docChanged)) return null;
            ranges = changedRanges(trs);
          }
          const seen = new Set<string>();
          const hits: Hit[] = [];
          for (const r of ranges)
            for (const h of collectHits(newState.doc, r.from, r.to)) {
              const k = `${h.from}:${h.to}`;
              if (seen.has(k)) continue;
              seen.add(k);
              hits.push(h);
            }
          const emojiType = newState.schema.nodes.emoji;
          if (hits.length === 0 || !emojiType) return null;
          hits.sort((a, b) => b.from - a.from);
          const tr = newState.tr;
          for (const h of hits) tr.replaceWith(h.from, h.to, emojiType.create({ char: h.char }));
          tr.setMeta(OWN, true);
          return tr;
        },
      }),
    ];
  },
});
