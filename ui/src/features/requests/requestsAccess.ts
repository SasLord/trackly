// Фаза 55, план 13 (D-02, D-03, D-05): решения страницы заявок по отказам чтения
// и событиям доступа. Без рун и без рантайм-импортов: исполняется гейтом
// check-request-access.mjs. Права решает сервер, здесь только отображение.
import type { WsEvent } from '@trackly/transport/ws';
import type { RequestsRole } from '@trackly/requests/types';

/** 'load' — открытие карточки, 'transition' — после действия, 'ws' — по событию. */
export type SelectedLoadMode = 'load' | 'transition' | 'ws';

export interface SelectedErrorAction {
  close: boolean;
  refresh: boolean;
  toast: string | null;
}

/** Коды, после которых заявки для этого пользователя больше нет. */
const GONE = { notFound: 'NOT_FOUND', forbidden: 'FORBIDDEN' } as const;

const GONE_TOASTS: Record<string, string> = {
  [GONE.notFound]: 'Заявка не найдена: возможно, её удалили',
  [GONE.forbidden]: 'Заявка больше недоступна',
};

export function selectedErrorAction(code: string, mode: SelectedLoadMode): SelectedErrorAction {
  if (code !== GONE.notFound && code !== GONE.forbidden) {
    return { close: false, refresh: false, toast: null };
  }
  return { close: true, refresh: true, toast: mode === 'ws' ? null : GONE_TOASTS[code]! };
}

export interface AccessEventDeps {
  selectedId: () => number | null;
  role: () => RequestsRole | null;
  refreshSession: () => Promise<void>;
  refreshAll: () => void;
  reloadSelected: (id: number) => void;
  close: () => void;
}

export async function handleAccessEvent(event: WsEvent, deps: AccessEventDeps): Promise<void> {
  switch (event.type) {
    case 'request_removed':
      // Удалённую не перечитываем: ответ известен заранее.
      if (deps.selectedId() === event.requestId) deps.close();
      deps.refreshAll();
      break;
    case 'access_changed': {
      await deps.refreshSession();
      const role = deps.role();
      if (role === null) return;
      deps.refreshAll();
      const id = deps.selectedId();
      if (id === null) return;
      deps.reloadSelected(id);
      break;
    }
  }
}
