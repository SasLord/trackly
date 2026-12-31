// .svelte.ts extension REQUIRED — Svelte 5 runes.
//
// Настройки пользователя для раздела «Заявки» и решение о тостах «Новая заявка» и «Ваша заявка …»
// (Фаза 57, D-16, D-21; UI-SPEC §10.3). Одна копия на раздел: перечитывает её по сигналу и после
// обрыва связи chatNotifications, запущенный обеими оболочками.
import { apiCall } from '@trackly/transport/client';
import { DEFAULT_PREFS, normalizePrefs, type LinkPrefs } from '@trackly/link-design/prefs';
import { notifyPrefsFrom } from '@trackly/chat/policies/notifyPrefs';
import { registerUserScopedReset } from '@trackly/kit/stores/userScoped.svelte';
import { isMuted, refreshUnread, unreadStore } from '@trackly/requests/chat/unreadStore.svelte';

export const requestPrefs = $state<{ value: LinkPrefs }>({ value: DEFAULT_PREFS });

/** Последняя загрузка; null - её не было или она не удалась. */
let load: Promise<void> | null = null;
let seq = 0;
/** Поколение пользователя: события прежнего новому не показываются (T-57-32-01). */
let epoch = 0;

registerUserScopedReset(() => {
  epoch += 1;
  seq += 1;
  load = null;
  requestPrefs.value = DEFAULT_PREFS;
});

async function read(mine: number): Promise<void> {
  try {
    const res = await apiCall<unknown>('link_prefs_get', {});
    if (mine === seq) requestPrefs.value = normalizePrefs(res);
  } catch {
    // Остаются прежние настройки; следующее решение попробует прочитать снова.
    if (mine === seq) load = null;
  }
}

export function refreshRequestPrefs(): void {
  load = read(++seq);
}

/** Ждёт последнюю загрузку, в том числе начатую за время ожидания. */
export async function requestPrefsReady(): Promise<void> {
  if (load === null) refreshRequestPrefs();
  let waited: Promise<void> | null = null;
  while (load !== null && load !== waited) {
    waited = load;
    await waited;
  }
}

/**
 * Показывать ли тост заявки: общий выключатель, свой повод, а для статуса ещё и заглушение.
 * Настройки ни разу не прочитались - действуют умолчания, где всё включено. Это намеренно:
 * пропущенное уведомление хуже лишнего (57-REVIEW, IN-B3).
 */
export async function requestToastAllowed(
  reason: 'created' | 'status',
  requestId: number,
): Promise<boolean> {
  const mine = epoch;
  await requestPrefsReady();
  const { enabled, requests } = notifyPrefsFrom(requestPrefs.value);
  if (mine !== epoch || !enabled || !requests[reason]) return false;
  if (reason === 'created') return true;
  // Заглушённые заявки ещё не пришли. Второй раз - если ответ вытеснило обновление по событию.
  for (let i = 0; i < 2 && !unreadStore.loaded; i++) await refreshUnread();
  return mine === epoch && !isMuted(requestId);
}
