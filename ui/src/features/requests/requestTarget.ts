// Переход Trackly к заявке роутером. Ссылка и её разбор - в @trackly/requests/requestTarget.
import { push } from 'svelte-spa-router';
import { requestTargetHref, type RequestTargetTab } from '@trackly/requests/requestTarget';

export function openRequestTarget(
  requestId: number,
  tab: RequestTargetTab,
  seq: number | null = null,
): void {
  void push(requestTargetHref(requestId, tab, seq));
}
