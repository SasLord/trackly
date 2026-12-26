// Чистые функции вкладки «Комнаты» (фаза 52, план 19; ADM-06, D-15, D-16).
// Без DOM и без рантайм-импортов: модуль грузится гейтом check-chat-moderation в Node (там
// типы снимает typescript); единственный рантайм-импорт - чистый policies/kinds.
import { isEveryone } from '@trackly/chat/policies/kinds';
import type { ModPersonDto, ModRoomRowDto } from './modApi';

export const PAGE_SIZE = 50;

export type RoomStateFilter = 'all' | 'active' | 'archived';

export const STATE_FILTERS: { value: RoomStateFilter; label: string }[] = [
  { value: 'all', label: 'Все' },
  { value: 'active', label: 'Активные' },
  { value: 'archived', label: 'В архиве' },
];

export type RoomAction = 'assign' | 'archive' | 'openToAll' | 'unarchive';

export interface RoomMenuItem {
  key: RoomAction;
  label: string;
  danger?: boolean;
}

export const ASSIGN_LABEL = 'Назначить Автора';
export const ARCHIVE_LABEL = 'Архивировать';
export const UNARCHIVE_LABEL = 'Вернуть из архива';
export const OPEN_TO_ALL_LABEL = 'Открыть для всех';

/** Пункты меню строки: активная комната и комната в архиве (от режима расследования не зависят). */
export function menuItemsFor(room: Pick<ModRoomRowDto, 'archived' | 'kind'>): RoomMenuItem[] {
  if (room.archived) return [{ key: 'unarchive', label: UNARCHIVE_LABEL }];
  const items: RoomMenuItem[] = [
    { key: 'assign', label: ASSIGN_LABEL },
    { key: 'archive', label: ARCHIVE_LABEL, danger: true },
  ];
  // Комната «для всех» уже открыта; обратного перехода нет (D-04).
  if (!isEveryone(room.kind)) items.push({ key: 'openToAll', label: OPEN_TO_ALL_LABEL });
  return items;
}

/**
 * Нужен ли выбор Автора при возврате из архива (D-16, Q5): нет действующего Автора или нет
 * активных участников. Сервер остаётся арбитром (AUTHOR_REQUIRED); это только подсказка клиенту.
 */
export function needsAuthorOnUnarchive(
  room: Pick<ModRoomRowDto, 'noAuthor' | 'activeMembers'>,
): boolean {
  return room.noAuthor || room.activeMembers === 0;
}

/** Значение фильтра для запроса: «Все» не передаётся. */
export function stateParam(f: RoomStateFilter): 'active' | 'archived' | undefined {
  return f === 'all' ? undefined : f;
}

export function stateLabel(room: Pick<ModRoomRowDto, 'archived'>): string {
  return room.archived ? 'В архиве' : 'Активна';
}

/** Порядок таблицы: активные, затем архив; внутри группы порядок сервера (по названию). */
export function sortRooms<T extends Pick<ModRoomRowDto, 'archived'>>(rows: T[]): T[] {
  return [...rows.filter((r) => !r.archived), ...rows.filter((r) => r.archived)];
}

export function footerText(shown: number, total: number): string {
  return `Показано ${shown} из ${total}`;
}

export const SECTION_MEMBERS = 'Участники комнаты';
export const SECTION_OTHERS = 'Другие сотрудники';
export const SECTION_EMPLOYEES = 'Сотрудники';
export const NOT_MEMBER_HINT = 'Сотрудник не состоит в комнате и будет добавлен в неё.';

export type PickerMode = 'assign' | 'unarchive';

/** Секция строки в списке выбора: в режиме возврата одна секция «Сотрудники». */
export function sectionOf(person: Pick<ModPersonDto, 'isMember'>, mode: PickerMode): string {
  if (mode === 'unarchive') return SECTION_EMPLOYEES;
  return person.isMember ? SECTION_MEMBERS : SECTION_OTHERS;
}

/** Участники комнаты идут выше остальных; внутри секции порядок сервера. */
export function orderPeople<T extends Pick<ModPersonDto, 'isMember'>>(
  people: T[],
  mode: PickerMode,
): T[] {
  if (mode === 'unarchive') return people;
  return [...people.filter((p) => p.isMember), ...people.filter((p) => !p.isMember)];
}

/** Подсказка под полем: только в режиме назначения и только для неучастника. */
export function showNotMemberHint(
  person: Pick<ModPersonDto, 'isMember'> | null,
  mode: PickerMode,
): boolean {
  return mode === 'assign' && person !== null && !person.isMember;
}

export function pickerIntro(mode: PickerMode, title: string, hasAuthor: boolean): string {
  if (mode === 'unarchive')
    return `В комнате «${title}» нет активных участников. Выберите Автора — он будет добавлен в комнату.`;
  return hasAuthor
    ? `Комната «${title}». Прежний Автор останется участником.`
    : `Комната «${title}».`;
}

function errField(e: unknown, key: 'code' | 'message'): string {
  if (e === null || typeof e !== 'object') return '';
  const v = (e as Record<string, unknown>)[key];
  return typeof v === 'string' ? v : '';
}

/** Сервер: возврат комнаты без действующего Автора (VALIDATION, details.message). */
export function isAuthorRequired(e: unknown): boolean {
  if (e === null || typeof e !== 'object') return false;
  const details = (e as Record<string, unknown>).details;
  const dm =
    details !== null && typeof details === 'object'
      ? (details as Record<string, unknown>).message
      : undefined;
  return dm === 'AUTHOR_REQUIRED' || errField(e, 'message').includes('AUTHOR_REQUIRED');
}

/** Сервер: состояние комнаты уже изменил другой администратор (CONFLICT). */
export function isStateConflict(e: unknown): boolean {
  return errField(e, 'code').toUpperCase() === 'CONFLICT';
}
