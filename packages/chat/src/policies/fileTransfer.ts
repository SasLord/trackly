// Политика «внешний файл или внутреннее перемещение» (Phase 49, план 26, G-9).
// На Windows (WebView2) Chromium прикладывает перетаскиваемую или копируемую картинку редактора
// к dataTransfer как ФАЙЛ (types содержит 'Files'). Без различения источника обработчики drop и
// paste заводят такой файл как новое вложение (`thumb.jpg`). Решает только источник события,
// а не имя файла. Проверяется гейтом check-chat-file-transfer.

import { isInternalPaste } from './pasteClean';

/** Поверхность редактора: dragstart, начатый внутри неё, это внутреннее перемещение узла. */
export const EDITOR_SURFACE_SELECTOR = '.ProseMirror';

interface ClosestLike {
  closest(selector: string): unknown;
}

/** dragstart начался внутри редактора. */
export function isInternalDrag(startTarget: unknown): boolean {
  if (startTarget === null || typeof startTarget !== 'object') return false;
  const t = startTarget as Partial<ClosestLike>;
  if (typeof t.closest !== 'function') return false;
  return t.closest(EDITOR_SURFACE_SELECTOR) != null;
}

/** Принимать ли файлы из drop: только внешние (проводник), не внутреннее перемещение. */
export function shouldAcceptDroppedFiles(args: {
  types: readonly string[];
  internalDrag: boolean;
}): boolean {
  if (args.internalDrag) return false;
  return args.types.includes('Files');
}

interface DroppedItem {
  kind: string;
  getAsFile(): globalThis.File | null;
  webkitGetAsEntry?(): { isDirectory: boolean; name: string } | null;
}

/**
 * Файлы и имена папок из drop. Папка приходит в `files` пустым файлом, поэтому её отделяет запись
 * файловой системы. Читать только внутри обработчика: после него браузер данные стирает.
 */
export function splitDropped(dt: {
  items?: ArrayLike<DroppedItem>;
  files?: ArrayLike<globalThis.File>;
}): { files: globalThis.File[]; folders: string[] } {
  const items = Array.from(dt.items ?? []).filter((i) => i.kind === 'file');
  if (items.length === 0) return { files: Array.from(dt.files ?? []), folders: [] };
  const files: globalThis.File[] = [];
  const folders: string[] = [];
  for (const item of items) {
    const entry = item.webkitGetAsEntry?.() ?? null;
    if (entry?.isDirectory) {
      folders.push(entry.name);
      continue;
    }
    const file = item.getAsFile();
    if (file) files.push(file);
  }
  return { files, folders };
}

/**
 * Копия картинки из самого редактора: срез ProseMirror (`data-pm-slice`) с нашей картинкой
 * `img[data-attachment-id]`. Один `data-pm-slice` маркером не считается: его несёт HTML любого
 * ProseMirror/TipTap-редактора, и настоящие файлы, скопированные вместе с ним, терялись (WR-07).
 */
export function isOwnImageCopy(html: string): boolean {
  return isInternalPaste(html) && /\bdata-attachment-id=/u.test(html);
}

const TABLE_HTML = /<table[\s>]/iu;

/**
 * Принимать ли файлы из буфера: не при копировании картинки из самого редактора и не вместе с
 * таблицей — Excel и Word кладут рядом с HTML её картинку, а вставить нужно таблицу (Phase 54).
 */
export function shouldAcceptPastedFiles(args: { fileCount: number; html: string }): boolean {
  if (args.fileCount <= 0) return false;
  if (TABLE_HTML.test(args.html)) return false;
  return !isOwnImageCopy(args.html);
}
