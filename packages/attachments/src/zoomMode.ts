// Фаза 49, план 27 (G-10): режим масштаба изображения в окне просмотра.
// Чистая политика без зависимостей от Svelte: расчёт размера и запоминание режима.

export type ZoomMode = 'fit' | 'width' | 'height' | 'actual';

export const ZOOM_KEY = 'trackly:attachments:viewer-zoom';
export const DEFAULT_ZOOM: ZoomMode = 'fit';
export const ZOOM_MODES: readonly ZoomMode[] = ['fit', 'width', 'height', 'actual'];

interface Size {
  w: number;
  h: number;
}

interface StorageLike {
  getItem(key: string): string | null;
  setItem(key: string, value: string): void;
}

/** Белый список: значение из хранилища может быть произвольным. */
export function parseZoomMode(raw: unknown): ZoomMode {
  return raw === 'fit' || raw === 'width' || raw === 'height' || raw === 'actual'
    ? raw
    : DEFAULT_ZOOM;
}

/** Размер картинки в px для режима: целое вниз, минимум 1; негодные входы дают 0x0. */
export function fitSize(
  mode: ZoomMode,
  natural: Size,
  stage: Size,
): { width: number; height: number } {
  if (!(natural.w > 0) || !(natural.h > 0) || !(stage.w > 0) || !(stage.h > 0)) {
    return { width: 0, height: 0 };
  }
  let scale: number;
  if (mode === 'fit') scale = Math.min(stage.w / natural.w, stage.h / natural.h);
  else if (mode === 'width') scale = stage.w / natural.w;
  else if (mode === 'height') scale = stage.h / natural.h;
  else scale = 1;
  return {
    width: Math.max(1, Math.floor(natural.w * scale)),
    height: Math.max(1, Math.floor(natural.h * scale)),
  };
}

function defaultStorage(): StorageLike | undefined {
  return (globalThis as { localStorage?: StorageLike }).localStorage;
}

export function loadZoomMode(storage: StorageLike | undefined = defaultStorage()): ZoomMode {
  try {
    return parseZoomMode(storage?.getItem(ZOOM_KEY) ?? null);
  } catch {
    return DEFAULT_ZOOM;
  }
}

export function saveZoomMode(
  mode: ZoomMode,
  storage: StorageLike | undefined = defaultStorage(),
): void {
  try {
    storage?.setItem(ZOOM_KEY, mode);
  } catch {
    // localStorage недоступен: просмотр не ломаем.
  }
}
