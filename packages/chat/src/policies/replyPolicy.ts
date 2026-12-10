// Ответ на сообщение (RTE-06, D-19): кому можно отвечать и как подписывать цитату в строке ответа.
// Чистые функции: сервер всё равно проверяет принадлежность оригинала беседе и окно читателя.
import { mediaPreview } from './preview';

/** Сколько знаков начала сообщения показывает строка ответа. */
export const REPLY_SNIPPET_MAX = 80;

export interface ReplyCandidate {
  /** `text` и прочие пользовательские виды; `system` и `deleted` отвечать не позволяют. */
  kind: string;
  /** Сообщение ещё не подтверждено сервером (неотправленное). */
  pending?: boolean;
}

export interface ReplySource extends ReplyCandidate {
  id: number;
  seq: number;
  bodyText: string;
  authorFullName?: string | null;
  attachments?: { mime: string; name: string }[];
}

/** Можно ли ответить на сообщение: только на отправленное пользовательское. */
export function canReply(m: ReplyCandidate): boolean {
  if (m.pending === true) return false;
  return m.kind !== 'system' && m.kind !== 'deleted';
}

/** Ответ, выбранный в беседе: то, что рисует строка над полем. */
export interface ReplyTarget {
  id: number;
  seq: number;
  author: string;
  snippet: string;
}

/** Автор и начало текста; без текста — «Изображение» или «Файл: имя» (D-06). */
export function replyLabel(m: ReplySource): { author: string; snippet: string } {
  const author = m.authorFullName ?? '';
  const flat = m.bodyText.replace(/\s+/g, ' ').trim();
  if (flat === '') {
    return { author, snippet: mediaPreview(m.attachments ?? []) };
  }
  return { author, snippet: [...flat].slice(0, REPLY_SNIPPET_MAX).join('') };
}
