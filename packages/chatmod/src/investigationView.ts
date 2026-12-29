// Чистые функции вкладки «Расследование» (фаза 52, план 14; ADM-04, D-05, O-11).
// Без DOM; единственный рантайм-импорт - чистый policies/kinds: модуль грузится гейтом
// check-chat-moderation в Node, остальные импорты только `import type`; форматирование даты
// передаётся снаружи.
import { isEveryone, isRequest, isRoomLike } from '@trackly/chat/policies/kinds';
import type { ModConversationRowDto, ModRequestRowDto } from './modApi';

export const PAGE_SIZE = 50;
export const NO_MESSAGES = '—';

export type KindFilter = 'all' | 'dialog' | 'room';

export const KIND_OPTIONS: ReadonlyArray<{ id: KindFilter; label: string }> = [
  { id: 'all', label: 'Все' },
  { id: 'dialog', label: 'Диалоги' },
  { id: 'room', label: 'Комнаты' },
];

/** Сколько ФИО показывается в колонке «Участники»; остальные — «и ещё {N}». */
export const SHOWN_PARTICIPANTS = 3;

/** «Петров П.П., Сидорова А.В., Иванов И.И. и ещё 2»; `list` — первые, `rest` — сколько ещё. */
export function participantsLabel(list: readonly string[], rest: number): string {
  const shown = list.slice(0, SHOWN_PARTICIPANTS).join(', ');
  const extra = Math.max(rest, 0) + Math.max(list.length - SHOWN_PARTICIPANTS, 0);
  if (extra > 0) return shown === '' ? `и ещё ${extra}` : `${shown} и ещё ${extra}`;
  return shown === '' ? '—' : shown;
}

/** Колонка «Участники»: у комнаты «для всех» вместо перечня ФИО - «Все сотрудники · N». */
export function rowParticipantsLabel(
  row: Pick<ModConversationRowDto, 'kind' | 'participants' | 'restCount' | 'memberCount'>,
): string {
  if (!isEveryone(row.kind)) return participantsLabel(row.participants, row.restCount);
  const n = row.memberCount;
  return n === null || n === undefined ? 'Все сотрудники' : `Все сотрудники · ${n}`;
}

/** Только дата и время последнего сообщения (O-11), «—», если сообщений нет. Текста нет. */
export function lastMessageLabel(
  utc: number | null | undefined,
  format: (utc: number) => string = String,
): string {
  if (utc === null || utc === undefined) return NO_MESSAGES;
  return format(utc);
}

export interface RowKind {
  /** Своя беседа: администратор действующий участник — открывается в разделе «Чат». */
  own: boolean;
  /** Чужая беседа: метка «Чужая беседа», вход только через промежуточный экран. */
  foreign: boolean;
  archived: boolean;
}

export function rowKind(row: Pick<ModConversationRowDto, 'foreign' | 'archived'>): RowKind {
  return { own: !row.foreign, foreign: row.foreign, archived: row.archived };
}

/** Фильтр «Тип» работает по уже загруженным строкам: сервер вида не принимает. */
export function matchesKind(row: Pick<ModConversationRowDto, 'kind'>, kind: KindFilter): boolean {
  if (kind === 'all') return true;
  return kind === 'dialog' ? !isRoomLike(row.kind) && !isRequest(row.kind) : isRoomLike(row.kind);
}

export function footerText(shown: number, total: number): string {
  return `Показано ${shown} из ${Math.max(total, shown)}`;
}

/** Слияние страницы без дублей (ответ по смещению может сдвинуться между запросами). */
export function mergePage(
  have: readonly ModConversationRowDto[],
  page: readonly ModConversationRowDto[],
): ModConversationRowDto[] {
  const ids = new Set(have.map((r) => r.id));
  return [...have, ...page.filter((r) => !ids.has(r.id))];
}

// ---- заявки (фаза 56, D-22) ----

/** Слова - как в списке заявок (RequestListRow). */
const REQUEST_TYPES: Record<string, string> = {
  cartridge_replace: 'Замена картриджа',
  repair: 'Ремонт',
  free_form: 'Свободная форма',
};

/** «Заявка №23 · Ремонт»; у незнакомого типа - только номер. */
export function requestTitle(id: number, type: string): string {
  const word = Object.hasOwn(REQUEST_TYPES, type) ? REQUEST_TYPES[type] : null;
  return word === null ? `Заявка №${id}` : `Заявка №${id} · ${word}`;
}

export function requestParticipantsLabel(
  row: Pick<ModRequestRowDto, 'participantNames' | 'participantTotal'>,
): string {
  return participantsLabel(
    row.participantNames,
    row.participantTotal - row.participantNames.length,
  );
}

/** Слияние страницы списка заявок без дублей. */
export function mergeRequestPage(
  have: readonly ModRequestRowDto[],
  page: readonly ModRequestRowDto[],
): ModRequestRowDto[] {
  const ids = new Set(have.map((r) => r.conversationId));
  return [...have, ...page.filter((r) => !ids.has(r.conversationId))];
}
