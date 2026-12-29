// Ответ на сообщение (RTE-06, D-19): кому можно отвечать и как подписывать цитату в строке ответа.
// Чистые функции: сервер всё равно проверяет принадлежность оригинала беседе и окно читателя.
import { authorLabel } from './author';
import { mediaPreview, previewText } from './preview';
import type { ImMessage, ImReplyTo } from '../types';

/** Сколько знаков начала сообщения показывает строка ответа. */
export const REPLY_SNIPPET_MAX = 80;

export interface ReplyCandidate {
  /** `text` и прочие пользовательские виды; `system` и `deleted` отвечать не позволяют. */
  kind: string;
  /** Сообщение ещё не подтверждено сервером (неотправленное). */
  pending?: boolean;
  /** Сообщение удалено (D-06): отвечать нельзя. */
  deleted?: boolean;
}

export interface ReplySource extends ReplyCandidate {
  id: number;
  seq: number;
  bodyJson: string;
  bodyText: string;
  authorUserId?: number | null;
  authorFullName?: string | null;
  attachments?: { mime: string; name: string; deleted?: boolean }[];
}

/** Можно ли ответить на сообщение: только на отправленное пользовательское. */
export function canReply(m: ReplyCandidate): boolean {
  if (m.pending === true) return false;
  if (m.deleted === true) return false;
  return m.kind !== 'system' && m.kind !== 'deleted';
}

/** Ответ, выбранный в беседе: то, что рисует строка над полем. */
export interface ReplyTarget {
  id: number;
  seq: number;
  author: string;
  snippet: string;
}

/** Превью по вложениям; удалённые из «Вложений» не называются (зеркало Rust `message_preview`). */
function filesPreview(items: { mime: string; name: string; deleted?: boolean }[]): string {
  const live = items.filter((a) => a.deleted !== true);
  return items.length > 0 && live.length === 0 ? 'Файл удалён' : mediaPreview(live);
}

/** Автор и начало текста; без текста — «Изображение» или «Файл: имя» (D-06). */
export function replyLabel(m: ReplySource): { author: string; snippet: string } {
  const author = authorLabel(m);
  const flat = previewText(m.bodyJson, m.bodyText).replace(/\s+/g, ' ').trim();
  if (flat === '') {
    return { author, snippet: filesPreview(m.attachments ?? []) };
  }
  return { author, snippet: [...flat].slice(0, REPLY_SNIPPET_MAX).join('') };
}

/** Предельная длина строки превью цитаты (зеркало Rust `first_line_preview`). */
const QUOTE_LINE_MAX = 120;

/** Превью цитаты: первая непустая строка до 120 знаков, без текста — по вложениям (D-06). */
function quotePreview(m: ImMessage): string {
  const line =
    previewText(m.bodyJson, m.bodyText)
      .split('\n')
      .map((l) => l.trim())
      .find((l) => l !== '') ?? '';
  if (line !== '') {
    const chars = [...line];
    return chars.length > QUOTE_LINE_MAX ? `${chars.slice(0, QUOTE_LINE_MAX).join('')}…` : line;
  }
  return filesPreview(m.attachments ?? []);
}

/**
 * Переписывает цитату во всех кэшированных ответах на изменённый или удалённый оригинал (D-04).
 * Ответ сам в дельту не попадает (rev растёт только у оригинала), поэтому клиент делает это при
 * слиянии. Правка: текущий текст из дельты; удаление: цитата без автора и текста. Оригинал вне
 * кэша ничего не меняет; прочие сообщения возвращаются теми же объектами.
 */
export function requoteReplies(items: ImMessage[], changed: ImMessage): ImMessage[] {
  return items.map((m) => {
    if (m.replyToId !== changed.id) return m;
    const prev: ImReplyTo = m.replyTo ?? {
      id: changed.id,
      seq: changed.seq,
      available: false,
      authorFullName: null,
      preview: null,
    };
    const replyTo: ImReplyTo =
      changed.deleted === true || changed.purged === true
        ? { ...prev, available: false, deleted: true, authorFullName: null, preview: null }
        : {
            ...prev,
            available: true,
            deleted: false,
            authorFullName: changed.authorFullName ?? null,
            preview: quotePreview(changed),
          };
    return { ...m, replyTo };
  });
}
