// Политика правки сообщения (Фаза 50, MOP-01, D-01..D-03). Чистые функции без рун и DOM:
// проверяются гейтом check-chat-edit. Права решает сервер; здесь только удобство интерфейса.

import { canSendDoc } from './composerKeys';
import { isWireBody } from './draftDoc';

/** Подсказка пустой правки (UI-SPEC §9.8). */
export const EDIT_EMPTY_HINT =
  'Сообщение не может быть пустым. Чтобы убрать его, выберите «Удалить».';

/** Минимум полей сообщения, нужных политике правки. */
export interface EditableSource {
  id: number;
  kind: string;
  isOwn: boolean;
  deleted?: boolean;
  pending?: boolean;
  /** Метка пересланной копии: не null — копию править нельзя (D-33). */
  forwardedFrom?: unknown;
}

/**
 * Своё, текстовое, не удалённое и не неотправленное сообщение (D-01: без ограничения по времени).
 * Пересланная копия не правится (D-33): иначе над чужим текстом осталась бы подпись
 * «Переслано · автор: …». Сервер отвечает на такую правку отказом.
 */
export function isEditable(m: EditableSource): boolean {
  if (m.forwardedFrom != null) return false;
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
