// Адаптер хоста: пакет чата не знает про сеть приложения. Trackly и Link подставляют свой
// `call` (сетевой клиент / invoke) один раз при монтировании экрана.

export interface ChatHost {
  /** Вызов серверной операции im_* по имени; ошибки пробрасываются как есть. */
  call(name: string, args: object): Promise<unknown>;
  /** id текущего пользователя или null до входа. */
  userId(): number | null;
  /** Текущее время, секунды unix (подменяется в тестах). */
  now(): number;
  /** Сессия кончилась (401 при отправке): хост ведёт на вход. Необязателен. */
  onUnauthorized?(): void;
  /** Открыть web-адрес системным браузером (Link, Фаза 51). Необязателен. */
  openExternal?(url: string): void;
  /** Показать путь UNC/file в Проводнике (Link, Фаза 51); ничего не запускает. Необязателен. */
  openPath?(path: string): void;
  /** Текущий пользователь — администратор (вправе писать «@все», WR-09). Необязателен. */
  isAdmin?(): boolean;
}

let host: ChatHost | null = null;

export function setChatHost(h: ChatHost | null): void {
  host = h;
}

export function getChatHost(): ChatHost {
  if (!host) throw new Error('ChatHost не задан: вызовите setChatHost при монтировании чата');
  return host;
}
