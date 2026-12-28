// Обрезан ли текст по числу строк (Фаза 56): от этого зависит кнопка «Показать полностью».

/**
 * Следит за элементом с `-webkit-line-clamp` и сообщает, помещается ли текст целиком. Сразу и при
 * каждой смене размера. Звать из `$effect`, прочитав в нём текст: сама смена текста размер
 * обрезанного блока не меняет. Возвращает отписку.
 */
export function watchClamp(el: HTMLElement, onchange: (clamped: boolean) => void): () => void {
  const measure = (): void => onchange(el.scrollHeight > el.clientHeight + 1);
  measure();
  const ro = new ResizeObserver(measure);
  ro.observe(el);
  return () => ro.disconnect();
}
