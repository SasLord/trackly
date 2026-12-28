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
  /** Приложение сохраняет файл само по номеру, без байтов в webview (Link: видео до 500 МБ). */
  saveById?(id: number, name: string): Promise<'saved' | 'cancelled'>;
}

/**
 * Страж скачивания (Фаза 52, D-06): приложение регистрирует функцию, которая вызывается ДО
 * сохранения файла. `false` — сохранение отменяется. Нет стража: сохранение идёт как прежде.
 */
export type DownloadGuard = (attachmentId: number) => Promise<boolean>;
let downloadGuard: DownloadGuard | null = null;

/** Поставить (или снять, `null`) стража скачивания; возвращает функцию снятия именно этого стража. */
export function setDownloadGuard(next: DownloadGuard | null): () => void {
  downloadGuard = next;
  return () => {
    if (downloadGuard === next) downloadGuard = null;
  };
}

/** Страж разрешил сохранение (или стража нет). */
export async function allowDownload(attachmentId: number): Promise<boolean> {
  return downloadGuard ? downloadGuard(attachmentId) : true;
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

/** Сохранить файл средствами приложения. `false` — таких нет, байты берёт вызывающий. */
export async function saveAttachmentById(id: number, name: string): Promise<boolean> {
  if (!host.saveById) return false;
  await host.saveById(id, name);
  return true;
}

/** Сохранение вложения: хук приложения или общий saveFile. */
export async function saveAttachmentFile(
  bytes: Uint8Array,
  name: string,
  mime: string,
): Promise<'saved' | 'cancelled'> {
  if (host.saveFile) return host.saveFile(bytes, name, mime);
  return saveFile(bytes, name, mime);
}
