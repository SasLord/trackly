// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Пересылка сообщения (Фаза 50, MOP-06). Состояние модалки «Переслать сообщение» и вызов
// im_forward. clientMsgId закрепляется за целью на время открытой модалки: повтор после сбоя сети
// сервер узнаёт как replay и копию не плодит. Результат по целям хранится для показа в модалке.
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { newClientId } from '@trackly/transport/sendWithRetry';
import { getChatHost } from '../host';
import { buildRequest, canSubmit, toggleTarget } from '../policies/forwardPolicy';
import { isUnauthorized } from '../policies/sendPolicy';
import { showChatToast } from '../toast.svelte';
import type { ImForwardResponse, ImForwardResult, ImMessage } from '../types';

export const FORWARD_ERROR_TEXT = 'Не удалось переслать сообщение.';
export const FORWARD_DONE_TEXT = 'Сообщение переслано';
export const FORWARD_OPEN_LABEL = 'Открыть беседу';

export const forwardState = $state({
  open: false,
  source: null as { conversationId: number; messageId: number } | null,
  busy: false,
  /** Ответ сервера по целям; null — ещё не отправляли. */
  results: null as ImForwardResult[] | null,
  /**
   * Отмеченные беседы и строка поиска модалки. Живут в сторе, а не в компоненте: ForwardModal
   * смонтирован всегда, и его $state пережил бы автозакрытие и смену пользователя (C-WR-01).
   */
  selected: [] as number[],
  query: '',
});

let ids = new Map<number, string>();
let token = 0;

function reset(): void {
  token += 1;
  forwardState.open = false;
  forwardState.source = null;
  forwardState.busy = false;
  forwardState.results = null;
  forwardState.selected = [];
  forwardState.query = '';
  ids = new Map();
}

registerUserScopedReset(reset);

/** Открыть модалку для сообщения. */
export function openForward(m: Pick<ImMessage, 'conversationId' | 'id'>): void {
  reset();
  forwardState.source = { conversationId: m.conversationId, messageId: m.id };
  forwardState.open = true;
}

export function closeForward(): void {
  reset();
}

/** Отметить беседу или снять отметку (не больше FORWARD_MAX). */
export function toggleForwardTarget(conversationId: number): void {
  forwardState.selected = toggleTarget(forwardState.selected, conversationId);
}

function idFor(conversationId: number): string {
  let id = ids.get(conversationId);
  if (id === undefined) {
    id = newClientId();
    ids.set(conversationId, id);
  }
  return id;
}

function parseResults(res: unknown): ImForwardResult[] | null {
  const list = (res as Partial<ImForwardResponse> | null)?.results;
  if (!Array.isArray(list)) return null;
  const out: ImForwardResult[] = [];
  for (const r of list) {
    if (typeof r !== 'object' || r === null) return null;
    const o = r as unknown as Record<string, unknown>;
    if (typeof o.conversationId !== 'number' || typeof o.ok !== 'boolean') return null;
    out.push({
      conversationId: o.conversationId,
      ok: o.ok,
      replay: o.replay === true,
      error: typeof o.error === 'string' ? o.error : null,
    });
  }
  return out;
}

/**
 * Переслать выбранным беседам. Одна цель и успех: модалка закрывается, тост со ссылкой
 * «Открыть беседу». Иначе модалка остаётся с результатом по целям. true — запрос дошёл до сервера.
 */
export async function submitForward(
  selected: number[],
  openConversation?: (conversationId: number) => void,
): Promise<boolean> {
  const source = forwardState.source;
  if (!source || forwardState.busy || !canSubmit(selected)) return false;
  const mine = token;
  forwardState.busy = true;
  try {
    const res = await getChatHost().call('im_forward', buildRequest(source, selected, idFor));
    if (mine !== token) return true;
    const results = parseResults(res);
    if (results === null) throw new Error('bad im_forward response');
    if (results.length === 1 && results[0].ok) {
      const target = results[0].conversationId;
      closeForward();
      showChatToast(
        'info',
        FORWARD_DONE_TEXT,
        openConversation
          ? { label: FORWARD_OPEN_LABEL, run: () => openConversation(target) }
          : undefined,
      );
      return true;
    }
    forwardState.results = results;
    return true;
  } catch (e) {
    if (mine === token) {
      if (isUnauthorized(e)) getChatHost().onUnauthorized?.();
      showChatToast('error', FORWARD_ERROR_TEXT);
    }
    return false;
  } finally {
    if (mine === token) forwardState.busy = false;
  }
}
