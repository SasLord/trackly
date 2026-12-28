// Запросы аватарок (Фаза 55.3): JSON-операции через ChatHost, байты через AvatarHost.
//
// Отказ приходит кодом в `rejectCode` (тексты - texts.ts), исключений нет. Кроме одного места:
// fetchAvatarSource отдаёт Blob и при отказе бросает AvatarSourceError с таким же кодом.
import type { Frame, Rotation } from '@trackly/link-design/cropGeometry';
import { getChatHost } from '../host';
import { getAvatarHost } from './host';

export interface SaveResult {
  rejectCode: string | null;
  version: string | null;
  rev: number | null;
}

export interface CropResult {
  rejectCode: string | null;
  version: string | null;
  frame: Frame | null;
}

/** Отказ загрузки исходника: `source_missing`, `forbidden` или `network`. */
export class AvatarSourceError extends Error {
  constructor(readonly code: string) {
    super(code);
    this.name = 'AvatarSourceError';
  }
}

/** Код отказа для ошибки транспорта; 401 заодно ведёт на вход. */
function failureCode(e: unknown): string {
  const raw = (e as { code?: unknown } | null | undefined)?.code;
  switch (typeof raw === 'string' ? raw.toUpperCase() : '') {
    case 'FORBIDDEN':
    case 'HTTP_403':
      return 'forbidden';
    case 'HTTP_413':
      return 'too_large';
    case 'UNAUTHORIZED':
    case 'HTTP_401':
      getChatHost().onUnauthorized?.();
      return 'network';
    default:
      return 'network';
  }
}

const str = (v: unknown): string | null => (typeof v === 'string' && v !== '' ? v : null);
const num = (v: unknown): number | null => (typeof v === 'number' && Number.isFinite(v) ? v : null);
const fields = (v: unknown): Record<string, unknown> =>
  v !== null && typeof v === 'object' ? (v as Record<string, unknown>) : {};

function refusedSave(rejectCode: string): SaveResult {
  return { rejectCode, version: null, rev: null };
}

/** Удача без версии и номера - не ответ этой операции, а сбой. */
function savedPhoto(res: unknown): SaveResult {
  const r = fields(res);
  const code = str(r.rejectCode);
  if (code !== null) return refusedSave(code);
  const version = str(r.version);
  const rev = num(r.rev);
  if (version === null || rev === null) return refusedSave('network');
  return { rejectCode: null, version, rev };
}

/** `userId: null` - своё фото. `view` - размеры фото, которое видел пользователь. */
export async function saveAvatar(
  userId: number | null,
  file: Blob,
  view: { w: number; h: number },
  frame: Frame,
): Promise<SaveResult> {
  const params = new URLSearchParams();
  if (userId !== null) params.set('user_id', String(userId));
  params.set('cx', frame.cx.toFixed(6));
  params.set('cy', frame.cy.toFixed(6));
  params.set('size', frame.size.toFixed(6));
  params.set('rotation', String(frame.rotation));
  params.set('view_w', String(view.w));
  params.set('view_h', String(view.h));
  try {
    return savedPhoto(await getAvatarHost().send('save', file, params.toString()));
  } catch (e) {
    return refusedSave(failureCode(e));
  }
}

/** Новый кадр того же фото; `version` - фото, которое правил пользователь. */
export async function setAvatarCrop(
  userId: number | null,
  version: string,
  frame: Frame,
): Promise<SaveResult> {
  const { cx, cy, size, rotation } = frame;
  try {
    return savedPhoto(
      await getChatHost().call('avatar_crop_set', { userId, version, cx, cy, size, rotation }),
    );
  } catch (e) {
    return refusedSave(failureCode(e));
  }
}

/** `rev: null` в удачном ответе: фото у человека никогда не было. */
export async function deleteAvatar(userId: number | null): Promise<SaveResult> {
  try {
    const res = await getChatHost().call('avatar_delete', { userId });
    if (res === null || typeof res !== 'object') return refusedSave('network');
    const r = fields(res);
    const code = str(r.rejectCode);
    return code !== null ? refusedSave(code) : { rejectCode: null, version: null, rev: num(r.rev) };
  } catch (e) {
    return refusedSave(failureCode(e));
  }
}

const isRotation = (v: unknown): v is Rotation => v === 0 || v === 90 || v === 180 || v === 270;

export async function getAvatarCrop(userId: number | null): Promise<CropResult> {
  const refused = (rejectCode: string): CropResult => ({ rejectCode, version: null, frame: null });
  try {
    const r = fields(await getChatHost().call('avatar_crop_get', { userId }));
    const code = str(r.rejectCode);
    if (code !== null) return refused(code);
    const version = str(r.version);
    const [cx, cy, size] = [num(r.cx), num(r.cy), num(r.size)];
    if (version === null || cx === null || cy === null || size === null || !isRotation(r.rotation))
      return refused('network');
    return { rejectCode: null, version, frame: { cx, cy, size, rotation: r.rotation } };
  } catch (e) {
    return refused(failureCode(e));
  }
}

function jpegFromBase64(base64: string): Blob {
  const text = globalThis.atob(base64);
  const bytes = new Uint8Array(text.length);
  for (let i = 0; i < text.length; i++) bytes[i] = text.charCodeAt(i);
  return new Blob([bytes], { type: 'image/jpeg' });
}

export async function convertHeic(
  file: Blob,
): Promise<{ rejectCode: string | null; jpeg: Blob | null }> {
  try {
    const r = fields(await getAvatarHost().send('heic', file, ''));
    const code = str(r.rejectCode);
    if (code !== null) return { rejectCode: code, jpeg: null };
    const base64 = str(r.jpegBase64);
    if (base64 === null) return { rejectCode: 'network', jpeg: null };
    return { rejectCode: null, jpeg: jpegFromBase64(base64) };
  } catch (e) {
    return { rejectCode: failureCode(e), jpeg: null };
  }
}

/** Исходник для правки кадра. Бросает только AvatarSourceError. */
export async function fetchAvatarSource(userId: number, version: string): Promise<Blob> {
  let res: globalThis.Response;
  let body: Blob;
  try {
    res = await fetch(getAvatarHost().url(userId, version, 'source'), {
      credentials: 'same-origin',
    });
    body = await res.blob();
  } catch {
    throw new AvatarSourceError('network');
  }
  if (res.status === 404) throw new AvatarSourceError('source_missing');
  if (!res.ok) throw new AvatarSourceError(failureCode({ code: `HTTP_${res.status}` }));
  // Сервер без маршрута отвечает страницей приложения с кодом 200.
  const type = (res.headers.get('content-type') ?? '').split(';')[0].trim().toLowerCase();
  if (type !== 'image/jpeg') throw new AvatarSourceError('network');
  return body;
}
