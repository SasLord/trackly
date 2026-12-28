// Фаза 49, план 12: клиентская подсказка лимитов файлов черновика (D-01, D-02).
// Решающая граница остаётся за сервером (RejectCode too_large / too_many); здесь файл
// отклоняется заранее, чтобы пользователь не ждал загрузки впустую. Чистая функция.
import { limitFor, type SizeLimits } from '@trackly/attachments/media';
import { chatRejectLine } from '@trackly/attachments/rejectText';

/** Зеркало IM_DRAFT_MAX_FILES (crates/trackly-core/src/domain/attachments.rs): файлов на сообщение. */
export const DRAFT_MAX_FILES = 10;

export type AddRejectCode = 'too_large' | 'too_many' | 'empty';

export interface IncomingFile {
  name: string;
  size: number;
  /** MIME от системы: по нему выбирается предел видео (55.4 D-04). */
  type?: string;
}

export interface RejectedFile {
  name: string;
  code: AddRejectCode;
  text: string;
}

export interface CheckAddResult<T extends IncomingFile> {
  accepted: T[];
  rejected: RejectedFile[];
}

/**
 * Разбор выбранных файлов. `existing` — сколько файлов уже в черновике (включая загружающиеся).
 * Размер и пустота проверяются первыми и слот не занимают; лишние сверх лимита — too_many.
 * У видео свой предел. Предел 0 — ещё неизвестен, решает сервер.
 */
export function checkAddFiles<T extends IncomingFile>(args: {
  existing: number;
  incoming: T[];
  limits: SizeLimits;
}): CheckAddResult<T> {
  const accepted: T[] = [];
  const rejected: RejectedFile[] = [];
  for (const f of args.incoming) {
    if (f.size === 0) {
      rejected.push({
        name: f.name,
        code: 'empty',
        text: chatRejectLine(f, 'empty', args.limits),
      });
      continue;
    }
    const max = limitFor(f, args.limits);
    if (max > 0 && f.size > max) {
      rejected.push({
        name: f.name,
        code: 'too_large',
        text: chatRejectLine(f, 'too_large', args.limits),
      });
      continue;
    }
    if (args.existing + accepted.length >= DRAFT_MAX_FILES) {
      rejected.push({
        name: f.name,
        code: 'too_many',
        text: chatRejectLine(f, 'too_many', args.limits),
      });
      continue;
    }
    accepted.push(f);
  }
  return { accepted, rejected };
}
