// Выбранный файл -> вертикальная картинка на canvas (AVA-01, D-08, D-11).
// Путь идёт только через байты: адресов на файл в памяти модуль не создаёт, поэтому
// CSP Link менять не нужно (DSN-04). Решающие проверки файла остаются за сервером.

export type ImageKind = 'jpeg' | 'png' | 'webp' | 'heic' | 'gif' | 'other';
export type DecodeCode = 'broken' | 'too_many_pixels' | 'too_small';

export class ImageDecodeError extends Error {
  readonly code: DecodeCode;

  constructor(code: DecodeCode) {
    super(code);
    this.name = 'ImageDecodeError';
    this.code = code;
  }
}

export interface DecodedImage {
  /** Вертикальное фото, большая сторона не больше WORK_SIDE, прозрачность залита белым. */
  canvas: HTMLCanvasElement;
  /** Размеры canvas. */
  width: number;
  height: number;
  /** Размеры фото до уменьшения, после EXIF. */
  viewW: number;
  viewH: number;
}

/** Рабочий размер по большей стороне. */
export const WORK_SIDE = 1600;
/** Наименьшая короткая сторона после уменьшения. */
export const MIN_SIDE = 96;
export const MAX_PIXELS = 100_000_000;

/** Сколько первых байтов достаточно для sniffImage. */
const HEAD_BYTES = 32;

function ascii(head: Uint8Array, at: number, len: number): string {
  if (head.length < at + len) return '';
  return String.fromCharCode(...head.subarray(at, at + len));
}

/** Те же марки, что у серверного sniff: heic/heix либо mif1/msf1 с совместимой heic. */
function isHeic(head: Uint8Array): boolean {
  if (ascii(head, 4, 4) !== 'ftyp') return false;
  const major = ascii(head, 8, 4);
  if (major === 'heic' || major === 'heix') return true;
  if (major !== 'mif1' && major !== 'msf1') return false;
  const boxLen = new DataView(head.buffer, head.byteOffset, 4).getUint32(0);
  const end = Math.min(boxLen, head.length);
  for (let at = 16; at + 4 <= end; at += 4) if (ascii(head, at, 4) === 'heic') return true;
  return false;
}

/** Тип по первым байтам, а не по имени файла (D-11). */
export function sniffImage(bytes: Uint8Array): ImageKind {
  const head = bytes.subarray(0, HEAD_BYTES);
  if (head[0] === 0xff && head[1] === 0xd8 && head[2] === 0xff) return 'jpeg';
  if (head[0] === 0x89 && ascii(head, 1, 7) === 'PNG\r\n\x1a\n') return 'png';
  if (ascii(head, 0, 4) === 'RIFF' && ascii(head, 8, 4) === 'WEBP') return 'webp';
  const gif = ascii(head, 0, 6);
  if (gif === 'GIF87a' || gif === 'GIF89a') return 'gif';
  return isHeic(head) ? 'heic' : 'other';
}

/** Прочитать Orientation из блока TIFF в [from, to) и заменить тег на 1. Нет тега: 0. */
function takeTiffOrientation(view: DataView, from: number, to: number): number {
  if (to - from < 8) return 0;
  const magic = view.getUint32(from);
  const le = magic === 0x49492a00;
  if (!le && magic !== 0x4d4d002a) return 0;
  const ifd = from + view.getUint32(from + 4, le);
  if (ifd + 2 > to) return 0;
  const entries = view.getUint16(ifd, le);
  for (let i = 0, at = ifd + 2; i < entries && at + 12 <= to; i += 1, at += 12) {
    const isOrientation =
      view.getUint16(at, le) === 0x0112 &&
      view.getUint16(at + 2, le) === 3 &&
      view.getUint32(at + 4, le) === 1;
    if (!isOrientation) continue;
    const value = view.getUint16(at + 8, le);
    view.setUint16(at + 8, 1, le);
    return value;
  }
  return 0;
}

/**
 * Ориентация WebP по правилам серверного крейта `image` (первый чанк EXIF расширенного
 * файла); в переданных байтах тег заменяется на 1. Кривые данные дают 1, исключений нет.
 *
 * Префикс «Exif\0\0» внутри чанка крейт не понимает и фото не поворачивает. Здесь так же:
 * тег обезврежен, чтобы движок не повернул сам, но ориентация считается равной 1.
 */
