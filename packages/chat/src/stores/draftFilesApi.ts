// Фаза 49, план 12: чтение серверного списка файлов черновика с охраной формы ответа.
// По HTTP отсутствующий `/api/`-маршрут отдаёт index.html с 200 (spa_fallback), а apiCall приводит
// строку к типу ответа без проверки; без охраны стор записал бы мусор в чипы. Модуль без рун.
import { attachments } from '@trackly/attachments/api';
import type { AttachmentDto } from '@trackly/attachments/types';

export interface DraftFilesSnapshot {
  items: AttachmentDto[];
  maxSizeBytes: number;
  maxVideoBytes: number;
}

/** Файлы im_draft вызывающего в беседе. Бросает, если ответ не похож на список вложений. */
export async function fetchDraftFiles(conversationId: number): Promise<DraftFilesSnapshot> {
  const dto: unknown = await attachments.list('im_draft', conversationId);
  const r = dto as {
    items?: unknown;
    maxSizeBytes?: unknown;
    maxVideoBytes?: unknown;
  } | null;
  if (!r || typeof r !== 'object' || !Array.isArray(r.items)) {
    throw new Error('Ответ списка вложений не похож на список');
  }
  const items = r.items.filter(
    (a): a is AttachmentDto =>
      !!a &&
      typeof (a as AttachmentDto).id === 'number' &&
      typeof (a as AttachmentDto).originalName === 'string' &&
      typeof (a as AttachmentDto).sizeBytes === 'number',
  );
  const num = (v: unknown) => (typeof v === 'number' ? v : 0);
  return { items, maxSizeBytes: num(r.maxSizeBytes), maxVideoBytes: num(r.maxVideoBytes) };
}
