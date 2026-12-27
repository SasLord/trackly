// Тексты строки набора (Фаза 55.2, UI-SPEC §3.5; D-19, D-20). Анимированные точки в текст
// не входят: их рисует компонент.

export interface TypingLineEntry {
  userName: string;
  state: 'typing' | 'sticker';
}

export interface TypingLine {
  /** Короткие имена; в личной беседе пусто. */
  who: string;
  verb: string;
}

/** «Иванов Иван Иванович» -> «Иванов И.»; одно слово - как есть; имени нет - «Участник». */
export function shortName(fullName: string): string {
  const [first, second] = fullName.trim().split(/\s+/);
  if (!first) return 'Участник';
  return second ? `${first} ${[...second][0]}.` : first;
}

/** entries - в порядке начала сигнала; никто не печатает - null (D-20). */
export function typingLine(
  entries: readonly TypingLineEntry[],
  isRoom: boolean,
): TypingLine | null {
  const last = entries.at(-1);
  if (!last) return null;
  if (!isRoom) {
    return { who: '', verb: last.state === 'sticker' ? 'выбирает стикер' : 'печатает' };
  }
  const names = entries.map((e) => shortName(e.userName));
  if (names.length === 1) return { who: names[0]!, verb: 'печатает' };
  if (names.length === 2) return { who: `${names[0]} и ${names[1]}`, verb: 'печатают' };
  return { who: `${names[0]} и ещё ${names.length - 1}`, verb: 'печатают' };
}
