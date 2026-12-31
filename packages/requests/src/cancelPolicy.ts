// Отмена заявки её автором (Фаза 57, D-25, UI-SPEC §5). Решает только видимость кнопки: права и
// статус проверяет сервер.
import type { RepairStateDto, RequestDto } from './types';

/** Устройство не перемещали и в сервис не отдавали. Состояние не загружено - неизвестно, то есть нет. */
export function isRepairFresh(
  state: Pick<RepairStateDto, 'moved' | 'visits'> | null | undefined,
): boolean {
  return state != null && !state.moved && state.visits.length === 0;
}

/** Роль не важна: отменяет только автор, какой бы она ни была. */
export function canCancelRequest({
  request,
  repairState,
  userId,
}: {
  request: Pick<RequestDto, 'id' | 'requestType' | 'status' | 'requestedByUserId'>;
  /** null - не ремонт или ещё не загружено. */
  repairState: RepairStateDto | null;
  userId: number | null;
}): boolean {
  if (userId === null || request.requestedByUserId !== userId) return false;
  switch (request.requestType) {
    case 'cartridge_replace':
    case 'free_form':
      return request.status === 'open';
    case 'repair':
      if (request.status === 'open') return true;
      return (
        request.status === 'in_progress' &&
        repairState?.requestId === request.id &&
        isRepairFresh(repairState)
      );
    default:
      return false;
  }
}
