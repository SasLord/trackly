// Адаптер хоста: пакет чата не знает про сеть приложения. Trackly и Link подставляют свой
// `call` (сетевой клиент / invoke) один раз при монтировании экрана.
import type { ImMessage, ImMessageInfo } from './types';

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
  /**
   * Показать путь UNC/file в Проводнике; ничего не запускает. Необязателен: задаётся только
   * в десктопе (Trackly: команда reveal_share_path; Link: link_reveal_path с Фазы 51).
   * В LAN-браузере свойства нет, остаётся «Скопировать путь».
   */
  openPath?(path: string): void;
  /** Подпись кнопки показа пути («Показать в Finder» на macOS). Необязательна. */
  openPathLabel?: string;
  /** Хост — Trackly Link: советы об обновлении называют его, а не страницу. Необязателен. */
  isLink?: boolean;
  /** Текущий пользователь — администратор (вправе писать «@все», WR-09). Необязателен. */
  isAdmin?(): boolean;
  /**
   * Поиск по сообщениям заявок в сайдбаре: открыть чат заявки на найденном сообщении. Необязателен:
   * без него нет ни секции «Заявки», ни запросов (Link).
   */
  requestSearch?: { open(requestId: number, seq: number): void };
}

let host: ChatHost | null = null;

export function setChatHost(h: ChatHost | null): void {
  host = h;
}

export function getChatHost(): ChatHost {
  if (!host) throw new Error('ChatHost не задан: вызовите setChatHost при монтировании чата');
  return host;
}

/**
 * Внедряемые обработчики «чужой ленты» (Фаза 52, режим расследования): компоненты чата в режиме
 * foreign не обращаются к getChatHost() и общим сторам, а зовут только эти обработчики. Нет
 * обработчика: действие не показывается (запасной заслон), а не уходит в общий стор.
 */
export interface ForeignHandlers {
  /** Перейти к сообщению внутри этой же ленты (цитата, плашка закреплённого). */
  jump?(seq: number): void;
  /** «Информация». */
  info?(m: ImMessage): void;
  /** «История правок». */
  history?(m: ImMessage): void;
  /** «Удалить» (подтверждение показывает владелец ленты). */
  delete?(m: ImMessage): void;
}

/** Данные «Информации о сообщении» чужой ленты: источник снаружи (chatmod_message_info). */
export interface ForeignInfoSource {
  open: boolean;
  message: ImMessage | null;
  info: ImMessageInfo | null;
  loading: boolean;
  error: boolean;
  onClose: () => void;
  onRetry: () => void;
}

/** Участник для панели «Участники» чужой ленты (только чтение). */
export interface ForeignMember {
  userId: number;
  fullName: string;
  /** `creator` — бейдж «Автор». */
  role?: string;
  /** Вышел из комнаты «для всех»: строка погашена и в число не входит (WR-06). */
  left?: boolean;
}
