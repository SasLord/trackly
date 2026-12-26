// Модель панели форматирования «Aa» (UI-SPEC §9.2-§9.4, RTE-01..03). Чистые данные без рун,
// DOM и TipTap: порядок групп, названия, сочетания и текст ошибки ссылки закреплены гейтом
// check-chat-editor-schema (часть D). Исполнение команд — в editor/Toolbar.svelte.

import { isAllowedHref } from '../doc/docSchema';

/** Ширина ленты, ниже которой группы 3 и 4 уходят в «Ещё» (§9.2). */
export const OVERFLOW_WIDTH = 560;

/**
 * Ниже этой ширины «Начертание» тоже уходит в «Ещё», в ленте остаётся только «Обычный текст» (G-5).
 * Расчётное значение (около 150 px + 210 px + «Ещё» с запасом), в живом приложении не измерено.
 */
export const NARROW_WIDTH = 400;

export type ToolbarGroupId = 'style' | 'marks' | 'blocks' | 'insert';

export interface ToolbarButtonDef {
  id: string;
  /** Название по §9.2, дословно. */
  label: string;
  /** Сочетание для title («Ctrl+B» или «⌘B»); null, если сочетания нет. */
  shortcut: string | null;
  /** `label · shortcut` либо просто label. */
  title: string;
  /** Выпадающий список («Обычный текст ▾», «Выравнивание ▾»). */
  menu: boolean;
  /** Имя иконки ДС Link; у кнопок без иконки рисуется glyph. */
  icon: string | null;
  glyph: string | null;
}

export interface ToolbarGroup {
  id: ToolbarGroupId;
  buttons: ToolbarButtonDef[];
}

function shortcutText(letter: string, isMac: boolean): string {
  return isMac ? `⌘${letter}` : `Ctrl+${letter}`;
}

function btn(
  isMac: boolean,
  id: string,
  label: string,
  opts: { key?: string; menu?: boolean; icon?: string; glyph?: string } = {},
): ToolbarButtonDef {
  const shortcut = opts.key ? shortcutText(opts.key, isMac) : null;
  return {
    id,
    label,
    shortcut,
    title: shortcut ? `${label} · ${shortcut}` : label,
    menu: opts.menu === true,
    icon: opts.icon ?? null,
    glyph: opts.glyph ?? null,
  };
}

/** Четыре группы панели в порядке §9.2. */
export function toolbarGroups(isMac: boolean): ToolbarGroup[] {
  return [
    { id: 'style', buttons: [btn(isMac, 'style', 'Обычный текст', { menu: true })] },
    {
      id: 'marks',
      buttons: [
        btn(isMac, 'bold', 'Жирный', { key: 'B', glyph: 'Ж' }),
        btn(isMac, 'italic', 'Курсив', { key: 'I', glyph: 'К' }),
        btn(isMac, 'underline', 'Подчёркнутый', { key: 'U', glyph: 'Ч' }),
        btn(isMac, 'strike', 'Зачёркнутый', { glyph: 'З' }),
        btn(isMac, 'superscript', 'Верхний индекс', { glyph: 'x²' }),
        btn(isMac, 'subscript', 'Нижний индекс', { glyph: 'x₂' }),
      ],
    },
    {
      id: 'blocks',
      buttons: [
        btn(isMac, 'bulletList', 'Маркированный список', { icon: 'list-bullet' }),
        btn(isMac, 'orderedList', 'Нумерованный список', { icon: 'list-number' }),
        btn(isMac, 'blockquote', 'Цитата', { icon: 'quote' }),
        btn(isMac, 'outdent', 'Уменьшить отступ', { icon: 'indent-out' }),
        btn(isMac, 'indent', 'Увеличить отступ', { icon: 'indent-in' }),
        btn(isMac, 'align', 'Выравнивание', { menu: true, icon: 'align-left' }),
      ],
    },
    {
      id: 'insert',
      buttons: [
        btn(isMac, 'link', 'Ссылка', { key: 'K', icon: 'link' }),
        btn(isMac, 'code', 'Код', { icon: 'code' }),
        btn(isMac, 'codeBlock', 'Блок кода', { icon: 'code-block' }),
        btn(isMac, 'table', 'Таблица', { menu: true, icon: 'table' }),
      ],
    },
  ];
}

/** Кнопки плавающего меню по выделению (§9.3), по порядку. */
export const FLOATING_IDS = ['bold', 'italic', 'link', 'code'] as const;

export interface HeadingOption {
  id: string;
  label: string;
  /** 0 — обычный абзац, 1..6 — заголовок. */
  level: number;
}

export const headingOptions: HeadingOption[] = [
  { id: 'h0', label: 'Обычный текст', level: 0 },
  { id: 'h1', label: 'Заголовок 1', level: 1 },
  { id: 'h2', label: 'Заголовок 2', level: 2 },
  { id: 'h3', label: 'Заголовок 3', level: 3 },
  { id: 'h4', label: 'Заголовок 4', level: 4 },
  { id: 'h5', label: 'Заголовок 5', level: 5 },
  { id: 'h6', label: 'Заголовок 6', level: 6 },
];

export interface AlignOption {
  id: 'left' | 'center' | 'right';
  label: string;
}

export const alignOptions: AlignOption[] = [
  { id: 'left', label: 'По левому краю' },
  { id: 'center', label: 'По центру' },
  { id: 'right', label: 'По правому краю' },
];

/** Текст ошибки под полем «Адрес» (§9.4); перечень схем — по грамматике D-19. */
export const LINK_ERROR_TEXT =
  'Такую ссылку вставить нельзя: подходят адреса http://, https://, mailto:, file://сервер/папка и \\\\сервер\\папка.';

/** null — адрес разрешён и ссылка ставится; иначе текст ошибки. */
export function linkError(href: string): string | null {
  return isAllowedHref(href) ? null : LINK_ERROR_TEXT;
}

/**
 * Какие группы остаются в ленте, а какие уходят в «Ещё»: при ширине < 560 — 3 и 4,
 * при ширине < NARROW_WIDTH — ещё и 2.
 */
export function overflowGroups(width: number): {
  inline: ToolbarGroupId[];
  overflow: ToolbarGroupId[];
} {
  if (width < NARROW_WIDTH) {
    return { inline: ['style'], overflow: ['marks', 'blocks', 'insert'] };
  }
  if (width < OVERFLOW_WIDTH) {
    return { inline: ['style', 'marks'], overflow: ['blocks', 'insert'] };
  }
  return { inline: ['style', 'marks', 'blocks', 'insert'], overflow: [] };
}