function takeWebpOrientation(bytes: Uint8Array): number {
  if (ascii(bytes, 12, 4) !== 'VP8X') return 1;
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  let result: number | null = null;
  let at = 12;
  while (at + 8 <= bytes.length) {
    const from = at + 8;
    const size = view.getUint32(at + 4, true);
    const to = from + size;
    if (to > bytes.length) break;
    if (ascii(bytes, at, 4) === 'EXIF') {
      const prefixed = ascii(bytes, from, 6) === 'Exif\0\0' && size >= 6;
      const value = takeTiffOrientation(view, prefixed ? from + 6 : from, to);
      result ??= !prefixed && value >= 1 && value <= 8 ? value : 1;
    }
    at = to + (size & 1);
  }
  return result ?? 1;
}

/**
 * WebView2 не учитывает EXIF в WebP, WKWebView учитывает, поэтому WebP движку отдаётся без
 * ориентации, а поворот делает decodeUpright. Остальные форматы движки поворачивают сами.
 */
async function withoutWebpOrientation(blob: Blob): Promise<{ blob: Blob; orientation: number }> {
  try {
    const head = new Uint8Array(await blob.slice(0, HEAD_BYTES).arrayBuffer());
    if (sniffImage(head) !== 'webp') return { blob, orientation: 1 };
    const bytes = new Uint8Array(await blob.arrayBuffer());
    const orientation = takeWebpOrientation(bytes);
    return { blob: new Blob([bytes], { type: 'image/webp' }), orientation };
  } catch {
    // Файл не читается (например, удалён после выбора).
    throw new ImageDecodeError('broken');
  }
}

/** Матрица «точка файла -> точка вертикального фото» для EXIF 2-8 на canvas w x h. */
function orientationMatrix(o: number, w: number, h: number): DOMMatrix2DInit | null {
  switch (o) {
    case 2:
      return { a: -1, b: 0, c: 0, d: 1, e: w, f: 0 };
    case 3:
      return { a: -1, b: 0, c: 0, d: -1, e: w, f: h };
    case 4:
      return { a: 1, b: 0, c: 0, d: -1, e: 0, f: h };
    case 5:
      return { a: 0, b: 1, c: 1, d: 0, e: 0, f: 0 };
    case 6:
      return { a: 0, b: 1, c: -1, d: 0, e: w, f: 0 };
    case 7:
      return { a: 0, b: -1, c: -1, d: 0, e: w, f: h };
    case 8:
      return { a: 0, b: -1, c: 1, d: 0, e: 0, f: h };
    default:
      return null;
  }
}

async function toBitmap(blob: Blob): Promise<ImageBitmap> {
  try {
    try {
      return await createImageBitmap(blob, { imageOrientation: 'from-image' });
    } catch (e) {
      // Старый движок не знает значения 'from-image'; без параметра EXIF учитывается сам.
      if (!(e instanceof TypeError)) throw e;
      return await createImageBitmap(blob);
    }
  } catch {
    throw new ImageDecodeError('broken');
  }
}

/** Декодировать файл с учётом EXIF и уменьшить до рабочего размера. */
export async function decodeUpright(blob: Blob): Promise<DecodedImage> {
  const source = await withoutWebpOrientation(blob);
  const bitmap = await toBitmap(source.blob);
  try {
    const swapped = source.orientation >= 5;
    const viewW = swapped ? bitmap.height : bitmap.width;
    const viewH = swapped ? bitmap.width : bitmap.height;
    if (viewW * viewH > MAX_PIXELS) throw new ImageDecodeError('too_many_pixels');

    const scale = Math.min(1, WORK_SIDE / Math.max(viewW, viewH));
    const width = Math.round(viewW * scale);
    const height = Math.round(viewH * scale);
    // После уменьшения: панорама 16000x300 даёт 1600x30 и для кадра не годится.
    if (Math.min(width, height) < MIN_SIDE) throw new ImageDecodeError('too_small');

    const canvas = document.createElement('canvas');
    canvas.width = width;
    canvas.height = height;
    const ctx = canvas.getContext('2d');
    if (!ctx) throw new ImageDecodeError('broken');
    ctx.fillStyle = '#ffffff';
    ctx.fillRect(0, 0, width, height);
    ctx.imageSmoothingQuality = 'high';
    const matrix = orientationMatrix(source.orientation, width, height);
    if (matrix) ctx.setTransform(matrix);
    ctx.drawImage(bitmap, 0, 0, swapped ? height : width, swapped ? width : height);
    ctx.resetTransform();
    return { canvas, width, height, viewW, viewH };
  } finally {
    bitmap.close();
  }
}
