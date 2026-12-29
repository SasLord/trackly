// Цель перехода из уведомления (Phase 41.5, gap R2-1): заявка + вкладка, для поиска ещё и сообщение.
//
// Ссылка ВСЕГДА уникальна (параметр n): повторный переход на тот же hash не вызывает
// hashchange в svelte-spa-router, а выбор заявки в списке hash не меняет. Без n клик по
// второму уведомлению или переход на уже выбранную заявку, но другую вкладку, терялся бы.
// RequestsPage параметр n игнорирует.
import { push } from 'svelte-spa-router';

export type RequestTargetTab = 'info' | 'chat';

export interface RequestTarget {
  requestId: number | null;
  tab: RequestTargetTab | null;
  /** Номер сообщения; бывает только вместе с заявкой и вкладкой «Чат». */
  seq: number | null;
}

let counter = 0;

/** `seq` - сообщение чата, на котором открыть ленту. */
export function requestTargetHref(
  requestId: number,
  tab: RequestTargetTab,
  seq: number | null = null,
): string {
  counter += 1;
  const at = seq === null ? '' : `&seq=${Number(seq)}`;
  return `#/requests?id=${Number(requestId)}&tab=${tab}${at}&n=${Date.now().toString(36)}${counter.toString(36)}`;
}

export function openRequestTarget(
  requestId: number,
  tab: RequestTargetTab,
  seq: number | null = null,
): void {
  void push(requestTargetHref(requestId, tab, seq));
}

function positive(raw: string | null): number | null {
  const n = raw === null ? NaN : Number(raw);
  return Number.isSafeInteger(n) && n > 0 ? n : null;
}

/** Разбор адреса. Значения недоверенные (T-56-28-01): доступ к заявке и сообщению проверяет сервер. */
export function parseRequestTarget(querystring: string | null | undefined): RequestTarget {
  const params = new URLSearchParams(querystring ?? '');
  const requestId = positive(params.get('id'));
  const raw = params.get('tab');
  const tab = raw === 'chat' || raw === 'info' ? raw : null;
  const seq = requestId !== null && tab === 'chat' ? positive(params.get('seq')) : null;
  return { requestId, tab, seq };
}
