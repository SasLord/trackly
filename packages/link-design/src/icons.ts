// Набор иконок ДС Link: сетка 20x20, штрих 1.5, скруглённые концы (ДС §8).
// Данные узлов из утверждённого прототипа Фазы 46; рендер узлами Svelte, без сырой HTML-разметки.

export type IconNode =
  | { t: 'path'; d: string }
  | { t: 'circle'; cx: number; cy: number; r: number }
  | { t: 'rect'; x: number; y: number; w: number; h: number; rx?: number };

const p = (d: string): IconNode => ({ t: 'path', d });
const c = (cx: number, cy: number, r: number): IconNode => ({ t: 'circle', cx, cy, r });

export const ICONS = {
  search: [c(9, 9, 5.5), p('M13.2 13.2L17 17')],
  compose: [
    p(
      'M9 4H5a1.5 1.5 0 0 0-1.5 1.5v9.5A1.5 1.5 0 0 0 5 16.5h9.5A1.5 1.5 0 0 0 16 15v-4M14 3.5l2.5 2.5L9.5 13H7v-2.5z',
    ),
  ],
  pin: [p('M7.5 3h5l-.8 4.6L15 11v1.5H5V11l3.3-3.4zM10 12.5V17')],
  check: [p('M4.5 10.5l3.5 3.5 7.5-8')],
  'check-double': [p('M1.5 10.5L5 14l7-7.5M8.5 13.2l.8.8L17.5 6')],
  send: [p('M17 3L9 11M17 3l-5.5 14-2.5-6-6-2.5z')],
  'arrow-down': [p('M10 4v12M5 11l5 5 5-5')],
  'arrow-up': [p('M10 16V4M5 9l5-5 5 5')],
  group: [
    c(7.5, 7, 2.7),
    p(
      'M2.5 16c0-2.8 2.2-4.6 5-4.6s5 1.8 5 4.6M13 4.6a2.7 2.7 0 0 1 0 4.8M14.5 11.6c1.8.5 3 2 3 4.4',
    ),
  ],
  more: [p('M5 10v.1M10 10v.1M15 10v.1')],
  close: [p('M5 5l10 10M15 5L5 15')],
  'user-add': [c(8, 7, 3), p('M2.5 16.5c0-3 2.4-5 5.5-5 1 0 1.9.2 2.7.6M15 11v5M12.5 13.5h5')],
  leave: [
    p('M8 3.5H5A1.5 1.5 0 0 0 3.5 5v10A1.5 1.5 0 0 0 5 16.5h3M12.5 6.5L16 10l-3.5 3.5M16 10H8'),
  ],
  paperclip: [
    p(
      'M15.5 9.5l-5.7 5.7a3.2 3.2 0 0 1-4.5-4.5l6-6a2.1 2.1 0 0 1 3 3l-6 6a1 1 0 0 1-1.5-1.5l5.5-5.5',
    ),
  ],
  smile: [c(10, 10, 7), p('M7 11.5c.8 1.4 1.8 2 3 2s2.2-.6 3-2M7.5 8v.1M12.5 8v.1')],
  at: [c(10, 10, 3), p('M13 7v4.2a1.8 1.8 0 0 0 3.6 0V10a6.6 6.6 0 1 0-2.6 5.2')],
  info: [c(10, 10, 7), p('M10 9v4.5M10 6.5v.1')],
  warning: [p('M10 3l8 13.5H2zM10 8v4M10 14.2v.1')],
  trash: [p('M4 6h12M8 6V4h4v2M5.5 6l.7 10h7.6l.7-10M8.5 9v4.5M11.5 9v4.5')],
  lock: [p('M5.5 9h9v7.5h-9zM7.5 9V6.5a2.5 2.5 0 0 1 5 0V9')],
  spinner: [p('M10 3a7 7 0 1 0 7 7')],
  'list-bullet': [p('M7.5 5.5H16M7.5 10H16M7.5 14.5H16M4 5.5v.1M4 10v.1M4 14.5v.1')],
  'list-number': [
    p('M8 5.5h8M8 10h8M8 14.5h8M3.5 4.5l1-.7v3.4M3.5 11.5c0-1 2-1 2 0s-2 1.5-2 2.2h2'),
  ],
  quote: [p('M4.5 6.5h4v4h-2.5c0 1.2.7 2 2.5 2.2M11.5 6.5h4v4H13c0 1.2.7 2 2.5 2.2')],
  'indent-in': [p('M3.5 4.5h13M9 8.5h7.5M9 12h7.5M3.5 15.5h13M3.5 8l3 2.2-3 2.2z')],
  'indent-out': [p('M3.5 4.5h13M9 8.5h7.5M9 12h7.5M3.5 15.5h13M6.5 8l-3 2.2 3 2.2z')],
  'align-left': [p('M3.5 5h13M3.5 8.5h8M3.5 12h13M3.5 15.5h8')],
  'align-center': [p('M3.5 5h13M6 8.5h8M3.5 12h13M6 15.5h8')],
  'align-right': [p('M3.5 5h13M8.5 8.5h8M3.5 12h13M8.5 15.5h8')],
  link: [
    p(
      'M8.5 11.5a3 3 0 0 0 4.2 0l2.6-2.6a3 3 0 0 0-4.2-4.2L10 5.8M11.5 8.5a3 3 0 0 0-4.2 0l-2.6 2.6a3 3 0 0 0 4.2 4.2L10 14.2',
    ),
  ],
  code: [p('M7 6l-4 4 4 4M13 6l4 4-4 4')],
  'code-block': [p('M3.5 4.5h13v11h-13zM8 8l-2 2 2 2M12 8l2 2-2 2')],
  pencil: [p('M12.5 4.5l3 3L8 15H5v-3zM11 6l3 3')],
  reply: [p('M8.5 4L3.5 9l5 5M3.5 9H12a4.5 4.5 0 0 1 4.5 4.5V16')],
  'chevron-down': [p('M5 8l5 5 5-5')],
  bell: [p('M5 14h10l-1.3-1.8V8.5a3.7 3.7 0 0 0-7.4 0v3.7zM8.5 16.5a1.6 1.6 0 0 0 3 0')],
  'bell-off': [
    p(
      'M5 14h10l-1.3-1.8V8.5A3.7 3.7 0 0 0 10 4.8M6.3 8.5v3.7L5 14M8.5 16.5a1.6 1.6 0 0 0 3 0M3 3l14 14',
    ),
  ],
  heart: [
    p(
      'M10 16.5S3.5 12.6 3.5 7.9A3.2 3.2 0 0 1 10 6.5a3.2 3.2 0 0 1 6.5 1.4c0 4.7-6.5 8.6-6.5 8.6z',
    ),
  ],
} as const satisfies Record<string, readonly IconNode[]>;

export type IconName = keyof typeof ICONS;

/** Значок «группа» в аватаре комнаты рисуется как `group`. */
export const LINK_MARK_COUNT = 3;
