// Адаптер аватарок (Фаза 55.3, AVA-03): пакет чата не знает ни про Tauri, ни про адреса сервера.
// Trackly и Link регистрируют свой до mount.

/** Мелкая копия, крупная копия и исходник для правки кадра. */
export type AvatarFile = 'small' | 'large' | 'source';

export interface AvatarHost {
  /** Адрес картинки. Версия входит в адрес: по ней кэш отличает новое фото от прежнего. */
  url(userId: number, version: string, kind: AvatarFile): string;
  /**
   * Отправка байтов: сохранение фото или перевод HEIC в JPEG. `params` - строка запроса
   * (для HEIC пустая). Отвечает телом сервера, ошибки пробрасывает с полем `code`.
   */
  send(op: 'save' | 'heic', file: Blob, params: string): Promise<unknown>;
}

let host: AvatarHost | null = null;

export function setAvatarHost(h: AvatarHost | null): void {
  host = h;
}

export function getAvatarHost(): AvatarHost {
  if (!host) throw new Error('AvatarHost не задан: вызовите setAvatarHost до mount');
  return host;
}
