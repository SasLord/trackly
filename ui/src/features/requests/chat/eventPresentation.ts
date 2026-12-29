// Вид события заявки по коду действия. `eventView` - лента на модели чата (Фаза 56, UI-SPEC
// §2.2), `presentationFor` - прежний чат (Фаза 41.5), его удаляет план 56-29.
// Импорт только типов: check-chat-dates.mjs исполняет файл отдельно от остальных.
import type { EventTone as ThreadTone } from '@trackly/chat/policies/threadModels';

export type EventTone = 'info' | 'success' | 'warning' | 'danger' | 'neutral';
export type IconKind =
  | 'plus'
  | 'play'
  | 'person-plus'
  | 'merge'
  | 'arrow-right'
  | 'wrench'
  | 'return'
  | 'monitor'
  | 'check'
  | 'cross'
  | 'ban'
  | 'paperclip'
  | 'dot';

export interface EventPresentation {
  tone: EventTone;
  icon: IconKind;
  resolution: 'complete' | 'reject' | null;
}

const P = (
  tone: EventTone,
  icon: IconKind,
  resolution: 'complete' | 'reject' | null = null,
): EventPresentation => ({ tone, icon, resolution });

/** Код без приставки `custom:`: сервер пишет его и с ней, и без неё. */
export function eventCode(action: string): string {
  return action.startsWith('custom:') ? action.slice('custom:'.length) : action;
}

export function presentationFor(action: string): EventPresentation {
  switch (eventCode(action)) {
    case 'create':
      return P('info', 'plus');
    case 'accept':
    case 'repair_accept':
      return P('info', 'play');
    case 'repair_join':
      return P('info', 'person-plus');
    case 'repair_merge':
      return P('info', 'merge');
    case 'repair_merged_into':
      return P('neutral', 'merge');
    case 'repair_move':
      return P('warning', 'arrow-right');
    case 'repair_send':
      return P('warning', 'wrench');
    case 'repair_receive':
      return P('success', 'return');
    case 'repair_assign_device':
      return P('neutral', 'monitor');
    case 'complete':
    case 'repair_complete':
      return P('success', 'check', 'complete');
    case 'reject':
      return P('danger', 'cross', 'reject');
    case 'cancel':
    case 'repair_cancel':
      return P('danger', 'ban');
    default:
      return P('neutral', 'dot');
  }
}

export interface EventView {
  level: 'plain' | 'notable';
  tone: ThreadTone;
  /** Имя иконки ДС Link. */
  icon: string;
  /** Статус заявки (`requests.status`), который наступает с этим событием. */
  status: string | null;
  /** Результат: под ним стоит комментарий специалиста. */
  result: boolean;
}

const plain = (tone: ThreadTone, icon: string, status: string | null = null): EventView => ({
  level: 'plain',
  tone,
  icon,
  status,
  result: false,
});
const notable = (
  tone: ThreadTone,
  icon: string,
  status: string | null,
  result = false,
): EventView => ({ level: 'notable', tone, icon, status, result });

/**
 * Уровень, тон и иконка события. `repair_receive` рядом с `repair_complete` становится рядовым:
 * это решает `toThreadEvents`, которому видны соседи.
 */
export function eventView(action: string): EventView {
  switch (eventCode(action)) {
    case 'create':
      return plain('info', 'plus-circle', 'open');
    case 'accept':
    case 'repair_accept':
      return notable('work', 'play', 'in_progress');
    case 'repair_send':
      return notable('work', 'wrench', 'in_repair');
    case 'repair_receive':
      return notable('work', 'return', 'in_progress');
    case 'complete':
    case 'repair_complete':
      return notable('success', 'check', 'completed', true);
    case 'reject':
      return notable('danger', 'close-circle', 'rejected', true);
    case 'cancel':
    case 'repair_cancel':
      return notable('neutral', 'ban', 'cancelled');
    case 'repair_merged_into':
      return notable('neutral', 'merge', 'cancelled');
    case 'delete':
      return notable('danger', 'trash', null);
    case 'repair_move':
      return plain('work', 'arrow-right');
    case 'repair_assign_device':
      return plain('work', 'device');
    case 'repair_join':
      return plain('info', 'user-add');
    case 'repair_merge':
      return plain('info', 'merge');
    case 'attachment_added':
      return plain('info', 'paperclip');
    case 'attachment_deleted':
    case 'attachment_purged':
      return plain('danger', 'trash');
    case 'attachment_restored':
      return plain('success', 'rotate');
    default:
      return plain('neutral', 'info');
  }
}
