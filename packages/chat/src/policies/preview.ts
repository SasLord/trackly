// Вторая строка беседы в сайдбаре (UI-SPEC §6.2). Возвращает данные, не разметку:
// рендер — только текстовыми узлами (T-48-13-01).

import { plainProjection } from '../doc/plainProjection';
import { isRoomLike } from './kinds';
import { plural } from './plural';

/** Предельная длина имени файла в строке превью (зеркало Rust MEDIA_PREVIEW_NAME_MAX). */
const MEDIA_NAME_MAX = 40;

/**
 * Превью сообщения без текста (D-06): одна картинка — «Изображение», один файл — «Файл: имя»,
 * несколько — «N файл/файла/файлов». Зеркало Rust `media_preview`; сверяется с общей
 * golden-фикстурой scripts/fixtures/chat-preview/cases.json гейтом check-chat-preview.
 */
export function mediaPreview(items: { mime: string; name: string }[]): string {
  if (items.length === 0) return '';
  if (items.length === 1) {
    const it = items[0] as { mime: string; name: string };
    if (it.mime.startsWith('image/')) return 'Изображение';
    const chars = [...it.name];
    return chars.length > MEDIA_NAME_MAX
      ? `Файл: ${chars.slice(0, MEDIA_NAME_MAX).join('')}…`
      : `Файл: ${it.name}`;
  }
  return `${items.length} ${plural(items.length, ['файл', 'файла', 'файлов'])}`;
}

/** Разделитель текстов ячеек в превью таблицы (D-15). */
const TABLE_CELL_SEPARATOR = ' · ';
/** Превью таблицы без единого слова (D-15). */
const EMPTY_TABLE_PREVIEW = 'Таблица';

interface PreviewNode {
  type?: string;
  content?: PreviewNode[];
}

const nodeText = (doc: unknown): string => plainProjection(JSON.stringify({ v: 1, doc }));

/**
 * Текст сообщения для превью (D-15). Без таблицы — `bodyText` как есть. С таблицей: текст блоков
 * до первой таблицы, иначе тексты её ячеек через « · », для пустой — «Таблица». Зеркало Rust
 * `preview_text`; сверяется с общей фикстурой scripts/fixtures/chat-preview/table-cases.json.
 */
export function previewText(bodyJson: string | undefined, bodyText: string): string {
  if (!bodyJson?.includes('"table"')) return bodyText;
  let blocks: PreviewNode[];
  try {
    const v = JSON.parse(bodyJson) as { doc?: { content?: unknown } } | null;
    const content = v?.doc?.content;
    if (!Array.isArray(content)) return bodyText;
    blocks = content as PreviewNode[];
  } catch {
    return bodyText;
  }
  const at = blocks.findIndex((b) => b?.type === 'table');
  if (at < 0) return bodyText;
  const before = nodeText({ type: 'doc', content: blocks.slice(0, at) });
  if (before.trim() !== '') return before;
  const cells = (blocks[at]?.content ?? [])
    .flatMap((row) => row.content ?? [])
    .map((cell) => nodeText(cell).trim())
    .filter((t) => t !== '');
  return cells.length > 0 ? cells.join(TABLE_CELL_SEPARATOR) : EMPTY_TABLE_PREVIEW;
}

export interface PreviewConv {
  kind: string;
  lastMessage?: {
    kind: string;
    authorUserId: number | null;
    bodyText: string;
    authorFullName?: string | null;
    /** Вложения последнего сообщения, если хост их знает (D-06). */
    media?: { mime: string; name: string }[];
    /** Явный признак удаления (D-06): текст не читается, превью «Сообщение удалено». */
    deleted?: boolean;
    /** Стёрто навсегда (Фаза 52): сервер подменяет превью предыдущим сообщением, строку не рисуем. */
    purged?: boolean;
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
  if (!m || m.purged === true) return { draft: false, prefix: '', text: '', italic: false };
  if (m.kind === 'system') return { draft: false, prefix: '', text: m.bodyText, italic: false };
  // Удалённое: по явному полю deleted (D-06), bodyText не читается.
  if (m.deleted === true || m.kind === 'deleted')
    return { draft: false, prefix: '', text: 'Сообщение удалено', italic: true };
  const text =
    m.bodyText.trim() !== ''
      ? m.bodyText
      : m.media && m.media.length > 0
        ? mediaPreview(m.media)
        : 'Вложение';
  const own = meId !== null && m.authorUserId === meId;
  let prefix = '';
  if (own) prefix = 'Вы: ';
  else if (isRoomLike(conv.kind) && m.authorFullName) prefix = `${m.authorFullName}: `;
  return { draft: false, prefix, text, italic: false };
}
