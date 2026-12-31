// Экран, которому принадлежат окна и меню (Фаза 57, WR-C2). Вкладки приложения не выгружаются, а
// прячутся; окна же перенесены в .lk-root и вместе с вкладкой не прячутся. Экран объявляет, показан
// ли он: окна на скрытом не рисуются и возвращаются вместе с ним, меню закрываются.
import { getContext, setContext } from 'svelte';

export const SURFACE = Symbol('lk-surface');

/** Зовёт корневой компонент экрана при создании. */
export function setSurface(shown: () => boolean): void {
  setContext(SURFACE, shown);
}

/** Показан ли экран, которому принадлежит компонент; вне такого экрана - всегда. */
export function getSurface(): () => boolean {
  return getContext<(() => boolean) | undefined>(SURFACE) ?? (() => true);
}
