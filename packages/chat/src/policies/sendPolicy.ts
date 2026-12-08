// Чистая политика отправки чата (D-11). Без рун и сторов: проверяется гейтом check-chat-send.
import { parseAppError } from '@trackly/transport/errors';
import { isNetworkFailure } from '@trackly/transport/sendWithRetry';

/** Паузы между попытками: 1, 2, 4 с и семь раз по 8 с; сумма 63 с (окно около минуты). */
export const CHAT_RETRY_DELAYS_MS: number[] = [
  1000, 2000, 4000, 8000, 8000, 8000, 8000, 8000, 8000, 8000,
];

/** Раньше этой паузы событие побудки сон не прерывает (защита от залипшего цикла). */
export const MIN_SLEEP_MS = 250;

/** Подписка на побудку: возвращает отписку. */
export type WakeSubscribe = (cb: () => void) => () => void;

/**
 * Сон между попытками, прерываемый событиями (online, открытие WebSocket): окно повторов
 * покрывает переподключение сокета. Не короче MIN_SLEEP_MS и не длиннее ms.
 */
export function interruptibleSleep(ms: number, wake: WakeSubscribe): Promise<void> {
  return new Promise<void>((resolve) => {
    const started = Date.now();
    let done = false;
    let early: ReturnType<typeof setTimeout> | undefined;
    let off: () => void = () => {};
    const finish = (): void => {
      if (done) return;
      done = true;
      clearTimeout(full);
      if (early !== undefined) clearTimeout(early);
      off();
      resolve();
    };
    const full = setTimeout(finish, ms);
    off = wake(() => {
      if (done || early !== undefined) return;
      const left = MIN_SLEEP_MS - (Date.now() - started);
      if (left <= 0) finish();
      else early = setTimeout(finish, left);
    });
    if (done) off();
  });
}

/** Повторять имеет смысл только сетевой сбой; 400/401/403/404 и доменные отказы — нет. */
export function isRetryableForChat(e: unknown): boolean {
  return isNetworkFailure(e);
}

/** 401: сессия кончилась, это не сбой сети. */
export function isUnauthorized(e: unknown): boolean {
  const code = parseAppError(e).code;
  return code === 'HTTP_401' || code === 'UNAUTHORIZED';
}

/** 403/404 беседы: записи об отправке в ней бессмысленны. */
export function isGoneOrForbidden(e: unknown): boolean {
  const code = parseAppError(e).code;
  return code === 'HTTP_403' || code === 'HTTP_404' || code === 'FORBIDDEN' || code === 'NOT_FOUND';
}
