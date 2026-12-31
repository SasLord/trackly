// Обёртки invoke для команд Link (кроме link_info — он в linkInfo.ts).
// Сетевых вызовов в webview нет: всё идёт через Rust (ADR 0002).
import { invoke } from '@tauri-apps/api/core';
import type { CmdError, CmdErrorCode, LinkEvent } from './linkState';
import { toProxyError } from './proxyError';

export { toProxyError };
export type { ProxyError } from './proxyError';

const KNOWN: ReadonlySet<string> = new Set<CmdErrorCode>([
  'empty_code',
  'invalid_code',
  'expired_code',
  'used_code',
  'server_unreachable',
  'pin_mismatch',
  'bad_credentials',
  'user_blocked',
  'device_banned',
  'rate_limited',
  'no_network',
  'auth_unavailable',
  'device_exists',
  'reset_forbidden',
  'internal',
]);

const INTERNAL_MESSAGE = 'Внутренняя ошибка Link. Повторите попытку.';

/** Приводит что угодно, пришедшее из invoke, к { code, message }. */
export function normalizeError(e: unknown): CmdError {
  if (e && typeof e === 'object') {
    const o = e as { code?: unknown; message?: unknown };
    if (typeof o.code === 'string' && KNOWN.has(o.code)) {
      return {
        code: o.code as CmdErrorCode,
        message: typeof o.message === 'string' ? o.message : INTERNAL_MESSAGE,
      };
    }
  }
  return { code: 'internal', message: INTERNAL_MESSAGE };
}

async function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) {
    throw normalizeError(null);
  }
  try {
    return await invoke<T>(cmd, args);
  } catch (e) {
    throw normalizeError(e);
  }
}

export const getState = () => call<LinkEvent>('link_get_state');
export const submitInvite = (code: string) => call<void>('link_submit_invite', { code });
export const login = (login: string, password: string) =>
  call<void>('link_login', { login, password });
export const retrySso = () => call<void>('link_retry_sso');
export const logout = () => call<void>('link_logout');
export const recheckPin = () => call<void>('link_recheck_pin');
export const retryNow = () => call<void>('link_retry_now');
export const formActivity = (active: boolean) => call<void>('link_form_activity', { active });
export const resetEnrollment = () => call<void>('link_reset_enrollment');
export const quit = () => call<void>('link_quit');
/** G-11: показать сетевой путь в Проводнике (ничего не запускает). Хост чата Фазы 51: ChatHost.openPath. */
export const revealPath = (path: string) => call<void>('link_reveal_path', { path });
/** Открыть http/https/mailto во внешнем браузере или почте. Хост чата: ChatHost.openExternal. */
export const openUrl = (url: string) => call<void>('link_open_url', { url });

/** Окно уведомления (ALR-01): состояние стопки, высота окна, действие карточки, скрытие. */
export const notifyState = (payload: unknown, count: number) =>
  call<void>('link_notify_state', { payload, count });
export const notifyResize = (height: number) => call<void>('link_notify_resize', { height });
export const notifyAction = (kind: 'open' | 'read' | 'close' | 'more', key: string) =>
  call<void>('link_notify_action', { kind, key });
export const notifyHide = () => call<void>('link_notify_hide');
/** Окно уведомления подписалось на события: ответ — последнее состояние стопки (R-CR-01). */
export const notifyReady = () => call<unknown>('link_notify_ready');

// Окна `announce-*` (спайк окна «поверх всех», фаза 53): другим окнам Rust эти команды не даёт.
export const announceReady = () => call<void>('link_announce_ready');
export const announceClose = () => call<void>('link_announce_close');

/** Трей (ALR-02, LNK-12): число бесед и заявок с непрочитанным и оформление значка. */
export const setUnread = (count: number) => call<void>('link_set_unread', { count });
/** Запасной нативный звук (ALR-10): при любой ошибке invoke — false. */
export const playSoundNative = async (kind: 'normal' | 'call', set: string): Promise<boolean> => {
  try {
    return (await call<boolean>('link_play_sound', { kind, set })) === true;
  } catch {
    return false;
  }
};
export const setLook = (direction: string, icon: number) =>
  call<void>('link_set_look', { direction, icon });

/** Системное уведомление ОС (ALR-01); исход: shown | suppressed | unsupported | failed. */
export const systemNotify = (title: string, body: string, key: string) =>
  call<string>('link_system_notify', { title, body, key });

/** Серверная настройка оформления (D-09). Вне Tauri и при любой ошибке — умолчания, без throw. */
export async function linkGetPrefs(): Promise<unknown> {
  if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) return null;
  try {
    return await invoke<unknown>('link_get_prefs');
  } catch {
    return null;
  }
}

/** CRIT-2: вызов /api/v1/{name} только через Rust (link_api), без fetch. */
export async function api<T>(name: string, args?: Record<string, unknown>): Promise<T> {
  if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) {
    throw toProxyError(null);
  }
  try {
    return await invoke<T>('link_api', { name, args: args ?? {} });
  } catch (e) {
    throw toProxyError(e);
  }
}

/** Сохранение вложения: нативный диалог и запись в Rust (link_save_file), байты мимо webview. */
export async function saveAttachmentNative(
  id: number,
  name: string,
): Promise<'saved' | 'cancelled'> {
  const r = await invoke<string>('link_save_file', { id, name });
  return r === 'saved' ? 'saved' : 'cancelled';
}

/** Загрузка вложения через link_upload: байты в теле, метаданные в заголовках. */
export async function upload<T>(
  parentKind: string,
  parentId: number,
  file: globalThis.File,
): Promise<T> {
  if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) {
    throw toProxyError(null);
  }
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    return await invoke<T>('link_upload', bytes, {
      headers: {
        'x-att-parent-kind': parentKind,
        'x-att-parent-id': String(parentId),
        'x-att-name': encodeURIComponent(file.name),
      },
    });
  } catch (e) {
    throw toProxyError(e);
  }
}

/** Отправка фото через link_avatar_upload: `params` - строка запроса с кадром, для HEIC пустая. */
export async function sendAvatar(
  op: 'save' | 'heic',
  file: globalThis.Blob,
  params: string,
): Promise<unknown> {
  if (typeof window === 'undefined' || !('__TAURI_INTERNALS__' in window)) {
    throw toProxyError(null);
  }
  try {
    const bytes = new Uint8Array(await file.arrayBuffer());
    return await invoke<unknown>('link_avatar_upload', bytes, {
      headers: { 'x-avatar-op': op, 'x-avatar-params': params },
    });
  } catch (e) {
    throw toProxyError(e);
  }
}
