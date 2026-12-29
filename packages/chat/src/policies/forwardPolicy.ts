// Политика пересылки сообщения (Фаза 50, MOP-06, D-18, D-19, D-23). Чистые функции без рун и DOM:
// проверяются гейтом check-chat-forward. Клиент лишь не предлагает недоступное, права проверяет
// сервер (поэлементно, план 12).
import type { ImForwardRequest } from '../types';
import { isRequest } from './kinds';
import { searchConversations, type SearchConv } from './search';

/** Предел целей за один вызов (зеркало серверной константы). */
export const FORWARD_MAX = 10;

export interface ForwardConv extends SearchConv {
  readOnly: boolean;
  archived?: boolean;
}

/**
 * Беседы, куда можно переслать: не архив, не только чтение (D-18), не чат заявки (Фаза 56,
 * D-15: из заявки можно, в неё нельзя). Убранные из списка беседы
 * сервер в im_list не отдаёт. Порядок сайдбара сохраняется, поиск — по названию и именам.
 */
export function forwardTargets<T extends ForwardConv>(convs: T[], query: string): T[] {
  return searchConversations(
    query,
    convs.filter((c) => !c.readOnly && c.archived !== true && !isRequest(c.kind)),
  );
}

/** Выбор по чекбоксу: повторный щелчок снимает, одиннадцатая цель игнорируется. */
export function toggleTarget(selected: number[], id: number): number[] {
  if (selected.includes(id)) return selected.filter((x) => x !== id);
  if (selected.length >= FORWARD_MAX) return selected;
  return [...selected, id];
}

/** Недоступен ли ещё один чекбокс: предел достигнут, а этот не выбран. */
export function targetDisabled(selected: number[], id: number): boolean {
  return selected.length >= FORWARD_MAX && !selected.includes(id);
}

/** Кнопка «Переслать» активна при выборе от 1 до FORWARD_MAX бесед. */
export function canSubmit(selected: number[]): boolean {
  return selected.length >= 1 && selected.length <= FORWARD_MAX;
}

/** Тело im_forward: только сообщение и цели с уникальными clientMsgId (D-19). */
export function buildRequest(
  source: { conversationId: number; messageId: number },
  selected: number[],
  idFor: (conversationId: number) => string,
): ImForwardRequest {
  return {
    sourceConversationId: source.conversationId,
    messageId: source.messageId,
    targets: selected.map((conversationId) => ({
      conversationId,
      clientMsgId: idFor(conversationId),
    })),
  };
}

/** Общая причина: неизвестный или пустой код отказа (C-IN-03). */
export const FORWARD_FAIL_GENERIC = 'Не удалось переслать. Повторите.';

// Известные причины сервера (im_service::forward_error_text) и их русский вид.
const FORWARD_REASONS: Record<string, string> = {
  'В эту беседу нельзя писать': 'В эту беседу нельзя писать.',
  'Беседа не найдена': 'Беседа не найдена.',
  'Сообщение нельзя переслать': 'Сообщение нельзя переслать.',
  forbidden: 'В эту беседу нельзя писать.',
  not_found: 'Беседа не найдена.',
  validation: 'Сообщение нельзя переслать.',
};

/** Причина отказа по цели для показа: сырой код наружу не выходит (T-52-24-01). */
export function forwardFailReason(error: string | null | undefined): string {
  if (error == null) return FORWARD_FAIL_GENERIC;
  return FORWARD_REASONS[error.trim()] ?? FORWARD_FAIL_GENERIC;
}
