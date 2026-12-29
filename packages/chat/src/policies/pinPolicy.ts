// Политика закрепа сообщения (Фаза 50, MOP-07, D-15, D-16, D-32). Чистые функции без рун и DOM:
// проверяются гейтом check-chat-pin. Клиент лишь не предлагает недоступное, права проверяет сервер.
import { isRequest } from './kinds';

export interface PinCtx {
  /** Вид беседы (policies/kinds). */
  kind: string;
  /** `creator` | `member`. */
  myRole?: string | null;
  isAdmin: boolean;
  /** Беседа только для чтения (D-11). */
  readOnly: boolean;
  /** Решение сервера из сводки; учитывается только в чате заявки. */
  canPin?: boolean;
}

/** Вправе ли закреплять и откреплять: диалог — оба; комната — Автор или администратор (D-16); заявка — по сводке. */
export function canPinIn(ctx: PinCtx): boolean {
  if (ctx.readOnly) return false;
  if (isRequest(ctx.kind)) return ctx.canPin === true;
  if (ctx.kind === 'dialog') return true;
  return ctx.myRole === 'creator' || ctx.isAdmin;
}

/** Крестик на плашке: то же правило, что и у пунктов меню. */
export function canUnpinFromBar(ctx: PinCtx): boolean {
  return canPinIn(ctx);
}

/** Плашка рисуется только когда сервер прислал pinnedMessage (D-32). */
export function pinnedBarVisible(conv: { pinnedMessage?: unknown | null }): boolean {
  return conv.pinnedMessage != null;
}

/** Закреплено ли это сообщение. */
export function isPinned(
  conv: { pinnedMessage?: { id: number } | null },
  messageId: number,
): boolean {
  return conv.pinnedMessage?.id === messageId;
}
