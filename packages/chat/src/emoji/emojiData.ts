// Данные набора эмодзи чата (Phase 49, RTE-07, D-14/D-15): чистый модуль без рун и DOM.
// Картинки (svgUrl) живут в emojiSet.ts — там import.meta.glob, который не исполняется в Node-гейтах.
import emojiRaw from './data/emoji-ru.json';
import synonymsRaw from './data/emoji-synonyms-ru.json';

export type EmojiCategory = 'smileys' | 'gestures' | 'nature' | 'food' | 'objects' | 'symbols';

export interface EmojiItem {
  /** Символ с FE0F там, где он нужен для эмодзи-представления. */
  char: string;
  /** Нижний регистр, без fe0f: ключ svg-файла. */
  hex: string;
  name: string;
  /** Ключевые слова (русские и английские). */
  tags: string[];
  category: EmojiCategory;
  /** Текстовые смайлики для автозамены (`:)`). */
  emoticons: string[];
}

/** Категории окна эмодзи в порядке показа (46-UI-SPEC §9.6; «Часто используемые» — с сервера). */
export const CATEGORIES: readonly { key: EmojiCategory; title: string }[] = [
  { key: 'smileys', title: 'Смайлики и люди' },
  { key: 'gestures', title: 'Жесты' },
  { key: 'nature', title: 'Природа' },
  { key: 'food', title: 'Еда' },
  { key: 'objects', title: 'Предметы' },
  { key: 'symbols', title: 'Символы' },
];

/** Ключ сравнения: символ без селектора представления FE0F. */
export function normalizeEmojiChar(s: string): string {
  return s.replaceAll('\uFE0F', '');
}

export const EMOJI: readonly EmojiItem[] = emojiRaw as EmojiItem[];

export const byChar: ReadonlyMap<string, EmojiItem> = new Map(
  EMOJI.map((e) => [normalizeEmojiChar(e.char), e]),
);

export const byHex: ReadonlyMap<string, EmojiItem> = new Map(EMOJI.map((e) => [e.hex, e]));

/** hex эмодзи -> русские слова-синонимы («ок», «спасибо»). */
export const synonymsByHex: ReadonlyMap<string, string[]> = (() => {
  const out = new Map<string, string[]>();
  for (const [word, chars] of Object.entries(synonymsRaw as Record<string, string[]>)) {
    for (const ch of chars) {
      const item = byChar.get(normalizeEmojiChar(ch));
      if (!item) continue;
      const list = out.get(item.hex) ?? [];
      list.push(word);
      out.set(item.hex, list);
    }
  }
  return out;
})();
