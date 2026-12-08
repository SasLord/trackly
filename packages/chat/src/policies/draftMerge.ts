// Чистая политика черновиков (D-02, D-03, D-12). Без рун и сторов: проверяется гейтом
// check-chat-drafts.

/** Запись черновика: локальная копия или серверная версия. */
export interface DraftEntry {
  body: string;
  /** Секунды unix: когда запись сделана. */
  ts: number;
}

/**
 * Склеивает возвращаемый неотправленный текст с набранным за это время (через перевод строки).
 * Равные тексты не склеиваются: старый серверный черновик, совпадающий с текстом отложенной
 * записи, не даёт «abc\nabc» после перезагрузки.
 */
export function restoreText(sent: string, current: string): string {
  if (sent === current) return current;
  if (sent === '') return current;
  if (current === '') return sent;
  return `${sent}\n${current}`;
}

/**
 * Начальное содержимое редактора при открытии беседы: локальная копия, если она новее серверной
 * версии (по ts), иначе серверная. Пусто — когда нет ни той ни другой.
 */
export function pickInitial(local: DraftEntry | null, server: DraftEntry | null): string {
  if (local && (!server || local.ts > server.ts)) return local.body;
  return server ? server.body : '';
}
