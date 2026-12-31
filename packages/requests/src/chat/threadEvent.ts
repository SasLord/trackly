// События заявки -> готовые строки ленты (Фаза 56, D-05; UI-SPEC §2.2, §2.3). Чистые функции.
import type { ThreadEvent } from '@trackly/chat/policies/threadModels';
import type { RequestChatEventDto } from '../types';
import { eventText } from '../historyLabels';
import { eventCode, eventView } from './eventPresentation';

const isFileEvent = (e: RequestChatEventDto): boolean =>
  eventCode(e.action).startsWith('attachment_');

/** Ключ события из аудита. */
export const auditKey = (auditId: number): string => `evt:${auditId}`;

/** Ключ строки: по нему же полоса состояния находит событие в ленте. */
export function eventKey(e: RequestChatEventDto): string {
  return e.auditId !== null
    ? auditKey(e.auditId)
    : `evt:att:${e.attachment?.id ?? 0}:${e.action}:${e.atUtc}`;
}

/** Возврат из сервиса сразу на рабочее место: сервер пишет его и «Выполнена» одной операцией. */
function returnedWithCompletion(events: readonly RequestChatEventDto[], i: number): boolean {
  if (eventCode(events[i].action) !== 'repair_receive') return false;
  const next = events.slice(i + 1).find((e) => !isFileEvent(e));
  return (
    next !== undefined &&
    eventCode(next.action) === 'repair_complete' &&
    next.atUtc === events[i].atUtc
  );
}

/** `events` - в порядке сервера: по времени, затем по id аудита. */
export function toThreadEvents(
  events: readonly RequestChatEventDto[],
  { meId }: { meId: number | null },
): ThreadEvent[] {
  return events.map((e, i) => {
    const view = eventView(e.action);
    const words = eventText(e);
    return {
      key: eventKey(e),
      auditId: e.auditId,
      atUtc: e.atUtc,
      own: meId !== null && e.actorUserId === meId,
      level: returnedWithCompletion(events, i) ? 'plain' : view.level,
      tone: view.tone,
      icon: view.icon,
      text: words.text,
      actor: e.actorName?.trim() || null,
      second: words.second,
      comment: view.result && e.showNotes ? e.resolutionNotes?.trim() || null : null,
      file:
        words.fileAfter && e.attachment
          ? { id: e.attachment.id, name: e.attachment.name, available: e.attachment.available }
          : null,
      request:
        words.requestLabel !== null && e.relatedRequestId !== null
          ? { id: e.relatedRequestId, label: words.requestLabel }
          : null,
    };
  });
}
