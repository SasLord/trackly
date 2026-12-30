// Вид события заявки по коду действия: уровень, тон, иконка и статус (Фаза 56, UI-SPEC §2.2).
import type { EventTone } from '@trackly/chat/policies/threadModels';

/** Код без приставки `custom:`: сервер пишет его и с ней, и без неё. */
export function eventCode(action: string): string {
  return action.startsWith('custom:') ? action.slice('custom:'.length) : action;
}

export interface EventView {
  level: 'plain' | 'notable';
  tone: EventTone;
  /** Имя иконки ДС Link. */
  icon: string;
  /** Статус заявки (`requests.status`), который наступает с этим событием. */
  status: string | null;
  /** Результат: под ним стоит комментарий специалиста. */
  result: boolean;
}

const plain = (tone: EventTone, icon: string, status: string | null = null): EventView => ({
  level: 'plain',
  tone,
  icon,
  status,
  result: false,
});
const notable = (
  tone: EventTone,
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
