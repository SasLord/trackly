// Аватары ДС Link: инициалы человека, буква комнаты, индекс цвета (ДС §13, UI-SPEC §7.2).
// Чистые функции, без DOM: проверяются гейтом check-lk-avatar.

/** Число токенов --lk-avatar-1..N в tokens.scss (гейт сверяет это число с файлом). */
export const AVATAR_COUNT = 8;

const LETTER = /[\p{L}\p{N}]/u;

function firstGlyph(word: string): string {
  for (const ch of word) if (LETTER.test(ch)) return ch.toUpperCase();
  return '';
}

/** Инициалы: первая буква первых двух слов («Иванов Иван Иванович» -> «ИИ»). */
export function initials(fullName: string): string {
  const words = (fullName ?? '').split(/\s+/).filter(Boolean);
  const glyphs: string[] = [];
  for (const w of words) {
    const g = firstGlyph(w);
    if (g) glyphs.push(g);
    if (glyphs.length === 2) break;
  }
  return glyphs.length ? glyphs.join('') : '?';
}

/** Буква комнаты: первая буква названия. */
export function roomLetter(title: string): string {
  return firstGlyph((title ?? '').trim()) || '?';
}

/** Стабильный индекс цвета 1..AVATAR_COUNT по id (число или строка). */
export function avatarColorIndex(id: number | string): number {
  let h: number;
  if (typeof id === 'number' && Number.isFinite(id)) {
    h = Math.abs(Math.trunc(id));
  } else {
    // FNV-1a, 32 бита.
    h = 0x811c9dc5;
    for (const ch of String(id)) {
      h ^= ch.codePointAt(0) ?? 0;
      h = Math.imul(h, 0x01000193) >>> 0;
    }
  }
  return (h % AVATAR_COUNT) + 1;
}
