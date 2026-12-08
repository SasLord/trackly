// Чистая политика черновиков (D-02, D-03, D-12). Без рун и сторов: проверяется гейтом
// check-chat-drafts.

/** Запись черновика: локальная копия или серверная версия. */
export interface DraftEntry {
  body: string;
  /** Секунды unix: когда запись сделана. */
  ts: number;
  /**
   * Серверная метка версии, поверх которой набрана локальная копия. Сравнивать с серверной можно
   * только её: ts локальной копии — часы ПК. Без неё (старая запись) — ts.
   */
  base?: number;
}

/** Локальная копия устарела: на сервере версия новее той, поверх которой она набрана. */
export function isOutdated(local: DraftEntry, server: DraftEntry | null): boolean {
  return server !== null && server.ts > (local.base ?? local.ts);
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
 * Начальное содержимое редактора при открытии беседы: локальная копия, если серверная версия её
 * не обогнала, иначе серверная. Пусто — когда нет ни той ни другой.
 */
export function pickInitial(local: DraftEntry | null, server: DraftEntry | null): string {
  if (local && !isOutdated(local, server)) return local.body;
  return server ? server.body : '';
}
