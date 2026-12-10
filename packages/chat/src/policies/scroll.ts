// Прокрутка ленты (UI-SPEC §7.4, CHT-08). Чистый TS без импортов: Node-гейт исполняет файл
// настоящим кодом. Safari не умеет якорение прокрутки, поэтому позицию после вставки сверху
// восстанавливаем вручную по сдвигу видимого сообщения (на контейнере overflow-anchor: none).

/** Допуск «лента у низа», px. */
export const NEAR_BOTTOM_PX = 40;

export interface AnchorInput {
  /** Положение сообщения-якоря в содержимом ленты до запроса. */
  prevOffset: number;
  /** Оно же после вставки. */
  newOffset: number;
  /** Текущая прокрутка: за время запроса человек мог уехать. */
  scrollTop: number;
}

/** scrollTop после вставки сверху: текущая позиция плюс сдвиг якоря. */
export function anchorScrollTop(a: AnchorInput): number {
  return a.scrollTop + (a.newOffset - a.prevOffset);
}

export interface TailChange {
  /** Сколько сообщений добавилось снизу. */
  grew: number;
  /** Среди них есть своё. */
  ownTail: boolean;
  /** Только что нажали «Отправить». */
  sentNow: boolean;
  /** Добавила подгрузка страницы вниз, а не новое сообщение. */
  fromPage: boolean;
  nearBottom: boolean;
  hasNewer: boolean;
}

/**
 * Хвост ленты изменился: ехать вниз, посчитать на «↓» или ничего (§7.4). Дочитанная страница
 * вниз не тянет: непрочитанное иначе пролетит мимо и отметится прочитанным (D-05).
 */
export function tailAction(c: TailChange): 'bottom' | 'count' | 'none' {
  if (c.sentNow) return 'bottom';
  if (c.grew === 0 || c.fromPage) return 'none';
  if (c.ownTail || (c.nearBottom && !c.hasNewer)) return 'bottom';
  return 'count';
}

export interface ScrollMetrics {
  scrollHeight: number;
  scrollTop: number;
  clientHeight: number;
}

/** Лента у низа: остаток до низа не больше допуска. */
export function isNearBottom(m: ScrollMetrics, tolerancePx: number = NEAR_BOTTOM_PX): boolean {
  return m.scrollHeight - m.scrollTop - m.clientHeight <= tolerancePx;
}

export interface MediaSettle {
  /** Начальная позиция уже задана. */
  positioned: boolean;
  nearBottom: boolean;
  /** В окне нет хвоста беседы. */
  hasNewer: boolean;
  /** Идёт подгрузка страницы: якорение позиции важнее. */
  paging: boolean;
}

/**
 * Картинка догрузилась и сдвинула содержимое уже после автоскролла (G-4): тянуть ленту вниз
 * только если человек был у низа и низ окна совпадает с низом беседы.
 */
export function shouldStickOnMediaLoad(c: MediaSettle): boolean {
  if (!c.positioned) return false;
  if (!c.nearBottom) return false;
  if (c.hasNewer) return false;
  if (c.paging) return false;
  return true;
}
