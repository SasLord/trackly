// Отправка формы «Новая заявка». Итог - значение: чем его показать, решает экран.
import { parseAppError } from '@trackly/transport/errors';
import { isNetworkFailure, newClientId, sendWithRetry } from '@trackly/transport/sendWithRetry';
import { repairs, requests } from '../api';
import { createRequestIdIssuer, requestSignature } from '../requestIdPolicy';
import type { RequestDto } from '../types';
import {
  FORM_TEXTS,
  OTHER_DEVICE_KEY,
  type RequestFormField,
  type RequestFormState,
} from './requestForm';

export type SubmitFailure = 'printer_forbidden' | 'field' | 'network' | 'network_repair' | 'other';

export type SubmitResult =
  | { ok: true; id: number; joined: boolean; request: RequestDto }
  | {
      ok: false;
      reason: SubmitFailure;
      /** Только при `field`. */
      field?: RequestFormField;
      text: string;
      /** Сообщение ошибки как есть, для тоста Trackly; в Link не показывать. */
      rawMessage: string | null;
    };

/** Поле сервера и поле формы. */
const SERVER_FIELDS: readonly (readonly [string, RequestFormField])[] = [
  ['printer_device_id', 'printer'],
  ['device_id', 'device'],
  ['description', 'description'],
];

/** Ответ не прочитан: запрос мог выполниться. */
const UNREAD_ANSWER: readonly string[] = ['DECODE', 'UnknownError'];

function rawMessage(e: unknown): string | null {
  return e && typeof e === 'object' && 'message' in e
    ? String((e as { message: unknown }).message)
    : null;
}

function failure(e: unknown, state: RequestFormState): SubmitResult {
  const { code, details } = parseAppError(e);
  const fail = (reason: SubmitFailure, text: string, field?: RequestFormField): SubmitResult => ({
    ok: false,
    reason,
    ...(field ? { field } : {}),
    text,
    rawMessage: rawMessage(e),
  });

  if (state.requestType === 'cartridge_replace' && ['FORBIDDEN', 'Forbidden'].includes(code))
    return fail('printer_forbidden', FORM_TEXTS.printer.forbidden, 'printer');
  if (state.requestType === 'repair') {
    if (isNetworkFailure(e) || UNREAD_ANSWER.includes(code))
      return fail('network_repair', FORM_TEXTS.failed.networkRepair);
  } else if (isNetworkFailure(e)) return fail('network', FORM_TEXTS.failed.network);

  const field =
    code === 'VALIDATION'
      ? SERVER_FIELDS.find(([name]) => name === details?.field)?.[1]
      : undefined;
  const message = details?.message;
  // Часть проверок сервера отвечает по-английски: такой текст пользователю не показываем.
  if (field && typeof message === 'string' && /[а-яё]/i.test(message))
    return fail('field', message, field);
  return fail('other', FORM_TEXTS.failed.other);
}

export interface RequestSubmitter {
  /** Пока идёт отправка, повторный вызов ждёт её же и второго запроса не создаёт. */
  submit(state: RequestFormState): Promise<SubmitResult>;
  /** Форма открыта заново: следующая отправка - новая заявка. */
  reset(): void;
}

/** Один на форму. Проверку (`validateRequestForm`) экран делает до отправки. */
export function createSubmitter(): RequestSubmitter {
  // id держится, пока тело заявки не менялось: повтор после потери ответа не создаёт дубль.
  const ids = createRequestIdIssuer(newClientId);
  let pending: Promise<SubmitResult> | null = null;

  async function send(state: RequestFormState): Promise<SubmitResult> {
    const { requestType, printerDeviceId, categoryId, description, repairChoice } = state;
    try {
      if (requestType === 'repair') {
        // У repairs.create нет id повтора: автоповтор мог бы создать вторую заявку.
        const res = await repairs.create({
          deviceId:
            repairChoice === null || repairChoice === OTHER_DEVICE_KEY
              ? null
              : Number(repairChoice),
          description: description.trim(),
        });
        return { ok: true, id: res.request.id, joined: res.joined, request: res.request };
      }
      const attemptId = ids.idFor(
        requestSignature(requestType, printerDeviceId, categoryId, description),
      );
      const request = await sendWithRetry(() =>
        requests.create({
          requestType,
          printerDeviceId: requestType === 'cartridge_replace' ? printerDeviceId : null,
          cartridgeModelId: null,
          categoryId: requestType === 'free_form' ? categoryId : null,
          description: description.trim() || null,
          clientRequestId: attemptId,
        }),
      );
      return { ok: true, id: request.id, joined: false, request };
    } catch (e: unknown) {
      return failure(e, state);
    }
  }

  return {
    submit(state) {
      if (pending !== null) return pending;
      const mine = send(state).finally(() => {
        if (pending === mine) pending = null;
      });
      pending = mine;
      return mine;
    },
    reset() {
      ids.reset();
      pending = null;
    },
  };
}
