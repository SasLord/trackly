// Уведомление о действии Администратора с фото вошедшего (Фаза 55.3, D-20, D-21): сервер хранит
// последнее действие и отдаёт его один раз, поэтому ответ показывается сразу.
import { getChatHost } from '../host';
import type { AvatarAction } from '../policies/notifyCards';
import { onOwnAvatarSignal } from '../stores/avatars.svelte';

/**
 * Запускать до startAvatars: прошедший сигнал не повторяется. Возвращает остановку; ответ,
 * пришедший после неё, не показывается - вошёл уже другой человек.
 */
export function startAvatarNotice(show: (action: AvatarAction) => void): () => void {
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

  const off = onOwnAvatarSignal(() => void take());
  return () => {
    stopped = true;
    off();
  };
}
