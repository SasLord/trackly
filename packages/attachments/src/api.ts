// Фаза 41.3, план 12: API-слой вложений.
//
// JSON-команды идут через apiCall (оба транспорта). Байты (загрузка, чтение
// файла) через apiCall НЕ ходят: на HTTP-пути он превращает бинарный ответ в
// number[]. Загрузка в Tauri — raw-invoke `attachments_upload` (команды нет в
// bindings.ts, см. 41.3-10-SUMMARY), в LAN — multipart POST (41.3-11-SUMMARY,
// query-ключи snake_case). Файл и миниатюра — схема `trackly-att` (десктоп) или
// GET /api/v1/attachments/{id}/file|thumb (браузер).

import { convertFileSrc } from '@tauri-apps/api/core';
import { apiCall } from '@trackly/transport/client';
import { parseAppError } from '@trackly/transport/errors';
import { saveFromUrl, saveParts } from '@trackly/kit/utils/saveFile';
import { fileUrlOverride, saveByApp, uploadCommand } from './host';
import type {
  AttachmentHistoryEventDto,
  AttachmentLimitDto,
  AttachmentListDto,
  IntegrityReportDto,
  AttachmentDto,
} from './types';

/** Результат загрузки одного файла (зеркало Rust `AttachmentUploadDto`). */
export interface AttachmentUploadDto {
  attachment: AttachmentDto | null;
  rejectCode: string | null;
}

export type AttachmentKind = 'file' | 'thumb';

function inTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export const attachments = {
  list: (parentKind: string, parentId: number) =>
    apiCall<AttachmentListDto>('attachments_list', { parentKind, parentId }),
  remove: (id: number) => apiCall<null>('attachments_delete', { id }),
  restore: (id: number) => apiCall<null>('attachments_restore', { id }),
  purge: (id: number) => apiCall<null>('attachments_purge', { id }),
  history: (parentKind: string, parentId: number) =>
    apiCall<AttachmentHistoryEventDto[]>('attachments_history', { parentKind, parentId }),
  getLimit: () => apiCall<AttachmentLimitDto>('attachments_get_limit', {}),
  setLimit: (bytes: number) => apiCall<null>('attachments_set_limit', { bytes }),
  setVideoLimit: (bytes: number) => apiCall<null>('attachments_set_video_limit', { bytes }),
  report: () => apiCall<IntegrityReportDto | null>('attachments_report', {}),
};

/** URL файла или миниатюры; работает в `<img>`/`<iframe>` обоих режимов. */
export function attachmentUrl(id: number, kind: AttachmentKind): string {
  const overridden = fileUrlOverride(id, kind);
  if (overridden !== null) return overridden;
  if (inTauri()) {
    // convertFileSrc кодирует аргумент через encodeURIComponent: "12/thumb"
    // превратился бы в "12%2Fthumb", и строгий parse_uri ответил бы 404 (G1).
    // Поэтому кодируется только id, а вид дописывается после него.
    return `${convertFileSrc(String(id), 'trackly-att')}/${kind}`;
  }
  return `/api/v1/attachments/${id}/${kind}`;
}

/** Ошибка чтения файла с кодом статуса (404 отличается от сетевого сбоя). */
export class AttachmentFetchError extends Error {
  readonly status: number | null;
  constructor(status: number | null, message: string) {
    super(message);
    this.name = 'AttachmentFetchError';
    this.status = status;
  }
}

/** Файл на месте, потерян (404) или не отдаётся (нет связи, доступа, сбой сервера). */
export type AttachmentProbe = 'ok' | 'missing' | 'error';

/**
 * Проба файла одним байтом. Проигрыватель называет нет связи, 404 и незнакомый кодек одной и той
 * же ошибкой, различает их только статус ответа. Не бросает.
 */
export async function probeAttachment(id: number): Promise<AttachmentProbe> {
  try {
    const res = await fetch(attachmentUrl(id, 'file'), {
      credentials: 'same-origin',
      headers: { Range: 'bytes=0-0' },
    });
    void res.body?.cancel().catch(() => undefined);
    if (res.status === 404) return 'missing';
    return res.ok ? 'ok' : 'error';
  } catch {
    return 'error';
  }
}

