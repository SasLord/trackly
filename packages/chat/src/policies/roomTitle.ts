// Название комнаты: зеркало серверной проверки normalize_room_title (GWR-04).
// Наборы кодов сверяются гейтом check-chat-search с Rust-исходником.

export const ROOM_TITLE_MAX = 80;

/** Невидимые глазу символы (is_invisible_title_char): диапазоны [от, до] включительно. */
export const INVISIBLE_RANGES: Array<[number, number]> = [
  [0x3164, 0x3164],
  [0x115f, 0x115f],
  [0x1160, 0x1160],
  [0x180e, 0x180e],
  [0x206a, 0x206f],
  [0x00ad, 0x00ad],
  [0x200d, 0x200d],
];

/** Символы подмены (is_spoofing_char): сервер отклоняет название целиком. */
export const SPOOFING_RANGES: Array<[number, number]> = [
  [0x061c, 0x061c],
  [0x200b, 0x200b],
  [0x200c, 0x200c],
  [0x200e, 0x200e],
  [0x200f, 0x200f],
  [0x202a, 0x202e],
  [0x2060, 0x2064],
  [0x2066, 0x2069],
  [0xfeff, 0xfeff],
];

const inRanges = (cp: number, rs: Array<[number, number]>): boolean =>
  rs.some(([a, b]) => cp >= a && cp <= b);

const isControl = (cp: number): boolean => cp <= 0x1f || (cp >= 0x7f && cp <= 0x9f);

const isSpace = (ch: string): boolean => /^\s$/u.test(ch);

/** Есть хотя бы один видимый символ (не пробел и не невидимка). */
export function hasVisibleTitle(raw: string): boolean {
  for (const ch of raw) {
    const cp = ch.codePointAt(0) as number;
    if (!isSpace(ch) && !inRanges(cp, INVISIBLE_RANGES)) return true;
  }
  return false;
}

/** null — название годится; иначе текст подсказки под полем. */
export function roomTitleError(raw: string): string | null {
  const t = raw.trim();
  if (!hasVisibleTitle(t)) return 'Без названия комнату не создать';
  if ([...t].length > ROOM_TITLE_MAX) return 'Название не длиннее 80 знаков';
  for (const ch of t) {
    const cp = ch.codePointAt(0) as number;
    if (isControl(cp) || inRanges(cp, SPOOFING_RANGES)) return 'В названии недопустимые символы';
  }
  return null;
}
