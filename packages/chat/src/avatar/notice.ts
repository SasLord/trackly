// Уведомление о действии Администратора с фото вошедшего (Фаза 55.3, D-20, D-21): сервер хранит
// последнее действие и отдаёт его один раз, поэтому ответ показывается сразу.
import { getChatHost } from '../host';
import type { AvatarAction } from '../policies/notifyCards';
import { onOwnAvatarSignal } from '../stores/avatars.svelte';

/** Когда клиент может показать уведомление; без этого запись остаётся другому клиенту. */
export interface NoticeGate {
  ready: () => boolean;
  /** Подписка на возможную смену ответа `ready`; возвращает отписку. */
  onChange: (cb: () => void) => () => void;
}

/**
 * Запускать до startAvatars: прошедший сигнал не повторяется. Возвращает остановку; ответ,
 * пришедший после неё, не показывается - вошёл уже другой человек.
 */
export function startAvatarNotice(
  show: (action: AvatarAction) => void,
  gate?: NoticeGate,
): () => void {
  /** Сигнал пришёл, когда показать было нельзя. */
  let missed = false;
  let stopped = false;
  let busy = false;
  let again = false;

  async function take(): Promise<void> {
    if (busy) {
      again = true;
      return;
    }
    busy = true;
    do {
      // Сигналы одного такта сливаются; пришедший во время запроса даёт ещё один после него.
      await Promise.resolve();
      again = false;
      if (stopped) return;
      missed = gate !== undefined && !gate.ready();
      if (missed) continue;
      try {
        const res = await getChatHost().call('avatar_notice_take', {});
        const kind = (res as { kind?: unknown } | null | undefined)?.kind;
        if (!stopped && (kind === 'changed' || kind === 'deleted')) show(kind);
      } catch {
        // Тихо: повтор по следующему сигналу.
      }
    } while (again);
    busy = false;
  }

  const offs = [onOwnAvatarSignal(() => void take())];
  if (gate) offs.push(gate.onChange(() => void (missed && take())));
  return () => {
    stopped = true;
    for (const off of offs) off();
  };
}