export async function fetchAttachmentBytes(id: number): Promise<ArrayBuffer> {
  const url = attachmentUrl(id, 'file');
  let res: globalThis.Response;
  try {
    res = await fetch(url, { credentials: 'same-origin' });
  } catch {
    throw new AttachmentFetchError(null, 'network');
  }
  if (!res.ok) {
    throw new AttachmentFetchError(res.status, `http ${res.status}`);
  }
  return res.arrayBuffer();
}

/**
 * Файл по частям: сервер и схема `trackly-att` отдают на `Range` не больше своего куска, поэтому
 * шаг задаёт длина ответа. Ответ 200 значит, что пришёл весь файл.
 */
export async function* fileParts(id: number, size: number): AsyncIterable<Uint8Array> {
  for (let at = 0; at < size; ) {
    const res = await fetch(attachmentUrl(id, 'file'), {
      credentials: 'same-origin',
      headers: { Range: `bytes=${at}-` },
    });
    if (!res.ok) throw new AttachmentFetchError(res.status, `http ${res.status}`);
    const part = new Uint8Array(await res.arrayBuffer());
    if (part.length === 0 || (res.status !== 206 && at > 0)) {
      throw new AttachmentFetchError(res.status, 'short');
    }
    yield part;
    if (res.status !== 206) return;
    at += part.length;
  }
}

/**
 * «Скачать»: файл до 500 МБ не собирается в памяти окна ни в одном из трёх приложений. Link пишет
 * его сам, окно Trackly получает по частям, в браузере качает браузер (сбой он показывает сам,
 * поэтому доступность файла проверяется заранее). Бросает, если файл не сохранён.
 */
export async function downloadAttachment(
  a: Pick<AttachmentDto, 'id' | 'originalName' | 'sizeBytes'>,
): Promise<void> {
  const byApp = saveByApp(a.id, a.originalName);
  if (byApp) {
    await byApp;
  } else if (inTauri()) {
    await saveParts(() => fileParts(a.id, a.sizeBytes), a.originalName);
  } else {
    const state = await probeAttachment(a.id);
    if (state !== 'ok') throw new AttachmentFetchError(state === 'missing' ? 404 : null, state);
    saveFromUrl(attachmentUrl(a.id, 'file'), a.originalName);
  }
}

function rejected(code: string): AttachmentUploadDto {
  return { attachment: null, rejectCode: code };
}

/**
 * Загрузка одного файла. Не бросает: отказ приходит в `rejectCode`
 * (`too_large`, `empty`, `type_not_allowed`, `heic_failed`, `forbidden`, `too_many`,
 * а для транспортных сбоев `network` / `forbidden`).
 */
export async function uploadAttachment(
  parentKind: string,
  parentId: number,
  file: globalThis.File,
): Promise<AttachmentUploadDto> {
  try {
    if (inTauri()) {
      const { invoke } = await import('@tauri-apps/api/core');
      const bytes = new Uint8Array(await file.arrayBuffer());
      return await invoke<AttachmentUploadDto>(uploadCommand(), bytes, {
        headers: {
          'x-att-parent-kind': parentKind,
          'x-att-parent-id': String(parentId),
          'x-att-name': encodeURIComponent(file.name),
        },
      });
    }
    const form = new FormData();
    form.append('file', file, file.name);
    const query = new URLSearchParams({
      parent_kind: parentKind,
      parent_id: String(parentId),
    });
    const res = await fetch(`/api/v1/attachments_upload?${query.toString()}`, {
      method: 'POST',
      body: form,
      credentials: 'same-origin',
    });
    // 404 - отказ доступа: чат отвечает постороннему как на отсутствующий объект.
    if (res.status === 401 || res.status === 403 || res.status === 404) {
      return rejected('forbidden');
    }
    if (!res.ok) {
      return rejected('network');
    }
    return (await res.json()) as AttachmentUploadDto;
  } catch (e) {
    const err = parseAppError(e);
    if (
      err.code === 'FORBIDDEN' ||
      err.code === 'Forbidden' ||
      err.code === 'NOT_FOUND' ||
      err.code === 'NotFound' ||
      err.code === 'UNAUTHORIZED'
    ) {
      return rejected('forbidden');
    }
    return rejected('network');
  }
}
