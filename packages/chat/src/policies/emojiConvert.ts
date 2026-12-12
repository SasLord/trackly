// Чистая политика замены эмодзи (Phase 49, RTE-07, D-16/D-17): без рун, DOM и TipTap.
// В узел `emoji` превращается только символ из набора; флаги, оттенки кожи, ZWJ-последовательности
// и редкие символы остаются обычным текстом (D-17). Системно введённый символ становится узлом,
// только если он явный эмодзи: первый знак кластера со свойством Emoji_Presentation или в кластере
// стоит U+FE0F (D-16 в, уточнено WR-08). Символы, по умолчанию текстовые (↗ ✔ ‼ ▶ ☺ ✉, ❤ без
// FE0F), остаются текстом, даже если есть в наборе: списки и стрелки из документов не меняются.
import { EMOJI, byChar, normalizeEmojiChar, type EmojiItem } from '../emoji/emojiData';

export { normalizeEmojiChar };

export type EmojiSegment =
  | { type: 'text'; value: string }
  | { type: 'emoji'; value: string; item: EmojiItem };

// Кластер: пара региональных индикаторов (флаг) либо пиктограмма с FE0F/оттенками и ZWJ-цепочкой.
const CLUSTER =
  /\p{Regional_Indicator}{2}|\p{Extended_Pictographic}(?:\uFE0F|[\u{1F3FB}-\u{1F3FF}])*(?:\u200D\p{Extended_Pictographic}(?:\uFE0F|[\u{1F3FB}-\u{1F3FF}])*)*/gu;

const EMOJI_PRESENTATION = /^\p{Emoji_Presentation}/u;

/** Явный эмодзи: первый знак с Emoji_Presentation или в кластере есть U+FE0F (WR-08). */
function isExplicitEmoji(cluster: string): boolean {
  return EMOJI_PRESENTATION.test(cluster) || cluster.includes('\uFE0F');
}

/** Разбить текст на сегменты: эмодзи из набора — `emoji`, всё остальное — `text`. */
export function convertSystemEmoji(text: string): EmojiSegment[] {
  const out: EmojiSegment[] = [];
  const pushText = (value: string): void => {
    if (value === '') return;
    const last = out[out.length - 1];
    if (last && last.type === 'text') last.value += value;
    else out.push({ type: 'text', value });
  };
  let pos = 0;
  for (const m of text.matchAll(CLUSTER)) {
    const at = m.index ?? 0;
    pushText(text.slice(pos, at));
    const item = isExplicitEmoji(m[0]) ? byChar.get(normalizeEmojiChar(m[0])) : undefined;
    if (item) out.push({ type: 'emoji', value: item.char, item });
    else pushText(m[0]);
    pos = at + m[0].length;
  }
  pushText(text.slice(pos));
  return out;
}

// Таблица берётся из данных набора (поле emoticons), без дубликата в коде.
const EMOTICONS: readonly { text: string; item: EmojiItem }[] = EMOJI.flatMap((item) =>
  item.emoticons.map((text) => ({ text, item })),
).sort((a, b) => b.text.length - a.text.length);

/**
 * Текстовый смайлик в конце `textBefore`: срабатывает, только если перед ним начало текста
 * или пробельный символ (нумерация `1)`, `8)` и адреса `http:/` не заменяются).
 */
export function emoticonAt(textBefore: string): { item: EmojiItem; length: number } | null {
  for (const e of EMOTICONS) {
    if (!textBefore.endsWith(e.text)) continue;
    const before = textBefore.slice(0, textBefore.length - e.text.length);
    if (before === '' || /\s$/u.test(before)) return { item: e.item, length: e.text.length };
  }
  return null;
}

/** Открывать ли список «:название» (≥ 2 букв после двоеточия; «12:30», «http:» — нет). */
export function shouldOpenColonSuggest(textBefore: string): boolean {
  const m = /(^|\s):(\p{L}{2,})$/u.exec(textBefore);
  return m !== null;
}
