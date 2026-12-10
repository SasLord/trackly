// Текст черновика Фазы 48 (format text) -> документ редактора (Phase 49).
// Пустая строка разделяет абзацы, одиночный перевод строки внутри абзаца — hardBreak.
// Результат — вход для `editor.commands.setContent` и для `toWireDoc` (чистку делает она).

interface TextNode {
  type: 'text';
  text: string;
}
interface BreakNode {
  type: 'hardBreak';
}
interface Paragraph {
  type: 'paragraph';
  content?: (TextNode | BreakNode)[];
}

export function textToDoc(text: string): { type: 'doc'; content: Paragraph[] } {
  const normalized = text.replace(/\r\n?/g, '\n');
  const blocks = normalized.split(/\n{2,}/);
  const content: Paragraph[] = blocks.map((block) => {
    const inline: (TextNode | BreakNode)[] = [];
    block.split('\n').forEach((line, i) => {
      if (i > 0) inline.push({ type: 'hardBreak' });
      if (line !== '') inline.push({ type: 'text', text: line });
    });
    return inline.length > 0 ? { type: 'paragraph', content: inline } : { type: 'paragraph' };
  });
  return { type: 'doc', content };
}
