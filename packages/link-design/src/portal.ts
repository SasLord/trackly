// Перенос узла в ближайший остров .lk-root (меню): токены и тема острова действуют, обрезка
// родителями — нет. Svelte-действие.
export function mountInIsland(node: HTMLElement): { destroy: () => void } {
  node.closest('.lk-root')?.appendChild(node);
  // Узел вынесен из своего места: Svelte снимает диапазон родительского блока и его не найдёт.
  return { destroy: () => node.remove() };
}
