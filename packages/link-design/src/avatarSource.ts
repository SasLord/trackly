// Источник фото для аватаров (Фаза 55.3, AVA-03, D-13). Хост кладёт функцию в контекст, Avatar
// читает её сам: места вызова фото не передают. Нет источника в контексте или нет фото у
// человека (null) - инициалы (D-19). В адресах уже есть версия фото.
// Чтение внутри функции должно быть реактивным (runes), иначе фото не обновится. После ресинка
// источник отдаёт новый объект AvatarUrls: по нему Avatar повторяет неудачную загрузку.
import { getContext, setContext } from 'svelte';

export interface AvatarUrls {
  /** Мелкая копия: размеры до 40. */
  small: string;
  /** Крупная копия: 64, 96 и просмотр. */
  large: string;
}

export type AvatarLookup = (userId: number) => AvatarUrls | null;

const KEY = Symbol.for('lk-avatar-source');

/** Вызывать при инициализации компонента-хоста (правило setContext). */
export function setAvatarSource(lookup: AvatarLookup): void {
  setContext(KEY, lookup);
}

export function getAvatarSource(): AvatarLookup | undefined {
  return getContext<AvatarLookup | undefined>(KEY);
}
