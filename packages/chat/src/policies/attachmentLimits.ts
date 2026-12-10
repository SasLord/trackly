// Фаза 49, план 12: клиентская подсказка лимитов файлов черновика (D-01, D-02).
// Решающая граница остаётся за сервером (RejectCode too_large / too_many); здесь файл
// отклоняется заранее, чтобы пользователь не ждал загрузки впустую. Чистая функция.
import { rejectLine } from '@trackly/attachments/rejectText';

/** Зеркало IM_DRAFT_MAX_FILES (crates/trackly-core/src/domain/attachments.rs): файлов на сообщение. */
export const DRAFT_MAX_FILES = 10;

export type AddRejectCode = 'too_large' | 'too_many' | 'empty';

export interface IncomingFile {
  name: string;
  size: number;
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
 * `maxBytes <= 0` — лимит ещё неизвестен, решает сервер.
 */
export function checkAddFiles<T extends IncomingFile>(args: {
  existing: number;
  incoming: T[];
  maxBytes: number;
}): CheckAddResult<T> {
  const accepted: T[] = [];
  const rejected: RejectedFile[] = [];
  for (const f of args.incoming) {
    if (f.size === 0) {
      rejected.push({
        name: f.name,
        code: 'empty',
        text: rejectLine(f.name, 'empty', f.size, args.maxBytes),
      });
      continue;
    }
    if (args.maxBytes > 0 && f.size > args.maxBytes) {
      rejected.push({
        name: f.name,
        code: 'too_large',
        text: rejectLine(f.name, 'too_large', f.size, args.maxBytes),
      });
      continue;
    }
    if (args.existing + accepted.length >= DRAFT_MAX_FILES) {
      rejected.push({
        name: f.name,
        code: 'too_many',
        text: rejectLine(f.name, 'too_many', f.size, args.maxBytes),
      });
      continue;
    }
    accepted.push(f);
  }
  return { accepted, rejected };
}
