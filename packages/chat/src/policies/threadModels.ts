// Готовые модели строки события и полосы состояния (Фаза 56, D-04, D-05). Пакет не знает, что это
// за сущность: слова, тон и иконку выбирает тот, кто строит модель. Только типы, без импортов.

/** Тон события или статуса; цвета - UI-SPEC §Color, акцент среди них не бывает (DSN-04). */
export type EventTone = 'info' | 'work' | 'success' | 'danger' | 'neutral';

export interface ThreadEvent {
  key: string;
  auditId: number | null;
  atUtc: number;
  own: boolean;
  level: 'plain' | 'notable';
  tone: EventTone;
  /** Имя иконки ДС Link; незнакомое рисуется как `info`. */
  icon: string;
  /**
   * Текст до имени файла и ссылки: «Создана», «Приложен файл», «Объединена с». `file` и `request`
   * рисуются сразу после него. Если имя стоит в середине фразы («Файл «foto.jpg» удалён
   * навсегда»), вся фраза идёт сюда, а `file` = null.
   */
  text: string;
  actor: string | null;
  /** Вторая строка мелким текстом; бывает и у заметного («Устройство перемещено: …»). */
  second: string | null;
  /** Комментарий специалиста у заметного события. */
  comment: string | null;
  /** Имя без кавычек; `available: false` - обычный текст вместо кнопки. */
  file: { id: number; name: string; available: boolean } | null;
  /** Связанная заявка; `label` - готовое слово в нужном падеже: «заявкой №23». */
  request: { id: number; label: string } | null;
}

export interface StateBarModel {
  tone: EventTone;
  icon: string;
  status: string;
  place: { short: string; full: string } | null;
  /** Остальные части первой строки по порядку. */
  details: string[];
  /** Та из `details`, что с датой: она не обрезается никогда. null - даты в строке нет. */
  date: string | null;
  comment: string | null;
  title: string;
  /** Ключ события; null - полоса не кнопка. */
  targetKey: string | null;
  /** Кнопка справа; `label` - весь её текст: «Открыть заявку №23». */
  related: { id: number; label: string } | null;
}

/** Слова ветки: сам компонент не знает, к чему она относится. */
export interface ThreadTexts {
  /** Доступное имя ленты. */
  feedLabel: string;
  /** Подпись разделителя непрочитанного. */
  divider: string;
  placeholder: string;
  emptyTitle: string;
  /** Вторая строка пустой ленты; показывается, пока писать можно. */
  emptyBody: string | null;
  forwardNote: string | null;
  deleteFilesNote: string | null;
  removedFileHint: string | null;
  loading: string;
  loadError: string;
  /** Писать стало нельзя: тосты о черновике и о правке, подпись неотправленного. */
  closedDraft: string;
  closedEdit: string;
  closedPending: string;
}
