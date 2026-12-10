// «Часто используемые» эмодзи (Phase 49, D-18): чистая политика без рун и DOM.
// Сервер — источник истины; локально список поднимается оптимистично и затем заменяется ответом.

/** Сколько эмодзи хранится в «Часто используемых». */
export const RECENT_MAX = 24;

/** Выбранное эмодзи встаёт первым, без повтора; длина не больше max. */
export function bumpRecent(
  list: readonly string[],
  char: string,
  max: number = RECENT_MAX,
): string[] {
  return [char, ...list.filter((c) => c !== char)].slice(0, max);
}
