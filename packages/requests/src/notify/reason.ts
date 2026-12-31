// Повод уведомления по записи журнала заявки (Фаза 57, D-14, D-17; UI-SPEC §9.1).
import { eventCode, eventView } from '../chat/eventPresentation';

export type EventReason = 'created' | 'status' | 'other';

/**
 * Повод «Смена статуса» - у записей, с которыми наступает новый статус; какой, говорит `eventView`.
 * Неизвестный код - «Прочее событие». Полная таблица кодов - в гейте check-link-request-notify [NR1].
 */
export function eventReason(action: string): EventReason {
  if (eventCode(action) === 'create') return 'created';
  return eventView(action).status !== null ? 'status' : 'other';
}
