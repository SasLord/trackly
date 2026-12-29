// Чистые функции вкладки «Журнал» (фаза 52, план 12; ADM-04, D-07, D-08). Без DOM: гейт
// check-chat-moderation грузит модуль в Node, рантайм-импорт один - подпись беседы. В журнале нет
// ни текстов сообщений, ни имён файлов (D-08): сервер их не присылает, а здесь их негде взять.
import { conversationLabel, isDeletedRequest } from './deletedView';
import type { ModLogRowDto } from './modApi';

export type ActionGroup = 'all' | 'mode' | 'views' | 'deletions' | 'rooms';

/** Единое отображение action -> строка «Действие» (UI-SPEC §6). Ровно 12 значений контракта. */
export const ACTION_LABELS: Readonly<Record<string, string>> = {
  mode_on: 'Режим расследования включён',
  mode_off: 'Режим расследования выключен',
  conv_open: 'Открыта чужая беседа',
  revisions_open: 'Открыта история правок',
  file_download: 'Скачан файл из чужой беседы',
  deleted_show: 'Показано удалённое сообщение',
  message_delete: 'Удалено чужое сообщение',
  message_purge: 'Сообщение удалено навсегда',
  author_assign: 'Назначен Автор',
  room_archive: 'Комната перенесена в архив',
  room_unarchive: 'Комната возвращена из архива',
  room_open_to_all: 'Комната открыта для всех',
};

export const MODE_OFF_AUTO = 'Режим расследования выключен автоматически';

/** Открытие расследованием, когда беседа - заявка (Фаза 56, UI-SPEC §10.4). */
export const CONV_OPEN_REQUEST = 'Открыта переписка заявки';

export const ACTION_FILTER_OPTIONS: ReadonlyArray<{ id: ActionGroup; label: string }> = [
  { id: 'all', label: 'Все действия' },
  { id: 'mode', label: 'Режим расследования' },
  { id: 'views', label: 'Просмотры' },
  { id: 'deletions', label: 'Удаления' },
  { id: 'rooms', label: 'Комнаты' },
];

export interface JournalRowView {
  id: number;
  atUtc: number;
  who: string;
  action: string;
  secondLine: string | null;
  conversation: string;
  requestDeleted: boolean;
}

/** «Выключен» со второй строкой-причиной — это автоматическое выключение (§6). */
export function actionText(
  action: string,
  secondLine?: string | null,
  requestId?: number | null,
): string {
  if (action === 'mode_off' && secondLine) return MODE_OFF_AUTO;
  if (action === 'conv_open' && requestId !== null && requestId !== undefined)
    return CONV_OPEN_REQUEST;
  return ACTION_LABELS[action] ?? action;
}

export function formatJournalRow(r: ModLogRowDto): JournalRowView {
  return {
    id: r.id,
    atUtc: r.atUtc,
    who: r.actorLabel,
    action: actionText(r.action, r.secondLine, r.requestId),
    secondLine: r.secondLine ? r.secondLine : null,
    conversation: conversationLabel(r) || '—',
    requestDeleted: isDeletedRequest(r),
  };
}

export interface ActorOption {
  id: string;
  label: string;
}

/** «Кто»: «Все» и встречавшиеся в загруженных строках; набор только растёт. */
export function mergeActors(known: ActorOption[], rows: readonly ModLogRowDto[]): ActorOption[] {
  const seen = new Set(known.map((a) => a.id));
  const out = [...known];
  for (const r of rows) {
    const id = String(r.actorUserId);
    if (seen.has(id)) continue;
    seen.add(id);
    out.push({ id, label: r.actorName });
  }
  return out;
}

export function footerText(shown: number, hasMore: boolean): string {
  return hasMore ? `Показано ${shown}` : `Показано ${shown} из ${shown}`;
}
