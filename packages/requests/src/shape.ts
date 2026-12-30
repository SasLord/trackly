// Проверка формы ответа сервера: чужой ответ с кодом 200 (страница вместо JSON, старый сервер)
// обязан стать ошибкой, а не пустым экраном (T-56-26-03, T-57-13-01).
import type { ImDraft } from '@trackly/chat/types';
import type { RequestChatEventDto } from './types';

export type Obj = Record<string, unknown>;

export const isObj = (v: unknown): v is Obj => v !== null && typeof v === 'object';
export const isNum = (v: unknown): v is number => typeof v === 'number';
export const listOf = (v: unknown, ok: (x: Obj) => boolean): boolean =>
  Array.isArray(v) && v.every((x) => isObj(x) && ok(x));

export const isEvent = (v: unknown): v is RequestChatEventDto =>
  isObj(v) && typeof v.action === 'string' && isNum(v.atUtc);

export const isDraft = (v: unknown): v is ImDraft =>
  isObj(v) && isNum(v.conversationId) && typeof v.body === 'string' && isNum(v.updatedAtUtc);

export function expectShape<T>(name: string, res: unknown, ok: (v: unknown) => v is T): T {
  if (!ok(res)) throw new Error(`${name}: неверный ответ`);
  return res;
}
