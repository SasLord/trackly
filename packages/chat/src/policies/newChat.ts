// Состояние диалога «Написать» (UI-SPEC §6.3): режим, подпись и доступность главной кнопки.
// Чистая функция; названия комнаты проверяются тем же зеркалом, что и сервером (GWR-04).
import { hasVisibleTitle, roomTitleError } from './roomTitle';
import { findExistingDialog } from './search';
import type { SearchConv } from './search';

/** Подсказка под полем «Название комнаты», пока видимого названия нет. */
export const NO_TITLE_HINT = 'Без названия комнату не создать';

export interface NewChatInput {
  /** id выбранных сотрудников (себя функция отбрасывает). */
  selected: number[];
  title: string;
  conversations: SearchConv[];
  meId?: number | null;
}

export interface NewChatState {
  mode: 'none' | 'dialog' | 'room';
  label: string;
  disabled: boolean;
  hint?: string;
  existingId?: number;
}

export function newChatState(input: NewChatInput): NewChatState {
  const ids = [...new Set(input.selected)].filter((id) => id !== input.meId);
  if (ids.length === 0) return { mode: 'none', label: 'Начать диалог', disabled: true };
  if (ids.length === 1) {
    const existing = findExistingDialog(ids[0], input.conversations);
    if (existing) {
      return { mode: 'dialog', label: 'Открыть диалог', disabled: false, existingId: existing.id };
    }
    return { mode: 'dialog', label: 'Начать диалог', disabled: false };
  }
  const err = roomTitleError(input.title);
  const state: NewChatState = {
    mode: 'room',
    label: 'Создать комнату',
    disabled: err !== null,
  };
  if (err !== null) state.hint = hasVisibleTitle(input.title) ? err : NO_TITLE_HINT;
  return state;
}
