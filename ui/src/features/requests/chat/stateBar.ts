// Полоса состояния заявки (Фаза 56, D-04; UI-SPEC §3.2). Чистая функция: текущее время приходит
// аргументом, сторов здесь нет. Тон и иконка - из eventView, своей таблицы не заводить.
import { happenedAt, sinceWhen } from '@trackly/chat/policies/dates';
import type { StateBarModel } from '@trackly/chat/policies/threadModels';
import type {
  RepairStateDto,
  RepairVisitDto,
  RequestChatEventDto,
  RequestDto,
} from '@trackly/requests/types';
import { eventCode, eventView } from '@trackly/requests/chat/eventPresentation';
import { eventKey } from './threadEvent';

export interface StateBarInput {
  request: Pick<
    RequestDto,
    'id' | 'requestType' | 'status' | 'printerDeviceId' | 'resolutionNotes'
  >;
  /** null - ещё не пришло или заявка не ремонтная: строка без места. */
  repair:
    | (Pick<RepairStateDto, 'requestId' | 'currentPlacePath'> & {
        visits: readonly Pick<RepairVisitDto, 'returnedAtUtc' | 'servicePlacePath'>[];
      })
    | null;
  /** В порядке сервера: по времени, затем по id аудита. */
  events: readonly RequestChatEventDto[];
  nowSec: number;
}

/** Слово статуса (те же, что в списке заявок) и код действия, чей вид берёт полоса. */
const STATUSES: Record<string, { word: string; code: string } | undefined> = {
  open: { word: 'Создана', code: 'create' },
  in_progress: { word: 'В работе', code: 'accept' },
  in_repair: { word: 'В ремонте', code: 'repair_send' },
  completed: { word: 'Выполнена', code: 'complete' },
  rejected: { word: 'Отклонена', code: 'reject' },
  cancelled: { word: 'Отменена', code: 'cancel' },
};

const lastNode = (path: string): string => path.split(' / ').pop() ?? path;

/** Где устройство: сервис открытого захода, иначе текущее место. */
function devicePlace({ request, repair }: StateBarInput): string | null {
  if (request.requestType !== 'repair' || repair === null) return null;
  // Состояние прежней карточки к этой заявке не относится.
  if (repair.requestId !== request.id) return null;
  const open = repair.visits.find((v) => v.returnedAtUtc === null);
  return open?.servicePlacePath?.trim() || repair.currentPlacePath?.trim() || null;
}

export function buildStateBar(input: StateBarInput): StateBarModel {
  const { request, events, nowSec } = input;
  const known = STATUSES[request.status];
  if (known === undefined) {
    const { tone, icon } = eventView('');
    const status = 'Состояние заявки изменено';
    return {
      tone,
      icon,
      status,
      place: null,
      details: [],
      date: null,
      comment: null,
      title: status,
      targetKey: null,
      related: null,
    };
  }

  const lasting = request.status === 'in_progress' || request.status === 'in_repair';
  const event = [...events].reverse().find((e) => eventView(e.action).status === request.status);
  const code = event ? eventCode(event.action) : null;
  const merged = code === 'repair_merged_into';
  const { tone, icon } = eventView(merged ? 'repair_merged_into' : known.code);

  const path = lasting ? devicePlace(input) : null;
  const label = (name: string) =>
    request.status === 'in_repair' ? `«${name}»` : `устройство: «${name}»`;
  const place = path === null ? null : { short: label(lastNode(path)), full: path };

  const relatedId = merged ? (event?.relatedRequestId ?? null) : null;
  let extra: string | null = null;
  if (merged)
    extra =
      relatedId === null ? 'объединена с другой заявкой' : `объединена с заявкой №${relatedId}`;
  else if (code === 'repair_cancel') extra = 'ремонт отменён';
  else if (
    request.status === 'in_progress' &&
    request.requestType === 'repair' &&
    request.printerDeviceId === null
  )
    extra = 'устройство не указано';

  const actor = event?.actorName?.trim() || null;
  const date = event ? (lasting ? sinceWhen : happenedAt)(event.atUtc, nowSec) : null;
  const details = [extra, ...(lasting ? [date, actor] : [actor, date])].filter((s) => s !== null);

  const resolved = eventView(known.code).result;
  return {
    tone,
    icon,
    status: known.word,
    place,
    details,
    date,
    comment: resolved
      ? request.resolutionNotes?.trim().replace(/\s*[\r\n]\s*/g, ' ') || null
      : null,
    title: [known.word, path === null ? null : label(path), ...details]
      .filter((s) => s !== null)
      .join(' · '),
    targetKey: event ? eventKey(event) : null,
    related: relatedId === null ? null : { id: relatedId, label: `Открыть заявку №${relatedId}` },
  };
}
