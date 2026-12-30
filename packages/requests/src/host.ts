// Адаптер приложения: пакет заявок не знает, в какой программе он работает (D-01). Trackly и Link
// один раз, до монтирования, подставляют роль, id, тост и переход. Вызовы сервера сюда не входят:
// они идут через apiCall из @trackly/transport/client.
import type { RequestTab } from './chat/tabStore.svelte';
import type { RequestsRole } from './types';

export interface RequestsHost {
  /** id текущего пользователя или null до входа. */
  userId(): number | null;
  /** Решает только видимость: права проверяет сервер. До входа - `employee`. */
  role(): RequestsRole;
  toast(kind: 'success' | 'info' | 'error', text: string): void;
  /** Без `tab` - вкладка, открытая последней (D-04); `seq` - сообщение чата, на котором открыть. */
  openRequest(id: number, tab?: RequestTab, seq?: number): void;
}

let host: RequestsHost | null = null;

export function setRequestsHost(h: RequestsHost | null): void {
  host = h;
}

export function getRequestsHost(): RequestsHost {
  if (!host)
    throw new Error('RequestsHost не задан: вызовите setRequestsHost до монтирования приложения');
  return host;
}
