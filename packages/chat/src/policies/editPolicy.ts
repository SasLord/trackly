// Политика правки сообщения (Фаза 50, MOP-01, D-01..D-03). Чистые функции без рун и DOM:
// проверяются гейтом check-chat-edit. Права решает сервер; здесь только удобство интерфейса.

import { parseAppError } from '@trackly/transport/errors';
import { canSendDoc } from './composerKeys';
import { isWireBody } from './draftDoc';
import { hasUnknownNode } from './unknownNodes';

/** Подсказка пустой правки (UI-SPEC §9.8). */
export const EDIT_EMPTY_HINT =
  'Сообщение не может быть пустым. Чтобы убрать его, выберите «Удалить».';

export const EDIT_ERROR_TEXT = 'Не удалось сохранить изменения. Попробуйте ещё раз.';
export const EDIT_MENTION_ERROR_TEXT =
  'В сообщении упомянут человек, которому эта переписка недоступна. Уберите упоминание и сохраните снова.';

/** Отказ сервера на упоминание (`unknown_mention` в im_service.rs): своего кода у него нет. */
const UNKNOWN_MENTION = 'упомянут неизвестный пользователь';

/** Текст отказа сохранения: повтор не поможет, пока упоминание потерявшего доступ не убрано. */
export function editErrorText(e: unknown): string {
  const err = parseAppError(e);
  return err.code === 'VALIDATION' && err.message.includes(UNKNOWN_MENTION)
    ? EDIT_MENTION_ERROR_TEXT
    : EDIT_ERROR_TEXT;
}

/** Минимум полей сообщения, нужных политике правки. */
export interface EditableSource {
  id: number;
  kind: string;
  isOwn: boolean;
  deleted?: boolean;
  pending?: boolean;
  /** Метка пересланной копии: не null — копию править нельзя (D-33). */
  forwardedFrom?: unknown;
  /** Проводное тело: по нему узнаётся содержимое, незнакомое этому клиенту. */
  bodyJson?: string;
}

/** В документе есть узел, которого клиент не знает: правка его бы потеряла (RTE-16). */
function hasUnknownContent(bodyJson: string | undefined): boolean {
  if (bodyJson === undefined) return false;
  try {
    const v: unknown = JSON.parse(bodyJson);
    if (typeof v !== 'object' || v === null) return false;
    const doc = (v as Record<string, unknown>)['doc'];
    return doc !== undefined && hasUnknownNode(doc);
  } catch {
    return false; // не документ: обычный текст
  }
}

/**
 * Своё, текстовое, не удалённое и не неотправленное сообщение (D-01: без ограничения по времени).
 * Пересланная копия не правится (D-33): иначе над чужим текстом осталась бы подпись
 * «Переслано · автор: …». Сервер отвечает на такую правку отказом.
 * Сообщение с неизвестным узлом не правится: редактор сохранил бы его без этой части.
 */
export function isEditable(m: EditableSource): boolean {
  if (m.forwardedFrom != null) return false;
  if (hasUnknownContent(m.bodyJson)) return false;
  return m.isOwn && m.kind === 'text' && m.deleted !== true && m.pending !== true;
}

/** Последнее своё правимое сообщение ленты (порядок — по возрастанию seq); null — править нечего. */
export function lastEditable<T extends EditableSource>(messages: readonly T[]): T | null {
  for (let i = messages.length - 1; i >= 0; i -= 1) {
    const m = messages[i]!;
    if (isEditable(m)) return m;
  }
  return null;
}

/** Можно ли сохранить правку: есть текст или файлы, длина в пределах лимита. */
export function canSave(
  body: string,
  chipCount: number,
  plainLen?: number,
  liveInvalid = false,
): boolean {
  return canSendDoc(body, chipCount, plainLen, liveInvalid);
}

/** Почему сохранение невозможно: 'empty' — показать подсказку §9.8; null — можно. */
export function saveBlockReason(
  body: string,
  chipCount: number,
  plainLen?: number,
  liveInvalid = false,
): 'empty' | 'invalid' | null {
  if (canSave(body, chipCount, plainLen, liveInvalid)) return null;
  if (liveInvalid) return 'invalid';
  const empty = !isWireBody(body) && body.trim() === '' && chipCount <= 0;
  return empty ? 'empty' : 'invalid';
}

export interface EditKeyCtx {
  /** Идёт правка. */
  editing: boolean;
  /** Поле ввода пусто. */
  fieldEmpty: boolean;
}

export type EditKeyAction = 'startEditLast' | 'cancelEdit' | 'none';

/** Действие по клавише: ↑ в пустом поле открывает правку, Esc в правке отменяет (D-03). */
export function editActionForKey(key: string, ctx: EditKeyCtx): EditKeyAction {
  if (key === 'Escape' && ctx.editing) return 'cancelEdit';
  if (key === 'ArrowUp' && !ctx.editing && ctx.fieldEmpty) return 'startEditLast';
  return 'none';
}

/** Пришло удаление сообщения, которое сейчас правится: режим правки надо сбросить. */
export function shouldDropEdit(
  editingMessageId: number | null,
  incoming: readonly EditableSource[],
): boolean {
  if (editingMessageId === null) return false;
  return incoming.some((m) => m.id === editingMessageId && m.deleted === true);
}
