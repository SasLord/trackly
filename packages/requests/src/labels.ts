// Подписи заявки: тип, статус, предмет. Одни и те же в Trackly и Link.
import type { RequestDto } from './types';

export const REQUEST_TYPE_LABELS = {
  cartridge_replace: 'Замена картриджа',
  repair: 'Ремонт',
  free_form: 'Свободная форма',
  /** Только в Trackly: в Link таких заявок нет. */
  ad_register: 'Регистрация AD',
} as const;

export function requestTypeLabel(type: string): string {
  return Object.hasOwn(REQUEST_TYPE_LABELS, type)
    ? REQUEST_TYPE_LABELS[type as keyof typeof REQUEST_TYPE_LABELS]
    : REQUEST_TYPE_LABELS.free_form;
}

/** Подписи статусов заявок — те же слова, что в списке и карточке заявки. */
export function requestStatusLabel(status: string): string {
  switch (status) {
    case 'open':
      return 'Создана';
    case 'in_progress':
      return 'В работе';
    case 'in_repair':
      return 'В ремонте';
    case 'completed':
      return 'Выполнена';
    case 'cancelled':
      return 'Отменена';
    default:
      return 'Отклонена';
  }
}

/** Тон Badge в Trackly. */
export function requestStatusVariant(status: string): 'default' | 'accent' | 'success' | 'warning' {
  if (status === 'open') return 'accent';
  if (status === 'in_progress' || status === 'in_repair') return 'warning';
  if (status === 'completed') return 'success';
  return 'default';
}

export type RequestStatusTone = 'info' | 'warning' | 'success' | 'danger' | 'muted';

/** Тон статуса в Link (UI-SPEC «Статусы»). */
export function requestStatusTone(status: string): RequestStatusTone {
  switch (status) {
    case 'open':
      return 'info';
    case 'in_progress':
    case 'in_repair':
      return 'warning';
    case 'completed':
      return 'success';
    case 'rejected':
      return 'danger';
    default:
      return 'muted';
  }
}

/** Заявка в списке «Активные»; остальные - в «Закрытых». */
export function isActiveStatus(status: string): boolean {
  return status === 'open' || status === 'in_progress' || status === 'in_repair';
}

const SUBJECT_MAX = 120;

/** Начало текста одной строкой; лишнее на экране обрезает многоточие. */
function beginning(text: string | null): string {
  const chars = Array.from((text ?? '').trim().replace(/\s+/g, ' '));
  return chars.length > SUBJECT_MAX ? `${chars.slice(0, SUBJECT_MAX).join('')}…` : chars.join('');
}

/** О чём заявка. У ремонта устройство сервер отдаёт в том же `printerName`. */
export function requestSubject(
  row: Pick<RequestDto, 'requestType' | 'printerName' | 'description'>,
): string {
  const device = row.printerName?.trim() || null;
  if (row.requestType === 'cartridge_replace') return device ?? 'Принтер не указан';
  if (row.requestType === 'repair' && device !== null) return device;
  return beginning(row.description);
}
