// Прокрутка ленты (UI-SPEC §7.4, CHT-08). Чистый TS без импортов: Node-гейт исполняет файл
// настоящим кодом. Safari не умеет якорение прокрутки, поэтому позицию после вставки сверху
// восстанавливаем вручную по приросту scrollHeight (на контейнере overflow-anchor: none).

/** Допуск «лента у низа», px. */
export const NEAR_BOTTOM_PX = 40;

export interface AnchorInput {
  prevScrollHeight: number;
  prevScrollTop: number;
  newScrollHeight: number;
}

/** scrollTop после вставки сверху: прежняя позиция плюс прирост высоты. */
export function anchorScrollTop(a: AnchorInput): number {
  return a.prevScrollTop + (a.newScrollHeight - a.prevScrollHeight);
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
