// Когда поле показывает плейсхолдер. Не `editor.isEmpty`: TipTap считает пустым любой документ без
// текста, и подсказка ложится поверх пустого списка, цитаты, блока кода или таблицы.
interface PlaceholderDoc {
  childCount: number;
  firstChild: { type: { name: string }; content: { size: number } } | null;
}

export function showPlaceholder(doc: PlaceholderDoc): boolean {
  const first = doc.firstChild;
  return doc.childCount === 1 && first?.type.name === 'paragraph' && first.content.size === 0;
}
