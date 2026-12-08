// Атрибуты корневого острова .lk-root (ДС Link §12).
// Чистая функция: перенос трёх проверок assertIsolation() прототипа Фазы 46.

export type Dir = 'A' | 'B' | 'V';
export type Theme = 'light' | 'dark';

export const DEFAULT_DIR: Dir = 'A';

export interface IslandInput {
  /** Тема Trackly: единственный источник data-theme острова. */
  trackly: Theme;
  /**
   * Тема окна Link. Принимается ради симметрии вызова, но СОЗНАТЕЛЬНО не читается:
   * тема окна Link на остров чата не влияет (ДС §12 п.3). Мутант «читает linkWindow»
   * ловит гейт check-lk-island.
   */
  linkWindow?: Theme;
  dir?: string;
}

export function normalizeDir(dir: string | undefined): Dir {
  return dir === 'B' || dir === 'V' ? dir : DEFAULT_DIR;
}

export function islandAttrs(input: IslandInput): { 'data-theme': Theme; 'data-dir': Dir } {
  return {
    'data-theme': input.trackly === 'dark' ? 'dark' : 'light',
    'data-dir': normalizeDir(input.dir),
  };
}
