import { saveFile } from '@trackly/kit/utils/saveFile';

// Хуки доступа вложений. Пакет не знает auth: приложение регистрирует адаптер
// (setAttachmentsHost) до mount. Без регистрации пользователя «нет» — минимум прав.

export interface AttachmentsHostUser {
  id: number;
  role: string;
}

export interface AttachmentsHost {
  /** Текущий пользователь; читается внутри $derived/шаблонов, должен быть реактивным. */
  currentUser(): AttachmentsHostUser | null;
  /** Имя raw-команды загрузки (по умолчанию 'attachments_upload'). */
  uploadCommand?: string;
  /** Переопределение URL файла/миниатюры (по умолчанию логика Trackly). */
  fileUrl?(id: number, kind: 'file' | 'thumb'): string;
  /** Сохранение байтов на диск (по умолчанию saveFile из kit: диалог Tauri или <a download>). */
  saveFile?(bytes: Uint8Array, name: string, mime: string): Promise<'saved' | 'cancelled'>;
}

let host: AttachmentsHost = { currentUser: () => null };

export function setAttachmentsHost(next: AttachmentsHost): void {
  host = next;
}

export function currentUser(): AttachmentsHostUser | null {
  return host.currentUser();
}

export function uploadCommand(): string {
  return host.uploadCommand ?? 'attachments_upload';
}

export function fileUrlOverride(id: number, kind: 'file' | 'thumb'): string | null {
  return host.fileUrl ? host.fileUrl(id, kind) : null;
}

/** Сохранение вложения: хук приложения или общий saveFile (Link не имеет плагинов dialog/fs). */
export async function saveAttachmentFile(
  bytes: Uint8Array,
  name: string,
  mime: string,
): Promise<'saved' | 'cancelled'> {
  if (host.saveFile) return host.saveFile(bytes, name, mime);
  return saveFile(bytes, name, mime);
}
