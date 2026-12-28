// Уведомление о действии Администратора с фото вошедшего в браузере Trackly (Фаза 55.3, D-20,
// D-21, UI-SPEC §8.2): тост на любом экране, без фокуса окна - ещё и системное уведомление.
import { startAvatarNotice } from '@trackly/chat/avatar/notice';
import { AVATAR_NOTICE_TEXT, type AvatarAction } from '@trackly/chat/policies/notifyCards';
import { onPrefsSignal } from '@trackly/chat/stores/conversations.svelte';
import { pushToast, removeToast } from '@trackly/kit/stores/toast.svelte';
import { normalizePrefs } from '@trackly/link-design/prefs';
import { apiCall } from '@trackly/transport/client';
import {
  appHasFocus,
  canNotifyInBrowser,
  isDesktopApp,
  showSystemNotification,
} from '$lib/platform/systemNotify';

/**
 * Запускать для каждого вошедшего заново и до startAvatars. В десктопе не работает: без блокировки
 * своего профиля там нет, и он забрал бы показ у того, кому уведомление предназначено.
 */
export function startBrowserAvatarNotice(userId: number | null): () => void {
  if (isDesktopApp() || !userId) return () => {};
  let toastId: string | null = null;
  let enabled = true;

  // Настройка читается заранее: ответ avatar_notice_take повторить нельзя, он показывается сразу.
  async function loadPrefs(): Promise<void> {
    try {
      enabled = normalizePrefs(await apiCall<unknown>('link_prefs_get', {})).notifEnabled;
    } catch {
      // Настройка неизвестна: уведомление показывается.
    }
    if (!enabled) dropToast();
  }

  function dropToast(): void {
    if (toastId !== null) removeToast(toastId);
    toastId = null;
  }

  function showAvatarNotice(action: AvatarAction): void {
    if (!enabled) return;
    const text = AVATAR_NOTICE_TEXT[action];
    // pushToast сравнивает только текст: «изменил» остался бы рядом с «удалил».
    dropToast();
    toastId = pushToast('info', text, { sticky: true });
    if (!appHasFocus()) void showSystemNotification('Trackly', text);
  }

  // Запись достаётся первому спросившему. Скрытая вкладка берёт её, только если покажет системное
  // уведомление, иначе оставляет видимой вкладке или Link и спрашивает, когда станет видимой.
  const gate = {
    ready: () => document.visibilityState === 'visible' || (enabled && canNotifyInBrowser()),
    onChange(cb: () => void) {
      document.addEventListener('visibilitychange', cb);
      return () => document.removeEventListener('visibilitychange', cb);
    },
  };

  const offs = [onPrefsSignal(() => void loadPrefs()), startAvatarNotice(showAvatarNotice, gate)];
  void loadPrefs();
  return () => {
    for (const off of offs) off();
    dropToast();
  };
}
