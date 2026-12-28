// Фаза 55.4 (D-01, D-04): аудио и видео во вложениях чата. Тип окончательно решает сервер по
// содержимому; здесь - список расширений для выбора файла и подсказка размера до загрузки.
// Чистый модуль без рантайм-импортов.

export type MediaKind = 'audio' | 'video';

const VIDEO_EXT = ['mp4', 'm4v', 'mov', 'webm'];
const AUDIO_EXT = ['mp3', 'm4a', 'aac', 'wav', 'ogg', 'oga', 'opus', 'flac'];

/** Продолжение атрибута `accept` у выбора файлов чата. */
export const MEDIA_ACCEPT = [...VIDEO_EXT, ...AUDIO_EXT].map((e) => `.${e}`).join(',');

/** Чем воспроизводить вложение; null - не аудио и не видео. */
export function mediaKind(mime: string): MediaKind | null {
  const m = mime.toLowerCase();
  if (m.startsWith('video/')) return 'video';
  if (m.startsWith('audio/')) return 'audio';
  return null;
}

/** Пределы размера, байт; 0 - неизвестен, решает сервер. */
export interface SizeLimits {
  maxBytes: number;
  maxVideoBytes: number;
}

/** Выбранный файл похож на видео: по типу от системы, без него - по расширению. */
export function looksLikeVideo(name: string, type = ''): boolean {
  const kind = mediaKind(type);
  if (kind !== null) return kind === 'video';
  const ext = name.includes('.') ? (name.split('.').pop() ?? '').toLowerCase() : '';
  return VIDEO_EXT.includes(ext);
}

/** Предел для выбранного файла: у видео свой (D-03), у всего остального общий. */
export function limitFor(file: { name: string; type?: string }, limits: SizeLimits): number {
  return looksLikeVideo(file.name, file.type) ? limits.maxVideoBytes : limits.maxBytes;
}

/** Текст, когда формат принят, но кодек этому компьютеру не знаком (D-07). */
export const CODEC_TEXT =
  'Этот файл нельзя воспроизвести здесь: на компьютере нет нужного кодека. Скачайте его и откройте в проигрывателе.';

/** Играет что-то одно: остальные проигрыватели страницы ставятся на паузу. */
export function pauseOthers(current: globalThis.EventTarget | null): void {
  for (const el of document.querySelectorAll<globalThis.HTMLMediaElement>('audio, video')) {
    if (el !== current && !el.paused) el.pause();
  }
}
