// Источник присутствия для аватаров (Фаза 55.2, ONL-01, D-09). Хост чата кладёт lookup в
// контекст, Avatar читает его сам: места вызова состояние не передают. Нет источника в
// контексте или нет записи о пользователе (null) - кружка нет (D-12).
// Чтение внутри lookup должно быть реактивным (runes), иначе кружки не обновятся.
import { getContext, setContext } from 'svelte';

export type PresenceState = 'online' | 'away' | 'offline';

export type PresenceLookup = (userId: number) => PresenceState | null;

const KEY = Symbol.for('lk-presence-source');

/** Вызывать при инициализации компонента-хоста (правило setContext). */
export function setPresenceSource(lookup: PresenceLookup): void {
  setContext(KEY, lookup);
}

export function getPresenceSource(): PresenceLookup | undefined {
  return getContext<PresenceLookup | undefined>(KEY);
}
