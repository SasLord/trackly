// Состояние диалога «Написать» (UI-SPEC §6.3): режим, подпись и доступность главной кнопки.
// Чистая функция; названия комнаты проверяются тем же зеркалом, что и сервером (GWR-04).
import { hasVisibleTitle, roomTitleError } from './roomTitle';
import { findExistingDialog, normalizeQuery } from './search';
import type { SearchConv } from './search';

/** Подсказка под полем «Название комнаты», пока видимого названия нет. */
export const NO_TITLE_HINT = 'Без названия комнату не создать';

export interface NewChatInput {
  /** id выбранных сотрудников (себя функция отбрасывает). */
  selected: number[];
  title: string;
  conversations: SearchConv[];
  meId?: number | null;
  /** Отмечена строка «Все сотрудники»: выбор людей на режим не влияет (D-12). */
  everyone?: boolean;
}

export interface NewChatState {
  mode: 'none' | 'dialog' | 'room' | 'everyone';
  label: string;
  disabled: boolean;
  hint?: string;
  existingId?: number;
}

/** Комната любого вида: главная кнопка ждёт видимого названия (D-13). */
function titled(mode: 'room' | 'everyone', label: string, title: string): NewChatState {
  const err = roomTitleError(title);
  const state: NewChatState = { mode, label, disabled: err !== null };
  if (err !== null) state.hint = hasVisibleTitle(title) ? err : NO_TITLE_HINT;
  return state;
}

export function newChatState(input: NewChatInput): NewChatState {
  if (input.everyone) {
    return titled('everyone', 'Создать комнату для всех', input.title);
  }
  const ids = [...new Set(input.selected)].filter((id) => id !== input.meId);
  if (ids.length === 0) return { mode: 'none', label: 'Начать диалог', disabled: true };
  if (ids.length === 1) {
    const existing = findExistingDialog(ids[0], input.conversations);
    if (existing) {
      return { mode: 'dialog', label: 'Открыть диалог', disabled: false, existingId: existing.id };
    }
    return { mode: 'dialog', label: 'Начать диалог', disabled: false };
  }
  return titled('room', 'Создать комнату', input.title);
}

/** Ключевые слова строки «Все сотрудники» (UI-SPEC §2.2). */
const EVERYONE_KEYS = [
  'все',
  'всем',
  'всех',
  'сотрудники',
  'сотрудников',
  'общий',
  'общая',
  'общее',
  'для',
];

/** Каждое слово запроса - начало хотя бы одного ключевого слова; пустой запрос совпадает. */
export function matchesEveryone(query: string): boolean {
  return normalizeQuery(query)
    .split(/\s+/)
    .filter(Boolean)
    .every((w) => EVERYONE_KEYS.some((k) => k.startsWith(w)));
}

export interface EveryoneToggle<T> {
  on: boolean;
  selected: T[];
  /** Выбор людей до отметки: вернётся при её снятии (D-16). */
  remembered: T[];
}

export function toggleEveryone<T>(s: EveryoneToggle<T>): EveryoneToggle<T> {
  if (s.on) return { on: false, selected: s.remembered, remembered: [] };
  return { on: true, selected: [], remembered: s.selected };
}
