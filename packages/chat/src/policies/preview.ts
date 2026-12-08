// Вторая строка беседы в сайдбаре (UI-SPEC §6.2). Возвращает данные, не разметку:
// рендер — только текстовыми узлами (T-48-13-01).

export interface PreviewConv {
  kind: string;
  lastMessage?: {
    kind: string;
    authorUserId: number | null;
    bodyText: string;
    authorFullName?: string | null;
  } | null;
}

export interface Preview {
  /** Жирный префикс «Черновик:» — рисуется отдельно от текста. */
  draft: boolean;
  /** Префикс автора («Иванов И.И.: », «Вы: ») либо пусто. */
  prefix: string;
  text: string;
  /** Курсив — «Сообщение удалено». */
  italic: boolean;
}

export function previewLine(conv: PreviewConv, meId: number | null, draftBody?: string): Preview {
  const dr = (draftBody ?? '').trim();
  if (dr) return { draft: true, prefix: '', text: dr, italic: false };
  const m = conv.lastMessage;
  if (!m) return { draft: false, prefix: '', text: '', italic: false };
  if (m.kind === 'system') return { draft: false, prefix: '', text: m.bodyText, italic: false };
  if (m.kind === 'deleted')
    return { draft: false, prefix: '', text: 'Сообщение удалено', italic: true };
  const text = m.bodyText.trim() === '' ? 'Вложение' : m.bodyText;
  const own = meId !== null && m.authorUserId === meId;
  let prefix = '';
  if (own) prefix = 'Вы: ';
  else if (conv.kind === 'room' && m.authorFullName) prefix = `${m.authorFullName}: `;
  return { draft: false, prefix, text, italic: false };
}
