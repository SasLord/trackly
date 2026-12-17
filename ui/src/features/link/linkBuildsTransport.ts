// Фаза 45-15: транспорт байтов сборок Link. Через apiCall байты не ходят (на HTTP он
// превращает бинарный ответ в number[]). Tauri — raw-invoke (команд нет в bindings.ts),
// LAN — POST /api/v1/link_builds_upload|download. Образец: packages/attachments/src/api.ts.
import { parseAppError } from '@trackly/transport/errors';
import type { LinkBuildDto } from '../../bindings';
import { buildUploadFrame } from './buildFrame';

/** Зеркало Rust `LinkBuildUploadDto` (raw-команды нет в bindings.ts). */
interface LinkBuildUploadDto {
  build: LinkBuildDto;
  created: boolean;
  /** Та же версия с другим содержимым: прежний установщик заменён. */
  replaced: boolean;
}

const GENERIC_UPLOAD_ERROR = 'Не удалось загрузить сборку. Повторите.';

function inTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function bytesOf(f: globalThis.File): Promise<Uint8Array> {
  return new Uint8Array(await f.arrayBuffer());
}

/** Текст ошибки валидации сервера (422) либо общий текст. */
function uploadError(e: unknown): Error {
  const err = parseAppError(e);
  if (err.code !== 'UnknownError' && /valid/i.test(err.code) && err.message) {
    return new Error(err.message);
  }
  return new Error(GENERIC_UPLOAD_ERROR);
}

export async function uploadBuild(files: {
  installer: globalThis.File;
  descriptor: globalThis.File;
  signature: globalThis.File;
}): Promise<{ version: string; created: boolean; replaced: boolean }> {
  const frame = buildUploadFrame(
    await bytesOf(files.descriptor),
    await bytesOf(files.signature),
    await bytesOf(files.installer),
  );
  let dto: LinkBuildUploadDto;
  if (inTauri()) {
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      dto = await invoke<LinkBuildUploadDto>('link_builds_upload', frame);
    } catch (e) {
      throw uploadError(e);
    }
  } else {
    let res: globalThis.Response;
    try {
      res = await fetch('/api/v1/link_builds_upload', {
        method: 'POST',
        headers: { 'content-type': 'application/octet-stream' },
        body: frame as unknown as Blob,
        credentials: 'same-origin',
      });
    } catch {
      throw new Error(GENERIC_UPLOAD_ERROR);
    }
    if (!res.ok) {
      if (res.status === 422) {
        let body: unknown;
        try {
          body = await res.json();
        } catch {
          body = null;
        }
        throw uploadError(body);
      }
      throw new Error(GENERIC_UPLOAD_ERROR);
    }
    dto = (await res.json()) as LinkBuildUploadDto;
  }
  return { version: dto.build.version, created: dto.created, replaced: dto.replaced === true };
}

function safeBaseName(raw: string): string {
  const base = raw.split(/[\\/]/).pop() ?? '';
  const clean = [...base]
    .filter((c) => c.charCodeAt(0) > 31 && !'"<>:*?|'.includes(c))
    .join('')
    .trim();
  return clean && clean !== '.' && clean !== '..' ? clean : 'link-setup.exe';
}

function nameFromDisposition(h: string | null): string | null {
  if (!h) return null;
  const star = /filename\*\s*=\s*UTF-8''([^;]+)/i.exec(h);
  if (star) {
    try {
      return safeBaseName(decodeURIComponent(star[1]));
    } catch {
      /* падаем на обычное имя */
    }
  }
  const plain = /filename\s*=\s*"?([^";]+)"?/i.exec(h);
  return plain ? safeBaseName(plain[1]) : null;
}

/**
 * Скачивание установщика (null = текущая стабильная). В Tauri имя файла сервер не
 * отдаёт: берётся fallbackName (имя из списка сборок) либо link-setup.exe.
 */
export async function downloadBuild(
  buildId: number | null,
  fallbackName?: string,
): Promise<{ bytes: ArrayBuffer; fileName: string }> {
  const fallback = safeBaseName(fallbackName ?? 'link-setup.exe');
  if (inTauri()) {
    const { invoke } = await import('@tauri-apps/api/core');
    const res = await invoke<ArrayBuffer | number[]>(
      'link_builds_download',
      undefined,
      buildId === null ? undefined : { headers: { 'x-build-id': String(buildId) } },
    );
    const bytes = res instanceof ArrayBuffer ? res : new Uint8Array(res).buffer;
    return { bytes, fileName: fallback };
  }
  const res = await fetch('/api/v1/link_builds_download', {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify(buildId === null ? {} : { buildId }),
    credentials: 'same-origin',
  });
  if (!res.ok) throw new Error('Не удалось скачать установщик. Повторите.');
  return {
    bytes: await res.arrayBuffer(),
    fileName: nameFromDisposition(res.headers.get('content-disposition')) ?? fallback,
  };
}
