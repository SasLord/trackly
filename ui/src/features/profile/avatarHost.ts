// Хост аватарок для Trackly (Фаза 55.3, AVA-03): адреса картинок и отправка байтов.
// Байты через apiCall не ходят (как у вложений): в браузере это multipart, в десктопе raw invoke.
import { convertFileSrc } from '@tauri-apps/api/core';
import { setAvatarHost, type AvatarFile } from '@trackly/chat/avatar/host';

const COMMAND = { save: 'avatar_upload', heic: 'avatar_heic_convert' } as const;

function inTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

/** Отказ HTTP: по `code` пакет чата выбирает текст. */
class AvatarSendError extends Error {
  readonly code: string;
  constructor(status: number) {
    super(`http ${status}`);
    this.name = 'AvatarSendError';
    this.code = `HTTP_${status}`;
  }
}

function url(userId: number, version: string, kind: AvatarFile): string {
  // convertFileSrc кодирует слэши, поэтому путь дописывается после него.
  const root = inTauri() ? convertFileSrc('avatar', 'trackly-att') : '/api/v1/avatars';
  return `${root}/${userId}/${version}/${kind}`;
}

async function send(op: keyof typeof COMMAND, file: Blob, params: string): Promise<unknown> {
  const command = COMMAND[op];
  if (inTauri()) {
    // Команд с сырым телом нет в bindings.ts. Ошибка invoke - AppError, `code` в ней уже есть.
    const { invoke } = await import('@tauri-apps/api/core');
    const bytes = new Uint8Array(await file.arrayBuffer());
    return invoke(command, bytes, params ? { headers: { 'x-avatar-params': params } } : undefined);
  }
  const form = new FormData();
  // Имя обязательно: без него сервер не считает поле файлом. Настоящее имя не отправляется.
  form.append('file', file, 'avatar');
  const res = await fetch(`/api/v1/${command}${params ? `?${params}` : ''}`, {
    method: 'POST',
    body: form,
    credentials: 'same-origin',
  });
  if (!res.ok) throw new AvatarSendError(res.status);
  return res.json();
}

/** Один раз из main.ts, до mount. */
export function installAvatarHost(): void {
  setAvatarHost({ url, send });
}
