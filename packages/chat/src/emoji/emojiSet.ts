// Набор эмодзи чата и адреса картинок Twemoji (Phase 49, RTE-07). Без рун и DOM.
// `?url&no-inline`: иначе Vite встраивает малые SVG data-URL в JS-бандл (~+1 МБ), а файлы
// должны лежать в dist отдельно (CSP Link допускает img-src 'self' data:, но раздувать бандл незачем).
export * from './emojiData';

const urls = import.meta.glob('./svg/*.svg', {
  query: '?url&no-inline',
  import: 'default',
  eager: true,
}) as Record<string, string>;

/** Адрес svg-картинки эмодзи по hex; пустая строка, если файла нет. */
export function svgUrl(hex: string): string {
  return urls[`./svg/${hex}.svg`] ?? '';
}
