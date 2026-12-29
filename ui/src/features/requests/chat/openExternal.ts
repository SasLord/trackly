// Открытие внешней ссылки («О программе»). Лента чата открывает свои через packages/chat linkOpen.ts.
// В десктопе webview не должен уходить со страницы: клик перехватывается и адрес
// открывается во внешнем браузере. В LAN-браузере работает обычная ссылка target=_blank.

import { pushToast } from '@trackly/kit/stores/toast.svelte';

const isTauri = typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;

export function onExternalLinkClick(event: MouseEvent, href: string): void {
  if (!isTauri) return;
  // Только http(s): адрес задаёт вызывающий, проверка — второй рубеж (T-41.5-51).
  if (!/^https?:\/\//i.test(href)) {
    event.preventDefault();
    return;
  }
  event.preventDefault();
  void (async () => {
    try {
      const { open } = await import('@tauri-apps/plugin-shell');
      await open(href);
    } catch {
      // Адрес в тосте и в консоли не показываем: в ссылке могут быть токены (T-41.5-74).
      pushToast('error', 'Не удалось открыть ссылку');
    }
  })();
}
