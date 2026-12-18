/** Ошибка прокси: форма {code, message, details} совместима с parseAppError общего транспорта. */
export interface ProxyError {
  code: string;
  message: string;
  details?: Record<string, unknown>;
}

/**
 * Приводит ответ Rust-прокси к ProxyError. Резервный код `NETWORK_ERROR` совпадает с кодом
 * браузерного apiCall, поэтому sendWithRetry повторяет такой сбой так же, как в браузере.
 * Чистый модуль без импорта tauri: его исполняет гейт check-link-proxy-errors.
 */
export function toProxyError(e: unknown): ProxyError {
  if (e && typeof e === 'object') {
    const o = e as { code?: unknown; message?: unknown; details?: unknown };
    if (typeof o.code === 'string' && typeof o.message === 'string') {
      const err: ProxyError = { code: o.code, message: o.message };
      if (o.details && typeof o.details === 'object') {
        err.details = o.details as Record<string, unknown>;
      }
      return err;
    }
  }
  return { code: 'NETWORK_ERROR', message: 'Нет связи с сервером' };
}
