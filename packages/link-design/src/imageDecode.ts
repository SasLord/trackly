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
  const bitmap = await toBitmap(blob);
  try {
    const viewW = bitmap.width;
    const viewH = bitmap.height;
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
    ctx.drawImage(bitmap, 0, 0, width, height);
    return { canvas, width, height, viewW, viewH };
  } finally {
    bitmap.close();
  }
}
