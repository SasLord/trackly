// Поиск по набору эмодзи (Phase 49, RTE-07): префиксное совпадение по СЛОВАМ названия, тегов и
// синонимов, регистронезависимо, ё=е. Подстрока внутри слова не совпадает («ок» ≠ «широко»).
import { EMOJI, synonymsByHex, type EmojiItem } from './emojiData';

/** Нормализация для сравнения: нижний регистр, «ё» -> «е». */
export function normalizeQuery(s: string): string {
  return s.toLowerCase().replaceAll('ё', 'е');
}

function words(s: string): string[] {
  return normalizeQuery(s)
    .split(/[^\p{L}\p{N}]+/u)
    .filter((w) => w.length > 0);
}

interface Indexed {
  item: EmojiItem;
  words: string[];
}

const INDEX: readonly Indexed[] = EMOJI.map((item) => ({
  item,
  words: [
    ...new Set([
      ...words(item.name),
      ...item.tags.flatMap(words),
      ...(synonymsByHex.get(item.hex) ?? []).flatMap(words),
    ]),
  ],
}));

/** Оценка слова запроса: 2 — слово целиком, 1 — префикс слова, 0 — нет. */
function wordScore(token: string, ws: readonly string[]): number {
  let best = 0;
  for (const w of ws) {
    if (w === token) return 2;
    if (w.startsWith(token)) best = 1;
  }
  return best;
}

export function searchEmoji(query: string, limit = 60): EmojiItem[] {
  const tokens = words(query);
  if (tokens.length === 0) return [];
  const hits: { item: EmojiItem; score: number; at: number }[] = [];
  INDEX.forEach((ix, at) => {
    let score = 0;
    for (const t of tokens) {
      const s = wordScore(t, ix.words);
      if (s === 0) return;
      score += s;
    }
    hits.push({ item: ix.item, score, at });
  });
  hits.sort((a, b) => b.score - a.score || a.at - b.at);
  return hits.slice(0, limit).map((h) => h.item);
}
