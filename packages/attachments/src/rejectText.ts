// Фаза 41.5, план 13: тексты отказов файла вынесены из AttachmentsBlock, чтобы
// блок «Вложения» и поле ввода чата говорили одними словами. Чистые функции.
import { formatFileSize } from '@trackly/kit/utils/formatFileSize';
import { limitFor, looksLikeVideo, type SizeLimits } from './media';

export function limitMb(maxBytes: number): number {
  return Math.floor(maxBytes / (1024 * 1024));
}

/**
 * Отказ файлу в чате (55.4 D-04): там принимаются аудио и видео, а у видео свой предел, поэтому
 * текст называет именно тот предел, который сработал. Предел выбран по имени и типу от системы, а
 * сервер решает по содержимому: если файл в этот предел укладывается или предел неизвестен, сработал
 * другой, и число не называется.
 */
export function chatRejectLine(
  file: { name: string; size: number; type?: string },
  code: string,
  limits: SizeLimits,
): string {
  if (code === 'type_not_allowed') {
    return `«${file.name}» — такой файл приложить нельзя. Подходят фото (JPEG, PNG, WebP, GIF, HEIC), видео (MP4, MOV, WebM), аудио (MP3, M4A, AAC, WAV, OGG, FLAC), PDF, документы Word, Excel и OpenDocument, TXT, CSV, LOG, архивы ZIP и 7z.`;
  }
  const max = limitFor(file, limits);
  if (code === 'too_large' && (max <= 0 || file.size <= max)) {
    return `«${file.name}» — файл больше допустимого размера (размер файла ${formatFileSize(file.size)}).`;
  }
  if (code === 'too_large' && looksLikeVideo(file.name, file.type)) {
    return `«${file.name}» — видео больше ${limitMb(max)} МБ (размер файла ${formatFileSize(file.size)}).`;
  }
  return rejectLine(file.name, code, file.size, max);
}

export function rejectLine(name: string, code: string, size: number, maxBytes: number): string {
  switch (code) {
    case 'too_large':
      if (maxBytes <= 0)
        return `«${name}» — файл больше допустимого размера (размер файла ${formatFileSize(size)}).`;
      return `«${name}» — больше ${limitMb(maxBytes)} МБ (размер файла ${formatFileSize(size)}).`;
    case 'empty':
      return `«${name}» — файл пустой.`;
    case 'type_not_allowed':
      return `«${name}» — такой файл приложить нельзя. Подходят фото (JPEG, PNG, WebP, GIF, HEIC), PDF, документы Word, Excel и OpenDocument, TXT, CSV, LOG, архивы ZIP и 7z.`;
    case 'heic_failed':
      return `«${name}» — не удалось преобразовать фото HEIC. Сохраните его в JPEG и приложите снова.`;
    case 'forbidden':
      return `«${name}» — нет доступа к карточке или она удалена.`;
    case 'too_many':
      return 'Не больше 10 файлов в сообщении';
    case 'no_space':
      return `«${name}» — на сервере заканчивается место, файл не принят. Сообщите администратору.`;
    default:
      return `«${name}» — не удалось загрузить. Проверьте подключение и попробуйте ещё раз.`;
  }
}
